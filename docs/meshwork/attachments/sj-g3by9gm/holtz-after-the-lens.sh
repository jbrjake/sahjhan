#!/bin/zsh
# usage: holtz-after-the-lens.sh <binary> <fresh dir> <holtz checkout>
# What a completed lens leads to, on holtz's enforcement/ with two test-only
# edits: a gateless way into fix_loop, and the lens gates emptied (they are not
# the subject). The SUMMARY.md render entry is put on a trigger that exists.
B=$1; D=$2; H=$3
export CLAUDE_PLUGIN_ROOT=$H
rm -rf $D && mkdir -p $D && cd $D && git init -q . && cp -R $H/enforcement cfg
sed -i '' -e 's/^trigger = "on_state"$/trigger = "on_transition"/' -e '/^state = "converged"$/d' cfg/renders.toml
awk '/^command = "set complete perspective"$/ {inlens=1} inlens && /^gates = \[$/ {print "gates = []"; skip=1; next} skip && /^\]$/ {skip=0; inlens=0; next} !skip {print}' cfg/transitions.toml > t && mv t cfg/transitions.toml
for pair in "recon fix_loop" "audit fix_loop"; do
  set -- ${=pair}
  printf '\n[[transitions]]\nfrom = "%s"\nto = "%s"\ncommand = "seed"\ngates = []\n' $1 $2 >> cfg/transitions.toml
done
r() { echo "\$ sahjhan $*"; $B --config-dir cfg "$@" 2>&1 | grep -v "no ledger found for template"; echo "  exit ${pipestatus[1]}"; }
$B --version
q() { $B --config-dir cfg "$@" > /dev/null 2>&1; }
q init; q transition run_start; q transition seed
r set complete perspective component
r transition lens_rotate component
q transition seed
for lens in integration security error-propagation data-flow contract semantic-fidelity temporal-protocol public-contract concurrency resource-lifecycle idempotency; do
  q set complete perspective $lens; q transition lens_rotate $lens; q transition seed
done
r set complete perspective observability
r transition all_perspectives
