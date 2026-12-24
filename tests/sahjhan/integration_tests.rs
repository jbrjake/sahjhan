// tests/sahjhan/integration_tests.rs
//
// End-to-end integration tests for the sahjhan CLI.

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::tempdir;

/// Lay the minimal example protocol out under `root` as `enforcement/`.
fn copy_minimal_config(root: &std::path::Path) {
    let config_dir = root.join("enforcement");
    std::fs::create_dir_all(&config_dir).unwrap();
    for file in &[
        "protocol.toml",
        "states.toml",
        "transitions.toml",
        "events.toml",
        "renders.toml",
    ] {
        std::fs::copy(format!("examples/minimal/{}", file), config_dir.join(file)).unwrap();
    }
    // Copy templates directory
    let templates_dir = config_dir.join("templates");
    std::fs::create_dir_all(&templates_dir).unwrap();
    for file in &["status.md.tera", "history.md.tera"] {
        std::fs::copy(
            format!("examples/minimal/templates/{}", file),
            templates_dir.join(file),
        )
        .unwrap();
    }
    // Also create the output directory
    std::fs::create_dir_all(root.join("output")).unwrap();
}

/// Create a temp directory with the minimal example config and run `init`.
fn setup_initialized_dir() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    copy_minimal_config(dir.path());

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();

    dir
}

/// The stderr of `command` on the minimal protocol with `entry` appended to
/// its renders.toml, after asserting that it failed.
fn refused_render(command: &str, entry: &str) -> String {
    let dir = tempdir().unwrap();
    copy_minimal_config(dir.path());
    let renders = dir.path().join("enforcement/renders.toml");
    let text = std::fs::read_to_string(&renders).unwrap();
    std::fs::write(&renders, format!("{}\n{}", text, entry)).unwrap();
    let out = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", command])
        .current_dir(dir.path())
        .assert()
        .failure();
    assert!(
        !dir.path().join("output/.sahjhan/ledger.jsonl").exists(),
        "a config whose render never fires must not be sealed"
    );
    String::from_utf8_lossy(&out.get_output().stderr).to_string()
}

#[test]
fn test_a_render_with_a_trigger_nothing_fires_is_refused() {
    // holtz#ho-1xz2eb6, its entry verbatim: this validated clean, and the run
    // that reached `converged` never got the file.
    let entry = "[[renders]]\ntarget = \"SUMMARY.md\"\ntemplate = \"templates/status.md.tera\"\ntrigger = \"on_state\"\nstate = \"converged\"\n";
    for command in ["validate", "init"] {
        let stderr = refused_render(command, entry);
        for want in [
            "SUMMARY.md",
            "'on_state'",
            "on_transition, on_event",
            "unknown key 'state'",
        ] {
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

#[test]
fn test_a_render_key_nothing_reads_is_refused_on_a_good_trigger() {
    let entry = "[[renders]]\ntarget = \"S.md\"\ntemplate = \"templates/status.md.tera\"\ntrigger = \"on_event\"\nevent_type = [\"set_member_complete\"]\n";
    let stderr = refused_render("validate", entry);
    assert!(stderr.contains("unknown key 'event_type'"), "{}", stderr);
    assert!(stderr.contains("event_types"), "names the keys: {}", stderr);
}

#[test]
fn test_a_render_on_an_empty_list_of_events_is_refused() {
    let entry = "[[renders]]\ntarget = \"S.md\"\ntemplate = \"templates/status.md.tera\"\ntrigger = \"on_event\"\nevent_types = []\n";
    let stderr = refused_render("validate", entry);
    assert!(stderr.contains("'S.md'"), "{}", stderr);
    assert!(stderr.contains("empty event_types"), "{}", stderr);
}

#[test]
fn test_a_render_may_name_the_completion_event_without_declaring_it() {
    // The engine writes `set_member_complete` and fires its renders, whether or
    // not events.toml mentions it.
    let dir = tempdir().unwrap();
    copy_minimal_config(dir.path());
    let events = dir.path().join("enforcement/events.toml");
    std::fs::write(
        &events,
        "[events.noted]\ndescription = \"n\"\nfields = []\n",
    )
    .unwrap();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "validate"])
        .current_dir(dir.path())
        .assert()
        .success();
}

#[test]
fn test_init_creates_ledger() {
    let dir = setup_initialized_dir();
    assert!(dir.path().join("output/.sahjhan/ledger.jsonl").exists());
    assert!(dir.path().join("output/.sahjhan/manifest.json").exists());
    // Registry should also be created by init
    assert!(dir.path().join("output/.sahjhan/ledgers.toml").exists());
}

#[test]
fn test_init_creates_status_cache() {
    let dir = setup_initialized_dir();
    let cache_path = dir.path().join("output/.sahjhan/status-cache.json");
    assert!(
        cache_path.exists(),
        "status-cache.json should exist after init"
    );

    let content = std::fs::read_to_string(&cache_path).unwrap();
    let cache: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert_eq!(cache["current_state"], "idle");
    assert_eq!(cache["protocol_name"], "minimal");
    assert!(cache["last_updated"].as_str().is_some());
}

#[test]
fn test_transition_updates_status_cache() {
    let dir = setup_initialized_dir();
    let cache_path = dir.path().join("output/.sahjhan/status-cache.json");

    // After init: idle
    let content = std::fs::read_to_string(&cache_path).unwrap();
    let cache: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert_eq!(cache["current_state"], "idle");

    // Transition to working
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .assert()
        .success();

    let content = std::fs::read_to_string(&cache_path).unwrap();
    let cache: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert_eq!(cache["current_state"], "working");
}

#[test]
fn test_status_shows_current_state() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("state:"))
        .stdout(predicate::str::contains("idle"));
}

#[test]
fn test_status_no_gates_skips_gate_evaluation() {
    // `status` evaluates every candidate transition's gates, which can run
    // arbitrary commands (test suites, etc.). `--no-gates` must skip them
    // entirely so hook callers can refresh state inside tight timeouts.
    let marker = "gate-ran.marker";
    let dir = setup_dir_with_custom_transitions(&format!(
        r#"[[transitions]]
from = "idle"
to = "working"
command = "begin"
gates = [
    {{ type = "command_succeeds", cmd = "touch {}" }},
]
"#,
        marker
    ));

    // Plain status runs the gate command — marker appears
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("next:"));
    assert!(
        dir.path().join(marker).exists(),
        "plain status should have evaluated the gate command"
    );
    std::fs::remove_file(dir.path().join(marker)).unwrap();

    // --no-gates must not run the gate command, must still report state,
    // and must say why the transitions section is absent.
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status", "--no-gates"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("state:"))
        .stdout(predicate::str::contains("idle"))
        .stdout(predicate::str::contains("gates not evaluated"))
        .stdout(predicate::str::contains("next:").not());
    assert!(
        !dir.path().join(marker).exists(),
        "--no-gates must not evaluate gate commands"
    );
}

#[test]
fn test_status_no_gates_json_omits_transitions() {
    let dir = setup_initialized_dir();
    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--json",
            "--config-dir",
            "enforcement",
            "status",
            "--no-gates",
        ])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    let v: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(v["data"]["state"], "idle");
    assert_eq!(
        v["data"]["transitions"],
        serde_json::json!([]),
        "transitions must be empty under --no-gates"
    );
    let warnings = v["data"]["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|w| w
            .as_str()
            .is_some_and(|s| s.contains("gates not evaluated"))),
        "JSON warnings must explain the omitted transitions, got: {:?}",
        warnings
    );
}

#[test]
fn test_status_warns_when_cache_missing() {
    let dir = setup_initialized_dir();
    let cache_path = dir.path().join("output/.sahjhan/status-cache.json");

    // Remove the cache
    std::fs::remove_file(&cache_path).unwrap();

    // Status should warn about missing cache
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("status-cache.json not found"));
}

#[test]
fn test_status_no_warning_when_cache_present() {
    let dir = setup_initialized_dir();

    // Status should NOT warn (cache was created by init)
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("status-cache.json").not());
}

#[test]
fn test_status_json_includes_warnings() {
    let dir = setup_initialized_dir();
    let cache_path = dir.path().join("output/.sahjhan/status-cache.json");
    std::fs::remove_file(&cache_path).unwrap();

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "--json", "status"])
        .current_dir(dir.path())
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert!(v["data"]["warnings"].is_array());
    assert!(v["data"]["warnings"][0]
        .as_str()
        .unwrap()
        .contains("status-cache.json not found"));
}

#[test]
fn test_transition_advances_state() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .assert()
        .success();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("working"));
}

#[test]
fn test_log_verify_clean() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "log", "verify"])
        .current_dir(dir.path())
        .assert()
        .success();
}

#[test]
fn test_manifest_verify_clean() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "manifest", "verify"])
        .current_dir(dir.path())
        .assert()
        .success();
}

#[test]
fn test_event_recording() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .assert()
        .success();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "event",
            "set_member_complete",
            "--field",
            "set=check",
            "--field",
            "member=tests",
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    // Check set status shows partial completion
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "set", "status", "check"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("tests"))
        .stdout(predicate::str::contains("1/2"));
}

#[test]
fn test_event_missing_required_field_rejected() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .assert()
        .success();

    // set_member_complete requires "set" and "member" fields — omit "member"
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "event",
            "set_member_complete",
            "--field",
            "set=check",
        ])
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("missing field 'member'"));
}

#[test]
fn test_full_workflow() {
    let dir = setup_initialized_dir();

    // begin
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .assert()
        .success();

    // complete both set members
    for member in &["tests", "lint"] {
        Command::cargo_bin("sahjhan")
            .unwrap()
            .args([
                "--config-dir",
                "enforcement",
                "set",
                "complete",
                "check",
                member,
            ])
            .current_dir(dir.path())
            .assert()
            .success();
    }

    // complete transition (gate should now pass)
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "complete"])
        .current_dir(dir.path())
        .assert()
        .success();

    // status should show done
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("done"));
}

#[test]
fn test_gate_check_dry_run() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .assert()
        .success();

    // Check gates for "complete" — should show failures
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "gate", "check", "complete"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\u{2717}")); // ✗
}

#[test]
fn test_alias_resolution() {
    let dir = setup_initialized_dir();
    // "start" is aliased to "transition begin"
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "start"])
        .current_dir(dir.path())
        .assert()
        .success();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("working"));
}

#[test]
fn test_log_dump() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "log", "dump"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("genesis"));
}

#[test]
fn test_log_tail() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "log", "tail", "1"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("genesis"));
}

#[test]
fn test_init_prevents_double_init() {
    let dir = setup_initialized_dir();
    // Second init should fail
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .code(4); // EXIT_USAGE_ERROR
}

#[test]
fn test_init_refused_by_e12_writes_nothing_and_retries() {
    // A refused init that leaves a genesis behind wedges the retry: the
    // leftover ledger makes `init` say "already initialized", and it sealed
    // the config as it was, so every other command reports tampering.
    let dir = tempdir().unwrap();
    copy_minimal_config(dir.path());
    let protocol = dir.path().join("enforcement/protocol.toml");
    let shipped = std::fs::read_to_string(&protocol).unwrap();
    std::fs::write(
        &protocol,
        shipped.replace("managed = [\"output\"]", "managed = []"),
    )
    .unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .code(3) // EXIT_CONFIG_ERROR
        .stderr(predicate::str::contains("E12"));
    assert!(
        !dir.path().join("output/.sahjhan").exists(),
        "a refused init must not create the data dir"
    );

    std::fs::write(&protocol, shipped).unwrap();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .assert()
        .success();
}

#[test]
fn test_init_failing_after_genesis_takes_back_what_it_wrote() {
    // The manifest is init's last write; a directory in its place fails it
    // after the genesis and the registry have landed. Both must go, and what
    // was already there must stay.
    let dir = tempdir().unwrap();
    copy_minimal_config(dir.path());
    let data_dir = dir.path().join("output/.sahjhan");
    std::fs::create_dir_all(data_dir.join("manifest.json")).unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .code(2) // EXIT_INTEGRITY_ERROR
        .stderr(predicate::str::contains("Cannot save manifest"));
    assert!(!data_dir.join("ledger.jsonl").exists());
    assert!(!data_dir.join("ledgers.toml").exists());
    assert!(data_dir.join("manifest.json").is_dir());

    std::fs::remove_dir(data_dir.join("manifest.json")).unwrap();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();
}

#[test]
fn test_transition_blocked_by_gate() {
    let dir = setup_initialized_dir();

    // begin first
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .assert()
        .success();

    // Try to complete without finishing set members — should fail
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "complete"])
        .current_dir(dir.path())
        .assert()
        .code(1); // EXIT_GATE_FAILED
}

#[test]
fn test_manifest_list() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "manifest", "list"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("ledger.jsonl"));
}

#[test]
fn test_set_status() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "set", "status", "check"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("0/2"))
        .stdout(predicate::str::contains("tests"))
        .stdout(predicate::str::contains("lint"));
}

#[test]
fn test_set_complete_unknown_set() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "set",
            "complete",
            "nonexistent",
            "foo",
        ])
        .current_dir(dir.path())
        .assert()
        .code(4); // EXIT_USAGE_ERROR
}

#[test]
fn test_set_complete_unknown_member() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "set",
            "complete",
            "check",
            "nonexistent",
        ])
        .current_dir(dir.path())
        .assert()
        .code(4); // EXIT_USAGE_ERROR
}

#[test]
fn test_invalid_transition_from_state() {
    let dir = setup_initialized_dir();
    // Try to "complete" from idle state — no such transition
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "complete"])
        .current_dir(dir.path())
        .assert()
        .code(4); // EXIT_USAGE_ERROR
}

#[test]
fn test_render_produces_status_file() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "render"])
        .current_dir(dir.path())
        .assert()
        .success();
    assert!(dir.path().join("output/STATUS.md").exists());
}

#[test]
fn test_render_produces_history_file() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "render"])
        .current_dir(dir.path())
        .assert()
        .success();
    assert!(dir.path().join("output/HISTORY.md").exists());
}

#[test]
fn test_render_status_contains_state() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "render"])
        .current_dir(dir.path())
        .assert()
        .success();
    let content = std::fs::read_to_string(dir.path().join("output/STATUS.md")).unwrap();
    assert!(content.contains("idle") || content.contains("Idle"));
}

#[test]
fn test_render_status_contains_protocol() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "render"])
        .current_dir(dir.path())
        .assert()
        .success();
    let content = std::fs::read_to_string(dir.path().join("output/STATUS.md")).unwrap();
    assert!(content.contains("minimal"));
    assert!(content.contains("1.0.0"));
}

#[test]
fn test_render_history_contains_events() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "render"])
        .current_dir(dir.path())
        .assert()
        .success();
    let content = std::fs::read_to_string(dir.path().join("output/HISTORY.md")).unwrap();
    assert!(content.contains("Event History"));
    assert!(content.contains("genesis"));
}

#[test]
fn test_render_reports_files() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "render"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("rendered:"));
}

#[test]
fn test_transition_triggers_render() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .assert()
        .success();
    // on_transition render should have produced STATUS.md
    assert!(dir.path().join("output/STATUS.md").exists());
    let content = std::fs::read_to_string(dir.path().join("output/STATUS.md")).unwrap();
    assert!(content.contains("working") || content.contains("Working"));
}

#[test]
fn test_set_complete_triggers_event_render() {
    let dir = setup_initialized_dir();
    // Transition to working state first
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .assert()
        .success();

    // Record a set_member_complete — should trigger on_event render for HISTORY.md
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "set",
            "complete",
            "check",
            "tests",
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    assert!(dir.path().join("output/HISTORY.md").exists());
    let content = std::fs::read_to_string(dir.path().join("output/HISTORY.md")).unwrap();
    assert!(content.contains("set_member_complete"));
}

#[test]
fn test_render_tracked_in_manifest() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "render"])
        .current_dir(dir.path())
        .assert()
        .success();

    // Manifest should now track the rendered files
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "manifest", "list"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("STATUS.md"))
        .stdout(predicate::str::contains("render"));
}

#[test]
fn test_hook_generate() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "hook", "generate"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("pre_tool_hook.py"))
        .stdout(predicate::str::contains("post_tool_hook.py"))
        .stdout(predicate::str::contains("stop_hook.py"))
        .stdout(predicate::str::contains("_sahjhan_bootstrap.py"))
        .stdout(predicate::str::contains(
            "Suggested hooks configuration for .claude/settings.json",
        ));
}

#[test]
fn test_hook_generate_with_output_dir() {
    let dir = setup_initialized_dir();
    let hooks_dir = dir.path().join(".hooks");
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "hook",
            "generate",
            "--output-dir",
            hooks_dir.to_str().unwrap(),
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Generated 4 hook scripts"));

    // Verify files were created
    assert!(hooks_dir.join("pre_tool_hook.py").exists());
    assert!(hooks_dir.join("post_tool_hook.py").exists());
    assert!(hooks_dir.join("stop_hook.py").exists());
    assert!(hooks_dir.join("_sahjhan_bootstrap.py").exists());
}

#[test]
fn test_log_verify_after_operations() {
    let dir = setup_initialized_dir();

    // Do some operations
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .assert()
        .success();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "set",
            "complete",
            "check",
            "tests",
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    // Verify should still pass
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "log", "verify"])
        .current_dir(dir.path())
        .assert()
        .success();
}

#[test]
fn test_status_shows_set_progress() {
    let dir = setup_initialized_dir();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .assert()
        .success();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "set",
            "complete",
            "check",
            "tests",
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("1/2"));
}

#[test]
fn test_status_terse_format() {
    let dir = setup_initialized_dir();
    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with("Ledger:"), "stdout was: {}", stdout);
    assert!(
        stdout.contains("Ledger: default (no active-ledger marker)"),
        "stdout was: {}",
        stdout
    );
    assert!(stdout.contains("state:"), "stdout was: {}", stdout);
    assert!(stdout.contains("next:"), "stdout was: {}", stdout);
    assert!(!stdout.contains("===="), "stdout was: {}", stdout);
    assert!(!stdout.contains("State:"), "stdout was: {}", stdout);
    assert!(!stdout.contains("Manifest:"), "stdout was: {}", stdout);
}

#[test]
fn test_finish_alias() {
    let dir = setup_initialized_dir();

    // begin
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "start"])
        .current_dir(dir.path())
        .assert()
        .success();

    // complete set members
    for member in &["tests", "lint"] {
        Command::cargo_bin("sahjhan")
            .unwrap()
            .args([
                "--config-dir",
                "enforcement",
                "set",
                "complete",
                "check",
                member,
            ])
            .current_dir(dir.path())
            .assert()
            .success();
    }

    // "finish" alias -> "transition complete"
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "finish"])
        .current_dir(dir.path())
        .assert()
        .success();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("done"));
}

// ---------------------------------------------------------------------------
// render --dump-context (issue #4)
// ---------------------------------------------------------------------------

#[test]
fn test_render_dump_context_outputs_json() {
    let dir = setup_initialized_dir();
    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "render", "--dump-context"])
        .current_dir(dir.path())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json: serde_json::Value =
        serde_json::from_slice(&output).expect("--dump-context output should be valid JSON");

    // Verify all documented context variables are present
    assert!(json.get("protocol").is_some(), "missing 'protocol'");
    assert!(json.get("state").is_some(), "missing 'state'");
    assert!(json.get("events").is_some(), "missing 'events'");
    assert!(json.get("sets").is_some(), "missing 'sets'");
    assert!(json.get("ledger_len").is_some(), "missing 'ledger_len'");
    assert!(json.get("violations").is_some(), "missing 'violations'");

    // Verify protocol sub-fields
    let protocol = json.get("protocol").unwrap();
    assert!(protocol.get("name").is_some(), "missing 'protocol.name'");
    assert!(
        protocol.get("version").is_some(),
        "missing 'protocol.version'"
    );

    // Verify state sub-fields
    let state = json.get("state").unwrap();
    assert!(state.get("name").is_some(), "missing 'state.name'");
    assert!(state.get("label").is_some(), "missing 'state.label'");
}

#[test]
fn test_render_dump_context_reflects_state_changes() {
    let dir = setup_initialized_dir();

    // Transition to working state
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .assert()
        .success();

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "render", "--dump-context"])
        .current_dir(dir.path())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json: serde_json::Value = serde_json::from_slice(&output).unwrap();

    // State should reflect the transition
    assert_eq!(json["state"]["name"].as_str().unwrap(), "working");
    assert_eq!(json["state"]["label"].as_str().unwrap(), "Working");

    // Events should include the genesis + transition
    let events = json["events"].as_array().unwrap();
    assert!(events.len() >= 2);

    // ledger_len should match
    assert_eq!(json["ledger_len"].as_u64().unwrap(), events.len() as u64);
}

// ---------------------------------------------------------------------------
// validate command tests
// ---------------------------------------------------------------------------

/// Helper: set up a config directory (without initializing a run) from the
/// minimal example.  Returns the tempdir so it stays alive.
fn setup_config_only_dir() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let config_dir = dir.path().join("enforcement");
    std::fs::create_dir_all(&config_dir).unwrap();
    for file in &[
        "protocol.toml",
        "states.toml",
        "transitions.toml",
        "events.toml",
        "renders.toml",
    ] {
        std::fs::copy(format!("examples/minimal/{}", file), config_dir.join(file)).unwrap();
    }
    // Copy templates directory
    let templates_dir = config_dir.join("templates");
    std::fs::create_dir_all(&templates_dir).unwrap();
    for file in &["status.md.tera", "history.md.tera"] {
        std::fs::copy(
            format!("examples/minimal/templates/{}", file),
            templates_dir.join(file),
        )
        .unwrap();
    }
    dir
}

#[test]
fn test_validate_clean_config() {
    let dir = setup_config_only_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "validate"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("valid."));
}

#[test]
fn test_validate_catches_bad_gate_type() {
    let dir = setup_config_only_dir();
    let config_dir = dir.path().join("enforcement");

    // Overwrite transitions.toml with an invalid gate type
    std::fs::write(
        config_dir.join("transitions.toml"),
        r#"
[[transitions]]
from = "idle"
to = "working"
command = "begin"
gates = [
    { type = "nonexistent_gate", foo = "bar" },
]
"#,
    )
    .unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "validate"])
        .current_dir(dir.path())
        .assert()
        .code(3)
        .stderr(predicate::str::contains(
            "unknown gate type 'nonexistent_gate'",
        ));
}

#[test]
fn test_validate_catches_missing_gate_param() {
    let dir = setup_config_only_dir();
    let config_dir = dir.path().join("enforcement");

    // file_exists gate without required "path" parameter
    std::fs::write(
        config_dir.join("transitions.toml"),
        r#"
[[transitions]]
from = "idle"
to = "working"
command = "begin"
gates = [
    { type = "file_exists" },
]
"#,
    )
    .unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "validate"])
        .current_dir(dir.path())
        .assert()
        .code(3)
        .stderr(predicate::str::contains(
            "missing required parameter 'path'",
        ));
}

#[test]
fn test_validate_catches_missing_template() {
    let dir = setup_config_only_dir();
    let config_dir = dir.path().join("enforcement");

    // Overwrite renders.toml to point to a nonexistent template
    std::fs::write(
        config_dir.join("renders.toml"),
        r#"
[[renders]]
target = "STATUS.md"
template = "templates/nonexistent.tera"
trigger = "on_transition"
"#,
    )
    .unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "validate"])
        .current_dir(dir.path())
        .assert()
        .code(3)
        .stderr(predicate::str::contains(
            "template 'templates/nonexistent.tera' does not exist",
        ));
}

#[test]
fn test_validate_catches_bad_alias_target() {
    let dir = setup_config_only_dir();
    let config_dir = dir.path().join("enforcement");

    // Overwrite protocol.toml with an alias pointing to a non-existent transition
    std::fs::write(
        config_dir.join("protocol.toml"),
        r#"
[protocol]
name = "minimal"
version = "1.0.0"
description = "Minimal example protocol"

[paths]
managed = ["output"]
data_dir = "output/.sahjhan"
render_dir = "output"

[sets.check]
description = "Verification checks"
values = ["tests", "lint"]

[aliases]
"start" = "transition begin"
"bogus" = "transition does_not_exist"
"#,
    )
    .unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "validate"])
        .current_dir(dir.path())
        .assert()
        .code(3)
        .stderr(predicate::str::contains(
            "alias 'bogus' targets transition 'does_not_exist' which is not defined",
        ));
}

#[test]
fn test_validate_catches_bad_render_event_type() {
    let dir = setup_config_only_dir();
    let config_dir = dir.path().join("enforcement");

    // Overwrite renders.toml with a reference to a non-existent event type
    std::fs::write(
        config_dir.join("renders.toml"),
        r#"
[[renders]]
target = "STATUS.md"
template = "templates/status.md.tera"
trigger = "on_transition"

[[renders]]
target = "HISTORY.md"
template = "templates/history.md.tera"
trigger = "on_event"
event_types = ["totally_fake_event"]
"#,
    )
    .unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "validate"])
        .current_dir(dir.path())
        .assert()
        .code(3)
        .stderr(predicate::str::contains(
            "undefined event type 'totally_fake_event'",
        ));
}

#[test]
fn test_validate_warns_terminal_state_outgoing() {
    let dir = setup_config_only_dir();
    let config_dir = dir.path().join("enforcement");

    // Add a transition from the terminal state "done"
    std::fs::write(
        config_dir.join("transitions.toml"),
        r#"
[[transitions]]
from = "idle"
to = "working"
command = "begin"
gates = []

[[transitions]]
from = "working"
to = "done"
command = "complete"
gates = [
    { type = "set_covered", set = "check", event = "set_member_complete", field = "member" },
]

[[transitions]]
from = "done"
to = "idle"
command = "restart"
gates = []
"#,
    )
    .unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "validate"])
        .current_dir(dir.path())
        .assert()
        .success() // warnings don't cause failure
        .stderr(predicate::str::contains(
            "terminal state 'done' has outgoing transition",
        ));
}

#[test]
fn test_validate_warns_unreachable_state() {
    let dir = setup_config_only_dir();
    let config_dir = dir.path().join("enforcement");

    // Add an orphan state that nothing transitions to
    std::fs::write(
        config_dir.join("states.toml"),
        r#"
[states.idle]
label = "Idle"
initial = true

[states.working]
label = "Working"

[states.done]
label = "Done"
terminal = true

[states.orphan]
label = "Orphan"
"#,
    )
    .unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "validate"])
        .current_dir(dir.path())
        .assert()
        .success() // warnings don't cause failure
        .stderr(predicate::str::contains("state 'orphan' is unreachable"));
}

// ===========================================================================
// Task 12 — ledger subcommand tests
// ===========================================================================

#[test]
fn test_ledger_list_empty() {
    // After init, the registry has a "default" entry created automatically.
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "list"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("default"));
}

#[test]
fn test_ledger_create_and_list() {
    let dir = setup_initialized_dir();

    // Create a ledger
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "create",
            "--name",
            "audit",
            "--path",
            "audit.jsonl",
            "--mode",
            "event-only",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("created: audit"));

    // List should show it
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "list"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("audit"))
        .stdout(predicate::str::contains("event-only"));
}

#[test]
fn test_ledger_create_and_remove() {
    let dir = setup_initialized_dir();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "create",
            "--name",
            "temp",
            "--path",
            "temp.jsonl",
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "remove",
            "--name",
            "temp",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("removed: temp"));

    // Verify the file still exists on disk (relative paths resolve against cwd)
    assert!(dir.path().join("temp.jsonl").exists());
}

#[test]
fn test_ledger_verify_by_name() {
    let dir = setup_initialized_dir();

    // Create a named ledger
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "create",
            "--name",
            "verifiable",
            "--path",
            "verifiable.jsonl",
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    // Verify by name
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "verify",
            "--name",
            "verifiable",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("chain valid"));
}

#[test]
fn test_ledger_checkpoint() {
    let dir = setup_initialized_dir();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "create",
            "--name",
            "cp-test",
            "--path",
            "cp-test.jsonl",
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "checkpoint",
            "--name",
            "cp-test",
            "--scope",
            "phase-1",
            "--snapshot",
            "midpoint",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("checkpoint: seq"));
}

#[test]
fn test_ledger_import_from_stdin() {
    let dir = setup_initialized_dir();

    // Import JSONL from stdin
    let input = r#"{"type":"note","fields":{"text":"hello"}}
{"type":"note","fields":{"text":"world"}}
"#;

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "import",
            "--name",
            "imported",
            "--path",
            "imported.jsonl",
        ])
        .write_stdin(input)
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("imported: imported"));

    // Verify the imported ledger
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "verify",
            "--name",
            "imported",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("3 entries")); // genesis + 2 events
}

#[test]
fn a_failed_create_or_import_takes_back_its_file() {
    // Both write the ledger file before registering it. One left behind makes
    // the retry `File exists`, with the mistake that caused it fixed.
    let dir = setup_initialized_dir();
    let ledger = |args: &[&str], stdin: &str| {
        Command::cargo_bin("sahjhan")
            .unwrap()
            .args(["--config-dir", "enforcement", "ledger"])
            .args(args)
            .write_stdin(stdin.to_string())
            .current_dir(dir.path())
            .assert()
    };
    let note = "{\"type\":\"note\"}\n";
    let cut_short = "{\"type\":\"note\"}\nnot json\n";

    // (command, name that fails, stdin that fails, exit code, name for the retry)
    let failures = [
        ("create", "default", "", 3, "made"),
        ("import", "default", note, 3, "brought"),
        ("import", "parsed", cut_short, 2, "parsed"),
    ];
    for (i, (command, name, stdin, code, retry)) in failures.into_iter().enumerate() {
        let path = format!("side-{}.jsonl", i);
        ledger(&[command, "--name", name, "--path", &path], stdin).code(code);
        assert!(
            !dir.path().join(&path).exists(),
            "ledger {} --name {} failed and left {}",
            command,
            name,
            path
        );
        let good = if command == "import" { note } else { "" };
        ledger(&[command, "--name", retry, "--path", &path], good).success();
    }

    // A file that was already there is not this command's to take back.
    let kept = dir.path().join("kept.jsonl");
    std::fs::write(&kept, "someone else's\n").unwrap();
    for (command, name) in [("create", "new"), ("create", "default"), ("import", "new")] {
        ledger(&[command, "--name", name, "--path", "kept.jsonl"], note).code(2);
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "someone else's\n");
    }
}

#[test]
fn test_ledger_remove_nonexistent() {
    let dir = setup_initialized_dir();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "remove",
            "--name",
            "ghost",
        ])
        .current_dir(dir.path())
        .assert()
        .code(3); // EXIT_CONFIG_ERROR
}

// ===========================================================================
// Task 13 — query subcommand tests
// ===========================================================================

#[test]
fn test_query_select_all() {
    let dir = setup_initialized_dir();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "query",
            "SELECT count(*) as count FROM events",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("count"))
        .stdout(predicate::str::contains("1")); // genesis only
}

#[test]
fn test_query_with_type_filter() {
    let dir = setup_initialized_dir();

    // Add a transition first
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .assert()
        .success();

    // Query for state_transition events
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "query",
            "--type",
            "state_transition",
            "--count",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("1"));
}

#[test]
fn test_query_json_output() {
    let dir = setup_initialized_dir();

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "query",
            "--json",
            "SELECT type, seq FROM events ORDER BY seq LIMIT 1",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json: serde_json::Value =
        serde_json::from_slice(&output).expect("should produce valid JSON");
    assert!(json.is_array());
    let arr = json.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["type"].as_str().unwrap(), "genesis");
}

#[test]
fn test_query_csv_output() {
    let dir = setup_initialized_dir();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "query",
            "--format",
            "csv",
            "SELECT type, seq FROM events ORDER BY seq LIMIT 1",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("seq,type"))
        .stdout(predicate::str::contains("0,genesis"));
}

#[test]
fn test_query_jsonl_output() {
    let dir = setup_initialized_dir();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "query",
            "--format",
            "jsonl",
            "SELECT type FROM events ORDER BY seq LIMIT 1",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""type":"genesis""#));
}

#[test]
fn test_query_convenience_no_sql() {
    let dir = setup_initialized_dir();

    // No SQL, just --type
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "query",
            "--type",
            "genesis",
            "--format",
            "json",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("genesis"));
}

// ===========================================================================
// Task 14 — --ledger / --ledger-path targeting tests
// ===========================================================================

#[test]
fn test_ledger_path_targeting_log_verify() {
    let dir = setup_initialized_dir();

    // Verify the default ledger via --ledger-path
    let ledger_file = dir
        .path()
        .join("output/.sahjhan/ledger.jsonl")
        .to_str()
        .unwrap()
        .to_string();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "--ledger-path",
            &ledger_file,
            "log",
            "verify",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("chain valid"));
}

#[test]
fn test_named_ledger_targeting_log_dump() {
    let dir = setup_initialized_dir();

    // Create a named ledger
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "create",
            "--name",
            "second",
            "--path",
            "second.jsonl",
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    // Use --ledger to target the named ledger for log dump
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "--ledger",
            "second",
            "log",
            "dump",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("genesis"));
}

#[test]
fn test_event_only_blocks_transition() {
    let dir = setup_initialized_dir();

    // Create an event-only ledger
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "create",
            "--name",
            "eo",
            "--path",
            "eo.jsonl",
            "--mode",
            "event-only",
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    // Try to transition on the event-only ledger — should fail with code 3
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "--ledger",
            "eo",
            "transition",
            "begin",
        ])
        .current_dir(dir.path())
        .assert()
        .code(3)
        .stderr(predicate::str::contains("event-only ledger"));
}

#[test]
fn test_event_only_blocks_gate_check() {
    let dir = setup_initialized_dir();

    // Create an event-only ledger
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "create",
            "--name",
            "eo2",
            "--path",
            "eo2.jsonl",
            "--mode",
            "event-only",
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    // Try to check gates on event-only ledger — should fail
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "--ledger",
            "eo2",
            "gate",
            "check",
            "begin",
        ])
        .current_dir(dir.path())
        .assert()
        .code(3)
        .stderr(predicate::str::contains("event-only ledger"));
}

#[test]
fn test_event_only_status_metadata() {
    let dir = setup_initialized_dir();

    // Create an event-only ledger
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "create",
            "--name",
            "eo3",
            "--path",
            "eo3.jsonl",
            "--mode",
            "event-only",
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    // Status on event-only should show metadata
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "--ledger", "eo3", "status"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("event-only"));
}

#[test]
fn test_query_on_named_ledger() {
    let dir = setup_initialized_dir();

    // Create a named ledger
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "create",
            "--name",
            "queryable",
            "--path",
            "queryable.jsonl",
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    // Query the named ledger using the global --ledger flag
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "--ledger",
            "queryable",
            "query",
            "SELECT count(*) as count FROM events",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("1")); // genesis only
}

#[test]
fn test_gate_check_with_args() {
    let dir = setup_dir_with_custom_transitions(
        r#"
[[transitions]]
from = "idle"
to = "working"
command = "begin"
gates = [
    { type = "command_succeeds", cmd = "test {{item_id}} = 'BH-019'" },
]

[[transitions]]
from = "working"
to = "done"
command = "complete"
gates = [
    { type = "set_covered", set = "check", event = "set_member_complete", field = "member" },
]
"#,
    );

    // Gate check with args should show the gate passing
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "gate",
            "check",
            "begin",
            "--",
            "item_id=BH-019",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("✓"));
}

#[test]
fn test_render_with_named_ledger_falls_back_to_default() {
    let dir = setup_dir_with_custom_renders(
        r#"
[[renders]]
target = "STATUS.md"
template = "templates/status.md.tera"
trigger = "on_transition"
ledger = "run"
"#,
    );

    // Render should succeed by falling back to the default ledger
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "render"])
        .current_dir(dir.path())
        .assert()
        .success();

    // STATUS.md should exist and have content from the default ledger
    assert!(dir.path().join("output/STATUS.md").exists());
    let content = std::fs::read_to_string(dir.path().join("output/STATUS.md")).unwrap();
    assert!(content.contains("idle") || content.contains("Idle"));
}

#[test]
fn test_transition_with_template_args() {
    let dir = setup_dir_with_custom_transitions(
        r#"
[[transitions]]
from = "idle"
to = "working"
command = "begin"
gates = [
    { type = "command_succeeds", cmd = "test {{item_id}} = 'BH-019'" },
]

[[transitions]]
from = "working"
to = "done"
command = "complete"
gates = [
    { type = "set_covered", set = "check", event = "set_member_complete", field = "member" },
]
"#,
    );

    // Transition with item_id arg should succeed
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "transition",
            "begin",
            "item_id=BH-019",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("\u{2192}"));
}

#[test]
fn test_transition_terse_output() {
    let dir = setup_initialized_dir();
    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\u{2192}"), "expected arrow in: {}", stdout);
    assert!(stdout.contains("idle"), "expected old state in: {}", stdout);
    assert!(
        stdout.contains("working"),
        "expected new state in: {}",
        stdout
    );
    assert!(
        !stdout.contains("Transition:"),
        "should not have old prefix in: {}",
        stdout
    );
    assert!(
        !stdout.contains("Recorded"),
        "should not have old suffix in: {}",
        stdout
    );
}

#[test]
fn test_transition_without_required_arg_fails() {
    let dir = setup_dir_with_custom_transitions(
        r#"
[[transitions]]
from = "idle"
to = "working"
command = "begin"
gates = [
    { type = "command_succeeds", cmd = "test {{item_id}} = 'BH-019'" },
]

[[transitions]]
from = "working"
to = "done"
command = "complete"
gates = [
    { type = "set_covered", set = "check", event = "set_member_complete", field = "member" },
]
"#,
    );

    // Transition without the arg — gate should fail because {{item_id}} is literal
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "begin"])
        .current_dir(dir.path())
        .assert()
        .code(1); // EXIT_GATE_FAILED
}

/// Create a temp directory with a minimal config but custom transitions.toml, then run `init`.
/// Use this instead of setup_initialized_dir() + overwrite when you need a different
/// transitions.toml — writing the config before init ensures the seal matches.
fn setup_dir_with_custom_transitions(transitions_toml: &str) -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let config_dir = dir.path().join("enforcement");
    std::fs::create_dir_all(&config_dir).unwrap();
    for file in &[
        "protocol.toml",
        "states.toml",
        "events.toml",
        "renders.toml",
    ] {
        std::fs::copy(format!("examples/minimal/{}", file), config_dir.join(file)).unwrap();
    }
    // Write the custom transitions.toml before init so the seal covers it
    std::fs::write(config_dir.join("transitions.toml"), transitions_toml).unwrap();
    // Copy templates directory
    let templates_dir = config_dir.join("templates");
    std::fs::create_dir_all(&templates_dir).unwrap();
    for file in &["status.md.tera", "history.md.tera"] {
        std::fs::copy(
            format!("examples/minimal/templates/{}", file),
            templates_dir.join(file),
        )
        .unwrap();
    }
    std::fs::create_dir_all(dir.path().join("output")).unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();

    dir
}

/// Create a temp directory with a minimal config but custom renders.toml, then run `init`.
fn setup_dir_with_custom_renders(renders_toml: &str) -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let config_dir = dir.path().join("enforcement");
    std::fs::create_dir_all(&config_dir).unwrap();
    for file in &[
        "protocol.toml",
        "states.toml",
        "transitions.toml",
        "events.toml",
    ] {
        std::fs::copy(format!("examples/minimal/{}", file), config_dir.join(file)).unwrap();
    }
    // Write the custom renders.toml before init so the seal covers it
    std::fs::write(config_dir.join("renders.toml"), renders_toml).unwrap();
    // Copy templates directory
    let templates_dir = config_dir.join("templates");
    std::fs::create_dir_all(&templates_dir).unwrap();
    for file in &["status.md.tera", "history.md.tera"] {
        std::fs::copy(
            format!("examples/minimal/templates/{}", file),
            templates_dir.join(file),
        )
        .unwrap();
    }
    std::fs::create_dir_all(dir.path().join("output")).unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();

    dir
}

/// Create a temp directory with a config that has an optional field, then run `init`.
fn setup_optional_field_dir() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let config_dir = dir.path().join("enforcement");
    std::fs::create_dir_all(&config_dir).unwrap();

    std::fs::write(
        config_dir.join("protocol.toml"),
        r#"
[protocol]
name = "test-optional"
version = "1.0.0"
description = "Optional field test"

[paths]
managed = ["output"]
data_dir = "output/.sahjhan"
render_dir = "output"
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("states.toml"),
        r#"
[states.idle]
label = "Idle"
initial = true
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("transitions.toml"),
        "[[transitions]]\nfrom = \"idle\"\nto = \"idle\"\ncommand = \"noop\"\ngates = []\n",
    )
    .unwrap();

    std::fs::write(
        config_dir.join("events.toml"),
        r#"
[events.finding_resolved]
description = "A finding was resolved"
fields = [
    { name = "id", type = "string", pattern = "^F-\\d{3}$" },
    { name = "commit_hash", type = "string" },
    { name = "evidence_path", type = "string", optional = true, pattern = "^evidence/" },
]
"#,
    )
    .unwrap();

    std::fs::create_dir_all(dir.path().join("output")).unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();

    dir
}

#[test]
fn test_optional_field_provided_and_validated() {
    let dir = setup_optional_field_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "event",
            "finding_resolved",
            "--field",
            "id=F-001",
            "--field",
            "commit_hash=abc1234",
            "--field",
            "evidence_path=evidence/justification.md",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("recorded: finding_resolved"));
}

#[test]
fn test_optional_field_omitted_accepted() {
    let dir = setup_optional_field_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "event",
            "finding_resolved",
            "--field",
            "id=F-002",
            "--field",
            "commit_hash=def5678",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("recorded: finding_resolved"));
}

#[test]
fn test_optional_field_bad_pattern_rejected() {
    let dir = setup_optional_field_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "event",
            "finding_resolved",
            "--field",
            "id=F-003",
            "--field",
            "commit_hash=abc1234",
            "--field",
            "evidence_path=wrong/path.md",
        ])
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("doesn't match pattern"));
}

#[test]
fn test_required_field_still_required_with_optional_present() {
    let dir = setup_optional_field_dir();
    // Omit required "id" field — should fail even though optional field exists
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "event",
            "finding_resolved",
            "--field",
            "commit_hash=abc1234",
        ])
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("missing field 'id'"));
}

// ---------------------------------------------------------------------------
// A field whose values come from a declared set (holtz#ho-j0j2a5k)
//
// holtz's shape: thirteen lens names in `[sets.perspective]`, and a
// `perspective` field on every finding-family event. Naming the set on the
// field validates it once, rather than restating the values in each event.
// ---------------------------------------------------------------------------

fn setup_field_set_dir() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let config_dir = dir.path().join("enforcement");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(
        config_dir.join("protocol.toml"),
        r#"
[protocol]
name = "test-field-set"
version = "1.0.0"
description = "Field set test"

[paths]
managed = ["output"]
data_dir = "output/.sahjhan"
render_dir = "output"

[sets.perspective]
description = "Analytical lens"
values = ["security", "data-flow", "concurrency"]
"#,
    )
    .unwrap();
    std::fs::write(
        config_dir.join("states.toml"),
        "[states.idle]\nlabel = \"Idle\"\ninitial = true\n",
    )
    .unwrap();
    std::fs::write(
        config_dir.join("transitions.toml"),
        "[[transitions]]\nfrom = \"idle\"\nto = \"idle\"\ncommand = \"noop\"\ngates = []\n",
    )
    .unwrap();
    std::fs::write(
        config_dir.join("events.toml"),
        r#"
[events.finding]
description = "A finding"
fields = [
    { name = "id", type = "string" },
    { name = "perspective", type = "string", set = "perspective" },
]

[events.lens_sweep_started]
description = "A lens sweep began"
fields = [
    { name = "perspective", type = "string", set = "perspective", optional = true },
]
"#,
    )
    .unwrap();
    std::fs::create_dir_all(dir.path().join("output")).unwrap();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();
    dir
}

fn findings_recorded(dir: &std::path::Path) -> usize {
    std::fs::read_to_string(dir.join("output/.sahjhan/ledger.jsonl"))
        .unwrap()
        .lines()
        .filter(|l| l.contains("\"type\":\"finding\""))
        .count()
}

#[test]
fn event_field_set_accepts_a_member() {
    let dir = setup_field_set_dir();
    for lens in ["security", "data-flow"] {
        Command::cargo_bin("sahjhan")
            .unwrap()
            .args([
                "--config-dir",
                "enforcement",
                "event",
                "finding",
                "--field",
                "id=F1",
                "--field",
                &format!("perspective={}", lens),
            ])
            .current_dir(dir.path())
            .assert()
            .success();
    }
    assert_eq!(findings_recorded(dir.path()), 2);
}

#[test]
fn event_field_set_refuses_a_non_member() {
    let dir = setup_field_set_dir();
    for value in ["not-a-lens", "Security", ""] {
        Command::cargo_bin("sahjhan")
            .unwrap()
            .args([
                "--config-dir",
                "enforcement",
                "event",
                "finding",
                "--field",
                "id=F1",
                "--field",
                &format!("perspective={}", value),
            ])
            .current_dir(dir.path())
            .assert()
            .code(4)
            .stderr(predicate::str::contains(format!(
                "field 'perspective' value '{}' is not a member of set 'perspective'",
                value
            )));
    }
    assert_eq!(
        findings_recorded(dir.path()),
        0,
        "a refused event lands nothing"
    );
}

#[test]
fn event_field_set_checks_an_optional_field_only_when_given() {
    let dir = setup_field_set_dir();
    let event = |fields: &[&str]| {
        let mut cmd = Command::cargo_bin("sahjhan").unwrap();
        cmd.args(["--config-dir", "enforcement", "event", "lens_sweep_started"]);
        for f in fields {
            cmd.args(["--field", f]);
        }
        cmd.current_dir(dir.path()).assert()
    };
    event(&[]).success();
    event(&["perspective=concurrency"]).success();
    event(&["perspective=nope"])
        .code(4)
        .stderr(predicate::str::contains(
            "not a member of set 'perspective'",
        ));
}

// ===========================================================================
// Task 5 — branching transition tests
// ===========================================================================

/// Create a temp directory with a branching protocol (two candidates for "go") and run `init`.
fn setup_branching_dir() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let config_dir = dir.path().join("enforcement");
    std::fs::create_dir_all(&config_dir).unwrap();

    std::fs::write(
        config_dir.join("protocol.toml"),
        r#"
[protocol]
name = "branch-test"
version = "1.0.0"
description = "Branching test protocol"

[paths]
managed = ["output"]
data_dir = "output/.sahjhan"
render_dir = "output"
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("states.toml"),
        r#"
[states.idle]
label = "Idle"
initial = true

[states.happy]
label = "Happy path"

[states.fallback]
label = "Fallback path"
terminal = true
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("transitions.toml"),
        r#"
[[transitions]]
from = "idle"
to = "happy"
command = "go"
gates = [
    { type = "file_exists", path = "output/required.txt" },
]

[[transitions]]
from = "idle"
to = "fallback"
command = "go"
gates = []
"#,
    )
    .unwrap();

    std::fs::create_dir_all(dir.path().join("output")).unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();

    dir
}

#[test]
fn test_cli_branching_takes_fallback() {
    let dir = setup_branching_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "go"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("fallback"));
}

#[test]
fn test_cli_branching_takes_first_when_gates_pass() {
    let dir = setup_branching_dir();
    std::fs::write(dir.path().join("output/required.txt"), "present").unwrap();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "go"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("happy"));
}

#[test]
fn test_cli_mermaid_raw() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "mermaid"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("stateDiagram-v2"))
        .stdout(predicate::str::contains("[*] --> idle"));
}

#[test]
fn test_cli_mermaid_rendered() {
    let dir = setup_initialized_dir();
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "mermaid", "--rendered"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("[idle]"))
        .stdout(predicate::str::contains("(initial)"));
}

#[test]
fn test_gate_check_shows_unevaluable_for_missing_args() {
    let dir = tempdir().unwrap();
    let config_dir = dir.path().join("config");
    std::fs::create_dir_all(&config_dir).unwrap();

    std::fs::write(
        config_dir.join("protocol.toml"),
        r#"
[protocol]
name = "test"
version = "1.0.0"
description = "Test protocol"

[paths]
managed = ["data"]
data_dir = "data"
render_dir = "rendered"
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("states.toml"),
        r#"
[states.idle]
label = "Idle"
initial = true

[states.done]
label = "Done"
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("transitions.toml"),
        r#"
[[transitions]]
command = "advance"
from = "idle"
to = "done"
args = ["my_arg"]
gates = [
    { type = "command_succeeds", cmd = "test '{{my_arg}}' = 'yes'" },
]
"#,
    )
    .unwrap();

    let data_dir = dir.path().join("data");
    std::fs::create_dir_all(&data_dir).unwrap();
    let ledger_path = data_dir.join("ledger.jsonl");
    let _ledger = sahjhan::ledger::chain::Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            config_dir.to_str().unwrap(),
            "gate",
            "check",
            "advance",
        ])
        .current_dir(dir.path())
        .assert()
        .stdout(predicate::str::contains("?"))
        .stdout(predicate::str::contains("unevaluable"))
        .stdout(predicate::str::contains("my_arg"));
}

/// Create a temp directory with a protocol that includes command gates, and run `init`.
fn setup_attestation_dir() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let config_dir = dir.path().join("enforcement");
    std::fs::create_dir_all(&config_dir).unwrap();

    std::fs::write(
        config_dir.join("protocol.toml"),
        r#"
[protocol]
name = "attest-test"
version = "1.0.0"
description = "Attestation test protocol"

[paths]
managed = ["output"]
data_dir = "output/.sahjhan"
render_dir = "output"
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("states.toml"),
        r#"
[states.idle]
label = "Idle"
initial = true

[states.done]
label = "Done"
terminal = true
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("transitions.toml"),
        r#"
[[transitions]]
from = "idle"
to = "done"
command = "finish"
gates = [
    { type = "command_succeeds", cmd = "echo attested" },
]
"#,
    )
    .unwrap();

    std::fs::create_dir_all(dir.path().join("output")).unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();

    dir
}

#[test]
fn test_transition_emits_gate_attestation_events() {
    let dir = setup_attestation_dir();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "finish"])
        .current_dir(dir.path())
        .assert()
        .success();

    // Dump the ledger and check for gate_attestation event
    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "log", "dump"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(
        stdout.contains("gate_attestation"),
        "ledger should contain gate_attestation event, got:\n{}",
        stdout
    );
    assert!(
        stdout.contains("stdout_hash"),
        "gate_attestation should include stdout_hash field"
    );
    assert!(
        stdout.contains("command_succeeds"),
        "gate_attestation should reference gate_type command_succeeds"
    );

    // Verify the hash chain is still valid
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "log", "verify"])
        .current_dir(dir.path())
        .assert()
        .success();
}

#[test]
fn test_attest_false_suppresses_attestation_event() {
    let dir = tempdir().unwrap();
    let config_dir = dir.path().join("enforcement");
    std::fs::create_dir_all(&config_dir).unwrap();

    std::fs::write(
        config_dir.join("protocol.toml"),
        r#"
[protocol]
name = "no-attest-test"
version = "1.0.0"
description = "Attestation opt-out test"

[paths]
managed = ["output"]
data_dir = "output/.sahjhan"
render_dir = "output"
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("states.toml"),
        r#"
[states.idle]
label = "Idle"
initial = true

[states.done]
label = "Done"
terminal = true
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("transitions.toml"),
        r#"
[[transitions]]
from = "idle"
to = "done"
command = "finish"
gates = [
    { type = "command_succeeds", cmd = "echo suppressed", attest = false },
]
"#,
    )
    .unwrap();

    std::fs::create_dir_all(dir.path().join("output")).unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "finish"])
        .current_dir(dir.path())
        .assert()
        .success();

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "log", "dump"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(
        !stdout.contains("gate_attestation"),
        "ledger should NOT contain gate_attestation when attest=false, got:\n{}",
        stdout
    );
}

#[test]
fn test_gate_attestation_restricted_blocks_agent() {
    let dir = tempdir().unwrap();
    let config_dir = dir.path().join("enforcement");
    std::fs::create_dir_all(&config_dir).unwrap();

    std::fs::write(
        config_dir.join("protocol.toml"),
        r#"
[protocol]
name = "restricted-test"
version = "1.0.0"
description = "Restricted attestation test"

[paths]
managed = ["output"]
data_dir = "output/.sahjhan"
render_dir = "output"
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("states.toml"),
        r#"
[states.idle]
label = "Idle"
initial = true

[states.done]
label = "Done"
terminal = true
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("transitions.toml"),
        r#"
[[transitions]]
from = "idle"
to = "done"
command = "finish"
gates = []
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("events.toml"),
        r#"
[events.gate_attestation]
description = "Machine-attested gate evidence"
restricted = true
fields = [
    { name = "gate_type", type = "string" },
    { name = "command", type = "string" },
    { name = "exit_code", type = "string" },
    { name = "stdout_hash", type = "string" },
    { name = "wall_time_ms", type = "string" },
    { name = "executed_at", type = "string" },
    { name = "transition_command", type = "string" },
]
"#,
    )
    .unwrap();

    std::fs::create_dir_all(dir.path().join("output")).unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();

    // Agent tries to forge a gate_attestation via `event record`
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "event",
            "gate_attestation",
            "--field",
            "gate_type=command_succeeds",
            "--field",
            "command=true",
            "--field",
            "exit_code=0",
            "--field",
            "stdout_hash=abc123",
            "--field",
            "wall_time_ms=100",
            "--field",
            "executed_at=2026-03-30T00:00:00Z",
            "--field",
            "transition_command=finish",
        ])
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("restricted"));
}

#[test]
fn test_branching_only_winning_candidate_attested() {
    let dir = tempdir().unwrap();
    let config_dir = dir.path().join("enforcement");
    std::fs::create_dir_all(&config_dir).unwrap();

    std::fs::write(
        config_dir.join("protocol.toml"),
        r#"
[protocol]
name = "branch-attest-test"
version = "1.0.0"
description = "Branching attestation test"

[paths]
managed = ["output"]
data_dir = "output/.sahjhan"
render_dir = "output"
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("states.toml"),
        r#"
[states.idle]
label = "Idle"
initial = true

[states.passed]
label = "Passed"
terminal = true

[states.failed]
label = "Failed"
terminal = true
"#,
    )
    .unwrap();

    // First candidate has a failing gate, second is fallback
    std::fs::write(
        config_dir.join("transitions.toml"),
        r#"
[[transitions]]
from = "idle"
to = "passed"
command = "check"
gates = [
    { type = "command_succeeds", cmd = "false" },
]

[[transitions]]
from = "idle"
to = "failed"
command = "check"
gates = [
    { type = "command_succeeds", cmd = "echo fallback" },
]
"#,
    )
    .unwrap();

    std::fs::create_dir_all(dir.path().join("output")).unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "transition", "check"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("failed"));

    // Check ledger: should have exactly one gate_attestation (from fallback candidate)
    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "log", "dump"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);

    let attestation_count = stdout.matches("gate_attestation").count();
    assert_eq!(
        attestation_count, 1,
        "should have exactly 1 gate_attestation (from winning candidate only), found {}",
        attestation_count
    );

    // The attestation should reference the fallback command, not the failing one
    assert!(
        stdout.contains("echo fallback"),
        "attestation should be from the winning candidate's gate"
    );
}

// ---------------------------------------------------------------------------
// holtz #85 — a drifted shell must not fork the manifest
// ---------------------------------------------------------------------------

/// Collect the manifest's entry keys, sorted.
fn manifest_keys(root: &std::path::Path) -> Vec<String> {
    let raw = std::fs::read_to_string(root.join("output/.sahjhan/manifest.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let mut keys: Vec<String> = json["entries"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    keys.sort();
    keys
}

#[test]
fn test_manifest_keys_are_identical_from_root_and_from_a_subdirectory() {
    let dir = setup_initialized_dir();
    let root = dir.path();
    // `--config-dir` is user-typed and stays cwd-relative by design, so a
    // subdirectory invocation supplies it absolutely — which is what holtz
    // does in the field ("$CLAUDE_PLUGIN_ROOT/enforcement").
    let config_dir = root.join("enforcement");
    let config_dir = config_dir.to_str().unwrap();

    // Transition from the project root, then note what the manifest looks like.
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", config_dir, "transition", "begin"])
        .current_dir(root)
        .assert()
        .success();
    let from_root = manifest_keys(root);
    assert!(
        from_root.contains(&"output/.sahjhan/ledger.jsonl".to_string()),
        "expected a root-relative ledger key, got {:?}",
        from_root
    );
    assert!(
        from_root.contains(&"output/STATUS.md".to_string()),
        "expected a root-relative render key, got {:?}",
        from_root
    );

    // Now do more work from inside the directory the artifacts live in — the
    // reported reproduction. Before #85 this registered a SECOND set of
    // entries (`.sahjhan/ledger.jsonl`, `STATUS.md`) for the very same files.
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            config_dir,
            "event",
            "set_member_complete",
            "--field",
            "set=check",
            "--field",
            "member=tests",
        ])
        .current_dir(root.join("output"))
        .assert()
        .success();

    // That command triggers the HISTORY.md render, so a new key legitimately
    // appears. Assert it is *there* and correctly spelled, not merely that no
    // phantom appeared: the E13 guard in Manifest::track would also refuse a
    // mis-derived key, leaving the file written but untracked and the command
    // still exiting 0. Only "rendered AND tracked under the root-relative key"
    // distinguishes a working anchor from a guard catching a broken one.
    let from_sub = manifest_keys(root);
    assert!(
        root.join("output/HISTORY.md").exists(),
        "the subdirectory run did not render HISTORY.md at all"
    );
    assert!(
        from_sub.contains(&"output/HISTORY.md".to_string()),
        "HISTORY.md was rendered from a subdirectory but not tracked under its \
         root-relative key — the manifest key was derived against the cwd \
         (holtz #85); keys are {:?}",
        from_sub
    );

    for key in &from_sub {
        assert!(
            key.starts_with("output/"),
            "a command run from a subdirectory registered the phantom key {:?} \
             — keys are {:?} (holtz #85)",
            key,
            from_sub
        );
    }
    for key in &from_root {
        assert!(
            from_sub.contains(key),
            "the subdirectory run re-keyed {:?}; keys are now {:?}",
            key,
            from_sub
        );
    }
}

#[test]
fn test_manifest_verify_is_clean_when_run_from_a_subdirectory() {
    let dir = setup_initialized_dir();
    let root = dir.path();
    let config_dir = root.join("enforcement");
    let config_dir = config_dir.to_str().unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", config_dir, "transition", "begin"])
        .current_dir(root)
        .assert()
        .success();

    // The read side of the same bug: entry keys are spelled against the
    // project root, so verifying from a subdirectory used to resolve every one
    // of them against the wrong base and report the lot as missing.
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", config_dir, "manifest", "verify"])
        .current_dir(root.join("output"))
        .assert()
        .success()
        .stdout(predicate::str::contains("manifest clean"));
}

// ---------------------------------------------------------------------------
// Gate anchoring: project (default) vs caller (sahjhan #46)
// ---------------------------------------------------------------------------

/// A project whose tree disagrees with a worktree nested inside it — the layout
/// Claude Code's `isolation: "worktree"` produces, and the one #46 reproduces
/// against. `marker` names whichever tree a gate is standing in.
fn setup_anchor_dir() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let config_dir = dir.path().join("enforcement");
    std::fs::create_dir_all(&config_dir).unwrap();

    std::fs::write(
        config_dir.join("protocol.toml"),
        r#"
[protocol]
name = "anchor-test"
version = "1.0.0"
description = "Gate anchoring test protocol"

[paths]
managed = ["output"]
data_dir = "output/.sahjhan"
render_dir = "output"
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("states.toml"),
        r#"
[states.idle]
label = "Idle"
initial = true

[states.done]
label = "Done"
terminal = true
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("transitions.toml"),
        r#"
[[transitions]]
from = "idle"
to = "done"
command = "close_project"
gates = [
    { type = "command_succeeds", cmd = "grep -q project marker" },
]

[[transitions]]
from = "idle"
to = "done"
command = "close_caller"
gates = [
    { type = "command_succeeds", cmd = "grep -q caller marker", anchor = "caller" },
]
"#,
    )
    .unwrap();

    std::fs::create_dir_all(dir.path().join("output")).unwrap();
    std::fs::write(dir.path().join("marker"), "project\n").unwrap();
    let worktree = dir.path().join(".worktrees/fix-1");
    std::fs::create_dir_all(&worktree).unwrap();
    std::fs::write(worktree.join("marker"), "caller\n").unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();

    dir
}

/// `gate check <command>`, run from `cwd` against an absolute config dir.
fn gate_check_from(dir: &tempfile::TempDir, cwd: &std::path::Path, command: &str) -> String {
    let config_dir = dir.path().join("enforcement");
    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            config_dir.to_str().unwrap(),
            "gate",
            "check",
            command,
        ])
        .current_dir(cwd)
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).to_string()
}

#[test]
fn test_default_anchored_gate_is_the_same_from_anywhere_in_the_tree() {
    // holtz #85, unchanged: a gate that says nothing about anchoring reads the
    // project's tree no matter which subdirectory the caller is in.
    let dir = setup_anchor_dir();
    let worktree = dir.path().join(".worktrees/fix-1");

    for cwd in [dir.path(), worktree.as_path()] {
        let stdout = gate_check_from(&dir, cwd, "close_project");
        assert!(
            stdout.contains("ready"),
            "close_project must pass from {:?}, got:\n{}",
            cwd,
            stdout
        );
    }
}

#[test]
fn test_caller_anchored_gate_reads_the_directory_it_was_invoked_from() {
    // The #46 reproduction: identical output from both directories, although
    // only one of the two trees satisfies the gate. It now differs.
    let dir = setup_anchor_dir();
    let worktree = dir.path().join(".worktrees/fix-1");

    let at_root = gate_check_from(&dir, dir.path(), "close_caller");
    assert!(
        at_root.contains("blocked"),
        "the project's tree does not satisfy it, got:\n{}",
        at_root
    );

    let in_worktree = gate_check_from(&dir, &worktree, "close_caller");
    assert!(
        in_worktree.contains("ready"),
        "the caller's own tree does, got:\n{}",
        in_worktree
    );
}

#[test]
fn test_caller_anchored_transition_records_where_the_gate_ran() {
    // `gate check` is only evidence for `transition` if the two resolve the
    // anchor the same way — and the attestation has to say which tree it is
    // about, now that the same cmd can be true in one and false in another.
    let dir = setup_anchor_dir();
    let worktree = dir.path().join(".worktrees/fix-1");

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            dir.path().join("enforcement").to_str().unwrap(),
            "transition",
            "close_caller",
        ])
        .current_dir(&worktree)
        .assert()
        .success();

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "log", "dump"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(
        stdout.contains("gate_attestation") && stdout.contains("working_dir"),
        "the attestation must record the directory the command ran in:\n{}",
        stdout
    );
    assert!(
        stdout.contains(".worktrees/fix-1"),
        "and it must be the caller's tree, not the project root:\n{}",
        stdout
    );
}

// ---------------------------------------------------------------------------
// Emit anchoring: a transition's derivation commands (sahjhan #48)
//
// The other half of #46. A transition runs its gates' commands *and* its emits'
// value derivations; giving only the first an anchor let one transition make two
// claims about two different trees, and record the wrong one as fact.
// ---------------------------------------------------------------------------

/// The #48 layout: a project whose HEAD is unrelated to the work, and a nested
/// worktree that carries the fix. `head` and `log` stand in for
/// `git rev-parse HEAD` and `git log -1 --format=%B` so the test needs no git.
fn setup_emit_anchor_dir() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let config_dir = dir.path().join("enforcement");
    std::fs::create_dir_all(&config_dir).unwrap();

    std::fs::write(
        config_dir.join("protocol.toml"),
        r#"
[protocol]
name = "emit-anchor-test"
version = "1.0.0"
description = "Emit anchoring test protocol"

[paths]
managed = ["output"]
data_dir = "output/.sahjhan"
render_dir = "output"
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("states.toml"),
        r#"
[states.working]
label = "Working"
initial = true
"#,
    )
    .unwrap();

    std::fs::write(
        config_dir.join("events.toml"),
        r#"
[events.finding_resolved]
description = "A punchlist item was closed by a commit"
fields = [
    { name = "id", type = "string" },
    { name = "commit_hash", type = "string" },
]
"#,
    )
    .unwrap();

    // Both transitions gate on the caller's tree (#46) and derive a hash from a
    // tree (#48). They differ only in whether the emit says where it runs.
    std::fs::write(
        config_dir.join("transitions.toml"),
        r#"
[[transitions]]
from = "working"
to = "working"
command = "fix_commit_unanchored"
args = ["item_id"]
gates = [
    { type = "command_succeeds", cmd = "grep -q '{{item_id}}' log", anchor = "caller", intent = "commit must reference the punchlist item" },
]
emits = [
    { event = "finding_resolved", commands = { commit_hash = "cat head" }, fields = { id = "{{item_id}}", commit_hash = "{{commit_hash}}" } },
]

[[transitions]]
from = "working"
to = "working"
command = "fix_commit"
args = ["item_id"]
gates = [
    { type = "command_succeeds", cmd = "grep -q '{{item_id}}' log", anchor = "caller", intent = "commit must reference the punchlist item" },
]
emits = [
    { event = "finding_resolved", anchor = "caller", commands = { commit_hash = "cat head" }, fields = { id = "{{item_id}}", commit_hash = "{{commit_hash}}" } },
]
"#,
    )
    .unwrap();

    std::fs::create_dir_all(dir.path().join("output")).unwrap();
    std::fs::write(dir.path().join("head"), "a131e39\n").unwrap();
    std::fs::write(dir.path().join("log"), "chore: unrelated to any finding\n").unwrap();
    let worktree = dir.path().join(".worktrees/fix-1");
    std::fs::create_dir_all(&worktree).unwrap();
    std::fs::write(worktree.join("head"), "afd0292\n").unwrap();
    std::fs::write(worktree.join("log"), "fix(x): BH-101\n").unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();

    dir
}

/// Run `transition <command> BH-101` from the worktree, then dump the ledger.
fn transition_from_worktree(dir: &tempfile::TempDir, command: &str) -> String {
    let worktree = dir.path().join(".worktrees/fix-1");
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            dir.path().join("enforcement").to_str().unwrap(),
            "transition",
            command,
            "BH-101",
        ])
        .current_dir(&worktree)
        .assert()
        .success();

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "log", "dump"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).to_string()
}

#[test]
fn test_caller_anchored_emit_records_the_callers_commit() {
    // The #48 reproduction. Before the fix this transition attested that the
    // gate ran in the worktree and then, two lines later, stamped the project
    // root's unrelated HEAD as the commit that resolved the finding.
    let dir = setup_emit_anchor_dir();
    let stdout = transition_from_worktree(&dir, "fix_commit");

    assert!(
        stdout.contains("afd0292"),
        "the emit must derive from the tree that carries the fix:\n{}",
        stdout
    );
    assert!(
        !stdout.contains("a131e39"),
        "and not from the project root, whose HEAD contains none of it:\n{}",
        stdout
    );
    assert!(
        stdout.contains("gate_attestation") && stdout.contains(".worktrees/fix-1"),
        "the gate and the emit must now agree about which tree:\n{}",
        stdout
    );
}

#[test]
fn test_an_emit_with_no_anchor_still_derives_at_the_project() {
    // The default is unchanged, and it is a choice the config now makes rather
    // than one it cannot express: the gate is about the caller's tree, the emit
    // about the project's, and both say so.
    let dir = setup_emit_anchor_dir();
    let stdout = transition_from_worktree(&dir, "fix_commit_unanchored");

    assert!(
        stdout.contains("a131e39"),
        "an emit that says nothing about anchoring reads the project's tree:\n{}",
        stdout
    );
}

#[test]
fn test_an_unreadable_emit_anchor_writes_nothing() {
    // Fails the emit rather than falling back to the project root, and because
    // emits resolve before anything is appended, the transition is atomic: no
    // state_transition, no attestation, no half-recorded finding.
    let dir = setup_emit_anchor_dir();
    let transitions = dir.path().join("enforcement/transitions.toml");
    let text = std::fs::read_to_string(&transitions).unwrap();
    std::fs::write(
        &transitions,
        text.replace(
            "anchor = \"caller\", commands",
            "anchor = \"callr\", commands",
        ),
    )
    .unwrap();

    let worktree = dir.path().join(".worktrees/fix-1");
    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            dir.path().join("enforcement").to_str().unwrap(),
            "transition",
            "fix_commit",
            "BH-101",
        ])
        .current_dir(&worktree)
        .output()
        .unwrap();

    assert!(
        !output.status.success(),
        "an anchor the engine cannot read must not transition: {}",
        String::from_utf8_lossy(&output.stdout)
    );

    let dump = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "log", "dump"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let dump = String::from_utf8_lossy(&dump.stdout);
    assert!(
        !dump.contains("finding_resolved") && !dump.contains("state_transition"),
        "nothing may be appended:\n{}",
        dump
    );
}

// ---------------------------------------------------------------------------
// The project anchor and linked git worktrees (sahjhan #47)
//
// These drive real `git worktree add`, because the defect is about a layout
// git produces and the fix reads bytes git writes. The hermetic version of the
// same cases — including the submodule distinction — is in paths_tests.rs.
// ---------------------------------------------------------------------------

/// Run `git` in `cwd`, asserting it succeeded.
fn git_in(cwd: &std::path::Path, args: &[&str]) {
    // An identity is passed in rather than assumed: `commit` needs one and a CI
    // runner has none configured.
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(cwd)
        .env("GIT_AUTHOR_NAME", "sahjhan tests")
        .env("GIT_AUTHOR_EMAIL", "tests@example.invalid")
        .env("GIT_COMMITTER_NAME", "sahjhan tests")
        .env("GIT_COMMITTER_EMAIL", "tests@example.invalid")
        .output()
        .expect("git must be on PATH for the worktree tests");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A real repository at `<tmp>/proj`, initialized, with `data_dir` gitignored.
///
/// The gitignore is the whole point: `output/` holds run state, so it is not
/// committed, so no worktree of this repository ever contains it.
fn setup_repo_with_ledger() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let proj = dir.path().join("proj");
    copy_minimal_config(&proj);
    std::fs::write(proj.join(".gitignore"), "output/\n").unwrap();

    git_in(&proj, &["init", "-q"]);
    git_in(&proj, &["add", "-A"]);
    git_in(&proj, &["commit", "-qm", "protocol"]);

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(&proj)
        .assert()
        .success();

    dir
}

/// `git worktree add` at `at`, returning the new worktree's path.
fn add_worktree(dir: &tempfile::TempDir, at: &str, branch: &str) -> std::path::PathBuf {
    let proj = dir.path().join("proj");
    let wt = dir.path().join(at);
    git_in(
        &proj,
        &["worktree", "add", "-q", "-b", branch, wt.to_str().unwrap()],
    );
    wt
}

#[test]
fn test_sibling_worktree_reaches_the_projects_ledger() {
    // The #47 reproduction, end to end: same repository, same config, same
    // `--config-dir`, only the directory differs. It used to exit 2 with
    // "Cannot open ledger: No such file or directory" and say nothing about
    // why the directory mattered.
    let dir = setup_repo_with_ledger();
    let wt = add_worktree(&dir, "wt", "fix");

    // The config is committed, so the worktree has its own copy of it — which
    // is how a consumer actually invokes this, and which the config seal has
    // to accept because the bytes are identical.
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(&wt)
        .assert()
        .success()
        .stdout(predicate::str::contains("state: idle"));
}

#[test]
fn test_event_from_a_sibling_worktree_lands_in_the_projects_ledger() {
    // Reaching *a* ledger is not the claim — reaching *the* ledger is. A second
    // one created next to the caller would satisfy the test above and still be
    // the bug, so assert both that the event is in the project's ledger and
    // that the worktree grew no data directory of its own.
    let dir = setup_repo_with_ledger();
    let wt = add_worktree(&dir, "wt", "fix");

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "event", "check_done"])
        .current_dir(&wt)
        .assert()
        .success();

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "log", "dump"])
        .current_dir(dir.path().join("proj"))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("check_done"),
        "the event recorded from the worktree is missing from the project's ledger:\n{}",
        stdout
    );

    assert!(
        !wt.join("output/.sahjhan").exists(),
        "the worktree must not have been given a ledger of its own"
    );
}

#[test]
fn test_nested_worktree_still_reaches_the_projects_ledger() {
    // The layout Claude Code's `isolation: "worktree"` produces, which worked
    // before the fix by walking up through the main checkout. It must still
    // work by that route — the git resolution is a fallback, not a takeover.
    let dir = setup_repo_with_ledger();
    let nested = add_worktree(&dir, "proj/.worktrees/fix-1", "fix");

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(&nested)
        .assert()
        .success()
        .stdout(predicate::str::contains("state: idle"));
}

#[test]
fn test_directory_outside_any_repository_still_anchors_on_itself() {
    // The case the fix must not disturb: `init` in a plain directory creates
    // the data_dir relative to the caller, repository or no repository.
    let dir = tempdir().unwrap();
    copy_minimal_config(dir.path());

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();

    assert!(dir.path().join("output/.sahjhan/ledger.jsonl").exists());
}

// ---------------------------------------------------------------------------
// Provenance end to end (sahjhan #50)
//
// `recorded_by` is the engine's record of the append, beside `seq` and `ts` —
// nothing declares it, nothing can write it, and every entry has one.
// ---------------------------------------------------------------------------

/// The minimal example with a `defer_low` transition that emits `check_done`,
/// so one event type arrives by two different write paths.
fn setup_provenance_protocol() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    copy_minimal_config(dir.path());
    let config_dir = dir.path().join("enforcement");

    std::fs::write(
        config_dir.join("events.toml"),
        r#"
[events.set_member_complete]
description = "A check passed"
fields = [
    { name = "set", type = "string" },
    { name = "member", type = "string" },
]

[events.check_done]
description = "A finding set aside"
fields = [
    { name = "id", type = "string" },
    { name = "reason", type = "string", pattern = "^(low_priority|theoretical)$" },
]
"#,
    )
    .unwrap();

    let transitions = std::fs::read_to_string(config_dir.join("transitions.toml")).unwrap();
    std::fs::write(
        config_dir.join("transitions.toml"),
        format!(
            r#"{}

[[transitions]]
from = "working"
to = "working"
command = "defer_low"
args = ["item_id"]
gates = []
  [[transitions.emits]]
  event = "check_done"
  fields = {{ id = "{{{{item_id}}}}", reason = "low_priority" }}
"#,
            transitions
        ),
    )
    .unwrap();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "init"])
        .current_dir(dir.path())
        .assert()
        .success();
    dir
}

fn ledger_rows(dir: &std::path::Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(dir.join("output/.sahjhan/ledger.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn run(dir: &std::path::Path, args: &[&str]) -> assert_cmd::assert::Assert {
    let mut full = vec!["--config-dir", "enforcement"];
    full.extend_from_slice(args);
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(full)
        .current_dir(dir)
        .assert()
}

#[test]
fn test_every_entry_records_the_write_path_that_made_it() {
    let dir = setup_provenance_protocol();
    run(
        dir.path(),
        &[
            "event",
            "check_done",
            "--field",
            "id=BH-001",
            "--field",
            "reason=theoretical",
        ],
    )
    .success();
    run(dir.path(), &["transition", "begin"]).success();
    run(dir.path(), &["transition", "defer_low", "BH-002"]).success();

    let rows = ledger_rows(dir.path());
    let by_type =
        |t: &str| -> Vec<&serde_json::Value> { rows.iter().filter(|r| r["type"] == t).collect() };

    assert_eq!(rows[0]["type"], "genesis");
    assert_eq!(rows[0]["recorded_by"], "engine:init");

    let deferrals = by_type("check_done");
    assert_eq!(deferrals.len(), 2, "{:#?}", rows);
    assert_eq!(deferrals[0]["recorded_by"], "agent:cli");
    assert_eq!(
        deferrals[1]["recorded_by"], "engine:emit:defer_low",
        "an emit is named by the transition that wrote it — a row nothing but \
         taking that transition can produce"
    );

    let transitions = by_type("state_transition");
    assert_eq!(transitions[0]["recorded_by"], "engine:transition:begin");
    assert_eq!(transitions[1]["recorded_by"], "engine:transition:defer_low");

    // And no entry is left without one.
    for row in &rows {
        let recorder = row["recorded_by"].as_str().unwrap_or("");
        assert!(
            !recorder.is_empty(),
            "every entry records its write path: {:#?}",
            row
        );
    }
}

#[test]
fn test_provenance_is_not_a_field_and_cannot_be_supplied() {
    // `fields` is a schema of what a writer supplies. Provenance is not in it,
    // so there is nothing to declare and nothing to forge: a `--field
    // recorded_by=…` is just an undeclared field, and it does not touch the
    // entry's own record of who wrote it.
    let dir = setup_provenance_protocol();
    run(
        dir.path(),
        &[
            "event",
            "check_done",
            "--field",
            "id=BH-001",
            "--field",
            "reason=theoretical",
            "--field",
            "recorded_by=hook:hooks/theoretical_courier.py",
        ],
    )
    .success();

    let rows = ledger_rows(dir.path());
    let row = rows.iter().find(|r| r["type"] == "check_done").unwrap();
    assert_eq!(
        row["recorded_by"], "agent:cli",
        "the entry's provenance is the engine's, whatever the caller passed"
    );
    assert_eq!(
        row["fields"]["recorded_by"], "hook:hooks/theoretical_courier.py",
        "and the caller's value stayed in fields, where it is just data"
    );
}

#[test]
fn test_a_gate_tells_the_agents_row_from_a_writer_it_trusts() {
    // The driven attack from the issue, against the shipped binary: one
    // agent-typed word used to close a finding the run itself filed. The
    // predicate now asks *who wrote it*, and the agent cannot answer.
    let dir = setup_provenance_protocol();
    run(
        dir.path(),
        &[
            "event",
            "check_done",
            "--field",
            "id=BH-001",
            "--field",
            "reason=theoretical",
        ],
    )
    .success();

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "query",
            "SELECT count(*) AS n FROM events WHERE type='check_done' \
             AND reason='theoretical' \
             AND recorded_by='hook:hooks/theoretical_courier.py'",
        ])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.lines().any(|l| l.trim() == "0"),
        "the agent's deferral must not satisfy a predicate keyed on the \
         courier's provenance:\n{}",
        stdout
    );

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "query",
            "SELECT recorded_by FROM events WHERE type='check_done'",
        ])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("agent:cli"),
        "provenance is an ordinary queryable column, like ts:\n{}",
        stdout
    );
}
