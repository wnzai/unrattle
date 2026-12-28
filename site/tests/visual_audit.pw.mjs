// NODE_PATH=<playwright install>/node_modules node site/tests/visual_audit.pw.mjs <site-url>
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
const { chromium, webkit } = createRequire(import.meta.url)('playwright');
const root = new URL(process.argv[2] || 'http://127.0.0.1:8770/');
const viewports = [[1440,900],[1024,768],[390,844],[320,568]];
const themes = ['light','dark'];
const locales = ['en','zh-CN'];
const pages = [['home',''],['playground','playground/']];
async function audit(browserType, engine) {
  let browser; try { browser=await browserType.launch({headless:true}); } catch { return {engine, skipped:true, checks:0, paletteWarm:0, contrast:0, touch:0, overflow:0, errors:0}; }
  const out={engine,skipped:false,checks:0,paletteWarm:0,contrast:0,touch:0,overflow:0,errors:0};
  for(const [name,path] of pages) for(const [width,height] of viewports) for(const theme of themes) for(const lang of locales) {
    const context=await browser.newContext({viewport:{width,height},colorScheme:theme,serviceWorkers:'block'});
    await context.addInitScript(() => { sessionStorage.setItem('unrattle-tab-draft','{"files":"<img src=x onerror=alert(1)>"' + 'x'.repeat(300000)); });
    const page=await context.newPage(); const errors=[]; page.on('pageerror',e=>errors.push(e)); page.on('console',m=>{if(m.type()==='error' && !m.text().includes('Failed to load resource'))errors.push(new Error(m.text()));});
    await page.goto(new URL(`${path}?lang=${lang}`,root).href,{waitUntil:'networkidle'}).catch(e=>errors.push(e));
    const metrics=await page.evaluate(() => {
      const visible=(e)=>{const s=getComputedStyle(e),r=e.getBoundingClientRect();return r.width>0&&r.height>0&&s.visibility!=='hidden'&&s.display!=='none'};
      const interactive=[...document.querySelectorAll('a,button,select,input,textarea,[role="button"]')].filter(visible).filter(e=>!e.matches('[type=hidden]'));
      const touch=innerWidth<=390 ? interactive.filter(e=>{const r=e.getBoundingClientRect();return r.width<44||r.height<44}).length : 0;
      const warm=/\#(?:f4efe6|fef7e8|14110e|c[89ab][0-9a-f]{4}|d[89ab][0-9a-f]{4})/i;
      const palette=[...document.querySelectorAll('*')].flatMap(e=>{const s=getComputedStyle(e);return [s.color,s.backgroundColor,s.borderColor,s.backgroundImage]}).filter(v=>warm.test(v)).length;
      const overflow=document.documentElement.scrollWidth>innerWidth?1:0;
      let contrast=0; const parse=(v)=>{const m=v.match(/rgba?\(([^)]+)\)/);if(!m)return null;const n=m[1].split(',').map(Number);return n.length>3&&n[3]===0?null:n.slice(0,3)};
      for(const e of document.querySelectorAll('p,h1,h2,h3,a,button,label,li,td,th')) if(visible(e)&&e.textContent.trim()){let p=e;let fg=parse(getComputedStyle(e).color),bg=null;while(p&&!bg){bg=parse(getComputedStyle(p).backgroundColor);p=p.parentElement}if(fg&&bg){const l=x=>{x=x/255;return x<=.03928?x/12.92:((x+.055)/1.055)**2.4};const a=.2126*l(fg[0])+.7152*l(fg[1])+.0722*l(fg[2]);const b=.2126*l(bg[0])+.7152*l(bg[1])+.0722*l(bg[2]);if((Math.max(a,b)+.05)/(Math.min(a,b)+.05)<4.5)contrast++}}
      return {touch,palette,overflow,contrast};
    });
    out.checks+=4; out.paletteWarm+=metrics.palette; out.contrast+=metrics.contrast; out.touch+=metrics.touch; out.overflow+=metrics.overflow; out.errors+=errors.length;
    await context.close();
  }
  await browser.close(); return out;
}
const results=[await audit(chromium,'chromium'),await audit(webkit,'webkit')];
console.log(JSON.stringify(results,null,2));
assert.equal(results.filter(r=>!r.skipped).length>0,true,'No Playwright engine available');
assert.equal(results.flatMap(r=>r.skipped?[]:[r.errors]).reduce((a,b)=>a+b,0),0,'console/page errors detected');
