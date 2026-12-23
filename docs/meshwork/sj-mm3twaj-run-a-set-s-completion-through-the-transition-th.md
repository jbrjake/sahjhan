---
id: sj-mm3twaj
title: Run a set's completion through the transition that gates it
category: state/sets
seq: 20
answers: holtz#ho-esqb98f
relates: [sj-s59swp6]
docs:
  - docs/design/2026-03-25-sahjhan-enforcement-engine-design.md#completion-sets
verify: run cargo test target=sahjhan set_complete_runs_the_gates_of_its_transition
status: open
created: 2026-12-23T20:18Z
---
holtz#ho-esqb98f: `set complete` is documented "(runs gates)" and runs none.
holtz declares a transition named `set complete perspective` holding a lens's
gates; `sahjhan set complete perspective X` records the completion without them.

The original design settles which way to go: "`sahjhan set complete perspective
component` — Engine verifies gates for the member_clean transition, appends
set_member_complete, transitions state", over a transition whose command is
`set complete …`. The code never did it.

The rule: a transition whose `command` is `set complete <set>` is how that set's
members are completed. Its first `args` name receives the member.

- `sahjhan set complete <set> <member>` takes that transition. A blocked gate,
  or no such transition from the current state, refuses and appends nothing.
- `sahjhan transition "set complete <set>" <member>` is the same act: it records
  `set_member_complete` too (0.29.0 records only the move, so the member is
  never complete). A member outside the set is refused.
- The completion is appended by the transition like an emit, once: a config
  that already emits it for that member gets one row, not two.
- `sahjhan event set_member_complete --field set=<set>` is refused for such a set.
- `[validate]` refuses a `set complete <x>` transition whose `<x>` is not a
  declared set (a typo there silently ungates the set) or that declares no
  `args` to take the member, or where `set_member_complete` is `restricted`.
- A set with no such transition behaves as before, and the help text says so.

holtz's test: its config, state `recon`, no other events; `sahjhan set complete
perspective component` exits non-zero and records nothing.

## log
- 2026-12-23T20:18Z created
