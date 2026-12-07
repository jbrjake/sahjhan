---
id: sj-kt4ah3y
title: Name the release carrying holtz's two answers on sj-eeacq4g and sj-j65t7j9 once it is cut
category: release
discovered-from: sj-j65t7j9
relates: [sj-eeacq4g, sj-j65t7j9, sj-dsnwna6]
seq: 10
docs: [CLAUDE.md#flow-ledger-resolution-order]
verify: contains Cargo.toml /^version = "0\.(29\.|[3-9]\d\.)/
status: open
created: 2026-12-07T22:21Z
attachments: [attachments/sj-kt4ah3y/holtz-repro.sh, attachments/sj-kt4ah3y/holtz-set-repro.sh, attachments/sj-kt4ah3y/override-repro.sh]
handoff: |
  Waiting on the owner: review of `RELEASE-NOTES-v0.29.0.md` (repo root,
  untracked) and an in-session OK to cut and push v0.29.0.
  
  Proven on main at 9e8ce0f, against v0.28.3..HEAD:
  - `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D
  warnings`, `cargo test` all clean (726 passed, 69 ignored in the
  integration target; 92 lib; 1 doctest). The daemon e2e set
  `daemon_record_event_tests::` passes with `--ignored` (9).
  - `cargo build --release` passes under the new `.cargo/config.toml` `-D
  warnings` (2m07s, no warnings). CI's release job builds four targets
  with the same flags. Linux cfgs are covered by CI's ubuntu clippy, not
  by this box.
  - holtz's `enforcement/` and all three examples `validate` clean on this
  build, so the new field refusals break none of them.
  
  To cut, once the owner says so: bump `version` in Cargo.toml to 0.29.0,
  run `cargo check`, commit `chore: bump version to 0.29.0` with
  Cargo.lock; then `git tag -a v0.29.0 -m "v0.29.0 — event fields from
  declared sets, and renders that name their run"`; then push main and the
  tag. CI's release job pins CARGO_BUILD_BUILD_DIR to
  `{workspace-root}/target`, which is new in this range. Watch that run
  before anything else. Then `gh release edit v0.29.0 --notes-file
  RELEASE-NOTES-v0.29.0.md` as the owner left it, and byte-compare it from
  the API JSON.
  
  Then this task: rerun the three attached reproductions against the
  published binary, and comment the tag on the two answer tasks in this
  task's `relates:` (holtz#ho-whmfx2g's and holtz#ho-j0j2a5k's).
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
