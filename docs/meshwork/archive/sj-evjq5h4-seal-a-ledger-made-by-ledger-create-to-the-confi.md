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
