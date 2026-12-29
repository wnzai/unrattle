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
const rawCss = readdirSync(siteDir, { withFileTypes:true }).flatMap(e => e.isFile() && e.name.endsWith('.css') ? [readFileSync(join(siteDir,e.name),'utf8')] : []).join('\n');
const parseColor = (value) => { const m=value.match(/rgba?\(([^)]+)\)/); if(!m)return null; const p=m[1].split(/[\s,/]+/).filter(Boolean).map(Number); return p.length>3&&p[3]===0?null:p.slice(0,3); };
const warmRgb = ([r,g,b]) => { const max=Math.max(r,g,b)/255,min=Math.min(r,g,b)/255,d=max-min; if(!d)return false; let h=0; if(max===r)h=((g-b)/(d*255))%6; else if(max===g)h=(b-r)/(d*255)+2; else h=(r-g)/(d*255)+4; h=(h*60+360)%360; const s=d/(max+min||1); return h>=18&&h<=58&&s>.22; };
const rawWarm = [...rawCss.matchAll(/#([0-9a-f]{6})\b/gi)].some(([,hex]) => { const n=[0,2,4].map(i=>parseInt(hex.slice(i,i+2),16)); return ['f4efe6','fef7e8','14110e'].includes(hex.toLowerCase()) || warmRgb(n); });
async function audit(browserType, engine) {
  let browser; try { browser=await browserType.launch({headless:true}); } catch { return {engine, skipped:true, checks:0, paletteWarm:0, contrast:0, touch:0, overflow:0, errors:0, focus:0, switching:0}; }
  const out={engine,skipped:false,checks:0,paletteWarm:rawWarm?1:0,contrast:0,touch:0,overflow:0,errors:0,focus:0,switching:0};
  for(const [name,path] of pages) for(const [width,height] of viewports) for(const theme of themes) for(const lang of locales) {
    const context=await browser.newContext({viewport:{width,height},colorScheme:theme,serviceWorkers:'block'});
    await context.addInitScript(() => { const bad='{"files":"<img src=x onerror=alert(1)>"'+'x'.repeat(300000); localStorage.setItem('unrattle-tab-draft',bad); sessionStorage.setItem('unrattle-tab-draft',bad); window.alert=()=>{ window.__auditAlert=true; }; });
    const page=await context.newPage(); const errors=[]; page.on('pageerror',e=>errors.push(e)); page.on('console',m=>{if(m.type()==='error'&&!m.text().includes('Failed to load resource'))errors.push(new Error(m.text()));});
    await page.goto(new URL(`${path}?lang=${lang}`,root).href,{waitUntil:'networkidle'}).catch(e=>errors.push(e));
    const metrics=await page.evaluate((name) => {
      const parseColor=value=>{const m=value.match(/rgba?\(([^)]+)\)/);if(!m)return null;const p=m[1].split(/[\s,/]+/).filter(Boolean).map(Number);return p.length>3&&p[3]===0?null:p.slice(0,3)};
      const warmRgb=([r,g,b])=>{const max=Math.max(r,g,b)/255,min=Math.min(r,g,b)/255,d=max-min;if(!d)return false;let h=0;if(max===r)h=((g-b)/(d*255))%6;else if(max===g)h=(b-r)/(d*255)+2;else h=(r-g)/(d*255)+4;h=(h*60+360)%360;return h>=18&&h<=58&&d/(max+min||1)>.22};
      const visible=e=>{const s=getComputedStyle(e),r=e.getBoundingClientRect();return r.width>0&&r.height>0&&s.visibility!=='hidden'&&s.display!=='none'};
      const standalone=e=>!e.closest('p,li,dd,dt,figcaption') || e.matches('.btn,.hero-links a,nav a,header a');
      const interactive=[...document.querySelectorAll('button,select,[role="button"],nav a,header a:not(.brand),.hero-links a,.btn,.tabs button,.modes label')].filter(visible).filter(standalone);
      const touch=innerWidth<=390?interactive.filter(e=>{const r=e.getBoundingClientRect();return r.width<44||r.height<44}).length:0;
      const colors=[...document.querySelectorAll('*')].flatMap(e=>{const s=getComputedStyle(e);return [s.color,s.backgroundColor,s.borderColor].map(parseColor).filter(Boolean)});
      const palette=colors.filter(warmRgb).length;
      const overflow=document.documentElement.scrollWidth>innerWidth?1:0;
      let contrast=0; const lum=x=>{x/=255;return x<=.03928?x/12.92:((x+.055)/1.055)**2.4};
      for(const e of document.querySelectorAll('p,h1,h2,h3,a,button,label,li,td,th')) if(visible(e)&&e.textContent.trim()){const fg=parseColor(getComputedStyle(e).color);let p=e,bg=null;while(p&&!bg){bg=parseColor(getComputedStyle(p).backgroundColor);p=p.parentElement}if(fg&&bg){const a=.2126*lum(fg[0])+.7152*lum(fg[1])+.0722*lum(fg[2]),b=.2126*lum(bg[0])+.7152*lum(bg[1])+.0722*lum(bg[2]);if((Math.max(a,b)+.05)/(Math.min(a,b)+.05)<4.5)contrast++}}
      let focus=0; const candidate=document.querySelector('button:not([disabled]),select,a[href]'); if(candidate){candidate.focus();const s=getComputedStyle(candidate);if(s.outlineStyle==='none'||parseFloat(s.outlineWidth)<2)focus=1}
      let switching=0; if(name==='playground'){const tabs=[...document.querySelectorAll('.tabs button')];if(tabs.length>1){const before=tabs.map(t=>t.getAttribute('aria-pressed'));tabs[0].click();const after=tabs.map(t=>t.getAttribute('aria-pressed'));if(after.join()===before.join())switching=1}}
      return {touch,palette,overflow,contrast,focus,switching,alert:Boolean(window.__auditAlert)};
    },name);
    out.checks+=7; out.paletteWarm+=metrics.palette; out.contrast+=metrics.contrast; out.touch+=metrics.touch; out.overflow+=metrics.overflow; out.errors+=errors.length+(metrics.alert?1:0); out.focus+=metrics.focus; out.switching+=metrics.switching;
    await context.close();
  }
  await browser.close(); return out;
}
const results=[await audit(chromium,'chromium'),await audit(webkit,'webkit')];
console.log(JSON.stringify(results,null,2));
const ran=results.filter(r=>!r.skipped); assert.ok(ran.length,'No Playwright engine available');
for(const r of ran) for(const key of ['paletteWarm','contrast','touch','overflow','errors','focus','switching']) assert.equal(r[key],0,`${r.engine} ${key}: ${r[key]}`);
