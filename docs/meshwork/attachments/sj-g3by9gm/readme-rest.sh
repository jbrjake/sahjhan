#!/bin/zsh
# The two README transcripts readme-run.sh does not cover. usage: readme-rest.sh <binary> <repo> <workdir>
B=$1; R=$2; W=$3
rm -rf $W; mkdir -p $W
r() { echo "\$ sahjhan $*"; $B "$@" 2>&1; }

broken() {
  cp -r $R/examples/lint-demo $W/broken
  awk '/^from = "paused"/ {p=1} p && /^to = / {print "to = \"fix_loop\""; p=0; next} {print}' $W/broken/transitions.toml > $W/edited.toml
  diff $W/broken/transitions.toml $W/edited.toml; cp $W/edited.toml $W/broken/transitions.toml
  r --config-dir $W/broken lint
}
quiz() {
  mkdir -p $W/q; cd $W/q; git init -q .; cp -r $R/examples/minimal enforcement; mkdir enforcement/hooks
  printf '\n[events.quiz_passed]\ndescription="q"\nrestricted=true\nfields=[{name="score",type="string"},{name="pass",type="string"}]\n' >> enforcement/events.toml
  cat > enforcement/hooks/quiz.py <<'EOF'
import base64, json, socket
def ask(req):
    s = socket.socket(socket.AF_UNIX); s.connect("output/.sahjhan/daemon.sock")
    s.sendall((json.dumps(req) + "\n").encode()); out = json.loads(s.makefile().readline()); s.close(); return out
bank = json.dumps({"q1": "what does spill_batch_size default to?"}, separators=(",", ":"))
ask({"op": "vault_store", "name": "quiz-bank", "data": base64.b64encode(bank.encode()).decode()})
print("questions:", base64.b64decode(ask({"op": "vault_read", "name": "quiz-bank"})["data"]).decode())
got = ask({"op": "record_event", "event_type": "quiz_passed", "fields": {"score": "5/5", "pass": "true"}})
print("recorded: quiz_passed" if got["ok"] else got)
EOF
  printf '[callers]\n"hooks/quiz.py" = "sha256:%s"\n' $(shasum -a 256 enforcement/hooks/quiz.py | cut -d' ' -f1) > enforcement/trusted-callers.toml
  $B init > /dev/null
  $B daemon start > d.log 2>&1 & P=$!
  for i in {1..50}; do [ -S output/.sahjhan/daemon.sock ] && break; sleep 0.1; done
  r event quiz_passed --field score=5/5 --field pass=true
  r vault read --name quiz-bank
  r sign --event-type quiz_passed --field score=5/5 --field pass=true
  echo '$ python3 enforcement/hooks/quiz.py'; python3 enforcement/hooks/quiz.py
  r log tail 1
  kill $P
}
for s in broken quiz; do ( $s > $W/$s.txt 2>&1 ) & done; wait
for s in broken quiz; do echo "=============== $s"; cat $W/$s.txt; done
