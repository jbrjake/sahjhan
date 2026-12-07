---
id: sj-dsnwna6
title: "Anchor a ledger template's path_template on the project root, not the cwd"
category: paths/ledgers
seq: 25
docs: [CLAUDE.md#flow-path-anchoring]
relates: [sj-eeacq4g]
verify: run cargo test target=sahjhan ledger_create_from_a_subdirectory_lands_the_run_in_the_project
status: done
created: 2026-12-07T22:11Z
---
Found while working sj-eeacq4g (2026-12-07). `ledger create --from <t> <id>`
joins the expanded `path_template` onto `std::env::current_dir()`
(`src/cli/ledger.rs`, the template branch of `cmd_ledger_create`). A
`path_template` is config, so by the paths.rs rule it is a path the system
owns and resolves against the project root; only `--path`, which the user
types, stays cwd-relative.

Reproduced with holtz's `enforcement/` on this build: from `src/deep`,
`ledger create --from run 3` writes `src/deep/docs/holtz/runs/3/ledger.jsonl`
and registers it by absolute path. That is outside `docs/holtz`, so every
append to it goes unsealed (`[track-ledger]` skips an unmanaged ledger), and
`--glob docs/holtz/runs/*/ledger.jsonl` never sees it. Holtz creates every
run with this command, from whatever directory the agent is in.

The fix: an absolute `path_template` stays as written; a relative one joins
`resolve_project_root(&config.paths.data_dir)`. Test against the built
binary: from a subdirectory, the run lands under the project and its
registry path is data-dir-relative; `--path` from a subdirectory still lands
relative to the cwd.

## log
- 2026-12-07T22:11Z created
- 2026-12-07T22:11Z open→doing — claimed by claude (7046447e-0029-4996-aa7e-68a91f702e04)
- 2026-12-07T22:12Z doing→done — verify exit 0 @ 36e2608+6

## comments
- 2026-12-07T22:12Z [claude (7046447e-0029-4996-aa7e-68a91f702e04)] Fixed in 36e2608. The only cwd join near a managed path: the other current_dir() calls in src/ are typed paths (--config-dir, --path, ledger import) or the deliberate caller_dir anchor. Ships in the same release as sj-eeacq4g and sj-j65t7j9; holtz's answer comment for ho-whmfx2g should mention it, since holtz creates every run with this command.
