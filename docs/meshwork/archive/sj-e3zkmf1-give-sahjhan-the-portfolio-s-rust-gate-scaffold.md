---
id: sj-e3zkmf1
title: Give sahjhan the portfolio's Rust gate scaffold
category: build
seq: 10
docs:
  - portfolio#CLAUDE.md#every-rust-workspace-gets-the-gate-scaffold-at-creation--not-after-the-gate-gets-slow
verify: "all(contains Cargo.toml /\\[profile\\.dev\\]/, exists .cargo/config.toml, exists tests/sahjhan/main.rs, absent tests/gate_tests.rs)"
status: done
created: 2026-10-23T20:24Z
relates: [sj-tz2yren]
---
Found while working sj-1zq2xr5 (2026-10-23): sahjhan has none of the four
items `portfolio/CLAUDE.md` requires of every Rust workspace. No
`[profile.dev]` in `Cargo.toml`, so full DWARF for every dependency; no
`.cargo/config.toml`; 36 files directly under `tests/`, so 36 test binaries,
each a full link plus a Gatekeeper first-exec stall; and `target/` sits under
`~/Documents` at 81 GB. The release build alone took 1m53s.

The work: the `[profile.dev]` block and `.cargo/config.toml` `[build]`
rustflags from the portfolio rule; the 36 test files folded into
`tests/sahjhan/main.rs` with one `mod` per former file (`env!`
`CARGO_BIN_EXE_sahjhan` still resolves); `CARGO_TARGET_DIR` out of
`~/Documents`, or `mdutil -i off`. Every `target=<name>` in this store's
verifies then names `sahjhan`, so the store's open verifies change with it.
CLAUDE.md's Test Files table and its `cargo test --test` lines follow.

## log
- 2026-10-23T20:24Z created
- 2026-10-28T17:02Z open→doing — claimed by claude (5b99787e-3e5f-4cac-892c-faec3ba0c708)
- 2026-12-07T21:56Z doing→open
- 2026-12-07T21:56Z open→doing — claimed by claude (7046447e-0029-4996-aa7e-68a91f702e04)
- 2026-12-07T22:00Z doing→done — verify exit 0 @ 0028929+5

## comments
- 2026-10-23T20:29Z [claude (458e1a62-9f03-498d-ab4d-d00dde1c6d95)] Do this after sj-tz2yren is ruled on. The scaffold folds every test file into one target, which rewrites each target= in the store's open verifies, sj-tz2yren's among them. Also: with -D warnings in .cargo/config.toml rustflags, the linker's 'warning: linker stderr: ld: __eh_frame section too large' (the linker_messages lint, warn by default) may turn into a build error. clippy never links, so it passes today and proves nothing about this. Check it in the same pass.
- 2026-12-07T21:56Z [claude (7046447e-0029-4996-aa7e-68a91f702e04)] Picked up 2026-12-07: ranked ahead of the two holtz answers (sj-eeacq4g, sj-j65t7j9), whose verifies name target=sahjhan. Plan: [profile.dev] in Cargo.toml; .cargo/config.toml with the -D warnings rustflags and build-dir = {cargo-cache-home}/build/{workspace-path-hash}, as sazed has it; CI pins CARGO_BUILD_BUILD_DIR back to {workspace-root}/target so rust-cache still caches the build; the 36 test files become modules of tests/sahjhan/main.rs; every open target= in the store moves with them.
