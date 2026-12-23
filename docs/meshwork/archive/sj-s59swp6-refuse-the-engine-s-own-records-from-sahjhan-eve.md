---
id: sj-s59swp6
title: Refuse the engine's own records from sahjhan event
category: cli/event
seq: 10
docs:
  - docs/hardening.md#what-the-agent-tries-and-what-happens
verify: run cargo test target=sahjhan event_refuses_the_engines_own_records
status: done
created: 2026-12-23T20:18Z
---
Found while reproducing holtz#ho-esqb98f, on the released 0.29.0 binary.
`cmd_event` (`src/cli/transition.rs`) lets an undeclared event type through
unvalidated, and the engine's own event types are never declared. So the agent
can write the rows the engine reads its authority from:

- `event state_transition --field to=final_sweep_clean` moves the machine there
  from `recon`, no gate run (holtz's config).
- `event config_reseal --field config_seal_transitions=<sha of an edited file> …`
  and then the edit: `find_effective_seal` takes the latest `config_reseal`,
  so the gutted `transitions.toml` passes the seal and every gate in it is gone
  (examples/minimal, `complete` taken at 0/2). No proof asked for.
- `event gate_attestation` forges a machine attestation unless the consumer
  thought to declare it `restricted`.

`docs/hardening.md` says the ledger, the seal and the gates do not rely on
hooks, and that an edited `transitions.toml` will not run. Both are false while
this is open.

The fix: `sahjhan event` refuses `genesis`, `state_transition`,
`gate_attestation` and `config_reseal`, exit 4, appending nothing and naming the
command that does write each. `_checkpoint` stays writable: the agent can run
`ledger checkpoint` anyway, and nothing derives authority from it.
`set_member_complete` stays writable for a set no transition completes, for the
same reason; the gated case is the task beside this one. `authed-event` and the
daemon's `record_event` keep their rule: they write only what the sealed
events.toml declares, for a caller holding a proof or an authenticated script.

Lint L8 has to follow: a predicate requiring `recorded_by = 'agent:cli'` on one
of the four now names a writer that cannot have written it.

Downstream: 17 places in holtz's tests seed a state with
`event state_transition`. They need another way in, named in the release.

## log
- 2026-12-23T20:18Z created
- 2026-12-23T20:18Z open→doing — claimed by claude (4f353f17-4cce-4675-ac7a-35b900f4da97)
- 2026-12-23T20:20Z doing→done — verify exit 0 @ 0ef2964+7
