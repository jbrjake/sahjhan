---
id: sj-89dz8q3
title: Refuse a render whose trigger the engine never fires
category: config/renders
seq: 30
answers: holtz#ho-1xz2eb6
docs:
  - docs/protocols.md#renders-status-files-the-agent-cant-write
verify: run cargo test target=sahjhan render_with_a_trigger_nothing_fires_is_refused
status: open
created: 2026-12-23T20:18Z
---
holtz#ho-1xz2eb6: `trigger = "on_state"` with `state = "converged"` validates
clean and never renders. `render_triggered` compares the string with the one it
was called with, and the engine calls it with `on_transition` and `on_event`
only. `RenderConfig` drops unknown keys, so `state` vanishes too. A converged
holtz run never got its SUMMARY.md.

The fix, in `[validate]` rather than `[validate-deep]`, because a config whose
render can never fire must not be sealable:

- a `trigger` that is neither is an error naming the target, the trigger and the
  two that exist;
- a key a `[[renders]]` entry does not have is an error naming the target and
  the key. Collected rather than `deny_unknown_fields`: the TOML parser would
  stop at the first unknown key and name neither the target nor the trigger.

holtz's test: its config as of f5d1d72 exits non-zero and names `SUMMARY.md` and
`on_state`; with that entry on a known trigger it validates.

## log
- 2026-12-23T20:18Z created
