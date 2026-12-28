import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

export async function launchChrome(chrome, profile, download) {
  const STARTUP_TIMEOUT_MS = 30_000;
  const STDERR_LIMIT = 16_384;
  const startMs = Date.now();
  const chromeArgs = [
    '--headless=new',
    '--disable-gpu',
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-background-networking',
    '--disable-component-update',
    '--disable-sync',
    '--disable-extensions',
    '--disable-default-apps',
    '--metrics-recording-only',
    '--password-store=basic',
    '--use-mock-keychain',
    '--disable-dev-shm-usage',
    '--remote-debugging-port=0',
    `--user-data-dir=${profile}`,
    '--lang=en-US',
    'about:blank',
  ];
  const proc = spawn(chrome, chromeArgs, { stdio: ['ignore', 'pipe', 'pipe'] });
  let chromeStderr = '';
  let detectedBrowserWsUrl = null;
  let spawnError = null;
  let exitInfo = null;
  const captureOutput = (chunk) => {
    const text = chunk.toString('utf8');
    chromeStderr = (chromeStderr + text).slice(-STDERR_LIMIT);
    if (!detectedBrowserWsUrl) {
      const match = chromeStderr.match(/DevTools listening on (ws:\/\/[^\s]+)/);
      if (match) detectedBrowserWsUrl = match[1];
    }
  };
  proc.stderr.on('data', captureOutput);
  proc.stdout.on('data', captureOutput);
  proc.on('error', (err) => { spawnError = err; });
  proc.on('exit', (code, signal) => { exitInfo = { code, signal }; });

  function readDevToolsEndpoint() {
    if (detectedBrowserWsUrl) {
      return { port: Number(new URL(detectedBrowserWsUrl).port), browserWsUrl: detectedBrowserWsUrl };
    }
    const portFile = path.join(profile, 'DevToolsActivePort');
    if (fs.existsSync(portFile)) {
      const [portLine, wsPath] = fs.readFileSync(portFile, 'utf8').trim().split(/\r?\n/);
      const port = Number(portLine);
      if (Number.isInteger(port) && port > 0) {
        return { port, browserWsUrl: wsPath ? `ws://127.0.0.1:${port}${wsPath}` : null };
      }
    }
    return null;
  }

  async function fetchJson(endpoint, init = {}) {
    const res = await fetch(endpoint, { ...init, signal: AbortSignal.timeout(3000) });
    const text = await res.text();
    if (!res.ok) throw new Error(`${init.method ?? 'GET'} ${endpoint} -> HTTP ${res.status}: ${text.slice(0, 200)}`);
    return JSON.parse(text);
  }

  function openWebSocket(wsUrl, timeoutMs = 10_000) {
    return new Promise((resolve, reject) => {
      const socket = new WebSocket(wsUrl);
      const cleanup = () => {
        clearTimeout(timer);
        socket.removeEventListener('open', onOpen);
        socket.removeEventListener('error', onError);
        socket.removeEventListener('close', onClose);
      };
      const onOpen = () => { cleanup(); resolve(socket); };
      const onError = (event) => { cleanup(); reject(new Error(`WebSocket error on ${wsUrl}: ${event.message ?? 'connection failed'}`)); };
      const onClose = (event) => { cleanup(); reject(new Error(`WebSocket closed before opening (${event.code}) on ${wsUrl}`)); };
      const timer = setTimeout(() => {
        cleanup();
        socket.close();
        reject(new Error(`timed out after ${timeoutMs}ms opening WebSocket ${wsUrl}`));
      }, timeoutMs);
      socket.addEventListener('open', onOpen);
      socket.addEventListener('error', onError);
      socket.addEventListener('close', onClose);
    });
  }

  async function createTargetViaBrowserWs(browserWsUrl) {
    const browserWs = await openWebSocket(browserWsUrl, 5000);
    try {
      return await new Promise((resolve, reject) => {
        const timer = setTimeout(() => reject(new Error('timed out waiting for Target.createTarget')), 5000);
        browserWs.addEventListener('message', (event) => {
          const msg = JSON.parse(event.data);
          if (msg.id !== 1) return;
          clearTimeout(timer);
          if (msg.error) reject(new Error(`Target.createTarget failed: ${msg.error.message}`));
          else resolve(msg.result?.targetId);
        });
        browserWs.addEventListener('close', () => {
          clearTimeout(timer);
          reject(new Error('browser WebSocket closed during Target.createTarget'));
        }, { once: true });
        browserWs.send(JSON.stringify({ id: 1, method: 'Target.createTarget', params: { url: 'about:blank' } }));
      });
    } finally {
      browserWs.close();
    }
  }

  function formatChromeFailure(reason, details = {}) {
    const lines = [
      `Chrome startup failed after ${Date.now() - startMs}ms: ${reason}`,
      `binary: ${chrome}`,
      exitInfo ? `process exit: code=${exitInfo.code} signal=${exitInfo.signal}` : 'process state: still running',
    ];
    if (details.port) lines.push(`devtools port: ${details.port}`);
    if (details.lastTargets !== undefined) lines.push(`last /json/list: ${JSON.stringify(details.lastTargets)}`);
    if (details.lastError) lines.push(`last probe error: ${details.lastError}`);
    const stderrText = chromeStderr.trim();
    lines.push(`chrome stderr:\n${stderrText || '(empty)'}`);
    return lines.join('\n');
  }

  async function waitForPageTarget() {
    const deadline = startMs + STARTUP_TIMEOUT_MS;
    let port = null;
    let browserWsUrl = null;
    let lastTargets;
    let lastError = null;
    let emptyListSince = null;

    while (Date.now() < deadline) {
      if (spawnError) throw new Error(formatChromeFailure(`spawn error: ${spawnError.message}`));
      if (exitInfo) throw new Error(formatChromeFailure('process exited before DevTools became ready'));

      const endpoint = readDevToolsEndpoint();
      if (endpoint) {
        port = endpoint.port;
        browserWsUrl = endpoint.browserWsUrl ?? browserWsUrl;
      }
      if (!port) {
        await sleep(100);
        continue;
      }

      try {
        const targets = await fetchJson(`http://127.0.0.1:${port}/json/list`);
        lastTargets = Array.isArray(targets) ? targets.map((t) => ({ id: t.id, type: t.type, url: t.url })) : targets;
        const page = Array.isArray(targets) ? targets.find((t) => t.type === 'page' && t.webSocketDebuggerUrl) : null;
        if (page) return { target: page, port, source: 'existing-page' };

        // DevTools is up without a page target yet: give about:blank a brief moment,
        // then explicitly create a page target via PUT /json/new or CDP Target.createTarget.
        emptyListSince ??= Date.now();
        if (Date.now() - emptyListSince >= 400) {
          try {
            const created = await fetchJson(`http://127.0.0.1:${port}/json/new?about:blank`, { method: 'PUT' });
            if (created?.webSocketDebuggerUrl) return { target: created, port, source: 'put-json-new' };
          } catch (putErr) {
            lastError = putErr.message;
            try {
              const version = await fetchJson(`http://127.0.0.1:${port}/json/version`);
              const wsEndpoint = version.webSocketDebuggerUrl ?? browserWsUrl;
              if (wsEndpoint) {
                const targetId = await createTargetViaBrowserWs(wsEndpoint);
                const refreshed = await fetchJson(`http://127.0.0.1:${port}/json/list`);
                const created = Array.isArray(refreshed)
                  ? refreshed.find((t) => (t.id === targetId || t.type === 'page') && t.webSocketDebuggerUrl)
                  : null;
                if (created) return { target: created, port, source: 'cdp-create-target' };
              }
            } catch (cdpErr) {
              lastError = `${putErr.message}; ${cdpErr.message}`;
            }
          }
        }
      } catch (err) {
        lastError = err.message;
      }
      await sleep(150);
    }
    throw new Error(formatChromeFailure(`timed out after ${STARTUP_TIMEOUT_MS}ms waiting for a page target`, { port, lastTargets, lastError }));
  }

  let ws;
  let id = 0; const pending = new Map(); const requests = []; const errors = [];
  const send = (method, params = {}) => new Promise((resolve, reject) => {
    if (!ws || ws.readyState !== WebSocket.OPEN) return reject(new Error(`CDP socket not open for ${method}`));
    pending.set(++id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params }));
  });
  async function js(expression) {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.error) throw new Error(r.error.message);
    if (r.result.exceptionDetails) throw new Error(`${expression}: ${r.result.exceptionDetails.exception?.description}`);
    return r.result.result.value;
  }
  // Polls until the expression is truthy. Errors count as "not yet": right after a
  // navigation the old document or about:blank may still be current.
  async function until(expression, what, ms = 20000) {
    let last = '';
    for (let t = 0; t < ms; t += 100) {
      try { if (await js(expression)) return; } catch (error) { last = error.message; }
      await sleep(100);
    }
    throw new Error(`timed out waiting for ${what} ${last}`);
  }
  async function close({ preserveProfile = false } = {}) {
    // localStorage writes can still be queued when the renderer reports success.
    // Let Chrome flush its profile and release the lock before a restart.
    const exited = new Promise((resolve) => proc.once('exit', resolve));
    const waitForExit = (ms) => Promise.race([exited, sleep(ms, undefined, { ref: false })]);
    if (!exitInfo && ws?.readyState === WebSocket.OPEN) {
      // Chrome can close the transport before acknowledging Browser.close.
      void send('Browser.close').catch(() => {});
      await waitForExit(5000);
    }
    ws?.close();
    if (!exitInfo) {
      proc.kill('SIGTERM');
      await waitForExit(3000);
    }
    if (!exitInfo) {
      proc.kill('SIGKILL');
      await waitForExit(1000);
    }
    if (preserveProfile && exitInfo?.code !== 0) {
      throw new Error(formatChromeFailure('Chrome did not exit cleanly before reopening the profile'));
    }
  }

  try {
    const { target, port, source: targetSource } = await waitForPageTarget();
    let browserVersion = 'unknown';
    try { browserVersion = (await fetchJson(`http://127.0.0.1:${port}/json/version`)).Browser ?? browserVersion; } catch {}
    console.log(`# chrome ready in ${Date.now() - startMs}ms (${browserVersion}, target=${targetSource})`);
    ws = await openWebSocket(target.webSocketDebuggerUrl);
    ws.addEventListener('message', (e) => {
      const m = JSON.parse(e.data);
      if (pending.has(m.id)) { pending.get(m.id).resolve(m); pending.delete(m.id); }
      if (m.method === 'Network.requestWillBeSent') requests.push(m.params.request.url);
      if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
      if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') errors.push(m.params.args.map((a) => a.value ?? a.description).join(' '));
    });
    ws.addEventListener('close', () => {
      for (const { reject } of pending.values()) reject(new Error('CDP WebSocket closed unexpectedly'));
      pending.clear();
    });
    await send('Network.enable'); await send('Runtime.enable'); await send('Page.enable');
    await send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: download, eventsEnabled: true });
    return { ws, send, js, until, requests, errors, close };
  } catch (error) {
    await close();
    throw error;
  }
}
