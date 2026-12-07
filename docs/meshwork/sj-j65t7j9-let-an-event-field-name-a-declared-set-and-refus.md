---
id: sj-j65t7j9
title: "Let an event field name a declared set, and refuse a value outside it"
answers: holtz#ho-j0j2a5k
category: config/events
seq: 30
needs: [sj-e3zkmf1]
docs: [CLAUDE.md#config--protocol-configuration-toml-deserialization--validation]
verify: run cargo test target=sahjhan event_field_set_refuses_a_non_member
status: open
created: 2026-12-07T21:56Z
---
holtz#ho-j0j2a5k: holtz declares `[sets.perspective]` (13 lens names, in
`protocol.toml`) and eight events carry a `perspective` field with no
`pattern`, so `event finding --field perspective=not-a-lens` lands. A field can
list `values`, but holtz would need eight copies of the set kept in step.

The fix: `EventFieldConfig` gains `set = "<name>"`; `validate_event_fields`
refuses a value that is not one of that set's `values`, the way it refuses a
pattern mismatch. Every writer that runs `validate_event_fields` gets it:
`event`, `authed-event`, the daemon's `record_event`.

`[validate]` refuses a `set` naming no declared set, so the reference cannot
validate clean and do nothing. The same check refuses a `pattern` that does not
compile: `validate_event_fields` skips one today (`if let Ok(re)`), which makes
a typo'd pattern a field nothing validates. `EventFieldConfig` takes
`deny_unknown_fields`, as `EmitConfig` did in #48: on 0.28.3 `set = …` on a
field parses clean and is ignored, and a misspelling of it would stay that way.
Holtz and every example use only `name/type/pattern/values/optional`.

Test, against the built binary, with holtz's shape: a declared set and a field
`{ name = "perspective", type = "string", set = "perspective" }`;
`--field perspective=security` lands, `--field perspective=not-a-lens` exits
non-zero naming the set. Config tests for the three load refusals.

## log
- 2026-12-07T21:56Z created
