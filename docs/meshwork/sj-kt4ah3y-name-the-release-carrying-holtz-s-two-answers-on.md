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
  Waiting on the owner: an in-session OK to cut and push v0.29.0. The
  notes are approved: `RELEASE-NOTES-v0.29.0.md` at the repo root,
  untracked, as the owner revised it on 2026-12-07. Publish it exactly as
  it stands, and re-read it first.
  
  README needs no change for this release (checked 2026-12-07). The
  quick-start run on 0.28.3 and on this build gives byte-identical output,
  matching README lines 22–45, and `validate` passes. Line 111, "`cargo
  build --release` works on source", is true on stable 1.99. Cargo 1.85
  and 1.90 ignore `build-dir` silently, and `RUSTFLAGS= cargo build
  --release` opts a source build out of `-D warnings`. Still unchecked:
  whether a rustc newer than 1.99 adds a warning sahjhan trips. No newer
  toolchain is installed here.
  
  Proven on main against v0.28.3..HEAD:
  - `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D
  warnings` and `cargo test` are clean: 726 passed and 69 ignored in the
  integration target, 92 lib, 1 doctest.
  - `daemon_record_event_tests::` passes with `--ignored` (9).
  - `cargo build --release` passes under `-D warnings` (2m07s, no
  warnings).
  - holtz's `enforcement/` and all three examples validate clean.
  
  To cut, once the owner says so:
  1. Bump `version` in Cargo.toml to 0.29.0 and run `cargo check`.
  2. Commit Cargo.toml and Cargo.lock as `chore: bump version to 0.29.0`.
  3. `git tag -a v0.29.0 -m "v0.29.0 — event fields from declared sets,
  and renders that name their run"`.
  4. Push main, then the tag. Before that, check that origin is reachable:
  `git fetch` failed over SSH from this sandbox on 2026-12-07.
  5. Watch CI's release run. CI pins CARGO_BUILD_BUILD_DIR to
  `{workspace-root}/target`, which is new in this range.
  6. `gh release edit v0.29.0 --notes-file RELEASE-NOTES-v0.29.0.md`, then
  compare the published body byte-for-byte using the API JSON.
  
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
- 2026-12-07T22:36Z handoff by claude (7046447e-0029-4996-aa7e-68a91f702e04)

## comments
- 2026-12-07T22:36Z [claude (7046447e-0029-4996-aa7e-68a91f702e04)] Owner, 2026-12-07, in session: approved the v0.29.0 notes as revised in RELEASE-NOTES-v0.29.0.md, and asked for README changes only if critical. Checked: none needed. Push permission has not been given.
