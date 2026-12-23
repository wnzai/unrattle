// Hero conversion stage: scans the locked Rattle input line by line and
// reveals the converted Cargo project. Every line shown is real converter
// input or output (see tests/fixtures and the README's measurements).
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const hl = (s) => esc(s)
  .replace(/"([^"]*)"/g, '\u0001$1\u0002')
  .replace(/^(\s*)(pub fn|fn|struct|let|const|use|if)\b/, '$1<span class="k">$2</span>')
  .replace(/(\/\*.*\*\/)/, '<span class="c">$1</span>')
  .replace(/\u0001([^\u0002]*)\u0002/g, '<span class="g">"$1"</span>');

// in: [file, rows]; row = [lineNo, text, kind] where kind is
// 'shed' (removed), 'lock' (Rattle marker, removed), 'pin' (strict blocker) or ''.
const SCENES = [
  {
    name: 'word_frequency', open: 'playground/?example=word_frequency',
    in: [
      ['BUILD.bazel', 'Bazel', [[3, 'rattle_binary(', 'shed'], [4, '    name = "word_frequency",', 'shed'], [5, '    deps = ["@rattle//library/std"],', 'shed']]],
      ['src/main.rt', 'Rattle', [[4, '#![dialect(Rust)]', 'lock'], [11, 'struct WordCount {', ''], [12, '    word: String,', ''], [13, '    count: usize,', ''], [14, '}', ''], [16, 'fn normalize(word: &str) -> String {', '']]],
    ],
    out: [
      ['Cargo.toml', 'Cargo', [[1, '[package]', 1], [2, 'name = "word_frequency"', 1], [4, 'edition = "2024"', 1]]],
      ['src/main.rs', 'Rust', [[4, '/* UnRattle: Rust dialect (edition 2024). */', 1], [11, 'struct WordCount {'], [12, '    word: String,'], [13, '    count: usize,'], [14, '}'], [16, 'fn normalize(word: &str) -> String {']]],
    ],
    ok: true, cmd: 'cargo run --offline', badge: 'byte-identical to expected.txt', result: 'Words: 31 · Longest word: lighthouse',
  },
  {
    name: 'app + stats', open: 'playground/',
    in: [
      ['BUILD.bazel', 'Bazel', [[3, 'rattle_binary(', 'shed'], [5, '    deps = ["//stats"],', 'shed']]],
      ['src/main.rt', 'Rattle', [[1, '#![dialect(Rust)]', 'lock'], [5, '    println!("mean = {}", stats::mean(&xs));', '']]],
      ['stats/src/lib.rt', 'Rattle', [[1, '#![dialect(Rust)]', 'lock'], [3, 'pub fn mean(xs: &[i32]) -> f64 {', '']]],
    ],
    out: [
      ['Cargo.toml', 'Cargo', [[20, '[dependencies]', 1], [21, 'stats = { path = "crates/stats" }', 1]]],
      ['src/main.rs', 'Rust', [[1, '/* UnRattle: Rust dialect (edition 2024). */', 1], [5, '    println!("mean = {}", stats::mean(&xs));']]],
      ['crates/stats/src/lib.rs', 'Rust', [[1, '/* UnRattle: Rust dialect (edition 2024). */', 1], [3, 'pub fn mean(xs: &[i32]) -> f64 {']]],
    ],
    ok: true, cmd: 'cargo run --offline', badge: 'path dependency builds', result: 'mean = 2.8',
  },
  {
    name: 'contract.rt', open: 'playground/',
    in: [
      ['contract.rt', 'Rattle', [[1, '#![dialect(Rust)]', ''], [3, '#[total]', 'pin'], [4, 'pub fn max(x: u8, y: u8) -> u8', ''], [5, '    ensures { result ≡ specs.larger x y }', 'pin'], [6, '{', ''], [7, '    if x < y { y } else { x }', ''], [8, '}', '']]],
    ],
    out: [
      ['MIGRATION.md', 'strict', [
        [3, 'contract.rt:3 Unsupported Rattle attribute "#[total]"; Rust cannot enforce its verification obligations.', 'bad'],
        [5, 'contract.rt:5 ensures requires migration: strict conversion cannot preserve formal contracts.', 'bad'],
        [0, 'Nothing written. Exit status 1.'],
      ]],
    ],
    ok: false, cmd: 'unrattle convert contract.rt', badge: '2 blockers · lines 3, 5', result: 'no silent miscompile',
  },
];

const $ = (id) => document.getElementById(id);
const stage = $('stage');
if (stage) {
  const conv = stage.querySelector('.conv');
  const inBox = $('stage-in'), outBox = $('stage-out');
  const buttons = [...stage.querySelectorAll('[data-scene]')];
  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  let run = 0, current = 0, timer = 0, visible = true, hovering = false, userPicked = false;

  const file = (name, tag, on) => `<div class="file${on ? ' on' : ''}"><b>${esc(name)}</b><em>${esc(tag)}</em></div>`;
  const row = (n, text, cls) => `<div class="row ${cls}"><i>${n || ''}</i>${cls.includes('shed') || cls.includes('lock') ? '<s>' + hl(text) + '</s>' : hl(text)}</div>`;

  function render(scene, done) {
    inBox.innerHTML = '<div class="scan" aria-hidden="true"></div>' + scene.in.map(([f, t, rows]) =>
      file(f, t, true) + rows.map(([n, text, kind]) => row(n, text,
        done && kind ? (kind === 'pin' ? 'pin' : 'shed ' + kind) : (kind === 'lock' ? 'lock' : ''))).join('')).join('');
    outBox.innerHTML = scene.out.map(([f, t, rows]) =>
      file(f, t, done) + rows.map(([n, text, fx]) => row(n, text,
        (done ? 'on ' : '') + (fx === 'bad' ? 'bad' : fx ? 'fresh' : ''))).join('')).join('');
    $('stage-name').textContent = scene.name;
    const upstream = scene === SCENES[0];
    $('stage-sub').hidden = !upstream;
    stage.querySelector('.conv-foot a[download]').hidden = !upstream;
    const lang = document.documentElement.lang || 'en';
    $('stage-open').href = scene.open + (scene.open.includes('?') ? '&' : '?') + 'lang=' + encodeURIComponent(lang);
    $('stage-cmd').innerHTML = '<span class="p">$</span> ' + esc(scene.cmd);
    const badge = $('stage-badge');
    badge.className = 'badge ' + (scene.ok ? 'ok' : 'bad') + (done ? ' on' : '');
    badge.textContent = scene.badge;
    const result = $('stage-result');
    result.className = 'out' + (done ? ' on' : '');
    result.textContent = scene.result;
    conv.classList.toggle('done-ok', done && scene.ok);
    conv.classList.toggle('done-bad', done && !scene.ok);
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
        await wait(115, id);
        const kind = kinds[i];
        if (kind === 'pin') { el.className = 'row pin'; await wait(260, id); }
        else if (kind) { el.classList.add('shed'); }
      }
      const out = [...outBox.children];
      for (const el of out) {
        el.classList.add('on');
        await wait(el.classList.contains('file') ? 70 : 85, id);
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
    }, 4200);
  }

  buttons.forEach((b, i) => b.addEventListener('click', () => { userPicked = true; clearTimeout(timer); play(i); }));
  stage.addEventListener('pointerenter', () => { hovering = true; });
  stage.addEventListener('pointerleave', () => { hovering = false; });
  stage.addEventListener('focusin', () => { hovering = true; });
  stage.addEventListener('focusout', () => { hovering = false; });
  new IntersectionObserver(([e]) => { visible = e.isIntersecting; }).observe(stage);
  reduce.addEventListener('change', () => play(current));
  // Static markup already shows the finished first scene; animate it once on load.
  setTimeout(() => play(0), 500);
}
