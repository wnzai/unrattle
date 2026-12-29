// NODE_PATH=<playwright install>/node_modules node site/tests/visual_audit.pw.mjs <site-url>
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
const { chromium, webkit } = createRequire(import.meta.url)('playwright');
const root = new URL(process.argv[2] || 'http://127.0.0.1:8770/');
const viewports = [[1440,900],[1024,768],[390,844],[320,568]];
const themes = ['light','dark'];
const locales = ['en','zh-CN'];
const pages = [['home',''],['playground','playground/']];
const siteDir = new URL('../', import.meta.url).pathname;
const walkCss = dir => readdirSync(dir,{withFileTypes:true}).flatMap(e => { const p=join(dir,e.name); return e.isDirectory() ? walkCss(p) : e.isFile()&&e.name.endsWith('.css') ? [readFileSync(p,'utf8')] : []; });
const rawCss = walkCss(siteDir).join('\n');
const parseColor = (value) => { const m=value.match(/rgba?\(([^)]+)\)/); if(!m)return null; const p=m[1].split(/[\s,/]+/).filter(Boolean).map(Number); return p.length>3&&p[3]===0?null:p.slice(0,3); };
const warmRgb = ([r,g,b]) => { const rn=r/255,gn=g/255,bn=b/255,max=Math.max(rn,gn,bn),min=Math.min(rn,gn,bn),d=max-min; if(!d)return false; let h=0; if(max===rn)h=((gn-bn)/d)%6; else if(max===gn)h=(bn-rn)/d+2; else h=(rn-gn)/d+4; h=(h*60+360)%360; const l=(max+min)/2,s=d/(1-Math.abs(2*l-1)||1); return h>=18&&h<=58&&s>=0.16&&(r-b)>=5; };
assert.equal(warmRgb([244,239,230]),true); assert.equal(warmRgb([254,247,232]),true); assert.equal(warmRgb([20,17,14]),true); assert.equal(warmRgb([248,250,252]),false); assert.equal(warmRgb([11,11,14]),false);
const rawWarm = [...rawCss.matchAll(/#([0-9a-f]{6})\b/gi)].some(([,hex]) => { const n=[0,2,4].map(i=>parseInt(hex.slice(i,i+2),16)); return ['f4efe6','fef7e8','14110e'].includes(hex.toLowerCase()) || warmRgb(n); });
async function audit(browserType, engine) {
  let browser; try { browser=await browserType.launch({headless:true}); } catch { return {engine, skipped:true, checks:0, paletteWarm:0, contrast:0, touch:0, overflow:0, errors:0, focus:0, clipping:0, switching:0}; }
  const out={engine,skipped:false,checks:0,paletteWarm:rawWarm?1:0,contrast:0,touch:0,overflow:0,errors:0,focus:0,switching:0};
  for(const [name,path] of pages) for(const [width,height] of viewports) for(const theme of themes) for(const lang of locales) {
    const context=await browser.newContext({viewport:{width,height},colorScheme:theme,serviceWorkers:'block'});
    await context.addInitScript(() => { const bad='{"files":"<img src=x onerror=alert(1)>"'+'x'.repeat(300000); const xss=JSON.stringify({files:{'x.rs':'<script>alert(1)</script><img src=x onerror=alert(1)>'}}); for(const store of [localStorage,sessionStorage]) { store.setItem('unrattle-tab-draft',bad); store.setItem('unrattle-pending-reload',xss); } window.alert=()=>{ window.__auditAlert=true; }; });
    const page=await context.newPage(); const errors=[]; page.on('pageerror',e=>errors.push(e)); page.on('console',m=>{if(m.type()==='error')errors.push(new Error(m.text()));}); page.on('response',r=>{if(r.status()>=400 && new URL(r.url()).origin===root.origin && !(process.env.ALLOW_MISSING_WASM==='1'&&r.url().includes('/playground/pkg/')))errors.push(new Error(`HTTP ${r.status()} ${r.url()}`));});
    await page.goto(new URL(`${path}?lang=${lang}`,root).href,{waitUntil:'networkidle'}).catch(e=>errors.push(e));
    await page.keyboard.press('Tab');
    const focusMetrics=await page.evaluate(() => { const e=document.activeElement; if(!e||e===document.body)return 1; const s=getComputedStyle(e); return e.matches(':focus-visible') && (s.outlineStyle!=='none'&&parseFloat(s.outlineWidth)>=2 || s.boxShadow!=='none') ? 0 : 1; });
    const metrics=await page.evaluate((name) => {
      const parseColor=value=>{const m=value.match(/rgba?\(([^)]+)\)/);if(!m)return null;const p=m[1].split(/[\s,/]+/).filter(Boolean).map(Number);return p.length>3&&p[3]===0?null:p.slice(0,3)};
      const warmRgb=([r,g,b])=>{const rn=r/255,gn=g/255,bn=b/255,max=Math.max(rn,gn,bn),min=Math.min(rn,gn,bn),d=max-min;if(!d)return false;let h=0;if(max===rn)h=((gn-bn)/d)%6;else if(max===gn)h=(bn-rn)/d+2;else h=(rn-gn)/d+4;h=(h*60+360)%360;const l=(max+min)/2,s=d/(1-Math.abs(2*l-1)||1);return h>=18&&h<=58&&s>=.16&&(r-b)>=5};
      const visible=e=>{const s=getComputedStyle(e),r=e.getBoundingClientRect();return r.width>0&&r.height>0&&s.visibility!=='hidden'&&s.display!=='none'};
      const standalone=e=>!e.closest('p,li,dd,dt,figcaption') || e.matches('.btn,.hero-links a,nav a,header a');
      const interactive=[...document.querySelectorAll('button,select,[role="button"],nav a,header a:not(.brand),.hero-links a,.btn,.tabs button,.modes label')].filter(visible).filter(standalone);
      const touch=innerWidth<=390?interactive.filter(e=>{const r=e.getBoundingClientRect();return r.width<44||r.height<44}).length:0; const clipping=interactive.filter(e=>e.scrollHeight>e.clientHeight+2||e.scrollWidth>e.clientWidth+2).length;
      const colors=[...document.querySelectorAll('*')].flatMap(e=>{const s=getComputedStyle(e);return [s.color,s.backgroundColor,s.borderColor].map(parseColor).filter(Boolean)});
      const palette=colors.filter(warmRgb).length;
      const overflow=document.documentElement.scrollWidth>innerWidth?1:0;
      let contrast=0; const lum=x=>{x/=255;return x<=.03928?x/12.92:((x+.055)/1.055)**2.4};
      for(const e of document.querySelectorAll('p,h1,h2,h3,a,button,label,li,td,th')) if(visible(e)&&e.textContent.trim()){const fg=parseColor(getComputedStyle(e).color);let p=e,bg=null;while(p&&!bg){bg=parseColor(getComputedStyle(p).backgroundColor);p=p.parentElement}if(fg&&bg){const a=.2126*lum(fg[0])+.7152*lum(fg[1])+.0722*lum(fg[2]),b=.2126*lum(bg[0])+.7152*lum(bg[1])+.0722*lum(bg[2]);if((Math.max(a,b)+.05)/(Math.min(a,b)+.05)<4.5)contrast++}}
      let focus=0;
      let switching=0; if(name==='playground'){const tabs=[...document.querySelectorAll('.tabs button')];if(tabs.length>1){const before=tabs.map(t=>t.getAttribute('aria-pressed'));const target=tabs.find(t=>t.getAttribute('aria-pressed')!=='true')||tabs[1];target.click();const after=tabs.map(t=>t.getAttribute('aria-pressed'));if(target.getAttribute('aria-pressed')!=='true'||after.join()===before.join())switching=1}}
      return {touch,palette,overflow,contrast,focus,clipping,switching,alert:Boolean(window.__auditAlert)};
    },name);
    out.checks+=8; out.paletteWarm+=metrics.palette; out.contrast+=metrics.contrast; out.touch+=metrics.touch; out.overflow+=metrics.overflow; out.errors+=errors.length+(metrics.alert?1:0); out.focus+=metrics.focus+focusMetrics; out.switching+=metrics.switching; out.clipping=(out.clipping||0)+(metrics.clipping||0);
    await context.close();
  }
  await browser.close(); return out;
}
const results=[await audit(chromium,'chromium'),await audit(webkit,'webkit')];
console.log(JSON.stringify(results,null,2));
const ran=results.filter(r=>!r.skipped); assert.ok(ran.length,'No Playwright engine available');
for(const r of ran) for(const key of ['paletteWarm','contrast','touch','overflow','errors','focus','clipping','switching']) assert.equal(r[key],0,`${r.engine} ${key}: ${r[key]}`);
