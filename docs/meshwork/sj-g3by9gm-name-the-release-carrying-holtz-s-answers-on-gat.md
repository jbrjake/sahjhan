---
id: sj-g3by9gm
title: Name the release carrying holtz's answers on gated completion and render triggers once it is cut
category: release
seq: 40
needs: [sj-s59swp6, sj-mm3twaj, sj-89dz8q3]
docs:
  - CLAUDE.md#release-rule
verify: contains Cargo.toml /^version = "0\.[3-9]\d\./
status: open
created: 2026-12-23T20:18Z
attachments: [attachments/sj-g3by9gm/holtz-after-the-lens.sh, attachments/sj-g3by9gm/holtz-render-repro.sh, attachments/sj-g3by9gm/event-forgery-repro.sh]
handoff: | # 2026-12-23T20:39Z claude (4f353f17-4cce-4675-ac7a-35b900f4da97)
  v0.30.0 is built and tested on main, and not cut. What is left is the
  RELEASE
  RULE in CLAUDE.md, from step 1 on the final commit. Pushing needs the
  owner's
  OK in the session that pushes; it has not been given.
  
  The range since v0.29.0 has two `feat!` commits (d6eaf7f, 679a9f4) and
  one
  `fix!` (ba07c5f), so it is a minor release. The notes draft is
  `RELEASE-NOTES-v0.30.0.md` at the repo root, untracked, for the owner to
  revise. Its TOML example and its SQL query were run as written.
  
  Proven on 4799b35 (debug build): fmt, clippy on the local 1.99.0 and on
  1.100.0,
  the full suite (744), and the 69 `--ignored` daemon tests. `rustup
  check` named
  1.100.1 as current stable on 2026-12-23 and only 1.100.0 was installed,
  so
  step 1 needs `rustup toolchain install` first.
  
  After the release: comment the tag on sj-mm3twaj and sj-89dz8q3, with
  the three
  attached scripts and sj-mm3twaj's `holtz-lens-repro.sh` rerun on the
  *published* binary. Each prints its own usage line.
  `holtz-lens-repro.sh` takes
  0.29.0 as a fourth argument, to seed the state the new binary refuses
  to.
  
  holtz has two things to do before it can move its pin, both in the
  answers:
  `SUMMARY.md` onto a real trigger, and 17 test call sites off
  `event state_transition`.
---
Both holtz asks wait on a version to pin. Cutting it is the owner's. When it is
cut: comment on both answer tasks with the tag, and rerun the attached
reproductions against the *published* binary. The notes draft is
`RELEASE-NOTES-v0.30.0.md` at the repo root, untracked, for the owner to revise.

## log
- 2026-12-23T20:18Z created
- 2026-12-23T20:39Z handoff by claude (4f353f17-4cce-4675-ac7a-35b900f4da97)
