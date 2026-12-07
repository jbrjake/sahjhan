#!/bin/bash
# A `ledger = "run-1"` render, while the command targets run-2 by marker and by flag.
# usage: override-repro.sh <sahjhan binary> <fresh work dir>
set -u
BIN=$1
W=$2
rm -rf "$W"
mkdir -p "$W/enforcement/templates" "$W/output"
cd "$W" || exit 1
cat > enforcement/protocol.toml <<'TOML'
[protocol]
name = "runs"
version = "1.0.0"
description = "d"
[paths]
managed = ["output"]
data_dir = "output/.sahjhan"
render_dir = "output"
[ledgers.run]
description = "Per-run ledger"
path_template = "output/runs/{template.instance_id}/ledger.jsonl"
TOML
printf '[states.idle]\nlabel = "Idle"\ninitial = true\n' > enforcement/states.toml
printf '[[transitions]]\nfrom = "idle"\nto = "idle"\ncommand = "noop"\ngates = []\n' > enforcement/transitions.toml
printf '[events.finding]\ndescription = "f"\nfields = [{ name = "id", type = "string" }]\n' > enforcement/events.toml
printf '[[renders]]\ntarget = "RUN1.md"\ntemplate = "templates/run.md.tera"\ntrigger = "on_event"\nevent_types = ["finding"]\nledger = "run-1"\n' > enforcement/renders.toml
printf 'Run: {{ template_instance_id | default(value="?") }} / findings: {{ events | where_eq(attribute="event_type", value="finding") | length }}\n' > enforcement/templates/run.md.tera
S() { "$BIN" --config-dir enforcement "$@"; }
echo "binary: $("$BIN" --version)"
S init > /dev/null 2>&1 || { S init; exit 1; }
S ledger create --from run 1 > /dev/null
S ledger create --from run 2 --activate > /dev/null
S event finding --field id=F1 > /dev/null
echo "| marker on run-2 | $(cat output/RUN1.md) |"
S --ledger run-2 event finding --field id=F2 > /dev/null
echo "| --ledger run-2  | $(cat output/RUN1.md) |"
