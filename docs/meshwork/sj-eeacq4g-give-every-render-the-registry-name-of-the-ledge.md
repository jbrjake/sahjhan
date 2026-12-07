---
id: sj-eeacq4g
title: "Give every render the registry name of the ledger its command resolved, the active-ledger marker included"
answers: holtz#ho-whmfx2g
category: render/ledger-resolution
seq: 20
needs: [sj-e3zkmf1]
docs: [CLAUDE.md#flow-ledger-resolution-order]
verify: run cargo test target=sahjhan render_names_the_ledger_the_marker_resolved
status: open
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
