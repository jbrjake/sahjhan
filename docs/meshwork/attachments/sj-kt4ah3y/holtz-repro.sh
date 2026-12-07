#!/bin/bash
# holtz#ho-whmfx2g's reproduction, against holtz's own enforcement/ config.
# usage: holtz-repro.sh <sahjhan binary> <fresh work dir>
set -u
BIN=$1
W=$2
rm -rf "$W"
mkdir -p "$W/docs/holtz"
cp -R /Users/jonr/Documents/code/holtz/enforcement "$W/enforcement"
cd "$W" || exit 1
S() { "$BIN" --config-dir enforcement "$@"; }
finding() {
  S "$@" --field project=demo --field run=1 --field auditor=holtz --field phase=audit \
    --field step=1 --field severity=LOW --field category=c --field location=l \
    --field perspective=security --field description=d --field predicted_by=0 \
    --field reachability=user_reachable
}
echo "binary: $("$BIN" --version)"
S init > init.log 2>&1 || { echo "init failed"; cat init.log; exit 1; }
S ledger create --from run 1 --activate > /dev/null || exit 1
S transition run_start > /dev/null || exit 1
finding event finding --field id=BH-001 > /dev/null || exit 1
echo "| active-ledger marker, no flag | $(grep -o '\*\*Run:\*\* .*' docs/holtz/STATUS.md) |"
S --ledger run-1 event finding --field id=BH-002 --field project=demo --field run=1 \
  --field auditor=holtz --field phase=audit --field step=1 --field severity=LOW \
  --field category=c --field location=l --field perspective=security --field description=d \
  --field predicted_by=0 --field reachability=user_reachable > /dev/null || exit 1
echo "| \`--ledger run-1\` | $(grep -o '\*\*Run:\*\* .*' docs/holtz/STATUS.md) |"
S render > /dev/null || exit 1
echo "| \`sahjhan render\`, no flag | $(grep -o '\*\*Run:\*\* .*' docs/holtz/STATUS.md) |"
