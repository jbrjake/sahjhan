---
id: sj-3hhgy3b
title: Take back the ledger file when ledger create or import fails after writing it
status: done
category: ledger/create
discovered-from: sj-evjq5h4
relates: [sj-55gzaec]
verify: run cargo test target=sahjhan a_failed_create_or_import_takes_back_its_file
docs:
  - docs/ledgers.md#multiple-ledgers
seq: 20
created: 2026-12-24T05:08Z
---

`ledger create` and `ledger import` write the ledger file, then register it. When
the registration is refused (the name is taken), or an import stops at a line it
cannot parse, the file stays. The retry with the mistake fixed is then refused
with `File exists (os error 17)`. On 0.29.1:

    ledger create --name default --path output/x.jsonl   # exit 3, x.jsonl written
    ledger create --name side --path output/x.jsonl      # exit 2, File exists
    ledger import --name z --path output/z.jsonl         # bad line 2: exit 2, z.jsonl written

Same class as sj-55gzaec, which fixed it for `init`. A failed create or import
takes back the file it wrote, and never one that was already there.

## log
- 2026-12-24T05:08Z created
- 2026-12-24T05:12Z open→doing — claimed by claude (d478bf9f-5ca2-48f5-91db-77e19358f38d)
- 2026-12-24T05:14Z doing→done — verify exit 0 @ 68adcfc+10
