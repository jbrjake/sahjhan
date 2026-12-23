// tests/sahjhan/set_completion_tests.rs
//
// Completing a set's member through the transition that gates it
// (holtz#ho-esqb98f): a transition whose command is `set complete <set>` is the
// only way a member of that set is completed.

use assert_cmd::Command;
use predicates::prelude::*;
use std::path::Path;
use tempfile::{tempdir, TempDir};

const STATES: &str = r#"
[states.recon]
label = "Recon"
initial = true

[states.fix_loop]
label = "Fix loop"

[states.lens_clean]
label = "Lens clean"
"#;

const TRANSITIONS: &str = r#"
[[transitions]]
from = "recon"
to = "fix_loop"
command = "start"
gates = []

[[transitions]]
from = "fix_loop"
to = "lens_clean"
command = "set complete lens"
args = ["current_lens"]
gates = [
    { type = "ledger_has_event", event = "swept", filter = { lens = "{{current_lens}}" }, intent = "sweep this lens first" },
]

[[transitions]]
from = "lens_clean"
to = "fix_loop"
command = "next"
gates = []
"#;

const EVENTS: &str = r#"
[events.swept]
description = "A lens was swept"
fields = [ { name = "lens", type = "string", set = "lens" } ]
"#;

const PROTOCOL: &str = r#"
[protocol]
name = "lenses"
version = "1.0.0"
description = "A set completed only through a transition"

[paths]
managed = ["output"]
data_dir = "output/.sahjhan"
render_dir = "output"

[sets.lens]
description = "Completed through `set complete lens`"
values = ["component", "security"]

[sets.chore]
description = "No transition completes it"
values = ["tidy"]

[aliases]
"lens complete" = "set complete lens"
"#;

const RENDERS: &str = r#"
[[renders]]
target = "DONE.md"
template = "done.md.tera"
trigger = "on_event"
event_types = ["set_member_complete"]
"#;

const TEMPLATE: &str = "{% for e in events | where_eq(attribute=\"event_type\", value=\"set_member_complete\") %}{{ e.fields.member }}\n{% endfor %}";

/// The protocol above with `transitions` and `events` as given, not initialized.
fn project(transitions: &str, events: &str) -> TempDir {
    let dir = tempdir().unwrap();
    let cfg = dir.path().join("enforcement");
    std::fs::create_dir_all(&cfg).unwrap();
    std::fs::create_dir_all(dir.path().join("output")).unwrap();
    for (file, text) in [
        ("protocol.toml", PROTOCOL),
        ("states.toml", STATES),
        ("transitions.toml", transitions),
        ("events.toml", events),
        ("renders.toml", RENDERS),
        ("done.md.tera", TEMPLATE),
    ] {
        std::fs::write(cfg.join(file), text).unwrap();
    }
    dir
}

fn sahjhan(dir: &Path, args: &[&str]) -> assert_cmd::assert::Assert {
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement"])
        .args(args)
        .current_dir(dir)
        .assert()
}

/// An initialized project in `fix_loop`.
fn in_fix_loop(transitions: &str, events: &str) -> TempDir {
    let dir = project(transitions, events);
    sahjhan(dir.path(), &["init"]).success();
    sahjhan(dir.path(), &["transition", "start"]).success();
    dir
}

fn entries(dir: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(dir.join("output/.sahjhan/ledger.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn completions(dir: &Path) -> Vec<serde_json::Value> {
    entries(dir)
        .into_iter()
        .filter(|e| e["type"] == "set_member_complete")
        .collect()
}

fn state(dir: &Path) -> String {
    entries(dir)
        .iter()
        .rev()
        .find(|e| e["type"] == "state_transition")
        .map(|e| e["fields"]["to"].as_str().unwrap().to_string())
        .unwrap_or_else(|| "recon".to_string())
}

#[test]
fn set_complete_runs_the_gates_of_its_transition() {
    let dir = project(TRANSITIONS, EVENTS);
    let d = dir.path();
    sahjhan(d, &["init"]).success();

    // holtz's own test: the wrong state, nothing else on the ledger.
    sahjhan(d, &["set", "complete", "lens", "component"])
        .code(4) // EXIT_USAGE_ERROR
        .stderr(predicate::str::contains("recon"));
    assert_eq!(entries(d).len(), 1, "a refusal appends nothing");

    // The right state, the gate unmet: blocked like the transition, intent and all.
    sahjhan(d, &["transition", "start"]).success();
    sahjhan(d, &["set", "complete", "lens", "component"])
        .code(1) // EXIT_GATE_FAILED
        .stderr(predicate::str::contains("sweep this lens first"));
    assert_eq!(state(d), "fix_loop");
    assert!(completions(d).is_empty());

    // Another member's evidence is not this one's.
    sahjhan(d, &["event", "swept", "--field", "lens=security"]).success();
    sahjhan(d, &["set", "complete", "lens", "component"]).code(1);
    assert!(completions(d).is_empty());

    // Met: the member is complete and the machine has moved, in one command.
    sahjhan(d, &["event", "swept", "--field", "lens=component"]).success();
    sahjhan(d, &["set", "complete", "lens", "component"])
        .success()
        .stdout(predicate::str::contains("fix_loop → lens_clean"))
        .stdout(predicate::str::contains("set lens: component done (1/2)"));
    assert_eq!(state(d), "lens_clean");
    let done = completions(d);
    assert_eq!(done.len(), 1);
    assert_eq!(
        done[0]["fields"],
        serde_json::json!({"set": "lens", "member": "component"})
    );
    assert_eq!(done[0]["recorded_by"], "engine:emit:set complete lens");

    // The completion fires its renders, and the seal covers what it appended.
    assert_eq!(
        std::fs::read_to_string(d.join("output/DONE.md")).unwrap(),
        "component\n"
    );
    sahjhan(d, &["manifest", "verify"]).success();
}

#[test]
fn set_complete_through_an_alias_runs_the_gates_too() {
    let dir = in_fix_loop(TRANSITIONS, EVENTS);
    sahjhan(dir.path(), &["lens", "complete", "component"]).code(1);
    assert!(completions(dir.path()).is_empty());
}

#[test]
fn the_transition_spelled_out_completes_the_member() {
    // One act, two spellings. The transition alone moving the machine and
    // leaving the member incomplete is what sent holtz to the ungated command.
    for arg in ["component", "current_lens=component"] {
        let dir = in_fix_loop(TRANSITIONS, EVENTS);
        let d = dir.path();
        sahjhan(d, &["event", "swept", "--field", "lens=component"]).success();
        sahjhan(d, &["transition", "set complete lens", arg]).success();
        let done = completions(d);
        assert_eq!(done.len(), 1, "given as '{}'", arg);
        assert_eq!(done[0]["fields"]["member"], "component");
    }
}

#[test]
fn a_member_outside_the_set_is_refused_before_any_gate() {
    let dir = in_fix_loop(TRANSITIONS, EVENTS);
    let d = dir.path();
    let before = entries(d).len();
    sahjhan(d, &["transition", "set complete lens", "componnet"])
        .code(4) // EXIT_USAGE_ERROR
        .stderr(predicate::str::contains("componnet"))
        .stderr(predicate::str::contains("component, security"));
    sahjhan(d, &["transition", "set complete lens"])
        .code(4)
        .stderr(predicate::str::contains("current_lens"));
    // The dry run agrees with the run it is a dry run for.
    sahjhan(d, &["gate", "check", "set complete lens", "componnet"])
        .code(4)
        .stderr(predicate::str::contains("component, security"));
    assert_eq!(entries(d).len(), before);
}

#[test]
fn an_emit_that_already_records_the_completion_is_the_completion() {
    // A config may want more on the row than `set` and `member`. It gets the
    // row it wrote, not a second beside it.
    let transitions = TRANSITIONS.replace(
        "\n[[transitions]]\nfrom = \"lens_clean\"",
        "emits = [ { event = \"set_member_complete\", fields = { set = \"lens\", member = \"{{current_lens}}\", note = \"clean\" } } ]\n\n[[transitions]]\nfrom = \"lens_clean\"",
    );
    assert_ne!(transitions, TRANSITIONS);
    let events = format!(
        "{}\n[events.set_member_complete]\ndescription = \"done\"\nfields = [ {{ name = \"set\", type = \"string\" }}, {{ name = \"member\", type = \"string\" }}, {{ name = \"note\", type = \"string\" }} ]\n",
        EVENTS
    );
    let dir = in_fix_loop(&transitions, &events);
    let d = dir.path();
    sahjhan(d, &["event", "swept", "--field", "lens=component"]).success();
    sahjhan(d, &["set", "complete", "lens", "component"]).success();
    let done = completions(d);
    assert_eq!(done.len(), 1, "{:?}", done);
    assert_eq!(done[0]["fields"]["note"], "clean");
}

#[test]
fn a_raw_event_cannot_complete_a_gated_member() {
    let dir = in_fix_loop(TRANSITIONS, EVENTS);
    let d = dir.path();
    sahjhan(
        d,
        &[
            "event",
            "set_member_complete",
            "--field",
            "set=lens",
            "--field",
            "member=component",
        ],
    )
    .code(4) // EXIT_USAGE_ERROR
    .stderr(predicate::str::contains("sahjhan set complete lens"));
    assert!(completions(d).is_empty());
}

#[test]
fn a_set_no_transition_completes_is_the_callers_to_check_off() {
    let dir = project(TRANSITIONS, EVENTS);
    let d = dir.path();
    sahjhan(d, &["init"]).success();
    sahjhan(d, &["set", "complete", "chore", "tidy"])
        .success()
        .stdout(predicate::str::contains("set chore: tidy done (1/1"));
    sahjhan(
        d,
        &[
            "event",
            "set_member_complete",
            "--field",
            "set=chore",
            "--field",
            "member=tidy",
        ],
    )
    .success();
    let done = completions(d);
    assert_eq!(done.len(), 2);
    assert_eq!(done[0]["recorded_by"], "agent:cli");
    assert_eq!(state(d), "recon", "checking it off moves nothing");
}

const RESTRICTED_COMPLETION: &str = "\n[events.set_member_complete]\ndescription = \"done\"\nrestricted = true\nfields = [ { name = \"set\", type = \"string\" }, { name = \"member\", type = \"string\" } ]\n";

#[test]
fn set_complete_does_not_write_a_restricted_completion() {
    // `restricted` means a proof, whichever command would write the row.
    let transitions = TRANSITIONS.replace("set complete lens", "lens done");
    let events = format!("{}{}", EVENTS, RESTRICTED_COMPLETION);
    let dir = in_fix_loop(&transitions, &events);
    sahjhan(dir.path(), &["set", "complete", "chore", "tidy"])
        .code(4) // EXIT_USAGE_ERROR
        .stderr(predicate::str::contains("authed-event"));
    assert!(completions(dir.path()).is_empty());
}

#[test]
fn validate_refuses_a_completion_transition_that_cannot_complete() {
    for (transitions, events, wants) in [
        // The typo that would leave `lens` ungated without a word.
        (
            TRANSITIONS.replace("set complete lens", "set complete lnes"),
            EVENTS.to_string(),
            ["'lnes'", "chore, lens"],
        ),
        (
            TRANSITIONS.replace("args = [\"current_lens\"]\n", ""),
            EVENTS.to_string(),
            ["'set complete lens'", "args"],
        ),
        (
            TRANSITIONS.to_string(),
            format!("{}{}", EVENTS, RESTRICTED_COMPLETION),
            ["'set complete lens'", "restricted"],
        ),
    ] {
        let dir = project(&transitions, &events);
        // `init` too: a config that cannot do what it says must not be sealed.
        for command in ["validate", "init"] {
            let out = sahjhan(dir.path(), &[command]).failure();
            let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
            for want in wants {
                assert!(
                    stderr.contains(want),
                    "{}: no {} in {}",
                    command,
                    want,
                    stderr
                );
            }
        }
    }
}
