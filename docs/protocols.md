# writing a protocol

A protocol is a directory of TOML files, passed to the binary with `--config-dir` (default: `enforcement`). Three files are required, five are optional.

| file | required | what it declares |
| --- | --- | --- |
| `states.toml` | yes | the steps, and which are initial and terminal |
| `transitions.toml` | yes | the edges between states, and the gates on each |
| `protocol.toml` | yes | project config: paths, sets, aliases, queries, boundaries |
| `events.toml` | no | the schema for what may go in the ledger |
| `renders.toml` | no | markdown views generated from the ledger |
| `hooks.toml` | no | rules evaluated on every tool call — see [hooks.md](hooks.md) |
| `vault.toml` | no | state-gated access to daemon vault keys — see [hardening.md](hardening.md#state-gated-vault-keys) |
| `trusted-callers.toml` | no | which scripts may authenticate to the daemon — see [hardening.md](hardening.md#the-daemon) |

All eight are SHA-256 sealed into a ledger's genesis entry by `init` and `ledger create`, whether or not they exist.

[`examples/minimal`](../examples/minimal) is the smallest working protocol, and the README's quick-start runs it. 

This page builds a larger one.

## a worked example: enforcing TDD

Five files, wired together. Transitions sit in the middle: they reference state names for where the agent is and where it's going, sets from `protocol.toml` for tracking work, event types from `events.toml` for gate conditions, and `renders.toml` fires when transitions happen.

```
states.toml            transitions.toml              events.toml
┌──────────────┐       ┌────────────────────┐        ┌──────────────────┐
│ idle         │◀─from─┤ start              │        │ finding          │
│ writing-tests│◀─to───┤                    │        │   severity       │
│ implementing │       │ tests-done         │        │   file           │
│ fix-and-retry│       │   file_exists      │        │                  │
│ verifying    │       │   any_of           │        │ set_member_      │
└──────────────┘       │     ├ cmd_succeeds │        │   complete       │
                       │     └ ledger_has   │        │   set, member    │
protocol.toml          │   set_covered──┐   │        └──────────────────┘
┌──────────────────┐   │                │   │               ▲
│ sets:            │◀──┼────────────────┘   │               │
│  test-suites:    │   │ submit (2 routes)  │               │
│  - unit-tests    │   │   → verifying      │               │
│  - integ.-tests  │   │     cmd_succeeds   │               │
└──────────────────┘   │     k_of_n (2/3)   │               │
                       │     no_violations  │               │
                       │   → fix-and-retry  │               │
                       │     (fallback)     │               │
                       │                    │               │
                       │ retry              │               │
                       │   fix-and-retry    │               │
                       │     → implementing │               │
                       └─────────┬──────────┘               │
                                 │trigger                   │
                       ┌─────────┴──────────┐               │
                       │ STATUS.md          │               │
                       │   on_transition    │               │
                       │ FINDINGS.md        │               │
                       │   on_event [finding]┼──────────────┘
                       └────────────────────┘  query: WHERE type='finding'
                       renders.toml
```

You don't need to grasp it all up front. Let's go piece by piece.

### states: where the agent is

```toml
# tdd-protocol/states.toml
[states.idle]
label = "Idle"
initial = true

[states.writing-tests]
label = "Writing tests"

[states.implementing]
label = "Implementing"

[states.fix-and-retry]
label = "Fix and retry"

[states.verifying]
label = "Verifying"
terminal = true
```

Exactly one state is `initial`, and the agent moves between states only where a transition exists. Marking the end states `terminal` is what quiets the no-outgoing-transition warning. Nothing forces a protocol to have one. `fix-and-retry` is here because tests fail sometimes and the honest thing is to loop back (the branching section below wires it up).

### transitions: how the agent moves

Each transition names a `command`, a `from` state, a `to` state, and its gates.

```toml
# tdd-protocol/transitions.toml
[[transitions]]
from = "idle"
to = "writing-tests"
command = "start"
gates = []

[[transitions]]
from = "writing-tests"
to = "implementing"
command = "tests-done"
gates = [
    { type = "file_exists", path = "tests/test_feature.py", intent = "test file must exist on disk before implementation begins" },
    { type = "any_of", intent = "tests must run or be explicitly overridden", gates = [
        { type = "command_succeeds", cmd = "python -m pytest -q tests/", timeout = 60 },
        { type = "ledger_has_event", event = "manual_test_override" },
    ]},
    { type = "set_covered", set = "test-suites", event = "set_member_complete", field = "member", intent = "every test suite must be written before implementing" },
]

# Happy path: tests pass + quality checks → advance
[[transitions]]
from = "implementing"
to = "verifying"
command = "submit"
gates = [
    { type = "command_succeeds", cmd = "python -m pytest -q tests/", timeout = 120, intent = "all tests must pass before verification" },
    { type = "k_of_n", k = 2, intent = "at least 2 of 3 code quality checks must pass", gates = [
        { type = "command_succeeds", cmd = "python -m mypy src/" },
        { type = "command_succeeds", cmd = "python -m pylint src/" },
        { type = "command_succeeds", cmd = "python -m bandit -r src/" },
    ]},
    { type = "no_violations", intent = "clean record — no tampering" },
]

# Fallback: tests fail → go fix them
[[transitions]]
from = "implementing"
to = "fix-and-retry"
command = "submit"
gates = []

# Recovery loop
[[transitions]]
from = "fix-and-retry"
to = "implementing"
command = "retry"
gates = []
```

The `any_of` on `tests-done` passes if the suite runs *or* someone recorded a `manual_test_override` event, because CI goes down and the escape hatch should be auditable rather than absent. The `k_of_n` requires 2 of 3 quality tools, because demanding perfection is how nothing ever ships.

Every gate is something sahjhan checks itself. `file_exists` looks at the disk. `command_succeeds` runs the suite. The agent self-reports nothing. Full gate reference: [gates.md](gates.md).

`intent` is optional and worth writing. sahjhan prints it beside the failure so the agent is told what to fix and why. Omit it and sahjhan generates a default from the gate type (for `query` gates that reference a named query, the query's own `intent` fills in first).

### protocol.toml: paths, sets, aliases

```toml
# tdd-protocol/protocol.toml
[protocol]
name = "tdd"
version = "1.0.0"
description = "Test-driven development enforcement"

[paths]
managed = ["output", "src", "tests"]
data_dir = "output/.sahjhan"
render_dir = "output"

[sets.test-suites]
description = "Test suites that must be written"
values = ["unit-tests", "integration-tests"]

[aliases]
"start" = "transition start"
"done" = "transition submit"
```

`managed` lists directories the agent may not write to directly. The hooks block edits there, and it bounds what the manifest may track. The manifest tracks the files sahjhan itself writes (the ledger and rendered views), not the contents of `src/` or `tests/`. sahjhan's artifacts must themselves live under a managed path, which is why `data_dir` and `render_dir` sit inside `output/` rather than at the project root. `data_dir` holds the ledger, manifest, and ledger registry. `render_dir` is where rendered markdown lands.

A **set** is a checklist the agent can't skip items on. Declare the members, and the agent checks them off one at a time:

```bash
$ sahjhan set complete test-suites unit-tests
```

That records a `set_member_complete` event with `set=test-suites` and `member=unit-tests`. The `set_covered` gate asks whether every member has one. Its `event` and `field` parameters name which events count as check-offs; you'll almost always use the values shown above, since that's what `set complete` writes.

On its own, a check-off is just the agent's word. To put conditions on it, name a transition `set complete <set>` and give it gates:

```toml
[[transitions]]
from = "writing-tests"
to = "writing-tests"
command = "set complete test-suites"
args = ["suite"]
gates = [
    { type = "command_succeeds", cmd = "ls tests/{{suite}}/test_*.py", intent = "a suite with no tests in it isn't written" },
]
```

Now `sahjhan set complete test-suites unit-tests` runs that transition. The first name in `args` receives the member, the gates run, and the completion is recorded with the move or not at all. In a state the transition doesn't leave from, nobody can check anything off. `sahjhan transition "set complete test-suites" unit-tests` is the same act spelled out, and `sahjhan event set_member_complete` is refused for that set. A config won't load if the transition names a set that isn't declared or has no `args` to receive the member.

Aliases are shorthand. `sahjhan start` expands to `sahjhan transition start`.

`protocol.toml` also carries `[queries]`, `[[boundaries]]`, `[attestation]`, and `[lint]`. Those are covered in [lint.md](lint.md). `[guards.write_gated]` is covered in [hooks.md](hooks.md), and `[ledgers]` is covered in
[ledgers.md](ledgers.md).

### events: what may go in the ledger

Without `events.toml`, any event type is accepted with any fields, apart from the engine's own records like `state_transition`. Declaring a type gets its fields validated at recording time and turned into native Arrow columns for SQL. Undeclared types still pass through unvalidated.

```toml
# tdd-protocol/events.toml
[events.finding]
description = "Code quality issue found during review"
fields = [
    { name = "id", type = "string" },
    { name = "severity", type = "string", pattern = "^(LOW|MEDIUM|HIGH|CRITICAL)$" },
    { name = "file", type = "string" },
]

[events.set_member_complete]
description = "A set member was checked off"
fields = [
    { name = "set", type = "string" },
    { name = "member", type = "string" },
]
```

The `pattern` regex on `severity` means the agent picks one of four values or gets rejected. Declaring `set_member_complete` doesn't change what `sahjhan set complete` records because that command writes its `set` and `member` fields directly, skipping validation. But the declaration is what turns those fields into SQL columns and gives lint its vocabulary entry.

Fields are required by default. Mark the ones that only matter sometimes as `optional`:

```toml
[events.finding_resolved]
description = "A finding was resolved"
fields = [
    { name = "id", type = "string", pattern = "^B[HJ]-\\d{3}$" },
    { name = "commit_hash", type = "string" },
    { name = "evidence_path", type = "string", optional = true },
]
```

Omit `evidence_path` and sahjhan accepts the event. Provide it and it's still checked against `pattern`. Deciding *when* the field matters is a job for your gates. The schema only decides whether to reject the event for leaving it out.

A field can take its values from a declared set. With `set`, a value that isn't one of the set's `values` is rejected, so one list in `protocol.toml` covers every event that carries the field:

```toml
[events.lens_sweep_started]
description = "A lens sweep began"
fields = [
    { name = "perspective", type = "string", set = "perspective" },
]
```

A config won't load if a field names a set that isn't declared, carries a `pattern` that doesn't compile, or uses a key fields don't have.

The key `restricted = true` means the event needs an HMAC proof and `sahjhan event` through the CLI will refuse it. `attestation = "<level>"` names how strong the evidence is. Both are covered in [hardening.md](hardening.md) and [lint.md](lint.md).

`fields` are what a *writer supplies*. Everything the engine records about an append, like when it happened, what it chained to, and which write path made it, lives on the ledger entry and is queryable without being declared. Those names are reserved, and `sahjhan validate` refuses a declared field that collides with one. See [provenance](hardening.md#provenance-who-recorded-an-entry).

### renders: status files the agent can't write

Say you want a `STATUS.md`, but you don't want the agent to gloss anything by narrating the file. You can have sahjhan materialize it instead.

```toml
# tdd-protocol/renders.toml
[[renders]]
target = "STATUS.md"
template = "templates/status.md.tera"
trigger = "on_transition"

[[renders]]
target = "FINDINGS.md"
template = "templates/findings.md.tera"
trigger = "on_event"
event_types = ["finding"]
```

`on_transition` renders fire on every state change. `on_event` renders fire when the named event types are recorded. Those are the only two triggers, and a config won't load with any other, with an empty `event_types`, or with a key renders don't have. Templates are [Tera](https://keats.github.io/tera/) (Jinja2 syntax).

Templates receive the full event history as `events`, an array of objects with `seq`, `event_type`, `timestamp`, and `fields`, plus `state`, `protocol`, `sets`, `ledger_len`, and `violations`.

When the ledger came from a `[ledgers.X]` template, they also get `template_name` and `template_instance_id`, whether `--ledger` or the active-ledger marker picked it.

You can inspect what they see with:

```bash
$ sahjhan render --dump-context
```

Two custom Tera filters ship with the engine. `where_eq` keeps array items whose attribute equals a value; `unique_by` deduplicates by a field, keeping the last occurrence. Both take dot-notation for nested fields:

```tera
{% set resolved = events | where_eq(attribute="event_type", value="finding_resolved")
                        | unique_by(attribute="fields.id") %}
Resolved: {{ resolved | length }}
```

Renders can target a specific ledger by name or by template, see [ledgers.md](ledgers.md).

## branching: two routes, one command

Several transitions may share a `from` state and a `command`. sahjhan evaluates the candidates in declaration order and takes the first whose gates all pass, so the specific case goes first and the fallback goes last.

```toml
# First candidate: strict gates
[[transitions]]
from = "implementing"
to = "verifying"
command = "submit"
gates = [
    { type = "command_succeeds", cmd = "python -m pytest -q tests/", timeout = 120 },
    { type = "k_of_n", k = 2, gates = [ ... ] },
    { type = "no_violations" },
]

# Second candidate: no gates, always matches
[[transitions]]
from = "implementing"
to = "fix-and-retry"
command = "submit"
gates = []
```

`submit` doesn't fail, it routes. The ledger records which candidate was taken, so afterward you can count the loops.

`sahjhan validate` warns when a branching command has no fallback, as in every candidate carries gates, so all of them can fail and the command becomes a dead end. Sometimes that's what you meant.

`sahjhan gate check submit` shows the candidates and which would match:

```bash
$ sahjhan gate check submit
gate-check: submit
candidate 1: implementing → verifying
  ✗ command_succeeds: command 'python -m pytest -q tests/' exited with status 1 — all tests must pass before verification
── stdout (tail) ──
F                                                                        [100%]
=================================== FAILURES ===================================
_________________________________ test_feature _________________________________

    def test_feature():
>       assert 2 + 2 == 5
E       assert (2 + 2) == 5

tests/test_feature.py:2: AssertionError
=========================== short test summary info ============================
FAILED tests/test_feature.py::test_feature - assert (2 + 2) == 5
1 failed in 0.01s
  ✗ k_of_n: only 0 of 2 required passed; failed: [command_succeeds: command succeeds: python -m mypy src/; command_succeeds: command succeeds: python -m pylint src/; command_succeeds: command succeeds: python -m bandit -r src/] — at least 2 of 3 code quality checks must pass
  ✓ no unresolved protocol_violation events
candidate 2: implementing → fix-and-retry
  (no gates — always passes)
result: would take → fix-and-retry
```

## template variables

Gate commands and SQL can carry `{{var}}` placeholders, which gives them a lot of flexibility. Values come from the declared params of the state a candidate transition points *to* — the destination, not where the agent currently stands — and from config. In command-running gates the values are POSIX shell-escaped before interpolation. In `sql` and file-gate paths they interpolate plain.

Declare a param on a state and say where it gets its value (it resolves when a transition targets that state):

```toml
[states.reviewing]
label = "Reviewing"
params = [{ name = "current_perspective", set = "perspectives", source = "current" }]
```

| `source` | value |
| --- | --- |
| `current` | the first set member with no `set_member_complete` event yet |
| `last_completed` | the most recently completed member |
| `values` (default) | every member, comma-joined |

The map handed to a gate also contains `paths.data_dir`, `paths.render_dir`, `paths.managed`, and each `sets.<name>` as a comma-joined string. Arguments on the command line override anything of the same name:

```bash
$ sahjhan transition review current_perspective=security
```

Positional arguments map onto the names a transition declares in `args`. A gate whose variables can't all be resolved is reported as *unevaluable* (`?`) instead of being run with a literal `{{var}}` in the string. See [gates.md](gates.md).

## emits: recording what a transition implies

A transition often implies a domain fact: `fix_commit` succeeding *means* a punchlist item was resolved. You can make the agent record that separately, but then the fact is a second command it might not run, and the record and the transition can drift apart. `emits` folds it into the transition:

```toml
[[transitions]]
from = "working"
to = "working"
command = "fix_commit"
args = ["item_id"]
gates = [
    { type = "command_succeeds", cmd = "git log -1 --format=%B | grep -q '{{item_id}}'", anchor = "caller", intent = "commit must reference the punchlist item" },
]
emits = [
    { event = "finding_resolved", anchor = "caller", commands = { commit_hash = "git rev-parse --short=7 HEAD" }, fields = { id = "{{item_id}}", commit_hash = "{{commit_hash}}" } },
]
```

When every gate passes, each emit resolves its `fields` and the event lands right after the `state_transition`. `commands` derive values from the environment. Templated fields resolve from the ledger (the most recent value of each field), then the transition's args, then command output, in that order.

It's atomic. Emits resolve *before* anything is appended, so a failed command or an unresolved `{{var}}` blocks the whole transition and leaves the ledger untouched. An emit can't name a `restricted` event. That would route around the HMAC proof `authed-event` demands.

That last rule is why an event with emits can never be restricted — and why it doesn't need to be. An emitted entry records `recorded_by = engine:emit:<command>`, which nothing can produce without taking the transition, gates and all. A gate can filter on that without the event giving up being agent-writable. See [provenance](hardening.md#provenance-who-recorded-an-entry).

**`anchor` says which tree the derivation reads**, exactly as it does on a gate. It matters most when the two appear together: the gate above asks whether the *caller's* commit references the item, so the hash recorded beside it had better come from the same tree. Without the anchor the emit derives at the project root, and the transition reports one tree while recording a commit from another. `anchor = "project"` is the default.

It's per emit entry, and it isn't inherited from the gates. Gates on one transition can be anchored differently. An `anchor` sahjhan can't read fails the emit rather than falling back, and `sahjhan validate` refuses to seal the config carrying it. This includes situations where an `anchor` is placed on an emit that declares no `commands`, where nothing would read it.

## violations

Nothing records a `protocol_violation` automatically. It's ledger vocabulary your protocol writes, typically via a `hooks.toml` rule with `auto_record` when a guard fires, or by hand when you catch something. The `no_violations` gate blocks while any are unresolved. Resolving one means recording the counterpart:

```bash
$ sahjhan event violation_resolved --field "detail=reverted unauthorized edit to src/main.rs"
```

Resolution is counter-based, not paired. Each `violation_resolved` cancels one `protocol_violation`, and the gate passes when the resolved count reaches the violation count. Both event types stay in the ledger permanently. The violations don't disappear, they get addressed.
