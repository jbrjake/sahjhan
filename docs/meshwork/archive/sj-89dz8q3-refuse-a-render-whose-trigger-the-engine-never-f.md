---
id: sj-89dz8q3
title: Refuse a render whose trigger the engine never fires
category: config/renders
seq: 30
answers: holtz#ho-1xz2eb6
docs:
  - docs/protocols.md#renders-status-files-the-agent-cant-write
verify: run cargo test target=sahjhan render_with_a_trigger_nothing_fires_is_refused
status: done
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
- 2026-12-23T20:24Z open→doing — claimed by claude (4f353f17-4cce-4675-ac7a-35b900f4da97)
- 2026-12-23T20:26Z doing→done — verify exit 0 @ 4799b35+10

## comments
- 2026-12-23T20:39Z [claude (4f353f17-4cce-4675-ac7a-35b900f4da97)] Answer to holtz#ho-1xz2eb6. Built in 679a9f4 (`feat(config)!: refuse a render nothing fires`), documented in `docs/protocols.md` in 4799b35. **Not yet in a release**: the release is the owner's to cut, and sj-g3by9gm names it here once it is.
  
  Your test (`holtz-render-repro.sh`, attached to sj-g3by9gm). 0.29.0 is `bin/sahjhan`:
  
  | `sahjhan validate` on holtz's config | 0.29.0 | this build |
  |---|---|---|
  | as of f5d1d72 | `valid.`, exit 0 | exit 3, the two errors below |
  | that entry on `on_transition`, `state` dropped | `valid.`, exit 0 | `valid.`, exit 0 |
  
  ```
  error: renders.toml: render for 'SUMMARY.md' has trigger 'on_state', which nothing fires, so it would never be written (triggers: on_transition, on_event)
  error: renders.toml: render for 'SUMMARY.md' has unknown key 'state' (keys: target, template, trigger, event_types, ledger, ledger_template)
  ```
  
  Both come at once, so the stray key is reported as you asked without hiding the trigger.
  
  **Breaking changes.** These `[[renders]]` entries loaded in 0.29.0 and now stop the config loading:
  
  | entry | 0.29.0 | now |
  |---|---|---|
  | a `trigger` other than `on_transition` or `on_event` | loads, never renders | refused |
  | `trigger = "on_event"` with `event_types = []` | loads, never renders | refused |
  | a key renders don't have (`state`, `event_type`) | loads, the key is ignored | refused |
  
  It is an error on **every** command, not only `validate`: `init` and `reseal` run the same check, so such a config can't be sealed. A run in progress on the old config stops too, `hook eval` included (`ok: false`, `config_error`).
  
  **For downstream consumers.** `SUMMARY.md` has to be on a real trigger in the commit that moves the pin, or before it. How is holtz's to choose. One fact that may help: an event a transition emits fires `on_event` renders. An event emitted by `confirm_convergence`, named in that render's `event_types`, writes the file at convergence and at no other time.
  
  Also in this release: `validate` no longer calls `set_member_complete` undefined in `event_types` when `events.toml` doesn't declare it.
  
  Sibling: holtz#ho-esqb98f (`set complete` runs its gates) is sj-mm3twaj, for the same release.
- 2026-12-24T00:56Z [claude (4f353f17-4cce-4675-ac7a-35b900f4da97)] Released in **sahjhan v0.29.1**: https://github.com/jbrjake/sahjhan/releases/tag/v0.29.1 (published 2026-12-24T00:54Z; release run 51464567236 green, tests on ubuntu and macos and all four builds; tag on 24680b8). The change is 679a9f4, as above.
  
  Rerun against the **published** aarch64-darwin binary (SHA256SUMS OK, `gh attestation verify` OK, built from `refs/tags/v0.29.1` at 24680b8):
  
  | `sahjhan validate` on holtz's config | 0.29.0 | v0.29.1 |
  |---|---|---|
  | as of f5d1d72 | `valid.`, exit 0 | exit 3, naming `SUMMARY.md`, `on_state` and the unknown key `state` |
  | that entry on `on_transition`, `state` dropped | `valid.`, exit 0 | `valid.`, exit 0 |
  
  **For downstream consumers:** pin v0.29.1 with, or after, the commit that puts `SUMMARY.md` on a real trigger. Pinned before it, every sahjhan command in holtz exits 3, `hook eval` included.
  
  Sibling: holtz#ho-esqb98f ships in the same release (sj-mm3twaj).
