---
id: sj-kt4ah3y
title: Name the release carrying holtz's two answers on sj-eeacq4g and sj-j65t7j9 once it is cut
category: release
discovered-from: sj-j65t7j9
relates: [sj-eeacq4g, sj-j65t7j9, sj-dsnwna6]
seq: 10
docs: [CLAUDE.md#flow-ledger-resolution-order]
verify: contains Cargo.toml /^version = "0\.(29\.|[3-9]\d\.)/
status: done
created: 2026-12-07T22:21Z
attachments: [attachments/sj-kt4ah3y/holtz-repro.sh, attachments/sj-kt4ah3y/holtz-set-repro.sh, attachments/sj-kt4ah3y/override-repro.sh]
---
Unreleased on main after v0.28.3: 9987874 and d255c9f (a render names its
run whatever picked the ledger, holtz#ho-whmfx2g), f099b42 (a field's `set`,
holtz#ho-j0j2a5k), 36e2608 (`path_template` on the project root), and the
gate scaffold 0028929. f099b42 is a `feat:`, so the release is 0.29.0, and it
breaks configs: three field declarations that loaded on 0.28.3 now refuse.
Cutting it is the owner's; the notes draft is `RELEASE-NOTES-v0.29.0.md` at
the repo root, untracked, for the owner to revise.

Both holtz asks' verifies want `answered by sahjhan vX.Y.Z` in holtz's own
task files, so the version is what holtz is waiting on. Once the release is
cut: `comment sj-eeacq4g` and `comment sj-j65t7j9` with the tag, and rerun
the reproductions attached to this task against the *published* binary
(`holtz-repro.sh`, `holtz-set-repro.sh`, `override-repro.sh`; each takes a
binary and a fresh dir, and the first two copy `../holtz/enforcement`),
then close this.

The verify checks only that the version was bumped past 0.28.x. The comments
are the act, and the store cannot check them.

## log
- 2026-12-07T22:21Z created
- 2026-12-07T22:21Z handoff by claude (7046447e-0029-4996-aa7e-68a91f702e04)
- 2026-12-07T22:21Z handoff by claude (7046447e-0029-4996-aa7e-68a91f702e04)
- 2026-12-07T22:36Z handoff by claude (7046447e-0029-4996-aa7e-68a91f702e04)
- 2026-12-07T23:16Z open→done — verify exit 0 @ 4502571+9

## comments
- 2026-12-07T22:36Z [claude (7046447e-0029-4996-aa7e-68a91f702e04)] Owner, 2026-12-07, in session: approved the v0.29.0 notes as revised in RELEASE-NOTES-v0.29.0.md, and asked for README changes only if critical. Checked: none needed. Push permission has not been given.
- 2026-12-07T23:16Z [claude (7046447e-0029-4996-aa7e-68a91f702e04)] v0.29.0 is released: https://github.com/jbrjake/sahjhan/releases/tag/v0.29.0 (published 2026-12-07T23:14Z, run 47939036978 green: tests on ubuntu and macos, four builds, publish). Tag on 72f4204. The first tag, on 8a36c95, failed CI clippy under 1.100 (duplicated attribute) before building anything. Fixed in 72f4204, which passed CI on rustc 1.100.1; the tag was deleted and re-made there on the owner's instruction. Body set from RELEASE-NOTES-v0.29.0.md, byte-identical (sha256 8f1ea2b9…, 3990 bytes). Published aarch64-darwin binary checked against SHA256SUMS and gh attestation verify (refs/tags/v0.29.0 @ 72f4204); the three attached reproductions, the path_template case and the README quick-start rerun on it as reported. The version is named on both answer tasks.
