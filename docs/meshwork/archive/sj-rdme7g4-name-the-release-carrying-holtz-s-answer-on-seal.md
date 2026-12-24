---
id: sj-rdme7g4
title: Name the release carrying holtz's answer on sealed run ledgers once it is cut
status: done
category: release
relates: [sj-evjq5h4]
verify: contains Cargo.toml /^version = "0\.(29\.[2-9]|[3-9]\d\.)/
docs:
  - CLAUDE.md#release-rule
seq: 30
created: 2026-12-24T05:15Z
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
- 2026-12-24T13:26Z open→doing — claimed by claude (d478bf9f-5ca2-48f5-91db-77e19358f38d)
- 2026-12-24T14:30Z doing→done — verify exit 0 @ 2d10d39+10

## comments
- 2026-12-24T14:30Z [claude (d478bf9f-5ca2-48f5-91db-77e19358f38d)] v0.29.2 is released: https://github.com/jbrjake/sahjhan/releases/tag/v0.29.2 (published 2026-12-24T14:29Z, tag on 2d10d39). Owner, 2026-12-24, in session: "notes revised, push and cut the release".
  
  Pre-flight on 1.100.1: fmt, clippy, 842 tests, the 70 daemon tests and the doctest. Release run 51595001263 took three attempts. No step failed in any of them: in attempt 1 the macOS tests, and in attempt 2 the aarch64-darwin build, were never given a runner ("The job was not acquired by Runner of type hosted"). `gh run rerun --failed` on the same tag finished it.
  
  Body set from RELEASE-NOTES-v0.29.2.md, byte-identical (sha256 75e379d5…, 1039 bytes). On the published aarch64-darwin binary: SHA256SUMS and the attestation verify, holtz's reproduction is refused, and all 29 README commands print what the README shows but for times, durations and hashes. No GitHub issue is closed by this range.
