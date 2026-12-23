#!/usr/bin/env python3
"""Run every command README.md shows with `$ ` and collect what it prints.

usage: readme_transcripts.py <binary> <repo> <fresh workdir> <spec.json>

Commands are read out of README.md, not retyped. Each terminal block runs in the
session its section describes. The output replaces the block's old output whole.
What is written is a batch_edit.py spec (old block -> new block), never README.md
itself.

The README is composed to be read, and that composition is the author's:

- JSON is condensed by hand. It is compared as JSON, and while the content still
  matches, the README's layout is kept exactly.
- `working_dir` is the placeholder /Users/you/proj, never this run's directory.
- `# …` annotations and the blank lines between commands stay.

Exits 1 when a line differs from the README by more than a time, a duration or a
hash, and prints each such line: that is a change to
read, not only to paste. Trailing spaces, which `query` pads its table with, are
dropped.
"""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

BINARY, REPO, WORK, SPEC = (Path(a).resolve() for a in sys.argv[1:5])
shutil.rmtree(WORK, ignore_errors=True)
(WORK / "bin").mkdir(parents=True)
(WORK / "bin" / "sahjhan").symlink_to(BINARY)
ENV = {**os.environ, "PATH": f"{WORK / 'bin'}:{os.environ['PATH']}"}
ENV.pop("SAHJHAN_DAEMON_SOCKET", None)

QUIZ = '''import base64, json, socket
def ask(req):
    s = socket.socket(socket.AF_UNIX); s.connect("output/.sahjhan/daemon.sock")
    s.sendall((json.dumps(req) + "\\n").encode()); out = json.loads(s.makefile().readline()); s.close(); return out
bank = json.dumps({"q1": "what does spill_batch_size default to?"}, separators=(",", ":"))
ask({"op": "vault_store", "name": "quiz-bank", "data": base64.b64encode(bank.encode()).decode()})
print("questions:", base64.b64decode(ask({"op": "vault_read", "name": "quiz-bank"})["data"]).decode())
got = ask({"op": "record_event", "event_type": "quiz_passed", "fields": {"score": "5/5", "pass": "true"}})
print("recorded: quiz_passed" if got["ok"] else got)
'''


PLACEHOLDER_DIR = "/Users/you/proj"


def as_json(lines):
    try:
        return json.loads("\n".join(lines))
    except ValueError:
        return None


def sh(cwd, command):
    p = subprocess.run(["bash", "-c", command], cwd=cwd, env=ENV, text=True,
                       stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    return [line.rstrip() for line in p.stdout.rstrip("\n").split("\n")] if p.stdout.strip() else []


def project(name, minimal=True):
    d = WORK / name
    d.mkdir()
    shutil.copytree(REPO / "examples", d / "examples")
    if minimal:
        shutil.copytree(REPO / "examples/minimal", d / "enforcement")
    sh(d, "git init -q .")
    return d


def edit(path, old, new):
    text = path.read_text()
    assert text.count(old) == 1, f"{path}: {old!r} occurs {text.count(old)} times"
    path.write_text(text.replace(old, new))


def crate(d, right):
    (d / "src").mkdir(exist_ok=True)
    (d / "Cargo.toml").write_text('[package]\nname = "demo"\nversion = "0.1.0"\nedition = "2021"\n[workspace]\n')
    (d / "src/lib.rs").write_text(f"#[test]\nfn adds() {{ assert_eq!(1 + 1, {right}); }}\n")


# ── What each block needs in place, which its section describes in prose ──

def gating():
    d = project("demo")
    crate(d, 3)
    readme = (REPO / "README.md").read_text()
    gate = next(line for line in readme.split("\n") if '"command_succeeds", cmd = "cargo test --quiet"' in line)
    covered = '    { type = "set_covered", set = "check", event = "set_member_complete", field = "member" },\n'
    edit(d / "enforcement/transitions.toml", covered, gate + "\n" + covered)
    sh(d, "sahjhan init && sahjhan transition begin")
    return d


def provenance():
    d = project("provenance", minimal=False)
    e = d / "enforcement"
    e.mkdir()
    (e / "protocol.toml").write_text('[protocol]\nname = "p"\nversion = "1.0.0"\ndescription = "p"\n[paths]\nmanaged = ["output"]\ndata_dir = "output/.sahjhan"\nrender_dir = "output"\n')
    (e / "states.toml").write_text('[states.fix_loop]\nlabel = "Fix loop"\ninitial = true\n')
    (e / "events.toml").write_text('[events.finding_deferred]\ndescription = "d"\nfields = [{ name = "id", type = "string" }]\n')
    (e / "transitions.toml").write_text('[[transitions]]\nfrom = "fix_loop"\nto = "fix_loop"\ncommand = "defer_low"\nargs = ["id"]\ngates = []\nemits = [{ event = "finding_deferred", fields = { id = "{{id}}" } }]\n')
    sh(d, "sahjhan init && sahjhan event finding_deferred --field id=1 && sahjhan transition defer_low 2")
    return d


def working(name):
    d = project(name)
    sh(d, "sahjhan init && sahjhan transition begin")
    return d


DAEMONS = []


def quiz():
    d = project("quiz")
    e = d / "enforcement"
    (e / "hooks").mkdir()
    (e / "hooks/quiz.py").write_text(QUIZ)
    with (e / "events.toml").open("a") as f:
        f.write('\n[events.quiz_passed]\ndescription = "q"\nrestricted = true\nfields = [{ name = "score", type = "string" }, { name = "pass", type = "string" }]\n')
    digest = hashlib.sha256(QUIZ.encode()).hexdigest()
    (e / "trusted-callers.toml").write_text(f'[callers]\n"hooks/quiz.py" = "sha256:{digest}"\n')
    sh(d, "sahjhan init")
    DAEMONS.append(subprocess.Popen([str(BINARY), "daemon", "start"], cwd=d, env=ENV,
                                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
    for _ in range(100):
        if (d / "output/.sahjhan/daemon.sock").exists():
            return d
        time.sleep(0.05)
    raise SystemExit("daemon did not start")


SESSIONS = {}


def session(name, make):
    if name not in SESSIONS:
        SESSIONS[name] = make()
    return SESSIONS[name]


def fix_the_code():
    d = session("gating", gating)
    crate(d, 2)
    return d


# A block is known by its first command. A block no rule names is an error, so a
# transcript added to the README cannot go unrun.
BLOCKS = [
    ("cp -r examples/minimal enforcement", lambda: session("quickstart", lambda: project("quickstart", minimal=False))),
    ("sahjhan set complete check tests # the agent", lambda: session("gating", gating)),
    ("sahjhan transition complete # only after", fix_the_code),
    ('sahjhan query "SELECT type, count(*)', lambda: session("quickstart", None)),
    ('sahjhan query "SELECT seq, type, recorded_by', provenance),
    ("sahjhan --config-dir examples/lint-demo lint", lambda: project("lint")),
    ("sahjhan gate check complete", lambda: working("gatecheck")),
    ("sahjhan --config-dir examples/lint-demo mermaid", lambda: project("mermaid")),
    ("sahjhan hook eval", lambda: working("hooks")),
    ("sahjhan event quiz_passed", quiz),
]


def run(cwd, command):
    # The README puts the copy in /tmp; this run keeps it in its own workdir.
    out = sh(cwd, command.replace("/tmp/broken", str(WORK / "broken")))
    out = [re.sub(r"working_dir=[^},]+", f"working_dir={PLACEHOLDER_DIR}", line) for line in out]
    assert not any(str(WORK) in line for line in out), out
    if command.startswith("cp -r examples/lint-demo"):  # its comment: "reroute paused's `resume` to fix_loop"
        edit(WORK / "broken/transitions.toml", 'from = "paused"\nto = "awaiting_clear"', 'from = "paused"\nto = "fix_loop"')
    return out


def same_but_for_the_run(old, new):
    def norm(s):
        s = re.sub(r"\d{4}-\d\d-\d\dT[\d:.]+Z", "<time>", s)
        s = re.sub(r"hash=[0-9a-f]{12}\b", "hash=<hash>", s)
        return re.sub(r"wall_time_ms=\d+", "wall_time_ms=<n>", s)
    return norm(old) == norm(new)


changed, edits, commands = [], [], 0
readme = (REPO / "README.md").read_text()
# Every fence is matched, in order, so a closing one is never taken for an opening.
for _, block in re.findall(r"^```(\w*)\n(.*?)^```$", readme, re.M | re.S):
    lines = block.rstrip("\n").split("\n")
    if not any(line.startswith("$ ") for line in lines):
        continue
    first = next(line[2:] for line in lines if line.startswith("$ "))
    makers = [make for prefix, make in BLOCKS if first.startswith(prefix)]
    if len(makers) != 1:
        raise SystemExit(f"{len(makers)} rules for the block starting: {first}")
    cwd = makers[0]()

    new, i = [], 0
    while i < len(lines):
        assert lines[i].startswith("$ "), f"expected a command: {lines[i]!r}"
        command = lines[i][2:]
        new.append(lines[i])
        i += 1
        old = []
        while i < len(lines) and not lines[i].startswith("$ "):
            old.append(lines[i])
            i += 1
        gap = 0
        while old and not old[-1]:
            old.pop()
            gap += 1
        while old and old[0].startswith("# "):  # the author talking, not the binary
            new.append(old.pop(0))
        out = run(cwd, command)
        commands += 1
        if as_json(out) is not None and as_json(out) == as_json(old):
            out = old  # the same content, in the README's own layout
        for n, line in enumerate(out):
            was = old[n] if n < len(old) else None
            if was is not None and was.startswith(line + " # "):
                line = was  # the same output, annotated
            elif was is None or not same_but_for_the_run(was, line):
                changed.append((command, was, line))
            new.append(line)
        changed += [(command, was, None) for was in old[len(out):]]
        new += [""] * gap
    text = "\n".join(new) + "\n"
    if text != block:
        edits.append([block, text])

for d in DAEMONS:
    d.terminate()
    d.wait()
SPEC.write_text(json.dumps([{"file": "README.md", "subs": edits}] if edits else [], ensure_ascii=False, indent=1))
print(f"{commands} commands run, {len(edits)} blocks to update, {len(changed)} lines differ by more than the run")
for command, was, now in changed:
    print(f"  $ {command[:70]}\n    - {was}\n    + {now}")
sys.exit(1 if changed else 0)
