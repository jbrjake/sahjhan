#!/bin/bash
# holtz#ho-j0j2a5k's test, against a copy of holtz's enforcement/ whose
# `perspective` fields name the declared set.
# usage: holtz-set-repro.sh <sahjhan binary> <fresh work dir>
set -u
BIN=$1
W=$2
rm -rf "$W"
mkdir -p "$W/docs/holtz"
cp -R /Users/jonr/Documents/code/holtz/enforcement "$W/enforcement"
cd "$W" || exit 1
sed 's/{ name = "perspective", type = "string" }/{ name = "perspective", type = "string", set = "perspective" }/' \
  enforcement/events.toml > events.toml.new && mv events.toml.new enforcement/events.toml
echo "binary: $("$BIN" --version); fields naming the set: $(grep -c 'set = "perspective"' enforcement/events.toml)"
S() { "$BIN" --config-dir enforcement "$@"; }
S init > init.log 2>&1 || { echo "init failed"; cat init.log; exit 1; }
S ledger create --from run 1 --activate > /dev/null || exit 1
S transition run_start > /dev/null || exit 1
for lens in security not-a-lens; do
  out=$(S event finding --field id=BH-001 --field project=demo --field run=1 --field auditor=holtz \
    --field phase=audit --field step=1 --field severity=LOW --field category=c --field location=l \
    --field perspective=$lens --field description=d --field predicted_by=0 \
    --field reachability=user_reachable 2>&1)
  echo "| \`--field perspective=$lens\` | exit $? | $(echo "$out" | head -1) |"
done
echo "findings in run-1: $(grep -c '"type":"finding"' docs/holtz/runs/1/ledger.jsonl)"
