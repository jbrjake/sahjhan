#!/bin/zsh
# usage: holtz-lens-repro.sh <binary> <fresh dir> <holtz checkout> [seeding binary]
# holtz#ho-esqb98f: `set complete perspective` against holtz's own enforcement/,
# in a copy whose SUMMARY.md render is on a trigger that exists. Without that
# edit v0.29.1 refuses the config (holtz#ho-1xz2eb6) before reaching a gate.
# The seeding binary only places the run in fix_loop; 0.29.0 can, later ones refuse.
B=$1; D=$2; H=$3; SEED=${4:-$1}
export CLAUDE_PLUGIN_ROOT=$H
rm -rf $D && mkdir -p $D && cd $D && git init -q . && cp -R $H/enforcement cfg
sed -i '' -e 's/^trigger = "on_state"$/trigger = "on_transition"/' -e '/^state = "converged"$/d' cfg/renders.toml
r() { echo "\$ sahjhan $*" | cut -c1-110; $B --config-dir cfg "$@" 2>&1 | grep -v "no ledger found for template" | cut -c1-220; echo "  exit ${pipestatus[1]}"; }
rows() { echo "  set_member_complete rows: $(grep -c '"type":"set_member_complete"' docs/holtz/.sahjhan/ledger.jsonl)"; }
$B --version
r init
r transition run_start
r set complete perspective component; rows
r lens complete component; rows
r event set_member_complete --field set=perspective --field member=component --field project=p --field run=1 --field auditor=holtz --field phase=fix_loop --field step=11; rows
$SEED --config-dir cfg event state_transition --field from=recon --field to=fix_loop --field command=seeded >/dev/null || echo "seeding refused"
r set complete perspective component; rows
r status --no-gates
