"""Render docs/assets/hero.svg and hero-dark.svg from a real conversion.

    python3 -I scripts/brand/hero.py <unrattle-binary>

The left pane is upstream tests/first_programs/word_frequency/src/main.rt
(lines 4-21). The right pane is the same lines of the src/main.rs that the
given binary writes. Figures come from the README's upstream measurements.
"""
import html
import pathlib
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
SOURCE = ROOT / "tests/fixtures/official/first_programs/word_frequency"
FIRST, LAST = 4, 21  # 1-based line numbers shown in both panes
OFFICIAL, MATCHED, RUNNABLE, CRATES, SECONDS, LINES = 26, 84, 97, 690, "3.92", "76,595"

with tempfile.TemporaryDirectory() as temp:
    out = pathlib.Path(temp) / "wf"
    subprocess.run([sys.argv[1], "convert", str(SOURCE), "--out", str(out)],
                   check=True, capture_output=True)
    rust = (out / "src/main.rs").read_text().splitlines()
rattle = (SOURCE / "src/main.rt").read_text().splitlines()
assert len(rattle) == len(rust)

KEYWORDS = {"fn", "let", "mut", "const", "struct", "for", "in", "match", "use", "impl", "pub"}


def highlight(line, theme):
    """Small tokenizer: comments, strings, attributes and keywords."""
    out, i = [], 0
    while i < len(line):
        rest = line[i:]
        if rest.startswith("/*") or rest.startswith("//"):
            out.append(("cm", rest)); break
        if rest.startswith("#") and "[" in rest[:3]:
            end = rest.find("]") + 1
            out.append(("at", rest[:end])); i += end; continue
        if rest[0] == '"':
            end = rest.find('"', 1) + 1 or len(rest)
            out.append(("st", rest[:end])); i += end; continue
        if rest[0].isalpha() or rest[0] == "_":
            j = 0
            while j < len(rest) and (rest[j].isalnum() or rest[j] == "_"):
                j += 1
            word = rest[:j]
            out.append(("kw" if word in KEYWORDS else "tx", word)); i += j; continue
        out.append(("tx", rest[0])); i += 1
    return "".join(f'<tspan class="{k}">{html.escape(t)}</tspan>' if k != "tx" else html.escape(t)
                   for k, t in out)


THEMES = {
    "hero.svg": dict(bg="#f8fafc", panel="#ffffff", line="#e5e7eb", fg="#17191d", mut="#4a505b",
                     acc="#2563eb", kw="#1d4ed8", st="#047857", cm="#5c6370", at="#2f55c4",
                     hl="#eaf1fe", ok="#047857", tile="#17191d", tileStroke="none"),
    "hero-dark.svg": dict(bg="#0b0b0e", panel="#141419", line="#26262d", fg="#e8ebf1", mut="#a9b1bf",
                          acc="#60a5fa", kw="#93c5fd", st="#34d399", cm="#8f98a8", at="#9ab6ff",
                          hl="#172554", ok="#34d399", tile="#141419", tileStroke="#3a3f4a"),
}

W, H = 1200, 620
PANE_W, PANE_Y, PANE_H, ROW = 500, 150, 368, 16.5
for name, c in THEMES.items():
    s = [f'''<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" role="img" aria-labelledby="t d">
<title id="t">UnRattle: Rattle source in, portable Rust out</title>
<desc id="d">Upstream Rattle word_frequency source next to the Rust that UnRattle generates. The only change is the dialect line. {OFFICIAL}/{OFFICIAL} official first_programs and {MATCHED}/{RUNNABLE} upstream runnable programs print byte-identical output with 0 build failures; {CRATES} crates convert in {SECONDS} s.</desc>
<style>
.mono{{font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace}}
.sans{{font-family:ui-sans-serif,system-ui,-apple-system,"Segoe UI",Helvetica,Arial,sans-serif}}
.kw{{fill:{c["kw"]}}}.st{{fill:{c["st"]}}}.cm{{fill:{c["cm"]}}}.at{{fill:{c["at"]}}}
</style>
<rect width="{W}" height="{H}" fill="{c["bg"]}"/>
<g transform="translate(48 40)">
  <rect x="1" y="1" width="62" height="62" rx="13" fill="{c["tile"]}" stroke="{c["tileStroke"]}" stroke-width="2"/>
  <rect x="7" y="22" width="10" height="20" rx="5" fill="#e6e6ec"/>
  <rect x="20" y="15" width="12" height="34" rx="6" fill="#e6e6ec"/>
  <path d="M38 15 L54 32 L38 49" fill="none" stroke="#3b82f6" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"/>
</g>
<text x="130" y="80" class="sans" font-size="40" font-weight="800" letter-spacing="-1" fill="{c["fg"]}"><tspan fill="{c["acc"]}">Un</tspan>Rattle</text>
<text x="132" y="108" class="sans" font-size="19" fill="{c["mut"]}">Rattle's Rust dialect in, a plain Cargo project out. Offline, with a line-by-line report.</text>''']
    for k, (x, title, lines) in enumerate([(48, "word_frequency/src/main.rt · Rattle", rattle),
                                          (652, "wf-rs/src/main.rs · Standard Rust", rust)]):
        s.append(f'<rect x="{x}" y="{PANE_Y}" width="{PANE_W}" height="{PANE_H}" rx="12" fill="{c["panel"]}" stroke="{c["line"]}"/>')
        s.append(f'<text x="{x + 18}" y="{PANE_Y + 26}" class="mono" font-size="13" fill="{c["mut"]}">{html.escape(title)}</text>')
        s.append(f'<line x1="{x}" y1="{PANE_Y + 40}" x2="{x + PANE_W}" y2="{PANE_Y + 40}" stroke="{c["line"]}"/>')
        y = PANE_Y + 62
        for number in range(FIRST, LAST + 1):
            text = lines[number - 1]
            changed = rattle[number - 1] != rust[number - 1]
            if changed:
                s.append(f'<rect x="{x + 1}" y="{y - 12.5}" width="{PANE_W - 2}" height="{ROW}" fill="{c["hl"]}"/>')
            shown = text if len(text) <= 52 else text[:51] + "…"
            s.append(f'<text x="{x + 18}" y="{y}" class="mono" font-size="12.5" fill="{c["mut"]}" opacity=".7">{number:>2}</text>'
                     f'<text x="{x + 46}" y="{y}" class="mono" font-size="12.5" fill="{c["fg"]}" xml:space="preserve">{highlight(shown, c)}</text>')
            y += ROW
    s.append(f'''<circle cx="600" cy="{PANE_Y + PANE_H / 2}" r="34" fill="{c["bg"]}" stroke="{c["line"]}"/>
<path d="M588 {PANE_Y + PANE_H / 2 - 16} L606 {PANE_Y + PANE_H / 2} L588 {PANE_Y + PANE_H / 2 + 16}" fill="none" stroke="{c["acc"]}" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/>
<text x="48" y="588" class="sans" font-size="30" font-weight="800" fill="{c["ok"]}">{MATCHED}/{RUNNABLE}</text>
<text x="160" y="580" class="sans" font-size="15" fill="{c["fg"]}">upstream runnable programs print</text>
<text x="160" y="599" class="sans" font-size="15" fill="{c["fg"]}">byte-identical output ({OFFICIAL}/{OFFICIAL} official)</text>
<text x="456" y="588" class="sans" font-size="30" font-weight="800" fill="{c["acc"]}">{SECONDS} s</text>
<text x="568" y="580" class="sans" font-size="15" fill="{c["fg"]}">to convert {CRATES} upstream crates</text>
<text x="568" y="599" class="sans" font-size="15" fill="{c["fg"]}">({LINES} lines · 0 build failures)</text>
<text x="1152" y="580" text-anchor="end" class="sans" font-size="15" fill="{c["mut"]}">Highlighted: the only changed line.</text>
<text x="1152" y="599" text-anchor="end" class="sans" font-size="15" fill="{c["mut"]}">Proofs are reported, not carried over.</text>
</svg>
''')
    (ROOT / "docs/assets" / name).write_text("\n".join(s))
    print("wrote", name)
