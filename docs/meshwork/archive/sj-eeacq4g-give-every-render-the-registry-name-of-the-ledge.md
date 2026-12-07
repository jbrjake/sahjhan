---
id: sj-eeacq4g
title: "Give every render the registry name of the ledger its command resolved, the active-ledger marker included"
answers: holtz#ho-whmfx2g
category: render/ledger-resolution
seq: 20
needs: [sj-e3zkmf1]
docs: [CLAUDE.md#flow-ledger-resolution-order]
verify: run cargo test target=sahjhan render_names_the_ledger_the_marker_resolved
status: done
created: 2026-12-07T21:56Z
---
holtz#ho-whmfx2g (tqdm run-1 postmortem §F9): a render injects
`template_instance_id` and `template_name` only when the engine was handed
`targeting.ledger_name`, which is the `--ledger` flag and nothing else. The
active-ledger marker is read once, inside `resolve_ledger_from_targeting`
(`src/cli/commands.rs` `[resolve-ledger]`), and the name it resolves is dropped
there. Holtz never passes `--ledger`, so STATUS.md says `Run: ?` all run.

Every render site reads the raw flag: `render_after_transitions` and
`record_and_render` (`src/cli/transition.rs`), `cmd_set_complete`
(`src/cli/status.rs`), `cmd_render` and `cmd_render_dump_context`
(`src/cli/render.rs`). The daemon's `record_event` builds an all-`None`
targeting and so always renders nameless.

There is already a second derivation of the same fact:
`determine_ledger_source` re-walks the resolution order for `status`, and it
checks `--ledger` before `--ledger-path` where the resolver checks the path
first, and calls the registry's first entry "default" whatever its name.

The fix: the resolver returns what it resolved (path, mode, registry name, and
which rule picked it), `open_targeted_ledger` hands that back, and the render
engine is built from it by one helper, so no site can read the raw flag.
`status` reads its name and source label from the same value and
`determine_ledger_source` goes.

Test, against the built binary: `ledger create --from run 1 --activate`, then
an `event` with no `--ledger` whose `on_event` render prints
`{{ template_instance_id }}` renders `1`; the same for an `on_transition` render
and for `sahjhan render`. Watch it fail on the unfixed code first.

## log
- 2026-12-07T21:56Z created
- 2026-12-07T22:00Z open→doing — claimed by claude (7046447e-0029-4996-aa7e-68a91f702e04)
- 2026-12-07T22:11Z doing→done — verify exit 0 @ d255c9f+6

## comments
- 2026-12-07T22:11Z [claude (7046447e-0029-4996-aa7e-68a91f702e04)] Answer to holtz#ho-whmfx2g. Fixed in 9987874 (`fix(render): name the ledger the command resolved, active-ledger marker included`) and d255c9f (`fix(render): a render with its own ledger names that ledger's run`); `docs/protocols.md` names the two variables in 32dc7d2. **Not yet in a release**: the release is the owner's to cut, and the task that names it on this ask is filed beside this one.
  
  **What changed.** The ledger resolver returns what it resolved: path, mode, the registry entry's name, and which rule picked it. Every render engine is built from that, so a render knows the run whether `--ledger`, the active-ledger marker or the registry default picked it. That covers `event`, `authed-event`, the daemon's `record_event`, `transition`, `batch`, `set complete`, `render` and `render --dump-context`. A render with its own `ledger` / `ledger_template` names *that* entry's run, so the run a template prints is the run whose events it shows. Before, a `ledger = "run-1"` render under an active run-2 printed `Run: 2`.
  
  Your reproduction, rerun with holtz's own `enforcement/` (`ledger create --from run 1 --activate`, `transition run_start`, then a `finding`):
  
  | how the `finding` reaches run-1 | 0.28.3 | this fix |
  |---|---|---|
  | active-ledger marker, no flag | `**Run:** ?` | `**Run:** 1` |
  | `--ledger run-1` | `**Run:** 1` | `**Run:** 1` |
  | `sahjhan render`, no flag | `**Run:** ?` | `**Run:** 1` |
  
  **Also fixed beside it.** `status` walked the resolution order a second time to print its `Ledger:` line, and got it wrong twice. With both `--ledger` and `--ledger-path` it named the `--ledger` entry while reading the path. It also called the registry's first entry `default` whatever that entry is named. It now prints the resolution that opened the ledger.
  
  **Breaking changes.** None. A template that printed `?` for a marker-reached run now prints the run. `status` output changes only in the two cases above.
  
  **For downstream consumers.** Nothing to change in holtz: `ledger_template = "run"` and `{{ template_instance_id | default(value="?") }}` work as written. Once the release is out, STATUS.md, PUNCHLIST.md, PUNCHLIST-ARCHIVE.md, DEFERRED.md and SUMMARY.md print the run all run, and nothing has to pass `--ledger` to get it.
  
  Sibling: holtz#ho-j0j2a5k (field `set =`) is sahjhan#sj-j65t7j9, for the same release.
- 2026-12-07T22:21Z [claude (7046447e-0029-4996-aa7e-68a91f702e04)] Correction to the answer above. It says that before the fix, "a `ledger = "run-1"` render under an active run-2 printed `Run: 2`". On 0.28.3 that render printed `Run: ?` under the marker, because the marker never reached a render. It printed `Run: 2` over run-1's events only with `--ledger run-2`. I checked both on holtz's pinned 0.28.3 binary and on this build:
  
  | the command targets run-2 by | 0.28.3 | this fix |
  |---|---|---|
  | active-ledger marker | `Run: ? / findings: 0` | `Run: 1 / findings: 0` |
  | `--ledger run-2` | `Run: 2 / findings: 0` | `Run: 1 / findings: 0` |
  
  The fix (d255c9f) is the same. Only the description of 0.28.3 was wrong.
- 2026-12-07T23:16Z [claude (7046447e-0029-4996-aa7e-68a91f702e04)] Released in **sahjhan v0.29.0**: https://github.com/jbrjake/sahjhan/releases/tag/v0.29.0 (published 2026-12-07T23:14Z; release run 47939036978 green, tests on ubuntu and macos and all four builds; tag on 72f4204). The fix is 9987874 and d255c9f, as above.
  
  Rerun against the **published** aarch64-darwin binary (SHA256SUMS OK, `gh attestation verify` OK, built from `refs/tags/v0.29.0` at 72f4204), with holtz's own `enforcement/`:
  
  | how the `finding` reaches run-1 | 0.28.3 | v0.29.0 |
  |---|---|---|
  | active-ledger marker, no flag | `**Run:** ?` | `**Run:** 1` |
  | `--ledger run-1` | `**Run:** 1` | `**Run:** 1` |
  | `sahjhan render`, no flag | `**Run:** ?` | `**Run:** 1` |
  
  A render with its own `ledger = "run-1"` while the command targets run-2 now prints `Run: 1 / findings: 0` both ways. On 0.28.3 it printed `Run: ?` under the marker and `Run: 2` with `--ledger run-2`.
  
  From a subdirectory, `ledger create --from run 3` now lands at `docs/holtz/runs/3/ledger.jsonl`, under the project (sj-dsnwna6, 36e2608). On 0.28.3 it landed under the subdirectory.
  
  **For downstream consumers:** pin v0.29.0. No template or config change is needed for this ask. Note v0.29.0's breaking change in its release notes: field declarations with an undeclared `set`, a `pattern` that doesn't compile, or an unknown key now refuse to load. Holtz's `enforcement/` validates clean on it.
