---
id: sj-rdme7g4
title: Name the release carrying holtz's answer on sealed run ledgers once it is cut
status: open
category: release
relates: [sj-evjq5h4]
verify: contains Cargo.toml /^version = "0\.(29\.[2-9]|[3-9]\d\.)/
docs:
  - CLAUDE.md#release-rule
seq: 30
created: 2026-12-24T05:15Z
handoff: | # 2026-12-24T05:26Z claude (d478bf9f-5ca2-48f5-91db-77e19358f38d)
  Everything for v0.29.2 is on local main and unpushed: 8fa31fc (create
  seals),
  0aac873 (docs), 68adcfc (failed create/import). On the 1.99 default:
  clippy
  clean, 842 tests and the 70 daemon tests pass. The release rule's
  pre-flight on
  CI's stable (1.100.1 by `rustup check`) has not been run.
  
  Next, once the owner says to cut it: CLAUDE.md's release rule from step
  1. The
  notes draft is RELEASE-NOTES-v0.29.2.md, for the owner to revise first.
  No
  README sentence went stale: its "sealed into the genesis entry" holds.
  
  After the release: rerun attachments/sj-evjq5h4/holtz-seal-repro.sh on
  the
  published binary and name the version on sj-evjq5h4.
---

holtz#ho-2ahqnhv is answered on sj-evjq5h4 and waits on a version to pin.
Cutting it is the owner's; push permission has not been given. When it is cut:
comment on sj-evjq5h4 with the tag, and rerun `holtz-seal-repro.sh` (attached
there) against the *published* binary. The range holds fixes only, so it is
v0.29.2. The notes draft is `RELEASE-NOTES-v0.29.2.md` at the repo root,
untracked, for the owner to revise.

## log
- 2026-12-24T05:15Z created
- 2026-12-24T05:26Z handoff by claude (d478bf9f-5ca2-48f5-91db-77e19358f38d)
