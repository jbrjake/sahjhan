# Sahjhan — Codebase Navigation

## DOCUMENTATION MAINTENANCE RULE

**This is a BLOCKING requirement. It is not optional. It is not "nice to have."**

When you modify any source file in this repository, you MUST update documentation before committing:

1. **If you add, rename, or remove a public function/struct/enum:** Update that file's `// ## Index` header AND the corresponding lookup table in this file.
2. **If you add a new source file:** Add a `// ## Index` header to it AND add it to the relevant module table below.
3. **If you change a cross-cutting flow** (e.g., how template variables propagate, how gates are evaluated): Update the Flow Maps section below.
4. **If you add a new gate type:** Add it to the Gates table, the `known_gates` map in `validate_deep`, AND the Gate Types section below.
5. **If you add a new lint check:** Add it to `CHECKS` in `lint/mod.rs`, call it from `[lint-run]` in dependency order, add a row to the lint table below and the Lint flow map, AND document it in the README's static-analysis section.

**Why:** An agent that reads stale docs will make wrong assumptions, write wrong code, and waste time. Every minute spent updating docs saves ten minutes of context-building for the next reader. Stale docs are worse than no docs — they actively mislead.

**How to verify:** Before committing, grep for any anchor slug you added (`// [your-slug]`) and confirm it appears in this file's lookup tables.

---

## ISSUE CLOSURE RULE

**This is a BLOCKING requirement, with the same standing as the rule above.**

`Closes #N` in a commit message closes the issue and explains nothing. A
downstream consumer then sees a closed issue with no idea what changed or what
to do about it. **Posting the resolution comment is part of closing the issue.**

Before pushing anything whose commits say `Closes #N` / `Fixes #N`, run
`gh issue view <N> --json comments` for each and post a comment carrying:

1. **The commits, and the release version it shipped in.** Not "fixed on main" —
   a consumer cannot pin to a branch. If the release isn't cut yet, say so and
   come back when it is.
2. **What changed behaviorally.** If the issue filed a reproduction, re-run it
   against the *shipped binary* and paste the result as a before/after table.
3. **Breaking changes, written as the migration to perform** — the old spelling,
   the new spelling, and what happens to a config that still has the old one.
4. **A "for downstream consumers" line:** what workaround they can now delete.
5. **Cross-links** to sibling issues fixed in the same release.

An existing comment written before the fix landed (or before a follow-up commit)
is **stale**, not done. Supersede it with a new comment; do not leave it.

**Why:** On 2026-08-31, #34 and #35 closed with v0.24.0. #35 had zero comments
and #34 had only a note saying "unpushed at the time of writing" — no release
named, predating the follow-up that finished the fix. The downstream consumer
was left with nothing. The rule lives here because it kept being agreed to in
conversation and then lost with the session.

---

## RELEASE RULE

**This is a BLOCKING requirement, with the same standing as the two above.**

A release is cut by these steps, the ones v0.28.2 and v0.28.3 were cut by.
None is skipped, shortened, or swapped for something that seems equivalent.

1. **Pre-flight, mirroring what CI gates on, toolchain included.** CI
   installs the latest `stable`, and this machine's default lags it.
   `rustup check` names the current stable (`rustup toolchain install
   <version> -c rustfmt -c clippy` if it is missing; without the `-c`s the
   minimal profile brings neither). Run `cargo fmt --all -- --check`,
   `cargo clippy --all-targets -- -D warnings` and `cargo test` as
   `cargo +<that version> …`, keeping each run's full output in a file.
2. **Notes from the range, before the version.** Draft them from
   `git log <prev-tag>..HEAD` as an untracked `RELEASE-NOTES-vX.Y.Z.md` at
   the repo root, for the owner to revise. A `feat:` in the range makes it
   a minor release; with none, it is a patch.
3. **Bump.** `version` in Cargo.toml, then `cargo check`. Commit Cargo.toml
   and Cargo.lock alone as `chore: bump version to X.Y.Z`.
4. **Tag.** `git tag -a vX.Y.Z -m "vX.Y.Z — <summary>"`.
5. **Push, with the owner's OK in this session.** `main`, then the tag.
   Origin is SSH, and this sandbox has no SSH identity, so push over HTTPS:
   `git -c url."https://github.com/".insteadOf=git@github.com: push origin <ref>`.
6. **Watch the release run to green.** Then
   `gh release edit vX.Y.Z --notes-file RELEASE-NOTES-vX.Y.Z.md` from the
   owner's file as they left it, and compare the published body byte for
   byte against the API JSON.
7. **Close the loop.** The closure comments the rule above requires, and
   the version named on every holtz ask the release answers.

A risk on the release path that has been named as unverified is resolved
before step 4. A tag CI cannot build is a broken public release.

**Why:** v0.29.0's first tag ran step 1 on the local 1.99 default while CI
was on 1.100.1, whose clippy rejects a duplicated attribute, so the tag
could not build. 1.100 was installed; `rustup toolchain list` had been cut
off with `head`. The process lived only in a private memory file. It was
read at the start of the session and then not followed.

---

## Worklist

The worklist is meshwork (ritual: the `meshwork@jbrjake` skill), through the committed `docs/meshwork/meshwork` shim pinned by `.meshwork-version`. Tasks are markdown files under `docs/meshwork/`, one per task. `meshwork prime` at session start is the handoff.

---

## Quick Reference

```
cargo build                    # Build
cargo test                     # Run all tests (860+ tests: lib unit tests + the one tests/sahjhan target)
cargo test <test_name>         # Run one test
cargo test --test sahjhan gate_tests::   # Run one test file (each is a module of tests/sahjhan/main.rs)
cargo clippy -- -D warnings    # Lint (Rust)
sahjhan lint                   # Lint (protocol graph — static integrity checks)
cargo fmt                      # Format
cargo fmt --all -- --check     # CI format check (run before every commit)
```

**Config dir:** Protocol TOML files (protocol.toml, states.toml, transitions.toml, events.toml, renders.toml, hooks.toml)
**Data dir:** Runtime state (ledger.jsonl, manifest.json, ledgers.toml registry, active-ledger marker)
**Example config:** `examples/minimal/` (smallest working protocol), `examples/lint-demo/` (every lint-checked surface: named queries, boundaries, producers, attestation, provenance filters)

---

## Architecture (10-second version)

Sahjhan is a protocol enforcement engine. It has:

1. **Config** — TOML files define states, transitions, gates, events, sets, renders
2. **Ledger** — Append-only, hash-chained JSONL event log (source of truth)
3. **State Machine** — Derives current state from ledger; transitions require gates to pass
4. **Gates** — Conditions checked before transitions (file exists, command succeeds, SQL query, etc.)
5. **Template Variables** — `{{var}}` placeholders in gate commands resolved from state params + config
6. **Rendering** — Tera templates generate read-only markdown views from ledger state
7. **CLI** — clap-based; parses args, resolves aliases, delegates to command modules

---

## Module Lookup Tables

**How to use:** Find your concept in the table → note the file → grep for the anchor slug → read just that function.

### config/ — Protocol Configuration (TOML deserialization + validation)

| Concept | File | Anchor/Item | Purpose |
|---------|------|-------------|---------|
| Unified config | `config/mod.rs` | `ProtocolConfig` | Loads all TOML, holds full config (includes hooks, monitors) |
| Config validation | `config/mod.rs` | `[validate]` | Basic structural validation, plus `since` anchors, a `set complete <set>` transition that can complete a member (3c), a render that something fires (6c), and per event field: a `set` naming a declared set, a `pattern` that compiles (the check every command runs, including the two that seal) |
| Completion command | `config/mod.rs` | `[completion-command]` | The transition command that completes a set's members, or `None` for a set the caller checks off. What `set complete` and `event set_member_complete` ask before writing a completion (holtz#ho-esqb98f) |
| Deep validation | `config/mod.rs` | `[validate-deep]` | File existence, gate types, aliases, ledger template, hooks, monitors, write_gated, named-query checks |
| Since anchor resolution | `config/mod.rs` | `[resolve-since-anchor]`, `SinceAnchorError` | `since` → the baseline event type, or why it names none: `last_transition`, or `last_event_of_type:<declared or engine event>`, and nothing else (#34) |
| Gate `since` param | `config/mod.rs` | `[resolve-gate-since]` | The one reader of the `since` param as written, so validation and evaluation agree on a gate's window: absent → `last_transition`, a string → `[resolve-since-anchor]`, anything else → `SinceAnchorError::NotAString` (TOML `since = 42` is not `"42"`; it used to read as absent and take the default) (#34) |
| Gate window walk | `config/mod.rs` | `[check-gate-windows]` | Recursive scan of a gate tree for a window it cannot express: a `since` that is unresolvable or not a string (#34), a `since_filter` that can never match (#35), a `{{event.<field>}}` correlation in a candidate-side `filter` |
| Anchor filter check | `config/mod.rs` | `[check-since-filter]`, `check_filter_field` | `since_filter` shape + both field sides against the declared vocabulary; silent where undecidable (engine events, events declared with no fields) (#35) |
| Gate anchor check | `config/mod.rs` | `[check-gate-anchor]` | Recursive scan of a gate tree for an `anchor` the engine cannot act on: a value naming neither anchor or not a string, and an `anchor` on a gate type that runs no command (composites included — anchoring is per leaf) (#46) |
| Emit anchor check | `config/mod.rs` | `[check-emit-anchor]` | The same two defects on a transition's emit: an `anchor` naming neither anchor or not a string, and an `anchor` on an emit that declares no `commands` (nothing there has a directory) (#48) |
| Recursive gate validator | `config/mod.rs` | `[validate-gate]` | Validates composite (any_of, all_of, not, k_of_n) and leaf gates recursively |
| Protocol metadata | `config/protocol.rs` | `ProtocolMeta`, `PathsConfig`, `SetConfig` | protocol.toml structures |
| Ledger template | `config/protocol.rs` | `LedgerTemplateConfig` | `[ledgers]` section; path or path_template for template-based ledger creation |
| Guards config | `config/protocol.rs` | `GuardsConfig` | `[guards]` section; `write_gated` lists state-gated writable paths |
| Attestation lattice | `config/protocol.rs` | `AttestationConfig` | `[attestation] levels` (weakest → strongest); opaque strings the engine only compares — `rank()` (#32) |
| Boundary | `config/protocol.rs` | `BoundaryConfig`, `BoundaryEdge` | `[[boundaries]]`; an edge that must not be routed around (`name` + `must_traverse = {from, to}`), checked by lint L3 (#32) |
| Lint config | `config/protocol.rs` | `LintConfig` | `[lint]` section; `require_producers`, `disabled_checks`, `similarity_threshold` (#32) |
| Named query | `config/protocol.rs` | `NamedQuery` | `[queries.<name>]` reusable SQL predicate (`sql` + optional `intent`); referenced by query gates as `query = "<name>"` (#32) |
| Batch | `config/protocol.rs` | `BatchConfig`, `BatchStep` | `[batches.<name>]`: `param` names the selector flag, each step maps a `value` to an `items` query and the `transition` its ids receive; `validate_deep` rejects a step naming an undeclared query or transition |
| Write-gated config | `config/protocol.rs` | `WriteGatedConfig` | A path whose writability is gated by protocol state (path, writable_in, message) |
| Daemon config | `config/protocol.rs` | `DaemonConfig` | `[daemon]` section; `require_sandbox` arms the sandbox fuse (protocol.toml is sealed, so arming can't be silently undone) |
| Hooks file | `config/hooks.rs` | `HooksFile` | Top-level hooks.toml wrapper (hooks + monitors) |
| Hook config | `config/hooks.rs` | `HookConfig` | Single hook rule (event, tools, states, gate, check, auto_record, filter) |
| Hook event | `config/hooks.rs` | `HookEvent` | PreToolUse, PostToolUse, Stop |
| Hook filter | `config/hooks.rs` | `HookFilter` | Path glob filters for tool arguments |
| Hook check | `config/hooks.rs` | `HookCheck` | Threshold/pattern check config (type, sql, compare, threshold, patterns) |
| Auto-record config | `config/hooks.rs` | `AutoRecordConfig` | Auto-record event config (event_type, fields) |
| Monitor config | `config/hooks.rs` | `MonitorConfig` | Monitor rule (name, states, action, message, trigger) |
| Monitor trigger | `config/hooks.rs` | `MonitorTrigger` | Monitor trigger condition (type, threshold) |
| State definitions | `config/states.rs` | `StateConfig`, `StateParam` | states.toml; `StateParam.source` controls set derivation |
| Transition integrity | `config/transitions.rs` | `IntegrityConfig` | `[transitions.integrity] requires_attestation`; a gate may override it with its own `requires_attestation` param (#32) |
| Transition defs | `config/transitions.rs` | `TransitionConfig`, `GateConfig` | transitions.toml; `args` declares positional params; `boundary` tags the edge as satisfying a `[[boundaries]]` entry; `intent` is optional per-gate "why"; `gates` holds nested child gates for composite types (any_of, all_of, not, k_of_n); remaining fields are `#[serde(flatten)]` into params |
| Completing transition | `config/transitions.rs` | `[completed-set]` | `set complete <set>` → `<set>`: the one reader of the command name that makes a transition the way a set's members are completed |
| Transition emit | `config/transitions.rs` | `EmitConfig` | `emits = [...]`: the event a successful transition appends by itself — `commands` derive values, `fields` template them, `anchor` says which tree those commands run in (#48). `deny_unknown_fields`: a key this struct cannot act on is a load error, not an inert line |
| Event definitions | `config/events.rs` | `EventConfig`, `EventFieldConfig` | events.toml; field `pattern`, `values` and `set` (a declared `[sets.<name>]` the value must belong to — holtz#ho-j0j2a5k) each constrain what a writer supplies, and `EventFieldConfig` refuses an unknown key (`deny_unknown_fields`); `restricted` marks HMAC-only events; `optional` marks non-required fields; `attestation` names its evidence strength. **`fields` is a schema of what a writer supplies** — provenance is deliberately not one of them (#50) |
| Event producers | `config/events.rs` | `ProducerConfig` | `[[events.X.producers]]`; opaque `id` + optional `available_in_states`; consumed by lint L1/L2 (#32) |
| Engine events | `config/events.rs` | `GENESIS` … `CONFIG_RESEAL`, `ENGINE_EVENTS`, `is_engine_event` | Event types the engine writes itself — part of the vocabulary without being declared; re-exported by `lint/index.rs`. Each is a constant that its writer, its readers and the list all use, so the list cannot name an event nothing writes (#33) |
| Engine-only records | `config/events.rs` | `engine_record_writer` | The four types `sahjhan event` refuses — `genesis`, `state_transition`, `gate_attestation`, `config_reseal` — each with the command that does write it. The state, the seal and an attestation are read straight out of these rows, so appending one by hand is a transition with no gates or a reseal with no proof |
| Render definitions | `config/renders.rs` | `RenderConfig`, `RENDER_KEYS` | renders.toml; trigger/template/target/event_types/ledger/ledger_template. A key that is none of these lands in `unknown` for `[check-render]`, rather than stopping the parse before the target can be named |
| Render triggers | `config/renders.rs` | `ON_TRANSITION`, `ON_EVENT`, `RENDER_TRIGGERS` | The two triggers the engine fires, each a constant that the code firing it and the check both use |
| Render check | `config/mod.rs` | `[check-render]` | An entry nothing would ever write: a `trigger` the engine does not fire, or an `on_event` with an empty `event_types`; and any key a render does not have. All of an entry's defects at once (holtz#ho-1xz2eb6) |
| Trusted callers | `config/trusted_callers.rs` | `TrustedCallersManifest` | trusted-callers.toml as loaded config: path → `sha256:<hex>`. One parse, two readers — the daemon verifies a peer against it, lint L8 asks whether a `hook:<path>` provenance can be produced at all. `None` (absent file) and `Some(empty)` are different claims (#50) |
| Sealed file list | `config/mod.rs` | `[config-seals]`, `CONFIG_SEALS` | The eight sealed config files as `(seal key, file name)` — one list, read by the seal and by the generated bootstrap hook, which protects a config at the project root as exactly these files |
| Config seal hashing | `config/mod.rs` | `compute_config_seals()` | SHA-256 hash all eight sealed config files (incl. `trusted-callers.toml` and `vault.toml`) |

### gates/ — Gate Evaluation

| Concept | File | Anchor | Purpose |
|---------|------|--------|---------|
| Gate dispatch | `gates/types.rs` | `[eval]` | Routes gate_type string to evaluator |
| Template var map | `gates/types.rs` | `[build-template-vars]` | Builds `{{var}}` map from state_params + config |
| Field validation | `gates/types.rs` | `[validate-template-fields]` | Validates var values against event field patterns |
| Entry filter | `gates/types.rs` | `[entry-matches-filter]` | Checks ledger entry against k/v filter |
| Gate filter | `gates/types.rs` | `[gate-filter]` | A gate's candidate-side `filter`, `{{var}}` resolved |
| Filter spec | `gates/types.rs` | `[filter-spec]`, `[resolve-filter-spec]` | A filter table as written, and its resolution — split because `since_filter` may resolve once per candidate (#35) |
| Window correlation | `gates/types.rs` | `[candidate-refs]`, `[candidate-vars]`, `CANDIDATE_PREFIX` | `{{event.<field>}}` — the fields a `since_filter` keys the window on, and the bindings one candidate entry contributes. Shared with `[check-since-filter]` so validation and evaluation agree on what a correlation is (#35) |
| Anchor | `gates/types.rs` | `[resolve-anchor]`, `Anchor`, `AnchorError` | The one reader of an `anchor` **as written**, shared by every surface that carries one — gates and a transition's emits — so validation and execution agree on where a command runs: absent → `project`, `"project"` / `"caller"`, anything else → an error rather than a silent default (#46, #48) |
| Gate anchor | `gates/types.rs` | `[resolve-gate-anchor]`, `ANCHORED_GATE_TYPES` | A gate's `anchor` param: a lookup in the flattened `params` map over `[resolve-anchor]`. `ANCHORED_GATE_TYPES` is the gate types that run a command, and so have a working directory to anchor (#46) |
| Gate working dir | `gates/types.rs` | `[gate-working-dir]` | The directory a command gate runs in: `ctx.working_dir` (project) or `ctx.caller_dir`. An unreadable anchor fails the gate rather than falling back — the fallback is spelled exactly like a deliberate project anchor (#46) |
| Gate context | `gates/evaluator.rs` | `GateContext` | All inputs needed to evaluate a gate; carries **both** anchors — `working_dir` (project, the default) and `caller_dir` (#46) |
| Gate attestation | `gates/evaluator.rs` | `GateAttestation` | Evidence from an external command execution (gate_type, command, exit_code, stdout_hash, wall_time_ms, executed_at, working_dir — *where* it ran, since a gate may be caller-anchored) |
| Gate result | `gates/evaluator.rs` | `GateResult` | Outcome: passed, evaluable, gate_type, description, reason, intent, attestation |
| Default intent | `gates/evaluator.rs` | `default_intent` | Returns default intent string for each gate type |
| evaluate_gate | `gates/evaluator.rs` | `[evaluate-gate]` | Evaluate single gate |
| evaluate_gates | `gates/evaluator.rs` | `[evaluate-gates]` | Evaluate all gates, returns all results |
| Shell command gate | `gates/command.rs` | `[eval-command-succeeds]` | Run command, pass if exit 0; runs at the anchor `[gate-working-dir]` resolves |
| Command output gate | `gates/command.rs` | `[eval-command-output]` | Run command, pass if stdout matches; same anchoring |
| File exists gate | `gates/file.rs` | `[eval-file-exists]` | Single file check |
| Files exist gate | `gates/file.rs` | `[eval-files-exist]` | Multiple files check |
| Ledger event gate | `gates/ledger.rs` | `[eval-ledger-has-event]` | N+ events of type; optional `max_count` for budget enforcement |
| Event since gate | `gates/ledger.rs` | `[eval-ledger-has-event-since]` | Event since a reference point; the anchor goes through `[resolve-gate-since]` and an unreadable one fails the gate rather than widening its window to seq 0 or taking the default (#34). `since_filter` scopes *which* baseline the window starts at — per actor, or per candidate via `{{event.<field>}}` — so N concurrent actors get N windows (#35) |
| Ledger lacks event gate | `gates/ledger.rs` | `[eval-ledger-lacks-event]` | Pass if NO matching events exist (negation gate) |
| Set covered gate | `gates/ledger.rs` | `[eval-set-covered]` | All set members in ledger |
| Min elapsed gate | `gates/ledger.rs` | `[eval-min-elapsed]` | Time since last event |
| No violations gate | `gates/ledger.rs` | `[eval-no-violations]` | No unresolved violations |
| Field not empty | `gates/ledger.rs` | `[eval-field-not-empty]` | Named event field non-empty |
| SQL query gate | `gates/query.rs` | `[eval-query-gate]` | DataFusion SQL, pass if result matches |
| Query predicate resolution | `gates/query.rs` | `[resolve-gate-sql]` | Resolve a query gate's SQL from `sql` (inline) or `query` (named, from `[queries]`) |
| Snapshot compare | `gates/snapshot.rs` | `[eval-snapshot-compare]` | Run command, extract JSON, compare; same anchoring |
| Snapshot reference | `gates/snapshot.rs` | `[resolve-snapshot-reference]` | Look up snapshot:key in ledger |
| Template resolution | `gates/template.rs` | `[resolve-template]` | `{{var}}` → shell-escaped value |
| Plain resolution | `gates/template.rs` | `[resolve-template-plain]` | `{{var}}` → raw value (for SQL) |
| Shell escaping | `gates/template.rs` | `[shell-escape]` | POSIX single-quote escaping |
| Unresolved var scan | `gates/template.rs` | `[find-unresolved-vars]` | Detect leftover `{{key}}` placeholders after resolution |
| any_of gate | `gates/types.rs` | `[eval]` (inline) | Composite: pass if any child gate passes |
| all_of gate | `gates/types.rs` | `[eval]` (inline) | Composite: pass if all child gates pass |
| not gate | `gates/types.rs` | `[eval]` (inline) | Composite: invert result of single child gate |
| k_of_n gate | `gates/types.rs` | `[eval]` (inline) | Composite: pass if >= k of n child gates pass |

### lint/ — Static Integrity Analysis (`sahjhan lint`, #32)

Config-only analysis: no ledger is opened, no gate command runs. Answers "is this protocol *coherent*" where `validate` answers "is this config well-formed."

| Concept | File | Anchor/Item | Purpose |
|---------|------|-------------|---------|
| Check registry | `lint/mod.rs` | `CHECKS` | Id + description of every implemented check |
| Finding | `lint/mod.rs` | `LintFinding`, `Severity` | check id, severity, location, message, hint |
| Options | `lint/mod.rs` | `LintOptions` | `--only` check selection |
| Shared analysis | `lint/mod.rs` | `Analysis` | Graph + producer index + consumed set + `unsatisfiable` map (L1 writes, L4 reads) |
| Run all checks | `lint/mod.rs` | `[lint-run]` | Runs checks in dependency order, filters by selection, sorts. Takes the directory the config loaded from, where render templates resolve |
| Transition graph | `lint/graph.rs` | `Graph`, `Edge` | Adjacency over transitions |
| Build graph | `lint/graph.rs` | `[graph-build]` | `build()` / `build_filtered()` (drop edges to test route-arounds) |
| Forward closure | `lint/graph.rs` | `[graph-reachable]` | States reachable from a state |
| Reverse closure | `lint/graph.rs` | `[graph-ancestors]` | States that can precede a state |
| Example path | `lint/graph.rs` | `[graph-path]` | Shortest path, for diagnostics |
| Engine events | `lint/index.rs` | `ENGINE_EVENTS`, `is_engine_event` | Re-export of the list in `config/events.rs` (the `since` anchor validator needs the same one) |
| Producer index | `lint/index.rs` | `ProducerIndex`, `[build-producers]` | declared + emits + hook auto_record + engine |
| Gate event refs | `lint/index.rs` | `EventRef`, `[gate-event-refs]` | Recursive walk; `not` flips polarity, `any_of`/`k_of_n` mark disjunctive |
| Consumed events | `lint/index.rs` | `[consumed-events]` | Every event any config surface reads, render templates included |
| SQL event mentions | `lint/index.rs` | `[sql-event-mentions]` | Declared event names quoted in a predicate |
| Template event mentions | `lint/index.rs` | `[template-event-mentions]` | Declared event names quoted inside a render template's `{{ }}` / `{% %}` tags — `where_eq(attribute="event_type", value="X")` reads `X` without the render's `event_types` naming it. Comments and output text read nothing (#33) |
| Producible stamps | `lint/index.rs` | `[producible-stamps]` | Every provenance value some writer of an event can stamp — one arm per `Recorder`, since each is reachable under different config (#50). `agent:cli` only where `sahjhan event` can write the type, so never on an engine-only record; `engine:emit:set complete <set>` on `set_member_complete` with no emit declared |
| Provenance filters | `lint/index.rs` | `ProvenanceFilter`, `[provenance-filters]` | Every literal a predicate compares against `recorded_by`, with whether a *positive equality* reaches it. The column is found by scanning left past punctuation, other literals and `IN`/`NOT`; `!=`, `<>`, `NOT (<col> = …)` and `IN` lists are negations, anything else reads as positive, which is the cost of not shipping a SQL parser into a lint pass |
| L1 unsatisfiable gate | `lint/checks.rs` | `[check-l1]` | Required event with no producer (error if restricted or `require_producers`) |
| L2 temporal unsatisfiability | `lint/checks.rs` | `[check-l2]` | Producer windows vs `ancestors(from) ∪ {from}`; a producer with no window is unconstrained |
| L3 boundary route-around | `lint/checks.rs` | `[check-l3]` | Delete tagged edges, re-test reachability; prints the surviving bypass path |
| L4 dead-end state | `lint/checks.rs` | `[check-l4]` | Non-terminal state with no exit, or all exits unsatisfiable |
| L5 dead vocabulary | `lint/checks.rs` | `[check-l5]` | Declared event nothing produces or consumes |
| L7 forgeable evidence | `lint/checks.rs` | `[check-l7]` | Event attestation vs the level a transition/gate requires, over the `[attestation]` ordering |
| L6 predicate drift | `lint/checks.rs` | `[check-l6]` | Inline predicate near-identical to a named query or to another inline one |
| L8 provenance filter | `lint/checks.rs` | `[check-l8]` | For a literal compared against `recorded_by`: one no writer can record (error — the gate names a writer that does not exist), or one the agent records required by a positive equality (warning — as evidence it constrains nobody). `import:<source>` is never judged (#50) |
| Inline predicates | `lint/checks.rs` | `[inline-predicates]` | Every query gate carrying inline `sql`, with its location |
| All predicates | `lint/checks.rs` | `[all-predicates]` | The above plus every named query. L6 deliberately skips named queries (a named query cannot drift from itself); L8 asks a question one can get wrong just as easily |
| SQL normalization | `lint/similarity.rs` | `[normalize-sql]` | Case/whitespace/punctuation-insensitive form |
| Predicate similarity | `lint/similarity.rs` | `[similarity]`, `DEFAULT_THRESHOLD` | Token-level normalized edit distance (0.0..=1.0), default cutoff 0.85 |

### state/ — State Machine

| Concept | File | Anchor/Item | Purpose |
|---------|------|-------------|---------|
| State machine | `state/machine.rs` | `StateMachine` | Owns config + ledger, executes transitions; holds both anchors (`working_dir` = project root, `caller_dir` = the cwd it was constructed from), and hands **both** to gates and to emits (#46, #48) |
| Transition outcome | `state/machine.rs` | `TransitionOutcome` | Result of a successful transition (from, to, attestations, emitted_events, and the `(set, member)` it completed) |
| Completing member | `state/machine.rs` | `[completing-member]` | The `(set, member)` a `set complete <set>` transition completes: the member is what its first `args` name was given, refused when the set does not have it. Asked by `[prepare-transition]` before the gates and by `gate check`, so the dry run refuses what the run would |
| Transition | `state/machine.rs` | `[transition]` | `[prepare-transition]` then `[commit-transition]`, for a caller that seals nothing. The `state_transition` and attestations record `engine:transition:<command>`; the emits record `engine:emit:<command>` (#50) |
| Prepare transition | `state/machine.rs` | `[prepare-transition]`, `PreparedTransition` | Build params → check gates → reload → resolve emits: every command the transition runs, and no write. A `set complete <set>` transition gets a `set_member_complete` emit it did not declare, unless a declared one already resolves to that set and member. The split is so a CLI caller takes the manifest lock *between* the halves — a gate command may run `sahjhan event`, which takes that lock (holtz#ho-0mvwg8q) |
| Commit transition | `state/machine.rs` | `[commit-transition]` | Re-read the ledger, and refuse with `StateError::StateMoved` — appending nothing — when the state is no longer the one the gates were checked in (another actor, or a gate command itself, moved it). Then append the `state_transition`, a `gate_attestation` per attested gate, then the resolved emits. Runs no command |
| Reload ledger | `state/machine.rs` | `[reload-ledger]` | Re-read the ledger and re-derive the current state; `batch` calls it under the lock before its closing render |
| Emit resolution | `state/emit.rs` | `[resolve-emit]` | One emitted event's fields: ledger field inheritance → `state_params` → `commands` stdout → `fields` templates. Any failure returns `Err` **before** anything is appended, so a transition with a bad emit is atomic |
| Emit working dir | `state/emit.rs` | `[emit-working-dir]` | The directory an emit's `commands` run in — the same two anchors a gate has, read by `[resolve-anchor]`. Unreadable fails the emit rather than falling back to the project, because the fallback is spelled exactly like a deliberate project anchor and the record it writes is false (#48) |
| Build state params | `state/machine.rs` | `[build-state-params]` | Derive params from state config + set state (`source` field) |
| Record event | `state/machine.rs` | `[record-event]` | Append event to ledger |
| Set status | `state/machine.rs` | `[set-status]` | Completion status of a named set |
| Derive state | `state/machine.rs` | `[derive-state]` | Find current state from last state_transition in ledger |
| Completed members | `state/machine.rs` | `[completed-members]` | Scan ledger for set_member_complete events |
| Set types | `state/sets.rs` | `MemberStatus`, `SetStatus` | Completion tracking structs |
| State errors | `state/machine.rs` | `StateError` | NoTransition, GateBlocked (carries gate intent), MemberMissing and UnknownMember (usage errors, exit 4), StateMoved (a blocked transition, exit 1 — run it again and its gates are checked where the machine is), Ledger, etc. |
| All blocked error | `state/machine.rs` | `StateError::AllCandidatesBlocked` | All candidate transitions for a command were gate-blocked; carries per-candidate `BlockedCandidate` results |
| Blocked candidate | `state/machine.rs` | `BlockedCandidate` | Per-candidate failure detail (target, gate_type, reason, intent) for blocked-transition reporting |

### ledger/ — Append-Only Hash-Chained Event Log

| Concept | File | Anchor/Item | Purpose |
|---------|------|-------------|---------|
| Ledger struct | `ledger/chain.rs` | `Ledger` | Open, append, reload, verify, tail |
| Ledger init | `ledger/chain.rs` | `[ledger-init]` | Create a ledger with no config seal — what `ledger import` makes, and nothing else outside the tests |
| Ledger open | `ledger/chain.rs` | `[ledger-open]` | Open existing ledger file |
| Ledger append | `ledger/chain.rs` | `[ledger-append]` | Append hash-chained entry; **requires** a `Recorder` (#50) |
| Ledger reload | `ledger/chain.rs` | `[ledger-reload]` | Re-read from disk (stale chain fix) |
| Ledger verify | `ledger/chain.rs` | `[ledger-verify]` | Verify hash chain integrity |
| Entry struct | `ledger/entry.rs` | `LedgerEntry` | seq, ts, event_type, recorded_by, fields, hash, prev_hash |
| Entry errors | `ledger/entry.rs` | `LedgerError` | Io, Parse, Integrity, etc. |
| Import | `ledger/import.rs` | `[import-jsonl]` | Wrap bare JSONL in hash-chained ledger; no config seal, since its rows were written under rules the engine never saw. A line it cannot import takes the file back with it |
| Registry | `ledger/registry.rs` | `LedgerRegistry` | Multi-ledger name→path mapping |
| Registry entry | `ledger/registry.rs` | `LedgerRegistryEntry` | name, path, mode, created, template, instance_id |
| Ledger mode | `ledger/registry.rs` | `LedgerMode` | Full vs EventOnly |
| Register with template | `ledger/registry.rs` | `create_with_template` | Register ledger with template + instance_id metadata |
| Template query | `ledger/registry.rs` | `resolve_by_template` | Find all entries for a given template name |
| Config seal init | `ledger/chain.rs` | `init_with_seals` | Create genesis with config integrity seals — `init`, `reset` and `ledger create` (holtz#ho-2ahqnhv) |
| Find effective seal | `ledger/chain.rs` | `[find-effective-seal]` | Most recent config_reseal or genesis seals; `None` for a ledger with neither, which opens under any config |
| Verify config seal | `ledger/chain.rs` | `[verify-config-seal]` | Verify config files match sealed hashes |
| Config integrity error | `ledger/entry.rs` | `ConfigIntegrityViolation` | Error when config files don't match seal |

### provenance.rs — Who Recorded an Entry (#50)

**The rule:** provenance is **not a field.** `fields = [...]` is a schema of
what a *writer supplies*, and every entry in it is a slot someone fills; a
provenance value a caller could fill in would be worth nothing. So "which write
path made this append" sits where the engine's other records of an append
already sit — beside `seq`, `ts`, `hash` and `prev` on the entry itself.
Nothing declares it, nothing can write it, every entry has one, and
`sahjhan query` exposes it as `recorded_by` the way it exposes `ts`.

**`Ledger::append` requires a `Recorder`.** There is no default and no
inference. A new way to reach the ledger cannot appear without saying which one
it is, because the code will not compile until it does — that is the whole
mechanism, and it is why the value means anything at a gate.

| Concept | File | Anchor/Item | Purpose |
|---------|------|-------------|---------|
| Column name | `provenance.rs` | `RECORDED_BY` | The entry key and SQL column, named once so `ledger/entry.rs`, `query/mod.rs` and `lint/index.rs` cannot drift |
| Write paths | `provenance.rs` | `Recorder` | Every way to append: `AgentCli`, `AgentHookEval`, `AuthedCli`, `Emit`, `Transition`, `Init`, `Import`, `TrustedCaller`, `UnverifiedPeer`. `agent:`-prefixed arms say plainly the agent could have produced them |
| Recorded value | `provenance.rs` | `[recorder-id]` | `agent:cli`, `agent:hook-eval`, `authed:cli`, `engine:emit:<transition>`, `engine:transition:<command>`, `engine:init`, `import:<source>`, `hook:<script path>`, `daemon:unverified` |
| Entry key | `ledger/entry.rs` | `LedgerEntry.recorded_by` | Hashed like every other key, so rewriting it breaks the chain. Empty **only** on entries written before the key existed |
| Canonical form | `ledger/entry.rs` | `recorded_by_key()` | Omits the key when empty, shared by the hash input and `to_jsonl` — which is the entire basis of a pre-#50 ledger still verifying |
| SQL column | `query/mod.rs` | `[build-schema]` | An envelope column beside `ts` and `hash`, not a declared-field column |
| Reserved names | `ledger/entry.rs` | `ENVELOPE_COLUMNS` | The entry's own keys. A declared field colliding with one would give `sahjhan query` two columns of a name and fail *every* query, so `[validate]` 5b refuses it |

### paths.rs — Project-Root Anchoring

**The rule:** paths the system owns (`data_dir`, `render_dir`, manifest keys,
the manifest verify base, a gate command's working directory, a ledger
template's `path_template`) are resolved
against the **project root**. Paths a user types on the command line
(`--config-dir`, `ledger create --path`, `ledger import`) stay relative to the
current directory. Reach for this module before writing
`std::env::current_dir()` anywhere near a managed file.

| Concept | File | Anchor/Item | Purpose |
|---------|------|-------------|---------|
| Project root | `paths.rs` | `[project-root]` | Ancestor of cwd that holds the relative `data_dir` — the anchor; falls back to the main worktree when cwd is a linked one (#47) |
| Walk-up | `paths.rs` | `[walk-up]` | The ancestor search itself, or `None`; run once from cwd and once from the main worktree, so the retry is the same walk rather than a second spelling of it |
| Linked worktree | `paths.rs` | `[linked-worktree]` | The main worktree behind the nearest `.git` *file*; a `.git` directory means the walk-up already covered it. Filesystem reads only — no `git` subprocess, and every unreadable case returns `None` (#47) |
| Git common dir | `paths.rs` | `[git-common-dir]` | `gitdir:` → `commondir` → the directory holding the shared `.git`. The `commondir` check is what separates a linked worktree from a submodule, which has a `.git` file too and is its own repository (#47) |
| Data dir | `paths.rs` | `[data-dir]` | `project_root_from(..).join(data_dir)`; one derivation, so the two cannot drift |
| Manifest key | `paths.rs` | `[manifest-key]` | Project-root-relative key for a managed file |
| Project-relative | `paths.rs` | `[project-relative]` | A path the user typed (relative to cwd, or absolute) spelled against the project root: relative when under it, absolute when not, `.` for the root. Lexical, so a directory that does not exist yet works. `hook generate` writes `--config-dir` and `--output-dir` through it, because the scripts join both onto the project root; `[track-ledger]` keys the ledger an append grew through it, because `--ledger-path` is typed relative to the cwd |
| Containment | `paths.rs` | `[path-under]` | Component-wise "is under" (not string `starts_with`); refuses `..` |
| Managed test | `paths.rs` | `[is-managed]` | Under any of `managed_paths`; empty list = unconstrained |

### manifest/ — File Integrity Tracking

| Concept | File | Anchor/Item | Purpose |
|---------|------|-------------|---------|
| Manifest | `manifest/tracker.rs` | `Manifest` | SHA-256 tracked file registry |
| Track file | `manifest/tracker.rs` | `[manifest-track]` | Record file hash + metadata; refuses keys outside `managed_paths` (E13) |
| Load/Save | `manifest/tracker.rs` | `[manifest-load]`, `[manifest-save]` | JSON persistence; the save goes through `[write-atomic]` |
| Atomic write | `manifest/tracker.rs` | `[write-atomic]` | Hidden sibling, then rename over the target. Manifest saves and renders both use it, so a reader or a writer that dies mid-write never leaves a truncated file — which every command would fail to load, or the next verify would read as tampering |
| Manifest lock | `manifest/lock.rs` | `[manifest-lock]`, `ManifestLock` | Exclusive `flock` on the **data dir itself** — no lock file, so a refused `init` still writes nothing. Every writer holds it from its manifest load to its last save: the append, the seal, and every render. Never across a gate or emit command (which may run `sahjhan event`, and would wait on its parent) or a daemon round trip. `LOCK_TIMEOUT_SECS` = 30 (holtz#ho-0mvwg8q) |
| Manifest read lock | `manifest/lock.rs` | `[manifest-read-lock]`, `ManifestReadLock` | Shared; `manifest verify` holds it across the load **and every hash**, so it reads the manifest and the files it seals as one state |
| Lock witness | `manifest/lock.rs` | `ManifestGuard` | What the CLI's `load_manifest` / `save_manifest` take instead of a path — a manifest loaded or saved outside the lock does not compile, the same mechanism as #50's required `Recorder` |
| Verify | `manifest/verify.rs` | `[verify]` | Compare files against manifest hashes; `base_dir` is the **project root** |
| Mismatch | `manifest/verify.rs` | `Mismatch` | File that differs from manifest, plus its `kind` |
| Mismatch kind | `manifest/verify.rs` | `MismatchKind` | `Modified` / `Missing` / `Unmanaged` — only the first two count against `clean` |

### render/ — Template Rendering

| Concept | File | Anchor/Item | Purpose |
|---------|------|-------------|---------|
| Render engine | `render/engine.rs` | `RenderEngine` | Tera-based markdown generation |
| where_eq filter | `render/engine.rs` | `filter_where_eq` | Tera filter: keep array items where attribute == value (dot-notation supported) |
| unique_by filter | `render/engine.rs` | `filter_unique_by` | Tera filter: deduplicate array by field, keeping last occurrence (dot-notation supported) |
| Active ledger name | `render/engine.rs` | `with_active_ledger_name` | The registry name of the ledger the command resolved — the flag's, the marker's or the default's. Only `cli/commands.rs` `[render-engine-for]` sets it |
| Resolve render ledger | `render/engine.rs` | `resolve_render_ledger` | Dispatch to by-name or by-template resolution; returns the ledger with the registry name it was opened under |
| Resolve by name | `render/engine.rs` | `resolve_ledger_by_name` | Literal registry lookup |
| Resolve by template | `render/engine.rs` | `resolve_ledger_by_template` | Template metadata lookup (active first, then most recent) |
| Open registry entry | `render/engine.rs` | `open_registry_entry` | Shared helper to open ledger from registry entry, and the entry's name beside it |
| Build context | `render/engine.rs` | `[build-context]` | Build template vars from ledger + config; injects `template_instance_id` / `template_name` of the registry entry it renders — the render's own `ledger` / `ledger_template` entry when it has one, else the command's — so the run a template names is the run whose events it shows (holtz#ho-whmfx2g) |
| Manifest key anchor | `render/engine.rs` | `[project-root]` | The directory rendered files are keyed against — from the config's `data_dir`, never the process cwd |
| Render triggered | `render/engine.rs` | `[render-triggered]` | Render on_transition / on_event; builds the context only once a render matches, since every caller holds the manifest lock and most events render nothing. Writes through `[write-atomic]` |
| Dump context | `render/engine.rs` | `[dump-context]` | Export render context as JSON |

### query/ — SQL Query Engine

| Concept | File | Anchor/Item | Purpose |
|---------|------|-------------|---------|
| Query engine | `query/mod.rs` | `QueryEngine` | DataFusion over JSONL ledger files |
| Query file | `query/mod.rs` | `[query-file]` | Run SQL against single ledger |
| Query glob | `query/mod.rs` | `[query-glob]` | Run SQL against multiple ledgers |

### mermaid/ — Protocol Visualization

| Concept | File | Anchor/Item | Purpose |
|---------|------|-------------|---------|
| Mermaid diagram | `mermaid.rs` | `[generate-mermaid]` | Emit `stateDiagram-v2` text from protocol config |
| ASCII tree | `mermaid.rs` | `[generate-ascii]` | DFS tree-walk diagram; detects cycles and fallback candidates |

### hooks/ — Claude Code Integration

| Concept | File | Anchor/Item | Purpose |
|---------|------|-------------|---------|
| Hook generator | `hooks/generate.rs` | `HookGenerator` | Produces Python hook scripts; each template is the emitted Python verbatim, with `{config_dir}` (and in the bootstrap `{sealed}`, `{scripts}`) substituted as Python literals. `config_dir` is `--config-dir` as `hook generate` got it, spelled by `paths.rs` `[project-relative]`. The bootstrap protects that config dir on the project root (a root-level config as its `CONFIG_SEALS` files), the generated scripts where they sit, and the binary the wrappers run, compared by whole path components — never anchored on the event's `cwd`, which follows Claude's `cd`. Every script prints one of the shapes Claude Code acts on, checked by running them as its hooks: `{}` to allow; `{"systemMessage": …}` to allow and tell the user only (an unevaluated `ok: false` reply naming the error — #51); a warning — a rule's, or a fired monitor's `monitor_warnings` text — as `systemMessage` plus `hookSpecificOutput.additionalContext` with the same text and the script's `HOOK_EVENT`, because `systemMessage` never reaches Claude and `additionalContext` does; `{"decision": "block", "reason": …}` to block. At Stop, `additionalContext` keeps Claude going, so a warning goes to Claude once per stop and is `systemMessage` only while `stop_hook_active`. `"decision": "allow"` is invalid hook output to Claude Code, and a top-level `message` is shown to no one — see the file header before changing any of it. The Stop wrapper passes Claude Code's `last_assistant_message` as `--output-text`, the only field its Stop input carries the final response in. Each wrapper builds `--config-dir` from `CLAUDE_PROJECT_DIR` (falling back to the event's `cwd`), because the event's `cwd` follows Claude's `cd`; sahjhan itself still runs in that `cwd`, so an `anchor = "caller"` gate (#46) reads the actor's tree. `suggested_hooks_json` prints the `.claude/settings.json` hooks block: matcher groups of `{"type": "command"}` handlers (bare strings register nothing), a relative hooks dir anchored on `${CLAUDE_PROJECT_DIR}` (a relative path breaks after one `cd`, and python3's exit 2 then blocks every call), spelled by `[project-relative]` |
| Generated hook | `hooks/generate.rs` | `GeneratedHook` | Hook type + content |
| Hook eval request | `hooks/eval.rs` | `HookEvalRequest` | Incoming evaluation request (event, tool, file, output_text) |
| Hook eval result | `hooks/eval.rs` | `HookEvalResult` | Aggregate result (decision, messages, auto_records, monitor_warnings) |
| Hook message | `hooks/eval.rs` | `HookMessage` | Single enforcement message (source, rule_index, action, message) |
| Auto-record result | `hooks/eval.rs` | `AutoRecordResult` | Event to auto-record in ledger |
| Monitor warning | `hooks/eval.rs` | `MonitorWarning` | Monitor that fired (name, message) |
| Evaluate hooks | `hooks/eval.rs` | `evaluate_hooks` | Main entry: managed paths, write-gated, hooks, monitors |
| Derive current state | `hooks/eval.rs` | `derive_current_state` | Find current state from last state_transition (pub(crate): also used by daemon enforcement_read overlay) |
| Hook matching | `hooks/eval.rs` | `hook_matches` | Check event/tool/states/filter |
| Glob matching | `hooks/eval.rs` | `glob_match` | Simple glob: `*`, `**`, `*.ext` |
| Hook condition eval | `hooks/eval.rs` | `eval_hook_condition` | Gate (fails=fire), check (matches=fire) |
| Managed path check | `hooks/eval.rs` | `eval_managed_paths` | Block writes to paths.managed |
| Write-gated check | `hooks/eval.rs` | `eval_write_gated` | Block writes outside writable_in states |
| Monitor eval | `hooks/eval.rs` | `eval_monitors` | Evaluate monitor triggers |

### daemon/ — Daemon Mode (Secret Holding + Unix Socket Server)

| Concept | File | Anchor/Item | Purpose |
|---------|------|-------------|---------|
| Socket path | `daemon/mod.rs` | `socket_path_for` | Daemon socket path: non-empty `SAHJHAN_DAEMON_SOCKET` overrides, else `data_dir/daemon.sock`; lets the socket live outside the project cwd (PID file stays in data_dir) |
| Daemon server | `daemon/mod.rs` | `DaemonServer` | Main server struct (socket_path, pid_path, session_key, vault, config/data dirs, optional trusted_callers — absent file = caller auth unconfigured/allow, present file = enforced, empty table denies everyone) |
| Server init | `daemon/mod.rs` | `DaemonServer::new` | Preload check, stale cleanup, key gen, mlock, deny debug, load trusted callers, idle timeout, sandbox fuse |
| Server start | `daemon/mod.rs` | `DaemonServer::start` | Bind socket, set 0600 perms, write PID, signal handling, non-blocking accept loop |
| Idle timeout | `daemon/mod.rs` | `DaemonServer::start` | last_activity tracking in accept loop; clean shutdown on idle_timeout expiry |
| Server cleanup | `daemon/mod.rs` | `DaemonServer::cleanup` | Remove socket and PID files |
| Handle connection | `daemon/mod.rs` | `handle_connection` | Read JSON lines from stream, dispatch to handle_request, write responses; I/O bounded by `CONNECTION_IO_TIMEOUT` (10s) so a silent client cannot wedge the sequential accept loop. Resolves the peer's `Recorder` once — the verified script path, or `daemon:unverified` when no manifest exists (#50) |
| Handle request | `daemon/mod.rs` | `handle_request` | Dispatch Request variant to sign/vault/status/enforcement/record_event operation |
| Record event (authed peer) | `daemon/mod.rs` | `handle_record_event` | Append a consumer-declared event to the active ledger for an authenticated peer; ledger-write analog of `enforcement_write` (validates against events.toml, no HMAC proof). Records `hook:<verified script path>` — the identity it authenticated is the identity it records (#50). Goes through `[record-and-render]`, so it holds the manifest lock like any CLI writer; an unloadable manifest still answers `manifest_error` |
| Ledger-state overlay | `daemon/mod.rs` | `overlay_ledger_state` | Override enforcement blob `state` key with ledger-derived state on enforcement_read (holtz #57); fail-soft to stored bytes |
| Derive ledger state | `daemon/mod.rs` | `derive_ledger_state` | Resolve active ledger (marker → registry → default), verify chain, derive current state; None on any failure |
| Compute sign | `daemon/mod.rs` | `compute_sign` | HMAC-SHA256 proof computation (same algorithm as authed_event.rs) |
| Canonical payload | `daemon/mod.rs` | `build_canonical_payload` | Build HMAC payload: event_type + null-separated sorted fields |
| Enforcement handlers | `daemon/mod.rs` | `handle_request` | enforcement_read/write/update/merge: opaque JSON state in vault under `_enforcement` (#27); read overrides the `state` key with ledger-derived state (holtz #57) and returns the version (#49) |
| Enforcement write | `daemon/mod.rs` | `handle_enforcement_write` | Whole-blob replace, optionally conditional on `expect_version` (#49) |
| Enforcement patch | `daemon/mod.rs` | `handle_enforcement_patch` | Read-merge-store under one vault lock; `PatchMode::TopLevel` (update) or `Recursive` (merge) (#49) |
| Patch mode | `daemon/mod.rs` | `PatchMode` | Which merge an op applies — the only difference between `enforcement_update` and `enforcement_merge` |
| Decode enforcement payload | `daemon/mod.rs` | `decode_enforcement_object` | base64 + JSON-object decode shared by every enforcement mutation; boxed refusal |
| Version check | `daemon/mod.rs` | `version_refusal` | Compare-and-set against `expect_version`, **inside the vault lock** — what makes a caller's retry loop safe rather than another race; absent = unconditional (#49) |
| Recursive merge | `daemon/enforcement.rs` | `[merge-patch]` | RFC 7386 JSON Merge Patch: objects on both sides recurse, `null` deletes, everything else replaces. The per-actor write — one actor's entry without its siblings (#49) |
| Version token | `daemon/enforcement.rs` | `[version-of]` | `sha256:<hex>` of the blob **as stored**, not as served: the read overlay follows the ledger, and a transition must not invalidate an outstanding token (#49) |
| Reserved vault namespace | `daemon/mod.rs` | `handle_request` | `_`-prefixed names rejected by generic vault ops, filtered from vault_list (#27) |
| Wire request | `daemon/protocol.rs` | `Request` | Tagged enum for incoming JSON operations (sign, vault_store, vault_read, vault_delete, vault_list, status, verify, enforcement_read, enforcement_write, enforcement_update, enforcement_merge, record_event); the three enforcement mutations carry an optional `expect_version` |
| Wire response | `daemon/protocol.rs` | `Response` | Output envelope; constructors: ok_sign, ok_data, ok_names, ok_status, ok_empty, err, err_with_reason; ok_status includes enforcement_active bool; includes optional `reason` field (#26) and optional `version` (#49) |
| Version on a response | `daemon/protocol.rs` | `[with-version]` | Chained onto whichever constructor an op already uses, so the CAS token is one field rather than a parallel set of constructors |
| Sandbox fuse | `daemon/fuse.rs` | `SandboxFuse` | Armed flag + project_root + socket_path; held by DaemonServer, consulted before every non-status request |
| Fuse refusal | `daemon/fuse.rs` | `SandboxFuse::refusal` | Evaluate the boundary; `Some(Response)` refusal (`error: sandbox_required` + machine-readable reason) when tripped |
| Fuse scopes | `daemon/fuse.rs` | `[fuse-scopes]` | Settings files consulted: project settings.local.json, project settings.json, ~/.claude/settings.json (precedence order) |
| Fuse checks | `daemon/fuse.rs` | `[fuse-evaluate]` | enabled=true, allowUnsandboxedCommands=false, failIfUnavailable=true (effective values); socket-allowlist + excludedCommands scans across all scopes; socket outside project root |
| Allowlist coverage | `daemon/fuse.rs` | `[fuse-entry-covers]` | Does an allowUnixSockets entry reach the socket (exact, dir prefix, or any glob = covering) |
| Trusted callers manifest | `daemon/auth.rs` | `TrustedCallersManifest` | Loads trusted-callers.toml (path → sha256 hash map) |
| Caller verification | `daemon/auth.rs` | `TrustedCallersManifest::verify_caller` | Checks relative script path is in manifest and its SHA-256 matches |
| Script path extractor | `daemon/auth.rs` | `extract_script_path` | Extracts first non-flag arg from interpreter cmdline (the script path) |
| Auth error | `daemon/auth.rs` | `AuthError` | NotInManifest, HashMismatch, ScriptNotFound, NoScriptPath, ManifestLoad, ManifestParse, Platform |
| Auth reason codes | `daemon/auth.rs` | `AuthError::reason_code` | Maps error to diagnostic reason: pid_resolution_failed, hash_mismatch, peer_cred_unavailable (#26) |
| Peer authentication | `daemon/auth.rs` | `authenticate_peer` | Direct-peer caller auth: peer PID → cmdline → script canonicalizes under --config-dir → manifest hash verify. No ancestor walk (authority is not inheritable), no own-binary exemption (the CLI never authenticates). Returns the manifest-relative path, which is what a `record_event` from this peer stamps (#50). Hardening, not the boundary — see daemon/fuse.rs |
| Peer PID | `daemon/platform.rs` | `[get-peer-pid]` | Extract connecting PID from Unix socket (macOS: LOCAL_PEERPID, Linux: SO_PEERCRED) |
| Exe path | `daemon/platform.rs` | `[get-exe-path]` | Resolve PID to executable path (macOS: proc_pidpath, Linux: /proc/pid/exe) |
| Command line | `daemon/platform.rs` | `[get-cmdline]` | Read process command-line arguments (macOS: KERN_PROCARGS2, Linux: /proc/pid/cmdline) |
| Parent PID | `daemon/platform.rs` | `[get-parent-pid]` | Look up parent PID (macOS: proc_pidinfo, Linux: /proc/pid/status) |
| Deny debug | `daemon/platform.rs` | `[deny-debug-attach]` | Prevent debugger attachment (macOS: PT_DENY_ATTACH, Linux: PR_SET_DUMPABLE) |
| Memory lock | `daemon/platform.rs` | `[try-mlock]` | Best-effort memory page locking (both: libc::mlock) |
| Preload check | `daemon/platform.rs` | `[check-preload-env]` | Detect LD_PRELOAD / DYLD_INSERT_LIBRARIES |
| Vault | `daemon/vault.rs` | `Vault` | In-memory Zeroizing key-value store (store, read, delete, list) |

### cli/ — Command Implementations

| Concept | File | Anchor | Purpose |
|---------|------|--------|---------|
| CLI entry point | `main.rs` | `[cli-main]` | clap arg parsing, alias resolution, dispatch; `--json` global flag |
| Alias resolution | `cli/aliases.rs` | `[resolve-alias]`, `[expand-alias]` | Rewrite CLI args via protocol aliases; keys may name several words (`"defer low"`), widest key wins, a flag ends the key |
| JSON output types | `cli/output.rs` | `CommandOutput`, `CommandResult<T>`, data structs | Structured output with JSON envelope (`schema_version: 1`) |
| Gate failure line | `cli/output.rs` | `[gate-failure-line]` | `<type>: <reason> — <intent>` for a blocked gate; the intent stays on the headline so a command gate's attached output tail follows it rather than swallowing it. Used by `transition`, `batch`, `status`, `gate check` |
| Shared helpers | `cli/commands.rs` | (see file index) | Exit codes, ledger targeting, config loading, active-ledger marker, `[compute-registry-path]`, `[status-cache-path]`, `[write-status-cache]`, `[seal-refusal]` (a config off its seal: the refusal both ledger openers and `ledger checkpoint` return, naming `reseal` or restoring the files — `init` and `reset` both refuse there), `[reseal-command]` (the `sahjhan reseal` that reaches the refused ledger: every ledger has a seal of its own, and `reseal` updates one) |
| Path anchoring | `cli/commands.rs` | `[resolve-data-dir]`, `[resolve-project-root]` | Resolve `data_dir` and the project root; both delegate to `paths.rs` so they cannot drift |
| Ledger resolution | `cli/commands.rs` | `[resolve-ledger]`, `[resolved-ledger]`, `[ledger-source]`, `[open-targeted]` | The targeted ledger, once: `ResolvedLedger` carries its path, mode, registry name and the rule that picked it (`LedgerSource`). `open_targeted_ledger` returns it beside the `Ledger`; `status` and every render read it rather than the flags. See Flow: Ledger Resolution Order |
| Render engine | `cli/commands.rs` | `[render-engine-for]` | The render engine for a `ResolvedLedger` — registry wired in, the entry's name set — so `template_instance_id` reaches the templates however the ledger was picked (holtz#ho-whmfx2g). Every render site builds its engine here |
| Manifest under lock | `cli/commands.rs` | `[lock-manifest]`, `[lock-manifest-shared]`, `[load-manifest]`, `[save-manifest]` | Take the exclusive (writer) or shared (reader) lock; load the manifest of the dir a held lock names; save it, which only an exclusive holder can. See Flow: Manifest Seal |
| Lint | `cli/lint.rs` | `[cmd-lint]` | Static integrity analysis; `--only <CHECK>`, `--strict`; exit 3 on errors |
| Init/validate/reset | `cli/init.rs` | `[cmd-init]`, `init_refusal`, `init_locked`, `[cmd-validate]`, `[cmd-reset]` | Lifecycle commands; init writes status-cache.json; reset requires HMAC proof via daemon (#26). `init_refusal` runs before any write and again under the lock; `init_locked` is a run's writes and their rollback, shared by init and by reset, which holds one lock across archiving the old run and starting the new |
| Transition/gate/event | `cli/transition.rs` | `[cmd-transition]`, `report_transition_error`, `[render-after-transitions]`, `[cmd-gate-check]`, `[record-and-render]`, `validate_event_fields`, `[cmd-event]` | State machine commands; transition updates status-cache.json. `[cmd-event]` refuses a `restricted` type, the engine's own records (`engine_record_writer`), whether or not events.toml declares them, and a `set_member_complete` for a set a transition completes. `[cmd-transition]` prepares outside the manifest lock and commits, seals and renders inside it. `[record-and-render]` takes the lock and loads the manifest itself, and carries the `Recorder` from `event` / `authed-event` / the daemon's `record_event` down to the append (#50) |
| Batch | `cli/batch.rs` | `[cmd-batch]`, `[parse-selector]`, `[select-steps]`, `[items-of]`, `[apply-item]` | `[batches.<name>]`: one transition per item a named query returns; selector flag named by the batch's own `param`; gate refusals are reported per item, not fatal. `[apply-item]` commits and seals each item under its own lock; renders once at the end, under a lock of its own, from the reloaded ledger |
| Status/sets | `cli/status.rs` | `[cmd-status]`, `[cmd-set-status]`, `[cmd-set-complete]` | Status display + set management; `[cmd-set-complete]` is `[cmd-transition]` for a set a `set complete <set>` transition completes, and records the completion as asked for any other (refused when `set_member_complete` is `restricted`); status warns on missing cache; `--no-gates` skips transition gate evaluation (fast, side-effect-free for hook callers) |
| Log inspection | `cli/log.rs` | `[cmd-log-dump]`, `[cmd-log-verify]`, `[cmd-log-tail]` | Ledger viewing |
| Ledger management | `cli/ledger.rs` | `[cmd-ledger-create]`, `[register-new-ledger]` (a create or import that cannot register takes its file back, so the retry is not `File exists`), `[cmd-ledger-list]`, `[cmd-ledger-activate]`, `[cmd-ledger-deactivate]`, `[cmd-ledger-checkpoint]`, etc. | Multi-ledger CRUD; create seals the ledger to its config and opens no other, so it works while the active one is off its seal; it supports `--from` template + `--activate`, the template's `path_template` anchored on the project root and `--path` on the cwd; activate/deactivate manage active-ledger marker; a checkpoint appends under the manifest lock and seals the ledger |
| Query | `cli/query.rs` | `[cmd-query]` | SQL queries over events |
| Render | `cli/render.rs` | `[cmd-render]`, `[cmd-render-dump-context]` | Template rendering; `render` takes the manifest lock before it reads the ledger |
| Manifest | `cli/manifest_cmd.rs` | `[cmd-manifest-verify]`, `[cmd-manifest-list]` | File integrity; verify, list and restore read under the shared lock |
| Authed event | `cli/authed_event.rs` | `[cmd-authed-event]` | HMAC-verified restricted event recording (proof verified via daemon) |
| Hooks | `cli/hooks_cmd.rs` | `[cmd-hook-generate]`, `[cmd-hook-eval]` | Hook script generation + runtime evaluation; a config or ledger that fails to load is `ok: false`, never a decision (#51). Auto-records append under the manifest lock, taken after every gate has run, and seal the ledger they grow |
| Mermaid | `cli/mermaid.rs` | `[cmd-mermaid]` | Diagram generation command (stateDiagram-v2 or ASCII) |
| Reseal | `cli/authed_event.rs` | `[cmd-reseal]` | HMAC-authenticated config reseal (proof verified via daemon); appends under the manifest lock and seals the ledger, warning rather than refusing when the manifest will not load — reseal is the way back from one broken seal and must not be refused for a second |
| Verify proof | `cli/verify_cmd.rs` | `[cmd-verify]` | Verify HMAC-SHA256 proof via daemon socket |
| Daemon start | `cli/daemon_cmd.rs` | `[cmd-daemon-start]` | Start daemon in foreground (accepts idle_timeout) |
| Daemon stop | `cli/daemon_cmd.rs` | `[cmd-daemon-stop]` | Stop running daemon (SIGTERM, then SIGKILL) |
| Daemon status | `cli/daemon_cmd.rs` | `[cmd-daemon-status]` | Query daemon status via socket |
| Socket path resolver | `cli/daemon_cmd.rs` | `[resolve-socket-path]` | Resolve daemon socket path from config (honors `SAHJHAN_DAEMON_SOCKET` via `socket_path_for`) |
| Socket request helper | `cli/daemon_cmd.rs` | `[connect-and-request]` | Send JSON request to daemon socket, read response |
| Sign via daemon | `cli/sign_cmd.rs` | `[cmd-sign]` | Request HMAC-SHA256 proof from daemon |
| Vault store | `cli/vault_cmd.rs` | `[cmd-vault-store]` | Store file contents in daemon vault |
| Vault read | `cli/vault_cmd.rs` | `[cmd-vault-read]` | Read vault entry to stdout |
| Vault delete | `cli/vault_cmd.rs` | `[cmd-vault-delete]` | Delete vault entry |
| Vault list | `cli/vault_cmd.rs` | `[cmd-vault-list]` | List vault entry names |

---

## Flow Maps

These trace how data moves through the system. When debugging or modifying a flow, read these files in order.

### Flow: Transition Lifecycle

How `sahjhan transition <command>` executes:

```
main.rs [cli-main]
  → cli/transition.rs [cmd-transition]
    → cli/commands.rs [load-config], [open-targeted]
    → state/machine.rs [prepare-transition]      ← every command the transition runs; no lock held, no write
      → state/machine.rs [build-state-params]    ← resolves StateParam.source ("current", "last_completed", "values")
      → CLI args merged: positional mapped to transition.args names, key=value as overrides
      → for each candidate transition (in TOML order):
        → for each gate:
          → state/machine.rs [evaluate-gate]     ← builds GateContext with state_params
            → gates/evaluator.rs [evaluate-gate]
              → gates/types.rs [eval]            ← dispatches by gate_type string
                → gates/command.rs [eval-command-succeeds]  (or other gate module)
                  → gates/types.rs [build-template-vars]    ← clones state_params + injects config paths/sets
                  → gates/types.rs [validate-template-fields]
                  → gates/template.rs [resolve-template]    ← {{var}} → shell-escaped value
                  → gates/types.rs [gate-working-dir]       ← project anchor, or the caller's (#46)
                  → gates/command.rs [run-shell-output-with-timeout]
        → if all gates pass: take this candidate, break
        → if any gate fails: try next candidate
      → if no candidate passed: StateError::AllCandidatesBlocked
      → ledger/chain.rs [ledger-reload]          ← re-read after gate commands may have appended
      → for each emit (BEFORE anything is appended — a bad emit blocks the whole transition):
        → state/emit.rs [resolve-emit]
          → state/emit.rs [emit-working-dir]      ← project anchor, or the caller's — per emit (#48)
          → gates/command.rs [run-shell-output-with-timeout]  ← each `commands` entry, at that anchor
          → gates/template.rs [resolve-template-plain]        ← `fields` templates
    → cli/commands.rs [lock-manifest], [load-manifest]  ← exclusive, held from here to the last save
    → state/machine.rs [commit-transition]       ← runs no command
      → state/machine.rs [reload-ledger]          ← state moved since the gates ran? StateMoved, nothing appended
      → ledger/chain.rs [ledger-append]           ← state_transition event
      → for each GateAttestation from passing gates:
        → ledger/chain.rs [ledger-append]           ← gate_attestation event (stdout_hash, exit_code, working_dir)
      → for each resolved emit:
        → ledger/chain.rs [ledger-append]           ← the emitted event
    → cli/commands.rs [track-ledger], [save-manifest]
    → cli/transition.rs [render-after-transitions]
      → render/engine.rs [render-triggered]       ← on_transition renders, then on_event for each emit
      → cli/commands.rs [save-manifest]           ← then the lock is released
```

The lock sits between the halves, not around the call, because a gate command
may itself run `sahjhan event` — which takes the same lock, and would wait on
its own parent until the timeout failed the gate. See Flow: Manifest Seal.

### Flow: Path Anchoring

Where a managed file's *name* comes from, and why it must not come from the cwd.

```
config paths.data_dir  (e.g. "docs/holtz/.sahjhan", relative)
  → paths.rs [project-root]        ← [walk-up] from cwd to the ancestor holding it
      │                              this ancestor IS the project root
      │  no ancestor holds it? → [linked-worktree] → [git-common-dir] → [walk-up] again
      │                              from the MAIN worktree (#47); still nothing → cwd
      ├→ paths.rs [data-dir]         = project_root.join(data_dir)   ← ledger, manifest, registry live here
      ├→ paths.rs [manifest-key]     = file.strip_prefix(project_root) ← every manifest entry key
      ├→ paths.rs [project-relative] ← a typed path (`hook generate`'s --config-dir, --output-dir)
      │                                spelled against the root, for scripts that join it back on;
      │                                and the ledger an append grew, for its manifest key
      │    → manifest/tracker.rs [manifest-track]  ← refuses a key outside managed_paths (E13)
      ├→ manifest/verify.rs [verify] ← base_dir for resolving those same keys
      └→ state/machine.rs StateMachine::new  ← working_dir for `command_succeeds` gates
```

**Why the walk-up alone is not enough (#47).** `data_dir` holds run state, so it
is gitignored, so `git worktree add` never produces it. A worktree nested inside
the main checkout is fine — the walk passes through the checkout and finds the
directory there — but a *sibling* worktree has no ancestor holding it and used
to anchor on itself, resolving every system-owned path to somewhere nothing has
ever been written. Same repository, same config, same `--config-dir`; exit 2 on
every command, saying only that a file was missing. So the walk falls back to
resolving a `.git` **file** to its main worktree and walking up from there.

The `commondir` check in `[git-common-dir]` is load-bearing, not defensive: a
submodule also replaces `.git` with a file pointing under the superproject, and
following that pointer would quietly hand every submodule the superproject's
ledger. A linked worktree's gitdir carries `commondir`; a submodule's does not.
Everything unreadable — a `.git` file that is not a pointer, a dangling gitdir,
an absent `commondir` — returns `None` and leaves the caller anchored exactly
where it was before the fix. This runs on the failure path of an anchor every
command computes, including `hook eval` on every tool call, which is why it
reads files rather than forking `git`.

**The one opt-out, and why it is per leaf (#46, #48).** The anchor above answers
"where is the project", which is what almost every command in config wants. It
cannot answer "does *this actor's* tree carry the commit" — and with several
actors working concurrently in separate git worktrees, a project-anchored
tree-reading gate is true for at most one of them, so the block it guards is a
dead end for the rest. A gate may therefore declare `anchor = "caller"`, and so
may a transition's emit:

```
gates/types.rs [resolve-anchor]        ← the `anchor` value as written — ONE reader
  ├ gates/types.rs [resolve-gate-anchor] → [gate-working-dir]
  │   ├ project (default, or absent)  → ctx.working_dir   ← the anchor above
  │   ├ caller                        → ctx.caller_dir    ← the cwd sahjhan was invoked from
  │   └ anything else                 → the gate FAILS    ← never a silent fallback
  │   → gate_attestation records working_dir ← which tree the evidence is about
  └ state/emit.rs [emit-working-dir]
      ├ project (default, or absent)  → machine.working_dir
      ├ caller                        → machine.caller_dir
      └ anything else                 → the emit FAILS, before anything is appended
```

`caller_dir` is carried on `GateContext` and on `StateMachine` rather than read
from the environment where the command runs, so "the caller's directory" is an
input a test can state. Not a global `--cwd` and not an env override: those
would undo #85 for every gate at once, and silently. The opt-in is in the sealed
config, where a reader of the protocol can see it — and `[check-gate-anchor]`
refuses it on any gate that runs no command, including composites, because
anchoring is per leaf and a composite that *looks* anchored is worse than none.

**Why the emit needed its own (#48).** A transition runs two kinds of command:
its gates' conditions and its emits' value derivations. #46 anchored the first
and left the second at the project root, so one transition could attest that the
caller's HEAD carries the fix and then record the *project's* unrelated HEAD as
the commit that resolved it. That is worse than the block #46 removed — a false
record, written confidently, on the config #46 itself recommends. The emit's
anchor is per emit entry and is **not** inherited from any gate: a transition's
gates can legitimately be anchored differently from each other, so an emit
following one of them would be guessing. `[check-emit-anchor]` refuses an
`anchor` on an emit that declares no `commands`, for the same reason
`[check-gate-anchor]` refuses one on a composite. And `EmitConfig` now carries
`deny_unknown_fields`: the original report was that `anchor` on an emit
*validated clean and did nothing*, which is the one outcome worse than either
answer.

**Invariant:** the anchor is computed once, by `project_root_from`, and
everything else is expressed in terms of it. holtz #85 was two derivations of
this one fact disagreeing — the walk-up found the root for `data_dir` while
manifest keys were re-derived from `std::env::current_dir()` at five sites. A
`cd` into a subdirectory then produced a second spelling of a file already
tracked, which resolved to nothing and read as permanent tampering. If you find
yourself calling `current_dir()` on the path of a managed file, you are
reintroducing that bug.

### Flow: Template Variable Resolution

How `{{current_perspective}}` gets its value:

```
1. State config (states.toml) declares:
   params = [{ name = "current_perspective", set = "perspectives", source = "current" }]

2. state/machine.rs [build-state-params]
   → reads StateParam.source
   → "current": scans ledger via [completed-members], finds first incomplete set member
   → "last_completed": scans ledger, takes last completed member
   → "values" (default): comma-joins all set values

3. CLI args (key=value) override any state_param

4. gates/types.rs [build-template-vars]
   → clones state_params
   → injects paths.data_dir, paths.render_dir, paths.managed
   → injects sets.<name> as comma-joined values

5. gates/template.rs [resolve-template] or [resolve-template-plain]
   → replaces {{key}} with value (shell-escaped or plain)
```

### Flow: Gate Evaluation Dispatch

```
gates/types.rs [eval] matches gate_type:
  "file_exists"         → gates/file.rs    [eval-file-exists]
  "files_exist"         → gates/file.rs    [eval-files-exist]
  "command_succeeds"    → gates/command.rs  [eval-command-succeeds]
  "command_output"      → gates/command.rs  [eval-command-output]
  "ledger_has_event"    → gates/ledger.rs   [eval-ledger-has-event]
  "ledger_has_event_since" → gates/ledger.rs [eval-ledger-has-event-since]
  "ledger_lacks_event"  → gates/ledger.rs   [eval-ledger-lacks-event]
  "set_covered"         → gates/ledger.rs   [eval-set-covered]
  "min_elapsed"         → gates/ledger.rs   [eval-min-elapsed]
  "no_violations"       → gates/ledger.rs   [eval-no-violations]
  "field_not_empty"     → gates/ledger.rs   [eval-field-not-empty]
  "snapshot_compare"    → gates/snapshot.rs  [eval-snapshot-compare]
  "query"               → gates/query.rs    [eval-query-gate]   — sql = "..." inline, or query = "<name>" from [queries]
  "any_of"              → gates/types.rs    [eval] (inline) — pass if any child passes
  "all_of"              → gates/types.rs    [eval] (inline) — pass if all children pass
  "not"                 → gates/types.rs    [eval] (inline) — invert single child result
  "k_of_n"              → gates/types.rs    [eval] (inline) — pass if >= k children pass
```

### Flow: Manifest Seal (one lock from load to last save)

What every writer holds, and why a verify beside it never reads a half-sealed
state (holtz#ho-0mvwg8q):

```
writer — event, authed-event, the daemon's record_event, set complete, the commit
         half of transition and of each batch item, hook eval's auto-record,
         checkpoint, reseal, render, init, reset
  → cli/commands.rs [lock-manifest]          ← manifest/lock.rs [manifest-lock]: flock(EX) on data_dir
  → cli/commands.rs [load-manifest]          ← takes the lock, not a path
  → ledger/chain.rs [ledger-append]          ← the ledger's own flock(EX), inside this one
  → cli/commands.rs [track-ledger]           ← the ledger that append grew, when it is managed
  → cli/commands.rs [save-manifest]          ← manifest/tracker.rs [write-atomic]
  → render/engine.rs [render-triggered]      ← [write-atomic] per target, then [manifest-track]
  → cli/commands.rs [save-manifest]
  → dropped                                  ← released

reader — manifest verify, list, restore, status
  → cli/commands.rs [lock-manifest-shared]   ← manifest/lock.rs [manifest-read-lock]: flock(SH)
  → cli/commands.rs [load-manifest]
  → manifest/verify.rs [verify]              ← every hash, still holding it
  → dropped
```

**What it rules out.** With the lock spanning less than load-to-last-save, a
verify beside a writer reads between a render's write and its seal, and a writer
that loaded the manifest before another's seal saves the old hashes back over
it — a mismatch nothing clears until the next render. Holtz records each
mismatch as a permanent `protocol_violation`, so either one ends a run.
`tests/sahjhan/concurrent_append_tests.rs` drives both against the built binary.

**Which ledger it seals.** The one the append grew — default, named, active, or
whatever `--ledger-path` named — under its project-root key, so `manifest
verify` catches a run ledger truncated by its last entries, which still chains.
A ledger outside every managed path is left untracked rather than refused with
E13. The cost, accepted by owner ruling (sj-tz2yren): a writer killed between
its append and its seal leaves that ledger's hash stale until the next append
to it reseals it. Claude Code kills a hook that overruns its timeout, and
holtz's couriers are hooks, so every run ledger carries that exposure.

**What may not happen under it.** A gate or emit command — `[prepare-transition]`
runs before the lock is taken — and a daemon round trip — `authed-event` and
`reset` verify their proof first. Either can reach another sahjhan process that
takes this lock, and it would wait on its own caller until the 30-second
timeout.

**Why the data dir and not a lock file.** Taking the lock creates nothing, so a
refused `init` still writes nothing and the rollback of a failed one still
removes the dir it made. A lock on `manifest.json` would not hold at all:
`[write-atomic]` replaces it by rename, so each save unlinks the inode the lock
is on.

**Order.** The manifest lock is outer and the ledger's is inner; nothing takes
them the other way round.

### Flow: Set Completion

```
main.rs [cli-main] → Commands::Set → SetAction::Complete
  → cli/status.rs [cmd-set-complete]
    → validates set exists, member exists
    → config/mod.rs [completion-command]           ← does a transition named `set complete <set>` exist?
      ├ yes → cli/transition.rs [cmd-transition]   ← the whole Transition Lifecycle, this member its arg
      │         → state/machine.rs [prepare-transition]
      │           → state/machine.rs [completing-member] ← refuses a non-member, before any gate
      │           → gates; then a `set_member_complete` {set, member} joins the emits
      │         → state/machine.rs [commit-transition]   ← state_transition, attestations, emits
      └ no  → cli/commands.rs [lock-manifest], [load-manifest]
              → state/machine.rs [record-event] type="set_member_complete" fields={set, member}
              → cli/commands.rs [track-ledger], [save-manifest]
              → render/engine.rs [render-triggered] trigger="on_event" event="set_member_complete"
```

**Why the name decides.** `sahjhan set complete perspective X` and a transition
called `set complete perspective` read as one thing, and holtz's config relied
on that: it put a lens's gates on the transition while its agents typed the
command, which recorded the completion and ran none of them (holtz#ho-esqb98f).
So they are one thing. Each spelling (`set complete`, an alias to it,
`transition "set complete <set>"`, a batch step) reaches the same transition,
and the completion is recorded in `[prepare-transition]`'s emits rather than by
any one command. A row written with `sahjhan event` is refused for such a set.
The routes left are the ones the sealed config opens itself: an emit, an
`auto_record`, or a declared event a trusted caller records.

### Flow: Provenance (who wrote this entry)

Every path that appends to a ledger, and the identity it records. `append`
takes the `Recorder` as a required argument, so this list cannot silently grow
a tenth entry — a new write path does not compile until it names itself (#50):

```
provenance.rs Recorder                     ← the identity; [recorder-id] the value
  ├ sahjhan event
  │   → cli/transition.rs [cmd-event] → [record-and-render]
  │     → Recorder::AgentCli                             → agent:cli
  ├ sahjhan authed-event  (HMAC proof verified by the daemon)
  │   → cli/authed_event.rs → [record-and-render]
  │     → Recorder::AuthedCli                            → authed:cli
  ├ a transition
  │   → state/machine.rs [transition]
  │     ├ state_transition + gate_attestation
  │     │   → Recorder::Transition(command)              → engine:transition:<command>
  │     └ each emit → state/emit.rs [resolve-emit]
  │         → Recorder::Emit(command)                    → engine:emit:<command>
  ├ a hook rule's auto_record
  │   → cli/hooks_cmd.rs [cmd-hook-eval]
  │     → Recorder::AgentHookEval                        → agent:hook-eval
  ├ sahjhan init
  │   → ledger/chain.rs [ledger-init]  → Recorder::Init  → engine:init
  ├ sahjhan ledger checkpoint
  │   → cli/ledger.rs [cmd-ledger-checkpoint] → Ledger::write_checkpoint
  │     → Recorder::AgentCli                             → agent:cli
  ├ sahjhan ledger import
  │   → ledger/import.rs [import-jsonl] → Recorder::Import(path) → import:<source>
  └ the daemon's record_event op
      → daemon/mod.rs handle_connection
        → daemon/auth.rs authenticate_peer ← returns the manifest-relative script path
          ├ manifest present, peer verified → Recorder::TrustedCaller(path) → hook:<path>
          └ no trusted-callers.toml at all  → Recorder::UnverifiedPeer      → daemon:unverified

  → ledger/chain.rs [ledger-append] → LedgerEntry.recorded_by, covered by the hash
```

**Why it is not a field.** `fields = [...]` on an event declares what a *writer
supplies*; every entry in that list is a slot someone fills. A provenance value
a caller could fill in proves nothing, so putting one in that list would invert
what the list means — same syntax, opposite semantics, no signal at the site
that it is not a field at all. (The first cut of #50 did exactly that, with a
`stamped = true` flag; the tell was having to reject `pattern`, `values` and
`optional` on it, because three keys of the field grammar do not apply to
something that is not a field.) It belongs with `seq`, `ts`, `hash` and `prev` —
the engine's record *of the append* — and that is where it is.

**What it costs a consumer to use: nothing.** There is no declaration. Every
entry has one, `sahjhan query` exposes `recorded_by` beside `ts`, and a gate
filters on it like any other column.

**Backward compatibility, and why the hash still works.** `recorded_by` is
omitted from the canonical JSON when empty rather than hashed as `""`, so an
entry written before the key existed recomputes to exactly the digest on disk.
Absent stays absent. `recorded_by_key()` is shared by the hash input and
`to_jsonl` so the two cannot disagree about whether the key is there, and
`tests/sahjhan/chain_integrity_tests.rs` pins a pre-#50 ledger opening, verifying, and
being appended to.

**What the values do and do not prove.** `agent:` says the agent could have
written it — `sahjhan event` from a hook that shells out is indistinguishable
from the agent, which is why the hardened path is the socket.
`hook:<path>` says the daemon authenticated a peer whose script that path names
and whose contents matched `trusted-callers.toml`. `engine:emit:<t>` and
`engine:transition:<t>` say the only way to produce it was to take transition
`t`, gates and all. `daemon:unverified` is the honest answer when caller auth
was never configured, and `import:<source>` says only that a row came from
outside — import validates nothing. Lint L8 keeps a gate from filtering on a
value nothing can record.

### Flow: Enforcement Read (state overlay)

Why enforcement_read never serves a stale `state` (holtz #57):

```
daemon/mod.rs handle_connection            ← caller authenticated via trusted-callers manifest
  → daemon/mod.rs handle_request Request::EnforcementRead
    → vault read "_enforcement"            ← consumer-owned JSON blob (may hold stale "state")
    → daemon/mod.rs overlay_ledger_state
      → daemon/mod.rs derive_ledger_state
        → config/mod.rs ProtocolConfig::load
        → cli/commands.rs [resolve-ledger]  ← same resolution as CLI: marker → registry → default
        → ledger/chain.rs [ledger-open], [ledger-verify]  ← hash chain must verify
        → hooks/eval.rs derive_current_state ← last state_transition "to", else initial state
      → blob["state"] = derived state       ← ledger is source of truth; stored value ignored
    → on ANY failure above: stored blob served unchanged (fail-soft)
```

Consumers keep writing bookkeeping fields (stall counters, commit lists) via
enforcement_write/update/merge; only `state` is daemon-maintained at read time.
There is deliberately no write path for `state`: an agent-invoked CLI cannot
authenticate to the daemon, and trusting the binary itself would let agents
mint HMAC proofs via `sahjhan sign`.

### Flow: Enforcement Mutation (per-actor merge, compare-and-set)

How the three mutations differ, and why a state keyed by *actor* needs the
middle one (#49):

```
daemon/mod.rs handle_request
  ├ Request::EnforcementWrite  → handle_enforcement_write            ← replace the whole blob
  ├ Request::EnforcementUpdate → handle_enforcement_patch TopLevel   ← Map::extend: a key is REPLACED
  └ Request::EnforcementMerge  → handle_enforcement_patch Recursive  ← [merge-patch]: a key is MERGED
      → vault.lock()                       ← one lock spans read, merge, and store
      → daemon/mod.rs version_refusal      ← expect_version vs [version-of] of the stored bytes
      │    absent            → unconditional (pre-#49 behavior)
      │    matches           → proceed
      │    differs / nothing stored → err "version_conflict" + the current version
      → apply the patch for this PatchMode
      → insert "last_refresh"              ← daemon clock, on every mutation
      → vault.store("_enforcement")
      → ok + data (patch ops) + version    ← the token the caller's next conditional write uses
```

**Why two patch ops rather than one changed one.** `enforcement_update`'s
top-level replace is right when the caller owns the whole key; it is exactly
wrong when the value is a map keyed by actor, because the only way to change
one entry is to send them all, and a sibling that writes inside that window is
silently overwritten. Changing the existing op's semantics would fix the
second case by breaking the first, for consumers already pinned to it. So the
recursion is a second op, and `null` is how a merge deletes — "absent from the
patch" has to keep meaning "unchanged", which is the whole point.

**Why the compare is here and not in the client.** A caller that re-reads and
compares around its own write re-opens the race it is closing. `version_refusal`
runs holding the same lock as the store, so a losing writer is *told* it lost
(`version_conflict`, carrying the current version) and can re-read and retry.
That covers the writes a merge cannot express — discharging an entry from
whichever actor's bucket holds it is inherently whole-map.

### Flow: Sandbox Fuse (daemon refuses without the boundary)

Why an armed daemon serves nothing privileged until the Claude Code sandbox
confines the agent (`[daemon] require_sandbox = true` in sealed protocol.toml):

```
cli/daemon_cmd.rs [cmd-daemon-start]
  → config.daemon.require_sandbox + resolve_project_root  → DaemonServer::new
    → daemon/fuse.rs SandboxFuse { armed, project_root, socket_path }
daemon/mod.rs handle_connection            ← per request, before auth; status exempt
  → daemon/fuse.rs SandboxFuse::refusal
    → [fuse-scopes]   .claude/settings.local.json → .claude/settings.json → ~/.claude/settings.json
    → [fuse-evaluate] effective sandbox.enabled == true
                      effective sandbox.allowUnsandboxedCommands == false
                      effective sandbox.failIfUnavailable == true
                      no scope allowlists the socket (allowUnixSockets/allowAllUnixSockets)
                      no scope has non-empty excludedCommands
                      socket outside the project root (C1 applied)
    → any failure → Response error "sandbox_required" + reason code (fail closed)
```

Evaluated fresh per request — the arming flow starts the daemon *before*
writing the settings, so the fuse begins passing the moment the boundary
appears, and trips again if it goes away. The fuse reads configuration, not
kernel state; `failIfUnavailable = true` is required precisely so "settings
demand the sandbox" implies "it is on, or the session halted." On Linux the
socket block additionally needs the optional seccomp filter
(`@anthropic-ai/sandbox-runtime`), which the fuse cannot verify.

### Flow: Lint (static integrity analysis)

How `sahjhan lint` decides a protocol is incoherent — config only, no ledger, no gate execution:

```
main.rs [cli-main] → Commands::Lint
  → cli/lint.rs [cmd-lint]
    → lint::unknown_check_ids()          ← reject --only L99 rather than silently running nothing
    → config/mod.rs ProtocolConfig::load  ← NOT load_config: a structurally invalid protocol is still lintable
    → lint/mod.rs [lint-run]
      → lint/mod.rs Analysis::new
        → lint/graph.rs [graph-build]     ← transition adjacency (forward + reverse)
        → lint/index.rs [build-producers] ← declared producers + emits + hook auto_record + engine built-ins
        → lint/index.rs [consumed-events] ← gates, renders and their templates, hook checks, named queries
      → lint/checks.rs [check-l1]         ← required event with no producer; fills Analysis.unsatisfiable
      → lint/checks.rs [check-l2]         ← graph.ancestors_of(t.from) ∪ {t.from} vs producer available_in_states
      → lint/checks.rs [check-l3]         ← graph.build_filtered() drops boundary-tagged edges, then path_between()
      → lint/checks.rs [check-l4]         ← reads Analysis.unsatisfiable: is any exit from this state real?
      → lint/checks.rs [check-l5]         ← declared event nothing produces or consumes
      → lint/checks.rs [check-l6]         ← similarity.rs normalize + token edit distance over inline predicates
      → lint/checks.rs [check-l7]         ← rank(event.attestation) vs rank(requires_attestation); silent with no [attestation]
      → lint/checks.rs [check-l8]         ← index.rs [provenance-filters] over every named + inline predicate,
                                            vs index.rs [producible-stamps] for the events it names
      → filter by --only / [lint] disabled_checks, sort by (check, location, message)
    → exit 3 if any error-severity finding (or any warning under --strict)
```

Check ordering is a dependency, not a preference: L4 asks whether a state's exits
are usable, which is only answerable after L1 and L2 have marked the transitions
that can never fire. `--only` filters the *findings*, never the run.

### Flow: Config Loading

```
cli/commands.rs [load-config]
  → config/mod.rs ProtocolConfig::load(dir)
    → reads protocol.toml → config/protocol.rs ProtocolFile
    → reads states.toml   → config/states.rs StatesFile
    → reads transitions.toml → config/transitions.rs TransitionsFile
    → reads events.toml (optional) → config/events.rs EventsFile
    → reads renders.toml (optional) → config/renders.rs RendersFile
    → reads hooks.toml (optional)   → config/hooks.rs HooksFile
  → config/mod.rs [validate] — structural checks; per event field, a `set` naming a declared set
                               and a `pattern` that compiles (5c, 5d)
    → config/mod.rs [check-gate-windows] — every transition gate + every hook gate, recursively
      → config/mod.rs [resolve-gate-since] — the `since` param as written; absent takes the default,
                                             a non-string is an error rather than a silent default
        → config/mod.rs [resolve-since-anchor] — "last_transition" | "last_event_of_type:<declared or engine event>"
      → config/mod.rs [check-since-filter] — since_filter keys vs the baseline event's declared fields,
                                             {{event.<field>}} correlations vs the counted event's
    → config/mod.rs [check-gate-anchor] — every transition gate + every hook gate, recursively:
                                          an `anchor` naming neither anchor, or on a gate that runs
                                          no command (where nothing would read it)
    → config/mod.rs [check-emit-anchor] — every transition emit: the same unreadable values, and an
                                          `anchor` on an emit that declares no commands
    → config/mod.rs [check-render] — every render: a trigger something fires, a non-empty `event_types`,
                                     no key a render does not have
  → config/mod.rs [validate-deep] (via cmd_validate) — file/alias/gate/ledger checks
```

**Which validation runs where matters.** `[validate]` is the one every command
makes, because `load_config` calls it — including `init` and `reseal`, the two
that write config seals. `[validate-deep]` runs only under `sahjhan validate`,
which nothing automates. So a check that must make a defect *unshippable*
belongs in `[validate]`; one that is advisory can live in `[validate-deep]`.
The `since` anchor check is in the first group: #34 was a typo'd anchor silently
widening a gate's window, and a config carrying one must not be sealable. The
`anchor` checks join it for the same reason — an unreadable `anchor` and a gate
or emit that never mentioned one both land at the project root (#46, #48). So do
the render checks: holtz's `trigger = "on_state"` validated clean, sealed, and
cost a converged run its SUMMARY.md (holtz#ho-1xz2eb6).

### Flow: Ledger Resolution Order

How `--ledger` / active-ledger marker / default are resolved, and where the
answer goes:

```
cli/commands.rs [resolve-ledger]           → ResolvedLedger { path, mode, name, source }
  1. --ledger-path <path>         ← explicit file path, highest priority; no name
  2. --ledger <name>              ← named ledger from registry
  3. active-ledger marker         ← {data_dir}/active-ledger file; warn if unregistered
  4. registry's first entry       ← `init` registers "default" first; else data_dir/ledger.jsonl, no name

cli/commands.rs [open-targeted]            ← opens it, returns the ResolvedLedger beside the Ledger
  ├→ cli/commands.rs [render-engine-for]   ← every render site; the entry's name → with_active_ledger_name
  │    → render/engine.rs [build-context]  ← template_instance_id, template_name from that registry entry,
  │                                          or from a render's own `ledger` / `ledger_template` entry
  └→ cli/status.rs [cmd-status]            ← display_name() + source.label() for the "Ledger:" line
```

**One derivation, read everywhere.** Each render site used to name the ledger
from `--ledger` alone, so a ledger the marker picked rendered with no
`template_instance_id` — holtz, which never passes the flag, printed `Run: ?`
all run (holtz#ho-whmfx2g). `status` had a second walk of the order of its own,
which checked `--ledger` before `--ledger-path` and called the registry's first
entry `default` whatever its name. Now the resolution that opened the ledger is
the only thing that names it: `record_and_render` and
`render_after_transitions` take the `ResolvedLedger`, not the flags.

### Flow: Config Integrity Verification

How config seals are created and verified:

```
cli/init.rs [cmd-init]
  → config/mod.rs compute_config_seals()      ← SHA-256 of all eight sealed config files (incl. trusted-callers.toml, vault.toml)
  → ledger/chain.rs init_with_seals()          ← seals stored in genesis entry fields

cli/ledger.rs [cmd-ledger-create]             ← the same two calls, for the ledger it makes; opens no other

cli/ledger.rs [cmd-ledger-import]
  → ledger/import.rs [import-jsonl] → ledger/chain.rs [ledger-init]  ← no seal: [verify-config-seal] passes it,
                                                 `ledger verify` warns, `reseal` gives it one

cli/commands.rs [open-ledger] or [open-targeted], or cli/ledger.rs [cmd-ledger-checkpoint]
  → ledger/chain.rs Ledger::open()             ← parse and verify hash chain
  → ledger/chain.rs [verify-config-seal]
    → ledger/chain.rs [find-effective-seal]     ← scan for config_reseal, fall back to genesis
    → config/mod.rs compute_config_seals()      ← re-hash current files
    → compare: mismatch → ConfigIntegrityViolation
  → cli/commands.rs [seal-refusal]              ← exit 2; the way past is reseal, or the sealed files back
    → cli/commands.rs [reseal-command]          ← names the refused ledger when a flag picked it

cli/authed_event.rs [cmd-reseal]
  → HMAC proof verification (session key)
  → config/mod.rs compute_config_seals()        ← new hashes
  → cli/commands.rs [lock-manifest]             ← after the daemon round trip, not across it
  → ledger/chain.rs [ledger-append]             ← config_reseal event
  → cli/commands.rs [track-ledger], [save-manifest]  ← a manifest that will not load warns, never refuses
```

### Flow: Hook Evaluation

How `sahjhan hook eval --event PreToolUse --tool Edit --file src/main.rs` executes:

```
main.rs [cli-main]
  → cli/hooks_cmd.rs [cmd-hook-eval]
    → cli/commands.rs [load-config]              ← on failure: ok:false config_error, no decision (#51)
    → cli/commands.rs [open-targeted]            ← on failure: ok:false integrity_error (unopenable
                                                   ledger, config off its seal) or config_error (#51)
    → parse event string → HookEvent enum
    → hooks/eval.rs evaluate_hooks()
      → hooks/eval.rs derive_current_state()     ← last state_transition "to" field
      → hooks/eval.rs eval_managed_paths()       ← PreToolUse Edit/Write only
      → hooks/eval.rs eval_write_gated()         ← PreToolUse Edit/Write only; glob match + state check
      → for each hook:
        → hooks/eval.rs hook_matches()           ← event/tool/states/filter
        → if auto_record: resolve templates, add to auto_records
        → if gate: gates/evaluator.rs evaluate_gate() — fire if gate FAILS
        → if check: eval check condition (output_contains_any, event_count_since_last_transition)
      → hooks/eval.rs eval_monitors()            ← event_count_since_last_transition triggers
    → if any auto_records:                        ← every gate above has already run
      → cli/commands.rs [lock-manifest], [load-manifest]
      → for auto_records: ledger.append()         ← record auto events
      → cli/commands.rs [track-ledger], [save-manifest]  ← unsealed, the next verify reads them as tampering
    → decision: block > warn > allow
    → CommandResult with exit_code 1 (block) or 0 (allow/warn)
```

**Why a load failure carries no decision (#51).** A reply with a `decision`
says the rules ran. When the config or ledger does not load, none did, and an
`allow` there is byte-identical to rules that ran and matched nothing — so a
malformed `protocol.toml`, or a sealed file edited so it still parses, would
switch off every gate and every `auto_record` without a trace. The reply is
the same failure `status` gives for the condition, code and exit status
included. What an unevaluated hook should *mean* — block, warn, allow — is the
caller's to decide, because only the caller knows what it is protecting.
The generated wrappers (`hooks/generate.rs`) are one such caller: they let the
call through, as on any failure, and name the error in `systemMessage` — the
field Claude Code shows the user — with no `decision` beside it.

---

## Test Files

One integration-test target, `tests/sahjhan/main.rs`, with each file below a
`mod` of it — one binary to link and, on macOS, one first-exec Gatekeeper
stall, rather than one per file. A new topic is a file in `tests/sahjhan/`
plus a `mod` line in `main.rs`, never a file directly under `tests/`. Every
module shares one process, so a test must not change the cwd or the
environment; drive the built binary with `.current_dir()` / `.env()`.

| Test file | Tests |
|-----------|-------|
| `tests/sahjhan/gate_tests.rs` | All gate types, template interpolation, field validation, StateParam source, attestation, `since` anchors failing closed — unrecognized, undeclared, and non-string (#34), a `since` anchor on the engine's own `_checkpoint` bounding the window (#33), `since_filter` per-actor and per-candidate windows (#35), gate `anchor` — project default, caller opt-in on all three command gates, unreadable anchors failing closed, attested working_dir (#46) |
| `tests/sahjhan/integration_tests.rs` | Full CLI end-to-end (init, transition, events, queries, renders, sets); a render nothing fires refused by `validate` and `init` alike (holtz#ho-1xz2eb6) — an unknown trigger with its stray key in one report, a key no render has on a good trigger, an empty `event_types` — and one on `set_member_complete` accepted undeclared; a refused `init` writing nothing, and one failing past its genesis taking back what it wrote, so the retry succeeds either way; the same for a `ledger create` or `import` that cannot register or parse, with a file that was already there left alone; provenance (#50) — every entry carrying its write path (`engine:init`, `agent:cli`, `engine:transition:<cmd>`, `engine:emit:<cmd>`) with nothing declared, a caller's `--field recorded_by=…` landing in `fields` and leaving the entry's own record alone, and the issue's driven attack: the agent's `theoretical` deferral failing a predicate keyed on the courier's provenance; gate anchoring from a nested worktree — the default unchanged from any cwd, `anchor = "caller"` differing, and the transition attesting where it ran (#46); emit anchoring on the same layout — a caller-anchored emit recording the tree that carries the fix while the gate attests the same tree, an unanchored emit still deriving at the project, and an unreadable anchor appending nothing at all (#48); the project anchor against **real** `git worktree add` — a sibling worktree reaching the project's ledger and writing to it rather than growing one of its own, a nested worktree unaffected, a plain directory still anchoring on itself (#47); a field naming a declared set — a member landing, a non-member (and a case variant, and the empty string) refused with exit 4 naming the set and landing nothing, an optional set field checked only when given (holtz#ho-j0j2a5k) |
| `tests/sahjhan/paths_tests.rs` | Project-root anchoring: the walk-up from every subdirectory, manifest keys with one spelling, component-wise containment (holtz #85); linked worktrees with the on-disk shapes git writes — sibling and nested, a submodule's `commondir`-less gitdir not anchoring on its superproject, every unreadable `.git` file anchoring on the caller (#47); `project_relative` — a typed path spelled against the root from a subdirectory, `.` for the root, a path outside it (or a string-prefix sibling) kept absolute |
| `tests/sahjhan/chain_integrity_tests.rs` | Ledger hash chain, append, reload, tamper detection; provenance (#50) — a pre-`recorded_by` ledger still opening and verifying, appending to one so the chain spans both shapes, and a rewritten `recorded_by` breaking the chain like any other tampered key |
| `tests/sahjhan/config_tests.rs` | Config loading, validation, hooks/monitors/write_gated validation, `since` anchor rejection in transition + hook + composite gates, incl. non-string values (#34), `since_filter` field/shape rejection and TOML round-trip (#35), gate `anchor` rejection — unrecognized, non-string, on a gate that runs no command, on a composite, and nested in one (#46); emit `anchor` rejection — the same unreadable values, an anchor on an emit with no commands, and an unknown emit key failing to parse at all (#48); trusted-callers.toml as loaded config — absent is `None`, empty is `Some(empty)`, malformed is a load error (#50); an anchor on `_checkpoint` accepted undeclared and one on `checkpoint`, which nothing writes, refused with a hint naming `_checkpoint` rather than declaring `checkpoint` (#33); a field's `set` — parsed, an undeclared one refused naming the declared, a declared one accepted — a `pattern` that does not compile refused, an unknown field key a parse error, and `validate_event_fields` refusing rather than skipping either broken constraint (holtz#ho-j0j2a5k) |
| `tests/sahjhan/state_machine_tests.rs` | StateMachine transitions, gates, sets, transition emits |
| `tests/sahjhan/set_completion_tests.rs` | A set completed through its `set complete <set>` transition (holtz#ho-esqb98f): refused from the wrong state and on an unmet gate with nothing appended, another member's evidence not counting, then state, completion, render and seal in one command; the same through an alias and through `transition "set complete …"`; a non-member or no member refused before the gates, by `gate check` too; a declared emit of the completion not doubled; a raw `event set_member_complete` refused; a set no transition completes checked off as asked; a `restricted` completion refused without a proof; `validate` and `init` refusing a completing transition with an undeclared set, no `args`, or a restricted completion |
| `tests/sahjhan/query_tests.rs` | DataFusion SQL queries over ledger |
| `tests/sahjhan/ledger_tests.rs` | LedgerEntry serialization, hashing, schema |
| `tests/sahjhan/manifest_tests.rs` | Manifest tracking, verification, restore |
| `tests/sahjhan/registry_tests.rs` | Multi-ledger registry CRUD |
| `tests/sahjhan/checkpoint_tests.rs` | Ledger checkpointing |
| `tests/sahjhan/import_tests.rs` | JSONL import |
| `tests/sahjhan/hook_generation_tests.rs` | Hook script generation; the suggested settings block parsed as the shape Claude Code registers from, relative paths anchored on `${CLAUDE_PROJECT_DIR}`; the generated wrappers **run** — python3 executes each against the built binary via `SAHJHAN_BIN`, driven to a block only a real `hook eval` round trip produces, with every reply held to the three shapes Claude Code acts on; an allow is exactly `{}` (all four scripts), a rule's warning and a fired monitor's (all three wrappers) a `systemMessage` plus the same text as `additionalContext` under the script's own event, a Stop warning to Claude once per stop (`systemMessage` only while `stop_hook_active`), a missing binary a `systemMessage` naming the error; the Stop wrapper fed an event shaped like Claude Code's Stop input; after a `cd` (event `cwd` a subdirectory, `CLAUDE_PROJECT_DIR` the project) all three still evaluate, and a caller-anchored gate reads the event's `cwd`, not the project root; against an unparseable config (all three) and a config edited after its seal, a `systemMessage` carrying the engine's code and no `decision` (#51); a config not named `enforcement/`, generated from a subdirectory with `--config-dir ../protocol --output-dir ../hooks`, written as `protocol` and `hooks` against the project root and driven to each wrapper's block; the bootstrap refusing an edit of the config after a `cd`, of a generated script, and of the binary the wrappers run, allowing `enforcement-old/`, and protecting a root-level config file by file |
| `tests/sahjhan/template_security_tests.rs` | Shell escaping, injection prevention |
| `tests/sahjhan/template_tests.rs` | Template-based ledger creation via cmd_ledger_create |
| `tests/sahjhan/auth_tests.rs` | Session key generation, restricted events, HMAC auth; `event` refusing the engine's own records undeclared, each naming its writer and appending nothing, while `_checkpoint` and `set_member_complete` still land |
| `tests/sahjhan/mermaid_tests.rs` | Mermaid stateDiagram-v2 output, hyphen sanitization, gate labels, ASCII tree, cycle detection |
| `tests/sahjhan/config_integrity_tests.rs` | Config sealing, tamper detection, reseal (and `manifest verify` clean after it, because the reseal seals the ledger it grows), backward compat; the tamper refusal offering only what recovers — `reseal`, or the files restored, which the test does — the same refusal from `ledger checkpoint`, appending nothing; a `config_reseal` recorded through `event` ahead of the edit it covers, refused, and the edit still off its seal; and `reset` with a valid proof refused by the same check (`#[ignore]`, needs a live daemon); ledgers made after `init` (holtz#ho-2ahqnhv) — a templated, a named and an event-only one each refusing another config with nothing appended, a new run created while the active one is off its seal, `ledger verify` warning on an imported ledger's missing seal, the refusal naming the ledger to reseal, and that command unblocking it alone (`#[ignore]`) |
| `tests/sahjhan/render_filter_tests.rs` | Custom Tera filters (where_eq, unique_by) |
| `tests/sahjhan/json_output_tests.rs` | JSON envelope serialization, per-command data structs, CLI --json integration |
| `tests/sahjhan/horizons1_tests.rs` | HORIZONS-1 mission protocol: status, transitions, gates, sets with --json |
| `tests/sahjhan/lint_tests.rs` | Static analysis (incl. `examples/lint-demo` lints clean, and runs as shipped — `init`, a `fix_commit`, and the `merge` its `fix_budget` query gates): L1 producer closure (restricted/require_producers/emits/auto_record/polarity), L2 producer windows vs reachability, L3 boundary route-arounds, L4 dead ends, L5 dead vocabulary (engine events, `_checkpoint` included, exempt; a render template's `where_eq` on `event_type` a read, a comment or output text not, a missing template read as nothing — #33), L6 predicate drift + similarity scoring, L7 attestation lattice, L8 provenance filters — a `hook:` path the manifest does not list, the same path once it does, the `engine:emits:` misspelling from #50's own prose, `engine:transition:` accepted, `agent:cli` on a declared `gate_attestation` an error because the CLI cannot write one, `engine:emit:set complete <set>` accepted once that transition exists, `import:` never judged, a provenance-shaped value on an ordinary field ignored, the `agent:cli` warning and the negations that must not trigger it, inline gate predicates as well as named queries — check selection, CLI exit codes + JSON |
| `tests/sahjhan/hook_eval_tests.rs` | Hook evaluation engine: gate/check/filter/state/monitor/write-gated/managed-path/CLI eval; a hook that could not be evaluated (#51) — a config that does not parse, a missing config dir, an uninitialised ledger, a config edited after its seal, an unregistered `--ledger` — answering `ok: false` with its code and no `data` |
| `tests/sahjhan/concurrent_append_tests.rs` | Concurrent ledger append stress tests (issue #21 TOCTOU race); the manifest seal under concurrent CLI writers (holtz#ho-0mvwg8q) — `event` writers against the built binary, half re-rendering three files and half rendering nothing, with `manifest verify` looping beside them: no verify fails, the final manifest seals every rendered file and the ledger, and the last render shows every finding; a transition whose gate runs `sahjhan event` not waiting on its own lock; a transition whose gate moves the machine refused with nothing recorded, rather than committed from the state it left; `hook eval`'s auto-record and a default-ledger checkpoint leaving verify clean; an append to a named ledger, by name and by a cwd-relative `--ledger-path` from a subdirectory, sealing it under one project-root key, so the ledger cut short by one entry, which still chains, fails `manifest verify`; an append to an unmanaged ledger leaving it untracked rather than failing E13 |
| `tests/sahjhan/daemon_platform_tests.rs` | Platform API smoke tests: preload env, exe path, cmdline, parent PID, mlock |
| `tests/sahjhan/daemon_protocol_tests.rs` | Wire protocol types: Request deserialization (all ops + unknowns, incl. `enforcement_merge` and the optional `expect_version` absent and present), Response serialization (all constructors incl. idle fields, and `version` present only when attached) |
| `tests/sahjhan/daemon_auth_tests.rs` | Trusted-callers manifest load/parse, hash match/mismatch, not-in-manifest, extract_script_path |
| `tests/sahjhan/daemon_vault_tests.rs` | Vault CRUD: store/read, overwrite, delete, list, read-not-found, delete-noop |
| `tests/sahjhan/daemon_signing_tests.rs` | E2E daemon signing (deterministic proofs, sign-without-daemon), lifecycle (socket/PID creation, stop cleanup, status, preload rejection, idle timeout shutdown, `SAHJHAN_DAEMON_SOCKET` relocation, silent-client wedge recovery), reset auth (#26), auth reason codes (#26), direct-peer auth (trusted script on the socket authenticates; CLI-mediated connection denied even with a trusted ancestor; empty manifest denies everyone) |
| `tests/sahjhan/daemon_vault_e2e_tests.rs` | E2E vault via CLI: store+read, list, delete, read-nonexistent (all require live daemon) |
| `tests/sahjhan/daemon_enforcement_tests.rs` | Enforcement state ops: write/read round-trip, update merge, not_found, reserved namespace, vault_list filtering, status enforcement_active, validation (#27); per-actor merge — siblings surviving the interleaving from the report, `null` deleting an entry, `enforcement_update` still replacing wholesale — and compare-and-set: a stale `expect_version` refused with the current one attached and nothing changed, the retry succeeding, and a ledger transition not invalidating a token (#49). All `#[ignore]`, need a live daemon; the merge rules and the version token themselves are unit-tested in `daemon/enforcement.rs` |
| `tests/sahjhan/active_ledger_tests.rs` | Active-ledger marker: activate/deactivate, create --activate, resolution priority, stale marker fallback, reset clears marker, status display, events land in active ledger; status naming the ledger it opened — the `--ledger-path` one when both flags are given, the registry's first entry by its own name; renders of a run ledger reached through the marker — `on_event`, `on_transition`, `sahjhan render` and `--dump-context` all carrying `template_instance_id` and `template_name`, a second activated run renamed over the first, `--ledger` still naming its own, a render's own `ledger = "run-1"` naming run 1 under an active run 2, a `ledger_template` render naming the run it fell back to, a ledger no template made rendering without one (holtz#ho-whmfx2g); `ledger create --from` from a subdirectory landing the run under the project, `--path` still under the cwd |
| `tests/sahjhan/daemon_record_event_tests.rs` | E2E `record_event` op: authenticated ledger append lands event in ledger (read-back), rejects undeclared event type, field pattern violation, and missing required field; provenance — `daemon:unverified` with no manifest, a real trusted courier script on the socket recording `hook:hooks/theoretical_courier.py`, and a peer sending its own `recorded_by` field reaching only `fields`, never the entry (#50); an `on_event` render naming the run the marker resolved, since the daemon takes no flags (holtz#ho-whmfx2g); a field's declared set enforced on the socket, a non-member answering `invalid_field` (holtz#ho-j0j2a5k). All `#[ignore]`, need live daemon |
| `tests/sahjhan/daemon_fuse_tests.rs` | E2E sandbox fuse: armed daemon follows the settings lifecycle (refuse → serve → refuse against one process), rejects weakened settings and in-project sockets, unarmed daemon unaffected (all `#[ignore]`, need live daemon; fuse check logic itself is unit-tested in `daemon/fuse.rs`) |
| `tests/sahjhan/batch_tests.rs` | `sahjhan batch`: one transition per item a named query returns, both steps in one command stopping at a budget gate without failing, the command that defers writing the view, a multi-word alias reaching the batch, a selector naming no step and an unknown flag refused, no selector running every step; `validate` refusing a step naming an undeclared query or transition |
| `tests/sahjhan/vault_policy_tests.rs` | Per-key vault access policy (`vault.toml`): the policy predicate (no whitelist permits any state, an empty one none), loading and validation (an unknown state refused); a store and a delete gated by the ledger's state through a real daemon (`#[ignore]`, need live daemon) |
