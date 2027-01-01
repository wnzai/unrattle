// Hero conversion stage: highlights ONLY real Rattle -> Rust diffs, Cargo
// outputs, and strict-mode diagnostics from repository fixtures (verbatim
// lines and line numbers, no fake timings, no edition year in visual examples,
// never conflating syntax conversion with compilation or formal proofs).
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const hl = (s) => esc(s)
  .replace(/"([^"]*)"/g, '\u0001$1\u0002')
  .replace(/^(\s*)(pub fn|fn|struct|let|const|use|if|mod|pub mod)\b/, '$1<span class="k">$2</span>')
  .replace(/(\/\*.*\*\/|\/\/.*$)/, '<span class="c">$1</span>')
  .replace(/\u0001([^\u0002]*)\u0002/g, '<span class="g">"$1"</span>');

// in: [file, tag, rows]; row = [lineNo, text, kind] where kind is
// 'shed' (removed), 'lock' (Rattle marker removed), 'pin' (strict blocker), 'ctx' (compact context), or ''.
// out: [file, tag, rows]; row = [lineNo, text, fx] where fx is 1 ('fresh'), 'wrap' ('fresh wrap'), 'bad', or undefined.
const SCENES = [
  {
    name: 'word_frequency', open: 'playground/?example=word_frequency',
    hudOk: 'Syntax converted', hudScanning: 'scanning…',
    in: [
      ['BUILD.bazel', 'removed', [[6, 'program_test(', 'shed'], [7, '    name = "word_frequency",', 'shed'], [9, '    deps = ["//library/std"],', 'shed']]],
      ['src/main.rt', '.rt → .rs', [[4, '#![dialect(Rust)]', 'lock'], ['…', '// 66 other lines kept unchanged', 'ctx']]],
    ],
    out: [
      ['Cargo.toml', 'new', [[2, 'name = "word_frequency"', 1], [8, 'overflow-checks = true', 1], [9, 'panic = "abort"', 1]]],
      ['src/main.rs', 'lowered', [[4, '/* UnRattle: #![dialect(Rust)] removed; edition is set in Cargo.toml. */', 'wrap']]],
      ['MIGRATION.md', 'report', [[15, 'src/main.rt -> src/main.rs', 1]]],
    ],
    ok: true, cmd: 'cargo check --offline && cargo run --offline', badge: 'CLI stdout matches expected.txt', result: 'Words: 31 · Longest word: lighthouse',
  },
  {
    name: 'modules', open: 'playground/?example=samples/modules',
    hudOk: '4 files converted', hudScanning: 'scanning…',
    in: [
      ['src/main.rt', '.rt → .rs', [[1, '#![dialect(Rust)]', 'lock'], [3, 'mod geometry;', 'ctx'], [4, 'mod report;', 'ctx']]],
      ['src/geometry/mod.rt', '.rt → .rs', [[1, '#![dialect(Rust)]', 'lock']]],
      ['src/report.rt', '.rt → .rs', [[1, '#![dialect(Rust)]', 'lock']]],
    ],
    out: [
      ['Cargo.toml', 'new', [[2, 'name = "modules"', 1], [8, 'overflow-checks = true', 1], [9, 'panic = "abort"', 1]]],
      ['src/main.rs', 'lowered', [[1, '/* UnRattle: #![dialect(Rust)] removed; edition is set in Cargo.toml. */', 'wrap']]],
      ['MIGRATION.md', 'report', [[5, '4 source file(s) convertible, 0 blocked', 'wrap']]],
    ],
    ok: true, cmd: 'cargo check --offline && cargo run --offline', badge: '4 modules match expected.txt', result: 'total: 7.14',
  },
  {
    name: 'contract.rt', open: 'playground/?example=rejected/contract',
    hudOk: 'Blocked · 0 written', hudScanning: 'auditing…',
    in: [
      ['contract.rt', 'Rattle', [[1, '#![dialect(Rust)]', ''], [3, '#[total]', 'pin'], [4, 'pub fn max(x: u8, y: u8) -> u8', 'ctx'], [5, '    ensures { result ≡ specs.larger x y }', 'pin']]],
    ],
    out: [
      ['MIGRATION.md', 'strict · 0 written', [
        [3, 'contract.rt:3: Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations. [rejected]', 'bad'],
        [5, 'contract.rt:5: ensures clause needs migration because strict conversion cannot preserve formal contracts: "result ≡ specs.larger x y" [rejected]', 'bad'],
        ['—', 'No project written.'],
      ]],
    ],
    ok: false, cmd: 'unrattle convert contract.rt', badge: '2 blockers · lines 3, 5', result: 'proofs never silently dropped',
  },
];

const $ = (id) => document.getElementById(id);
const stage = $('stage');
if (stage) {
  const conv = stage.querySelector('.conv');
  const inBox = $('stage-in'), outBox = $('stage-out');
  const hudVerdict = $('hud-verdict');
  const buttons = [...stage.querySelectorAll('[data-scene]')];
  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  let run = 0, current = 0, timer = 0, visible = true, hovering = false, userPicked = false;

  const file = (name, tag, on) => `<div class="file${on ? ' on' : ''}"><b>${esc(name)}</b><em>${esc(tag)}</em></div>`;
  const row = (n, text, cls) => `<div class="row ${cls}"><i>${n || ''}</i>${cls.includes('shed') || cls.includes('lock') ? '<s>' + hl(text) + '</s>' : hl(text)}</div>`;
  const outClass = (done, fx) => (done ? 'on ' : '') + (fx === 'bad' ? 'bad' : fx === 'wrap' ? 'fresh wrap' : fx ? 'fresh' : '');

  function setHud(mode, text) {
    if (hudVerdict) {
      hudVerdict.className = 'hud-verdict ' + mode;
      hudVerdict.textContent = text;
    }
  }

  function render(scene, done) {
    inBox.innerHTML = '<div class="scan" aria-hidden="true"></div>' + scene.in.map(([f, t, rows]) =>
      file(f, t, true) + rows.map(([n, text, kind]) => row(n, text,
        done && kind && kind !== 'ctx' ? (kind === 'pin' ? 'pin' : 'shed ' + kind) : kind)).join('')).join('');
    outBox.innerHTML = scene.out.map(([f, t, rows]) =>
      file(f, t, done) + rows.map(([n, text, fx]) => row(n, text, outClass(done, fx))).join('')).join('');
    $('stage-name').textContent = scene.name;
    const upstream = scene === SCENES[0];
    $('stage-sub').hidden = !upstream;
    stage.querySelector('.conv-foot a[download]').hidden = !upstream;
    const lang = document.documentElement.lang || new URL(location.href).searchParams.get('lang') || 'en';
    const playgroundOrigin = lang === 'zh-CN' || lang === 'zh-TW' ? 'https://unrattle.pages.dev' : '';
    $('stage-open').href = playgroundOrigin + '/' + scene.open + (scene.open.includes('?') ? '&' : '?') + 'lang=' + encodeURIComponent(lang);
    $('stage-cmd').innerHTML = '<span class="p">$</span> ' + esc(scene.cmd);
    const badge = $('stage-badge');
    badge.className = 'badge ' + (scene.ok ? 'ok' : 'bad') + (done ? ' on' : '');
    badge.textContent = scene.badge;
    const result = $('stage-result');
    result.className = 'out' + (done ? ' on' : '');
    result.textContent = scene.result;
    conv.classList.toggle('done-ok', done && scene.ok);
    conv.classList.toggle('done-bad', done && !scene.ok);
    if (done) {
      const label = upstream && hudVerdict?.dataset.localized ? hudVerdict.dataset.localized : scene.hudOk;
      setHud(scene.ok ? 'ok' : 'bad', label);
    } else {
      setHud('scanning', scene.hudScanning);
    }
  }

  const wait = (ms, id) => new Promise((resolve, reject) => setTimeout(() => (id === run ? resolve() : reject()), ms));

  async function play(index) {
    const id = ++run;
    current = index;
    buttons.forEach((b, i) => b.setAttribute('aria-pressed', String(i === index)));
    const scene = SCENES[index];
    render(scene, false);
    if (reduce.matches) { render(scene, true); return; }
    try {
      conv.classList.add('running');
      const scan = inBox.querySelector('.scan');
      const inRows = [...inBox.querySelectorAll('.row')];
      const kinds = scene.in.flatMap(([, , rows]) => rows.map((r) => r[2]));
      for (const [i, el] of inRows.entries()) {
        scan.style.transform = `translateY(${el.offsetTop}px)`;
        await wait(95, id);
        const kind = kinds[i];
        if (kind === 'pin') { el.className = 'row pin'; await wait(200, id); }
        else if (kind && kind !== 'ctx') { el.classList.add('shed'); }
      }
      const out = [...outBox.children];
      for (const el of out) {
        el.classList.add('on');
        await wait(el.classList.contains('file') ? 55 : 65, id);
      }
      conv.classList.remove('running');
      render(scene, true);
    } catch { /* superseded by a newer run */ } finally {
      if (id === run) conv.classList.remove('running');
    }
    schedule();
  }

  function schedule() {
    clearTimeout(timer);
    if (reduce.matches || userPicked) return;
    timer = setTimeout(() => {
      if (!visible || hovering || document.hidden) return schedule();
      play((current + 1) % SCENES.length);
    }, 5200);
  }

  buttons.forEach((b, i) => b.addEventListener('click', () => { userPicked = true; clearTimeout(timer); play(i); }));
  stage.addEventListener('pointerenter', () => { hovering = true; });
  stage.addEventListener('pointerleave', () => { hovering = false; });
  stage.addEventListener('focusin', () => { hovering = true; });
  stage.addEventListener('focusout', () => { hovering = false; });
  new IntersectionObserver(([e]) => { visible = e.isIntersecting; }).observe(stage);
  reduce.addEventListener('change', () => play(current));
  setTimeout(() => play(0), 350);
}
