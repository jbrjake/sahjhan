#!/bin/zsh
# usage: holtz-seal-repro.sh <binary> <fresh dir> <holtz checkout>
# holtz#ho-2ahqnhv: a run ledger under holtz's own enforcement/ (cfg), then a
# transition under cfg2, the same config with one gateless transition added.
B=$1; D=$2; H=$3
export CLAUDE_PLUGIN_ROOT=$H
rm -rf $D && mkdir -p $D && cd $D && git init -q . && cp -R $H/enforcement cfg && cp -R cfg cfg2
printf '\n[[transitions]]\nfrom = "idle"\nto = "fix_loop"\ncommand = "seed_fix_loop"\ngates = []\n' >> cfg2/transitions.toml
r() { local c=$1; shift; echo "\$ sahjhan --config-dir $c $*"; $B --config-dir $c "$@" 2>&1 | cut -c1-200 | sed 's/^/    /'; echo "    exit ${pipestatus[1]}"; }
R=docs/holtz/runs/1/ledger.jsonl
$B --version
r cfg init
r cfg2 transition seed_fix_loop
r cfg ledger create --from run 1 --activate
echo "  seals in the run's genesis: $(head -1 $R | grep -o 'config_seal_[a-z_]*' | sort -u | wc -l | tr -d ' ')"
r cfg2 transition seed_fix_loop
echo "  entries in the run ledger: $(wc -l < $R | tr -d ' ')"
r cfg2 --json hook eval --event PreToolUse --tool Edit --file src/a.py
r cfg ledger verify --name run-1
r cfg transition run_start
r cfg2 ledger create --from run 2 --activate
r cfg2 status --no-gates
r cfg query "SELECT count(*) AS n FROM events"
