---
id: sj-j65t7j9
title: "Let an event field name a declared set, and refuse a value outside it"
answers: holtz#ho-j0j2a5k
category: config/events
seq: 30
needs: [sj-e3zkmf1]
docs: [CLAUDE.md#config--protocol-configuration-toml-deserialization--validation]
verify: run cargo test target=sahjhan event_field_set_refuses_a_non_member
status: done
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
- 2026-12-07T22:13Z open→doing — claimed by claude (7046447e-0029-4996-aa7e-68a91f702e04)
- 2026-12-07T22:17Z doing→done — verify exit 0 @ 0592a91+6

## comments
- 2026-12-07T22:17Z [claude (7046447e-0029-4996-aa7e-68a91f702e04)] Answer to holtz#ho-j0j2a5k. Built in f099b42 (`feat(events): a field can name the declared set its values come from`), documented in `docs/protocols.md` in 0592a91. **Not yet in a release**: the release is the owner's to cut, and the task that names it on this ask is filed beside this one.
  
  **What changed.** A field declaration can name a set:
  
  ```toml
  { name = "perspective", type = "string", set = "perspective" }
  ```
  
  A value that is not one of `[sets.perspective]`'s `values` is refused the way a pattern mismatch is: exit 4, nothing appended, and the message names the set and its members. `event`, `authed-event` and the daemon's `record_event` all check it. `set` works with `optional = true` (checked only when the field is given) and alongside `pattern` / `values` (a value must pass every one the field declares).
  
  Your test, with holtz's own `enforcement/` and `set = "perspective"` added to its eight `perspective` fields, after `ledger create --from run 1 --activate` and `transition run_start`:
  
  | `event finding …` | 0.28.3 | this build |
  |---|---|---|
  | `--field perspective=security` | exit 0, recorded | exit 0, recorded |
  | `--field perspective=not-a-lens` | exit 0, **recorded** | exit 4: `field 'perspective' value 'not-a-lens' is not a member of set 'perspective' (component, integration, security, …, observability)` |
  
  **Breaking changes.** Three field declarations that loaded on 0.28.3 now refuse to load, on every command (the same check `init` and `reseal` run):
  
  | declaration | 0.28.3 | now |
  |---|---|---|
  | `set = "<name>"` with no `[sets.<name>]` | loads; `set` ignored | refused, naming the declared sets |
  | a `pattern` that does not compile | loads; the pattern is skipped, so the field accepts anything | refused, with the regex error |
  | any key a field does not have (`sets = …`, `optinal = true`) | loads; the key is ignored | refused by the TOML parser, naming the key |
  
  Migration: declare the set, fix the regex, or fix the key. Holtz's `enforcement/` validates clean on this build as it stands.
  
  **For downstream consumers.** Add `set = "perspective"` to the `perspective` field of each event that carries it, once holtz pins the release. Don't add it before: 0.28.3 parses `set` and ignores it, so the field would look validated without being validated. Once pinned, a lens name typed wrong is refused at the `event` call instead of landing a row that no `{{current_perspective}}` query will ever match.
  
  Sibling: holtz#ho-whmfx2g (`template_instance_id` through the active-ledger marker) is sahjhan#sj-eeacq4g, for the same release. The same release fixes `ledger create --from run N` from a subdirectory (sj-dsnwna6). It used to create the run under the cwd, outside `docs/holtz`, and unsealed.
- 2026-12-07T23:16Z [claude (7046447e-0029-4996-aa7e-68a91f702e04)] Released in **sahjhan v0.29.0**: https://github.com/jbrjake/sahjhan/releases/tag/v0.29.0 (published 2026-12-07T23:14Z; release run 47939036978 green, tests on ubuntu and macos and all four builds; tag on 72f4204). The feature is f099b42, as above.
  
  Rerun against the **published** aarch64-darwin binary (SHA256SUMS OK, `gh attestation verify` OK, built from `refs/tags/v0.29.0` at 72f4204), with holtz's `enforcement/` and `set = "perspective"` on its eight `perspective` fields:
  
  | `event finding …` | 0.28.3 | v0.29.0 |
  |---|---|---|
  | `--field perspective=security` | exit 0, recorded | exit 0, recorded |
  | `--field perspective=not-a-lens` | exit 0, **recorded** | exit 4: `field 'perspective' value 'not-a-lens' is not a member of set 'perspective' (component, integration, …, observability)` |
  
  **For downstream consumers:** pin v0.29.0, then add `set = "perspective"` to each `perspective` field. In that order: 0.28.3 parses `set` and ignores it. The three load refusals listed above (undeclared `set`, a `pattern` that doesn't compile, an unknown field key) ship in this release. Holtz's `enforcement/` validates clean on it as it stands.
  
  Sibling: holtz#ho-whmfx2g ships in the same release (sj-eeacq4g).
