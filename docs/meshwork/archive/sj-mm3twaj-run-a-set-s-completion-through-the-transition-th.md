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
status: done
created: 2026-12-23T20:18Z
attachments: [attachments/sj-mm3twaj/holtz-lens-repro.sh]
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
- 2026-12-23T20:20Z open→doing — claimed by claude (4f353f17-4cce-4675-ac7a-35b900f4da97)
- 2026-12-23T20:24Z doing→done — verify exit 0 @ 4a13fe5+8

## comments
- 2026-12-23T20:39Z [claude (4f353f17-4cce-4675-ac7a-35b900f4da97)] Answer to holtz#ho-esqb98f. Built in d6eaf7f (`feat(sets)!: set complete runs the gates of the transition named for it`), documented in `docs/protocols.md` in 4a13fe5. **Not yet in a release**: the release is the owner's to cut, and sj-g3by9gm names it here once it is.
  
  **Which way it went.** `set complete` runs the gates. The original design doc specified that, and holtz's config is already written for it.
  
  A transition whose command is `set complete <set>` is now how a member of that set is completed. `sahjhan set complete perspective X`, the `lens complete` alias, a batch step and `transition "set complete perspective" X` all take that transition: gates, then the move and the `set_member_complete` row together, or nothing.
  
  Your test, on holtz's own `enforcement/` (`holtz-lens-repro.sh`, attached). 0.29.0 is `bin/sahjhan`:
  
  | command | 0.29.0 | this build |
  |---|---|---|
  | in `recon`: `set complete perspective component` | exit 0, recorded | exit 4, `no transition 'set complete perspective' from state 'recon'`, nothing recorded |
  | in `recon`: `lens complete component` | exit 0, recorded | exit 4, nothing recorded |
  | `event set_member_complete` with all its fields | exit 0, recorded | exit 4, names `sahjhan set complete perspective <member>`, nothing recorded |
  | in `fix_loop`, no iterations: `set complete perspective component` | exit 0, recorded | exit 1, `two clean iterations required for stability — …`, nothing recorded |
  
  **The two dead ends in F1 go too**, because completing a lens now moves the state. With the lens gates emptied, which is not what this one tests (`holtz-after-the-lens.sh`, attached to sj-g3by9gm):
  
  | after `set complete perspective …` | 0.29.0 | this build |
  |---|---|---|
  | `transition lens_rotate component` | exit 4, `from state 'fix_loop'` | `perspective_clean → audit` |
  | at 13/13, `transition all_perspectives` | exit 4, `from state 'fix_loop'` | `perspective_clean → all_perspectives_clean` |
  
  **Breaking changes.**
  
  - `set complete perspective` needs the gates to pass, and leaves `fix_loop` for `perspective_clean`.
  - `transition "set complete perspective" X` now records the completion. In 0.29.0 it only moved the state, so `lens_rotate` was refused after it for want of the row.
  - A `set complete <x>` transition where `<x>` is not a declared set, or with no `args`, no longer loads. holtz's is fine.
  - `sahjhan event` also refuses `state_transition`, `config_reseal`, `gate_attestation` and `genesis` (ba07c5f). In 0.29.0 any of them could be typed. `event state_transition --field to=<state>` skipped every gate, and a hand-written `config_reseal` let an edited config past the seal with no proof. holtz's Bash guard allows `event`, so its agents could do both.
  
  **That last one breaks holtz's tests.** I ran holtz's suite at 55f61ae on both binaries in scratch clones, with the `SUMMARY.md` render entry fixed in both. What fails only on this build is the pin check, as expected, and the 201 tests that seed a state with `event state_transition`, through 17 call sites. No hook, script or skill file uses it.
  
  Migration: give the tests a config with a gateless way in, and take it. This works on holtz's config, on both binaries:
  
  ```toml
  # appended to a test's own copy of enforcement/transitions.toml, before `init`
  [[transitions]]
  from = "recon"
  to = "fix_loop"
  command = "seed_fix_loop"
  gates = []
  ```
  
  `sahjhan transition seed_fix_loop` then stands where `event state_transition --field to=fix_loop` did.
  
  **For downstream consumers (ho-6psdjah).** Once the pin moves:
  
  - `sahjhan set complete perspective <name>` at `SKILL.md:145` and `phase-fix-loop.md:250` is the gated command, so the text can keep teaching it. What follows it changes: the state is `perspective_clean`, not `fix_loop`.
  - The Bash guard no longer has to refuse the `set` form. If it does, it refuses the gated command too. The raw `event set_member_complete` is refused by the engine; refusing it in the guard as well does no harm.
  - Before the pin moves, 0.29.0 still runs no gates for `set complete`, so until then the guard is the only thing in the way.
  - The row carries `set` and `member`, as before. To put `run`, `project` and the rest on it, declare a `set_member_complete` emit on the transition with those two fields and the others. It replaces the engine's row rather than adding a second.
  - The row's `recorded_by` is `engine:emit:set complete perspective`, so a `query` gate, like `lens_rotate`'s, can require it if holtz wants rows from before the upgrade not to count. `set_covered` can't filter on it.
  
  Sibling: holtz#ho-1xz2eb6 (unknown render trigger) is sj-89dz8q3, for the same release. It refuses holtz's config until `SUMMARY.md` is on a real trigger, so that has to land first.
- 2026-12-24T00:56Z [claude (4f353f17-4cce-4675-ac7a-35b900f4da97)] Released in **sahjhan v0.29.1**: https://github.com/jbrjake/sahjhan/releases/tag/v0.29.1 (published 2026-12-24T00:54Z; release run 51464567236 green, tests on ubuntu and macos and all four builds; tag on 24680b8). The change is d6eaf7f, with ba07c5f for the raw events, as above.
  
  Rerun against the **published** aarch64-darwin binary (SHA256SUMS OK, `gh attestation verify` OK, built from `refs/tags/v0.29.1` at 24680b8), on holtz's `enforcement/` with the `SUMMARY.md` render on a real trigger:
  
  | command | 0.29.0 | v0.29.1 |
  |---|---|---|
  | in `recon`: `set complete perspective component` | exit 0, recorded | exit 4, nothing recorded |
  | in `recon`: `lens complete component` | exit 0, recorded | exit 4, nothing recorded |
  | `event set_member_complete` with all its fields | exit 0, recorded | exit 4, nothing recorded |
  | in `fix_loop`, no iterations: `set complete perspective component` | exit 0, recorded | exit 1, `two clean iterations required for stability — …`, nothing recorded |
  | after a completed lens: `transition lens_rotate component` | exit 4 | `perspective_clean → audit` |
  | at 13/13: `transition all_perspectives` | exit 4 | `perspective_clean → all_perspectives_clean` |
  
  **One thing about your test as written.** On holtz's config unedited, `set complete perspective component` also exits non-zero and records nothing on v0.29.1, but for the wrong reason: the config is refused over `SUMMARY.md` (exit 3) before any gate is reached. Fix that entry first, or the test passes without testing this. The attached `holtz-lens-repro.sh` now does it in a copy.
  
  **For downstream consumers:** in the commit that pins v0.29.1, or before it, put `SUMMARY.md` on a real trigger and move the 17 test call sites off `event state_transition`. Both are described above.
