"""Run the README demo commands for real and render their output as an SVG terminal.

    python3 -I scripts/brand/terminal.py <unrattle-binary> docs/assets/terminal.svg [terminal.cast]

With a third argument it also writes an asciicast v2 recording of the same
captured output, typed out command by command. Render it to a GIF with agg
(https://github.com/asciinema/agg), headless:

    agg --font-size 15 --theme 101216,c9d1dc terminal.cast docs/assets/terminal.gif

Needs cargo on PATH. Every line in the image is captured from these commands;
the reject step is filtered to the report lines with grep-like matching.
"""
import html
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
BIN = str(pathlib.Path(sys.argv[1]).resolve())
OUT = pathlib.Path(sys.argv[2])
CAST = pathlib.Path(sys.argv[3]) if len(sys.argv) > 3 else None

work = pathlib.Path(tempfile.mkdtemp())
shutil.copytree(ROOT / "tests/fixtures/official/first_programs/word_frequency", work / "word_frequency")
shutil.copy(ROOT / "tests/fixtures/rejected/linear_drop.rt", work)
env = dict(os.environ, PATH=os.path.dirname(BIN) + os.pathsep + os.environ["PATH"])


def run(shown, actual=None, keep=None, cwd=work):
    result = subprocess.run(actual or shown, shell=True, cwd=cwd, env=env,
                            capture_output=True, text=True)
    lines = (result.stdout + result.stderr).splitlines()
    if keep:
        lines = [line.strip() for line in lines if keep(line)]
    return shown, lines, result.returncode


steps = [
    ("Create an example crate", [run("unrattle new hello")]),
    ("Convert it and run the Rust", [
        run("unrattle convert hello --out hello-rs"),
        run("cd hello-rs && cargo run -q"),
    ]),
    ("Upstream program: output matches expected.txt", [
        run("unrattle convert word_frequency --out wf-rs"),
        run("cd wf-rs && cargo run -q | diff - ../word_frequency/expected.txt && echo identical",
            "cd wf-rs && cargo run -q 2>/dev/null | diff - ../word_frequency/expected.txt && echo identical"),
    ]),
    ("Strict mode rejects what it cannot translate, with the line", [
        run("unrattle convert linear_drop.rt --out drop-rs",
            keep=lambda line: "[rejected]" in line or "No project written" in line),
    ]),
]
shutil.rmtree(work)

WIDTH, PAD, LINE, CHARS = 1000, 24, 19, 112
rows = []  # (kind, text, step index)
for index, (title, commands) in enumerate(steps):
    rows.append(("title", f"# {index + 1}. {title}", index))
    for shown, lines, code in commands:
        rows.append(("cmd", shown, index))
        for line in lines:
            kind = "bad" if "[rejected]" in line else "out"
            while len(line) > CHARS:
                cut = line.rfind(" ", 0, CHARS)
                cut = cut if cut > 40 else CHARS
                rows.append((kind, line[:cut], index))
                line = "  " + line[cut:].lstrip()
            rows.append((kind, line, index))
        rows.append(("exit", f"exit {code}", index))
    rows.append(("gap", "", index))
rows.pop()

height = 44 + PAD + LINE * len(rows) + PAD
parts = [f'''<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{height}" viewBox="0 0 {WIDTH} {height}" role="img" aria-labelledby="t d">
<title id="t">UnRattle terminal session</title>
<desc id="d">Recorded output of unrattle new, unrattle convert, cargo run matching upstream expected output, and a strict-mode rejection that names line 3.</desc>
<style>
text{{font:13px/1 ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;white-space:pre}}
.title{{fill:#8f98a8}}.cmd{{fill:#f4efe6}}.p{{fill:#f08a4b}}.out{{fill:#c9d1dc}}.bad{{fill:#ff9a9a}}
.exit{{fill:#9be0b6}}.exit.nz{{fill:#ff9a9a}}
</style>
<rect width="{WIDTH}" height="{height}" rx="12" fill="#101216"/>
<rect x=".5" y=".5" width="{WIDTH - 1}" height="{height - 1}" rx="11.5" fill="none" stroke="#2c323d"/>
<circle cx="22" cy="22" r="6" fill="#ff5f57"/><circle cx="42" cy="22" r="6" fill="#febc2e"/><circle cx="62" cy="22" r="6" fill="#28c840"/>
<text x="{WIDTH // 2}" y="27" text-anchor="middle" class="title">unrattle — recorded session</text>
<line x1="0" y1="44" x2="{WIDTH}" y2="44" stroke="#2c323d"/>''']
y = 44 + PAD + 13
for kind, text, index in rows:
    escaped = html.escape(text)
    if kind == "cmd":
        parts.append(f'<text x="{PAD}" y="{y}" class="cmd"><tspan class="p">$ </tspan>{escaped}</text>')
    elif kind == "exit":
        nz = " nz" if text != "exit 0" else ""
        parts.append(f'<text x="{PAD}" y="{y}" class="exit{nz}">[{escaped}]</text>')
    elif kind != "gap":
        parts.append(f'<text x="{PAD}" y="{y}" class="{kind}">{escaped}</text>')
    y += LINE
parts.append("</svg>\n")
OUT.write_text("\n".join(parts))
print(f"wrote {OUT} ({len(rows)} rows)")

if CAST:
    import json

    ESC = "\x1b["
    color = {"title": "90", "cmd": "97", "out": "37", "bad": "91", "exit": "92", "nz": "91"}
    events, clock = [], 0.5

    def emit(text, pause):
        global clock
        events.append([round(clock, 3), "o", text])
        clock += pause

    # Replay the same wrapped rows as the SVG, typing each command.
    for kind, text, _ in rows:
        if kind == "cmd":
            emit(f"{ESC}38;5;209m$ {ESC}0m", 0.25)
            for char in text:
                emit(f"{ESC}{color['cmd']}m{char}{ESC}0m", 0.035)
            emit("\r\n", 0.5)
        elif kind == "exit":
            emit(f"{ESC}{color['exit' if text == 'exit 0' else 'nz']}m[{text}]{ESC}0m\r\n", 1.0)
        elif kind == "gap":
            emit("\r\n", 0.4)
        else:
            emit(f"{ESC}{color[kind]}m{text}{ESC}0m\r\n", 0.6 if kind == "title" else 0.06)
    emit("", 2.5)
    width = max(len(text) for _, text, _ in rows) + 2
    # One spare row for the cursor, so the first line never scrolls away.
    header = {"version": 2, "width": max(width, 80), "height": len(rows) + 1,
              "title": "unrattle — recorded session", "env": {"TERM": "xterm-256color"}}
    CAST.write_text("\n".join([json.dumps(header)] + [json.dumps(event) for event in events]) + "\n")
    print(f"wrote {CAST} ({len(events)} events, {clock:.1f}s)")
