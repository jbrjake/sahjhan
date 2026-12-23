#!/bin/zsh
# Every transcript in README.md, run against one binary. usage: readme-run.sh <binary> <repo> <workdir>
B=$1; R=$2; W=$3
rm -rf $W; mkdir -p $W
sahjhan() { $B "$@"; }
r() { echo "\$ sahjhan $*"; $B "$@" 2>&1; }

quickstart() {
  mkdir -p $W/qs; cd $W/qs; git init -q .; cp -r $R/examples/minimal enforcement
  r init; r status; r transition begin; r transition complete
  r gate check complete
  r set complete check tests; r set complete check lint; r transition complete; r log tail 3
  r query "SELECT type, count(*) AS n FROM events GROUP BY 1 ORDER BY 2 DESC"
}
gating() {
  mkdir -p $W/g; cd $W/g; git init -q .; cp -r $R/examples/minimal enforcement
  printf '[package]\nname = "demo"\nversion = "0.1.0"\nedition = "2021"\n[workspace]\n' > Cargo.toml; mkdir src
  printf '#[test]\nfn t() { assert_eq!(1, 2); }\n' > src/lib.rs
  awk '/^    \{ type = "set_covered"/ {print "    { type = \"command_succeeds\", cmd = \"cargo test --quiet\", timeout = 300, intent = \"the suite has to be green, and sahjhan runs it, not the agent\" },"} {print}' enforcement/transitions.toml > t && mv t enforcement/transitions.toml
  $B init >/dev/null; $B transition begin >/dev/null
  r set complete check tests; r set complete check lint; r transition complete
  printf '#[test]\nfn t() { assert_eq!(1, 1); }\n' > src/lib.rs
  r transition complete; r log tail 1
}
provenance() {
  mkdir -p $W/p/enforcement; cd $W/p; git init -q .; E=enforcement
  printf '[protocol]\nname="p"\nversion="1.0.0"\ndescription="p"\n[paths]\nmanaged=["output"]\ndata_dir="output/.sahjhan"\nrender_dir="output"\n' > $E/protocol.toml
  printf '[states.fix_loop]\nlabel="F"\ninitial=true\n' > $E/states.toml
  printf '[events.finding_deferred]\ndescription="d"\nfields=[{name="id",type="string"}]\n' > $E/events.toml
  printf '[[transitions]]\nfrom="fix_loop"\nto="fix_loop"\ncommand="defer_low"\nargs=["id"]\ngates=[]\nemits=[{event="finding_deferred",fields={id="{{id}}"}}]\n' > $E/transitions.toml
  $B init >/dev/null; $B event finding_deferred --field id=1 >/dev/null; $B transition defer_low 2 >/dev/null
  r query "SELECT seq, type, recorded_by FROM events ORDER BY seq"
  echo "-- undeclared types, for the sentence at README:191"
  r event anything_at_all --field x=y; r event state_transition --field to=fix_loop
}
lint() {
  cd $R; r --config-dir examples/lint-demo lint
  cp -r examples/lint-demo $W/broken
  awk '/^from = "paused"/ {p=1} p && /^to = / {print "to = \"fix_loop\""; p=0; next} {print}' $W/broken/transitions.toml > $W/t && mv $W/t $W/broken/transitions.toml
  r --config-dir $W/broken lint
  r --config-dir examples/lint-demo mermaid --rendered
}
hooks() {
  mkdir -p $W/h; cd $W/h; git init -q .; cp -r $R/examples/minimal enforcement
  $B init >/dev/null; $B transition begin >/dev/null
  r hook eval --event PreToolUse --tool Edit --file src/main.rs; r event check_done
  r hook eval --event PreToolUse --tool Edit --file src/main.rs
  r hook generate --harness cc | head -12
}
trusted() {
  mkdir -p $W/t; cd $W/t; git init -q .; cp -r $R/examples/minimal enforcement
  printf '\n[events.quiz_passed]\ndescription="q"\nrestricted=true\nfields=[{name="score",type="string"},{name="pass",type="string"}]\n' >> enforcement/events.toml
  printf '[callers]\n' > enforcement/trusted-callers.toml
  $B init >/dev/null
  $B daemon start > d.log 2>&1 & P=$!
  for i in {1..50}; do [ -S output/.sahjhan/daemon.sock ] && break; sleep 0.1; done
  r event quiz_passed --field score=5/5 --field pass=true
  r vault read --name quiz-bank; r sign --event-type quiz_passed --field score=5/5 --field pass=true
  kill $P
}
for s in quickstart gating provenance lint hooks trusted; do ( $s > $W/$s.txt 2>&1 ) & done; wait
for s in quickstart gating provenance lint hooks trusted; do echo "=============== $s"; cat $W/$s.txt; done
