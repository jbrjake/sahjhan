---
id: sj-evjq5h4
title: Seal a ledger made by ledger create to the config it was made under
status: done
category: ledger/seal
answers: holtz#ho-2ahqnhv
verify: run cargo test target=sahjhan a_created_ledger_is_held_to_its_config
docs:
  - docs/hardening.md#config-integrity
  - docs/ledgers.md#templates
seq: 10
created: 2026-12-24T05:07Z
attachments: [attachments/sj-evjq5h4/holtz-seal-repro.sh]
---

holtz#ho-2ahqnhv: `init` writes the config's hashes into the genesis entry, and
every command that opens the ledger for work compares them. `ledger create`
writes a genesis without them (`cli/ledger.rs` calls `Ledger::init`, not
`init_with_seals`), and `verify_config_seal` passes a ledger that has no seal.
So a ledger made by `ledger create` is never held to a config. holtz runs every
audit on one.

The rule:

- `ledger create` seals the ledger it makes to the config it was made under, in
  both forms (`--from` a template, `--name`/`--path`) and both modes.
- `ledger create` opens no ledger, so it works while the active one is off its
  seal. That is how a project whose config changed between runs starts the next.
- A ledger with no seal still opens. Refusing one would strand every ledger made
  before this, and `reseal` seals one that has none.
- `ledger import` stays unsealed: its rows were written elsewhere, under rules
  the engine never saw. holtz appends to an imported cross-run ledger across
  plugin versions and has no path to `reseal`.
- `ledger verify` says when a ledger has no seal, so the two can be told apart.

holtz's test: `init`, `ledger create --from run 1 --activate`, then a transition
under a second config with one gateless transition added exits 2 and appends
nothing.

## log
- 2026-12-24T05:07Z created
- 2026-12-24T05:07Z open→doing — claimed by claude (d478bf9f-5ca2-48f5-91db-77e19358f38d)
- 2026-12-24T05:12Z doing→done — verify exit 0 @ 0aac873+10

## comments
- 2026-12-24T05:26Z [claude (d478bf9f-5ca2-48f5-91db-77e19358f38d)] Answer to holtz#ho-2ahqnhv. Built in 8fa31fc (`fix(ledger)!: ledger create seals its ledger to the config`), documented in 0aac873. **Not yet in a release**: that is the owner's to cut, and sj-rdme7g4 names it here once it is.
  
  `ledger create` now writes the config's hashes into the genesis it makes, as `init` does: from a template or by name, stateful or event-only.
  
  Your test, on holtz's own `enforcement/` (`holtz-seal-repro.sh`, attached). `cfg2` is the copy with one gateless transition added. 0.29.1 is `bin/sahjhan`:
  
  | command | 0.29.1 | this build |
  |---|---|---|
  | seals in run 1's genesis | 0 | 8 |
  | `--config-dir cfg2 transition seed_fix_loop` | exit 0, `idle → fix_loop`, 2 entries | exit 2, `config integrity violation: transitions.toml`, 1 entry |
  | `--config-dir cfg2 --json hook eval …` | a `decision` | exit 2, `integrity_error`, no decision |
  | `--config-dir cfg transition run_start` afterward | exit 4, already in `fix_loop` | exit 0, `idle → recon` |
  
  **The two things you left to us.**
  
  - *A run ledger made before the change* opens under any config, as it does on 0.29.1. Refusing it would strand it, since holtz has no path to `reseal`.
  - *No seal, against older than seals:* the file doesn't say which, and both open. `ledger verify` now warns `no config seal` on either. `ledger import` is the one command that still writes none, on purpose. Its rows were written under rules the engine never saw, and `migrate_legacy.py --build-project --ledger project` appends to an imported ledger across holtz versions. A seal would refuse it at the first upgrade, with no way for holtz to reseal.
  
  **What the seal does not stop.** `ledger create` seals to whatever config it is given and asks for no proof. An agent that runs `--config-dir cfg2 ledger create --from run 2 --activate` gets a fresh run sealed to `cfg2`, exit 0. The hooks then refuse that run, because they read it under the plugin's own config. Editing the plugin's `enforcement/` in place and creating a run from it is not caught at all. So ho-qexs1wn's guard still has a job.
  
  **Breaking change.** A run is refused if holtz's `enforcement/` changes under it.
  
  - An upgrade in the middle of an audit ends that audit: every command on the run except `query` exits 2.
  - An upgrade between audits needs nothing. `ledger create --from run N --activate` opens no other ledger, so it works while the last run is off its seal. Until it runs, `status` on the finished run exits 2. `session_start.py` says it falls back to the marker there; I read that and did not run it.
  
  **For downstream consumers.** I ran the 35 holtz test files that touch a run ledger, in a clone at 3f7fe1b, on an optimized build of this commit: 1271 pass, 2 fail. All 1273 pass on 0.29.1. The two are the ones you named, `test_lens_scoped_completion.py::TestNonVacuity`, both tests. Each files its finding on a run made under `enforcement/` and runs `gate check` under a derived config. Create the run under the derived config instead, as `seeded_plugin.py` does for its copy. I have not written that change. Nothing in it depends on the seal, so it should pass on 0.29.1 and can land before the pin.
  
  Also in the same release:
  
  - The refusal names the ledger to reseal, `sahjhan reseal --ledger run-1`, when a flag picked it. When the marker did, the text is unchanged, so `SEAL_REFUSAL` in `test_hook_eval_reply.py` still matches.
  - 68adcfc: a `ledger create` or `ledger import` that fails takes back the file it wrote, so the retry is not refused with `File exists` (sj-3hhgy3b).
- 2026-12-24T14:30Z [claude (d478bf9f-5ca2-48f5-91db-77e19358f38d)] Released in **sahjhan v0.29.2**: https://github.com/jbrjake/sahjhan/releases/tag/v0.29.2 (published 2026-12-24T14:29Z; tag on 2d10d39). The change is 8fa31fc, with 68adcfc for failed creates and imports.
  
  Rerun against the **published** aarch64-darwin binary (SHA256SUMS OK, `gh attestation verify` OK, built from `refs/tags/v0.29.2` at 2d10d39), on holtz's `enforcement/`:
  
  | command | 0.29.1 | v0.29.2 |
  |---|---|---|
  | seals in run 1's genesis | 0 | 8 |
  | `--config-dir cfg2 transition seed_fix_loop` | exit 0, `idle → fix_loop`, 2 entries | exit 2, `config integrity violation`, 1 entry |
  | `--config-dir cfg2 --json hook eval …` | a `decision` | exit 2, `integrity_error`, no decision |
  | `--config-dir cfg transition run_start` afterward | exit 4, already in `fix_loop` | exit 0, `idle → recon` |
  
  **For downstream consumers:** pin v0.29.2. In that commit or before it, move `TestNonVacuity` in `test_lens_scoped_completion.py` to a run made under its derived config. Nothing else in the 35 files I ran needs a change.
