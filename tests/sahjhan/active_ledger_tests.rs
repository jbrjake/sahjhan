// tests/sahjhan/active_ledger_tests.rs
//
// Tests for the active-ledger marker feature (#25).

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::tempdir;

/// Create a temp directory with the minimal example config and run `init`.
fn setup_initialized_dir() -> tempfile::TempDir {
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

/// Create a second named ledger via direct creation.
fn create_named_ledger(dir: &std::path::Path, name: &str) {
    let data_dir = dir.join("output/.sahjhan");
    let ledger_path = data_dir.join(format!("{}.jsonl", name));
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "create",
            "--name",
            name,
            "--path",
            ledger_path.to_str().unwrap(),
        ])
        .current_dir(dir)
        .assert()
        .success();
}

// ---------------------------------------------------------------------------
// ledger activate
// ---------------------------------------------------------------------------

#[test]
fn test_activate_valid_ledger() {
    let dir = setup_initialized_dir();
    create_named_ledger(dir.path(), "run-1");

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "activate", "run-1"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Activated ledger: run-1"));

    // Verify the marker file was written
    let marker = dir.path().join("output/.sahjhan/active-ledger");
    assert!(marker.exists());
    let content = std::fs::read_to_string(&marker).unwrap();
    assert_eq!(content.trim(), "run-1");
}

#[test]
fn test_activate_unregistered_ledger_fails() {
    let dir = setup_initialized_dir();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "activate",
            "nonexistent",
        ])
        .current_dir(dir.path())
        .assert()
        .failure();

    // Marker should NOT have been written
    let marker = dir.path().join("output/.sahjhan/active-ledger");
    assert!(!marker.exists());
}

#[test]
fn test_activate_json_output() {
    let dir = setup_initialized_dir();
    create_named_ledger(dir.path(), "run-1");

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "--json",
            "ledger",
            "activate",
            "run-1",
        ])
        .current_dir(dir.path())
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["ok"], true);
    assert_eq!(v["data"]["activated"], "run-1");
}

// ---------------------------------------------------------------------------
// ledger deactivate
// ---------------------------------------------------------------------------

#[test]
fn test_deactivate_removes_marker() {
    let dir = setup_initialized_dir();
    create_named_ledger(dir.path(), "run-1");

    // Activate first
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "activate", "run-1"])
        .current_dir(dir.path())
        .assert()
        .success();

    let marker = dir.path().join("output/.sahjhan/active-ledger");
    assert!(marker.exists());

    // Now deactivate
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "deactivate"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Deactivated active ledger"));

    assert!(!marker.exists());
}

#[test]
fn test_deactivate_noop_when_no_marker() {
    let dir = setup_initialized_dir();

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "deactivate"])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("No active ledger to deactivate"));
}

#[test]
fn test_deactivate_json_output() {
    let dir = setup_initialized_dir();
    create_named_ledger(dir.path(), "run-1");

    // Activate then deactivate
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "activate", "run-1"])
        .current_dir(dir.path())
        .assert()
        .success();

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "--json",
            "ledger",
            "deactivate",
        ])
        .current_dir(dir.path())
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["ok"], true);
    assert_eq!(v["data"]["deactivated"], true);

    // Deactivate again — should report false
    let output2 = Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "--json",
            "ledger",
            "deactivate",
        ])
        .current_dir(dir.path())
        .output()
        .unwrap();

    let stdout2 = String::from_utf8(output2.stdout).unwrap();
    let v2: serde_json::Value = serde_json::from_str(&stdout2).unwrap();
    assert_eq!(v2["data"]["deactivated"], false);
}

// ---------------------------------------------------------------------------
// ledger create --activate
// ---------------------------------------------------------------------------

#[test]
fn test_create_with_activate_flag() {
    let dir = setup_initialized_dir();
    let data_dir = dir.path().join("output/.sahjhan");
    let ledger_path = data_dir.join("run-5.jsonl");

    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "create",
            "--name",
            "run-5",
            "--path",
            ledger_path.to_str().unwrap(),
            "--activate",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("created: run-5"))
        .stdout(predicate::str::contains("Activated ledger: run-5"));

    // Verify the marker file was written
    let marker = data_dir.join("active-ledger");
    assert!(marker.exists());
    let content = std::fs::read_to_string(&marker).unwrap();
    assert_eq!(content.trim(), "run-5");
}

// ---------------------------------------------------------------------------
// Resolution priority
// ---------------------------------------------------------------------------

#[test]
fn test_explicit_ledger_flag_beats_active_marker() {
    let dir = setup_initialized_dir();
    create_named_ledger(dir.path(), "run-1");

    // Activate run-1
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "activate", "run-1"])
        .current_dir(dir.path())
        .assert()
        .success();

    // Record an event to the default ledger explicitly
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "--ledger",
            "default",
            "event",
            "note",
            "--field",
            "message=explicit-target",
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    // Verify status with --ledger default shows explicit source
    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "--json",
            "--ledger",
            "default",
            "status",
        ])
        .current_dir(dir.path())
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["data"]["ledger_source"], "explicit --ledger flag");
    assert_eq!(v["data"]["ledger_name"], "default");
}

#[test]
fn test_active_marker_used_when_no_explicit_flag() {
    let dir = setup_initialized_dir();
    create_named_ledger(dir.path(), "run-1");

    // Activate run-1
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "activate", "run-1"])
        .current_dir(dir.path())
        .assert()
        .success();

    // Status without --ledger should show active-ledger marker
    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "--json", "status"])
        .current_dir(dir.path())
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["data"]["ledger_source"], "active-ledger marker");
    assert_eq!(v["data"]["ledger_name"], "run-1");
}

#[test]
fn test_no_marker_falls_back_to_default() {
    let dir = setup_initialized_dir();

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "--json", "status"])
        .current_dir(dir.path())
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["data"]["ledger_source"], "no active-ledger marker");
    assert_eq!(v["data"]["ledger_name"], "default");
}

// ---------------------------------------------------------------------------
// Stale marker
// ---------------------------------------------------------------------------

#[test]
fn test_stale_marker_warns_and_falls_back() {
    let dir = setup_initialized_dir();

    // Write a marker pointing to a non-existent ledger
    let marker = dir.path().join("output/.sahjhan/active-ledger");
    std::fs::write(&marker, "deleted-ledger\n").unwrap();

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .output()
        .unwrap();

    // Should succeed (fell back to default)
    assert!(output.status.success());

    // Should have warned on stderr
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("active-ledger 'deleted-ledger' is not registered"),
        "stderr was: {}",
        stderr
    );

    // Status text should show default
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Ledger: default"), "stdout was: {}", stdout);
}

// ---------------------------------------------------------------------------
// reset clears marker (requires daemon for proof — #26)
// ---------------------------------------------------------------------------

/// Spawn the daemon as a background process.
fn start_daemon(dir: &std::path::Path) -> std::process::Child {
    std::process::Command::new(env!("CARGO_BIN_EXE_sahjhan"))
        .args(["--config-dir", "enforcement", "daemon", "start"])
        .current_dir(dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("failed to start daemon")
}

/// Block until the daemon socket file appears (up to 5 seconds).
fn wait_for_socket(dir: &std::path::Path) {
    let socket_path = dir.join("output/.sahjhan/daemon.sock");
    for _ in 0..50 {
        if socket_path.exists() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("Daemon socket did not appear at {:?}", socket_path);
}

/// Kill the daemon and reap the child process.
fn stop_daemon(child: &mut std::process::Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Setup dir for daemon-backed reset tests. No trusted-callers.toml —
/// caller auth unconfigured; the daemon accepts test connections (a present
/// manifest is enforced; an empty one denies).
fn setup_dir_for_reset() -> tempfile::TempDir {
    setup_initialized_dir()
}

#[test]
#[ignore]
fn test_reset_removes_active_ledger_marker() {
    let dir = setup_dir_for_reset();
    create_named_ledger(dir.path(), "run-1");

    // Activate
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "activate", "run-1"])
        .current_dir(dir.path())
        .assert()
        .success();

    let marker = dir.path().join("output/.sahjhan/active-ledger");
    assert!(marker.exists());

    // Start daemon for proof
    let mut daemon = start_daemon(dir.path());
    wait_for_socket(dir.path());

    // Get proof from daemon
    let sign_output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "sign",
            "--event-type",
            "reset",
        ])
        .current_dir(dir.path())
        .output()
        .expect("sign command failed");
    assert!(sign_output.status.success(), "sign should succeed");
    let proof = String::from_utf8_lossy(&sign_output.stdout)
        .trim()
        .to_string();

    // Run actual reset with proof
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "reset",
            "--confirm",
            "--proof",
            &proof,
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    // Marker should be gone
    assert!(
        !marker.exists(),
        "active-ledger marker should be removed by reset"
    );

    stop_daemon(&mut daemon);
}

// ---------------------------------------------------------------------------
// Status display
// ---------------------------------------------------------------------------

#[test]
fn test_status_text_shows_ledger_source() {
    let dir = setup_initialized_dir();

    // Without marker
    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Ledger: default (no active-ledger marker)"),
        "stdout was: {}",
        stdout
    );

    // With marker
    create_named_ledger(dir.path(), "run-1");
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "activate", "run-1"])
        .current_dir(dir.path())
        .assert()
        .success();

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Ledger: run-1 (active-ledger marker)"),
        "stdout was: {}",
        stdout
    );
}

#[test]
fn test_status_names_the_ledger_it_opened_when_both_flags_are_given() {
    // `--ledger-path` wins the resolution; the status line must say so rather
    // than naming the `--ledger` entry it never opened.
    let dir = setup_initialized_dir();
    create_named_ledger(dir.path(), "run-1");

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "--ledger",
            "run-1",
            "--ledger-path",
            "output/.sahjhan/ledger.jsonl",
            "status",
        ])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Ledger: output/.sahjhan/ledger.jsonl (explicit --ledger-path flag)"),
        "stdout was: {}",
        stdout
    );
}

#[test]
fn test_status_names_the_registry_default_by_its_own_name() {
    // A registry with no `default` entry — every ledger made with `ledger
    // create` — still resolves to its first entry; status names that entry.
    let dir = setup_run_template_dir();
    std::fs::remove_file(dir.path().join("output/.sahjhan/ledgers.toml")).unwrap();
    sahjhan(dir.path(), &["ledger", "create", "--from", "run", "7"]);

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "status"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Ledger: run-7 (no active-ledger marker)"),
        "stdout was: {}",
        stdout
    );
}

// ---------------------------------------------------------------------------
// Events land in active ledger
// ---------------------------------------------------------------------------

#[test]
fn test_events_land_in_active_ledger() {
    let dir = setup_initialized_dir();
    create_named_ledger(dir.path(), "run-1");

    // Activate run-1
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "activate", "run-1"])
        .current_dir(dir.path())
        .assert()
        .success();

    // Record an event (no --ledger flag — should use active marker)
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "event",
            "note",
            "--field",
            "message=active-test",
        ])
        .current_dir(dir.path())
        .assert()
        .success();

    // Verify event is in run-1 by querying that ledger
    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "--ledger",
            "run-1",
            "log",
            "tail",
            "1",
        ])
        .current_dir(dir.path())
        .output()
        .unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("note") && stdout.contains("active-test"),
        "Event should be in run-1 ledger. stdout: {}",
        stdout
    );
}

// ---------------------------------------------------------------------------
// Activate overwrites prior marker
// ---------------------------------------------------------------------------

#[test]
fn test_activate_overwrites_prior_marker() {
    let dir = setup_initialized_dir();
    create_named_ledger(dir.path(), "run-1");
    create_named_ledger(dir.path(), "run-2");

    // Activate run-1
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "activate", "run-1"])
        .current_dir(dir.path())
        .assert()
        .success();

    let marker = dir.path().join("output/.sahjhan/active-ledger");
    assert_eq!(std::fs::read_to_string(&marker).unwrap().trim(), "run-1");

    // Activate run-2 — overwrites
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "activate", "run-2"])
        .current_dir(dir.path())
        .assert()
        .success();

    assert_eq!(std::fs::read_to_string(&marker).unwrap().trim(), "run-2");
}

// ---------------------------------------------------------------------------
// ledger checkpoint defaults to active ledger (#28)
// ---------------------------------------------------------------------------

#[test]
fn test_checkpoint_defaults_to_active_ledger() {
    let dir = setup_initialized_dir();
    create_named_ledger(dir.path(), "run-1");

    // Activate run-1
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "ledger", "activate", "run-1"])
        .current_dir(dir.path())
        .assert()
        .success();

    // Checkpoint without --name should use active ledger
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "checkpoint",
            "--snapshot",
            "pre-clear",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("checkpoint: seq"));
}

#[test]
fn test_checkpoint_explicit_name_still_works() {
    let dir = setup_initialized_dir();
    create_named_ledger(dir.path(), "run-1");

    // Checkpoint with explicit --name (no active ledger needed)
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "checkpoint",
            "--name",
            "run-1",
            "--snapshot",
            "manual",
        ])
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("checkpoint: seq"));
}

#[test]
fn test_checkpoint_no_name_no_active_ledger_fails() {
    let dir = setup_initialized_dir();

    // No --name and no active ledger — should fail
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args([
            "--config-dir",
            "enforcement",
            "ledger",
            "checkpoint",
            "--snapshot",
            "pre-clear",
        ])
        .current_dir(dir.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "no --name provided and no active ledger set",
        ));
}

// ---------------------------------------------------------------------------
// Renders see the ledger the marker resolved (holtz#ho-whmfx2g)
//
// A run ledger is created from a template and activated, and every later
// command reaches it through the marker — no `--ledger`. That is holtz's whole
// flow. Each render path must then know which registry entry it rendered from,
// so `template_instance_id` and `template_name` reach the template.
// ---------------------------------------------------------------------------

const RUN_TEMPLATE: &str = "Run: {{ template_instance_id | default(value=\"?\") }}\n\
                            Template: {{ template_name | default(value=\"?\") }}\n";

/// The run a render names, beside how many findings the ledger it rendered
/// holds — so a test can tell whether the name and the events agree.
const RUN_EVENTS_TEMPLATE: &str = "Run: {{ template_instance_id | default(value=\"?\") }}\n\
    Findings: {{ events | where_eq(attribute=\"event_type\", value=\"finding\") | length }}\n";

/// A project whose run ledgers come from `[ledgers.run]`, with one
/// `on_transition` render and one `on_event` render, both printing the run.
fn setup_run_template_dir() -> tempfile::TempDir {
    setup_run_template_dir_with("")
}

/// `setup_run_template_dir`, with `extra_renders` appended to renders.toml.
/// They may use `templates/run.md.tera` ([`RUN_EVENTS_TEMPLATE`]).
fn setup_run_template_dir_with(extra_renders: &str) -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let config_dir = dir.path().join("enforcement");
    std::fs::create_dir_all(config_dir.join("templates")).unwrap();
    std::fs::write(
        config_dir.join("protocol.toml"),
        r#"
[protocol]
name = "runs"
version = "1.0.0"
description = "Run ledgers from a template"

[paths]
managed = ["output"]
data_dir = "output/.sahjhan"
render_dir = "output"

[ledgers.run]
description = "Per-run ledger"
path_template = "output/runs/{template.instance_id}/ledger.jsonl"
"#,
    )
    .unwrap();
    std::fs::write(
        config_dir.join("states.toml"),
        r#"
[states.idle]
label = "Idle"
initial = true

[states.running]
label = "Running"
"#,
    )
    .unwrap();
    std::fs::write(
        config_dir.join("transitions.toml"),
        r#"
[[transitions]]
from = "idle"
to = "running"
command = "run_start"
gates = []
"#,
    )
    .unwrap();
    std::fs::write(
        config_dir.join("events.toml"),
        r#"
[events.finding]
description = "A finding"
fields = [{ name = "id", type = "string" }]
"#,
    )
    .unwrap();
    std::fs::write(
        config_dir.join("renders.toml"),
        format!(
            r#"
[[renders]]
target = "STATUS.md"
template = "templates/status.md.tera"
trigger = "on_transition"

[[renders]]
target = "FINDINGS.md"
template = "templates/findings.md.tera"
trigger = "on_event"
event_types = ["finding"]
{extra_renders}"#
        ),
    )
    .unwrap();
    for name in ["status.md.tera", "findings.md.tera"] {
        std::fs::write(config_dir.join("templates").join(name), RUN_TEMPLATE).unwrap();
    }
    std::fs::write(
        config_dir.join("templates/run.md.tera"),
        RUN_EVENTS_TEMPLATE,
    )
    .unwrap();
    std::fs::create_dir_all(dir.path().join("output")).unwrap();

    sahjhan(dir.path(), &["init"]);
    dir
}

/// Run sahjhan in `dir` against `enforcement/`, asserting success.
fn sahjhan(dir: &std::path::Path, args: &[&str]) {
    Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement"])
        .args(args)
        .current_dir(dir)
        .assert()
        .success();
}

fn rendered(dir: &std::path::Path, target: &str) -> String {
    std::fs::read_to_string(dir.join("output").join(target)).unwrap()
}

#[test]
fn on_transition_render_names_the_ledger_the_marker_resolved() {
    let dir = setup_run_template_dir();
    sahjhan(
        dir.path(),
        &["ledger", "create", "--from", "run", "1", "--activate"],
    );

    sahjhan(dir.path(), &["transition", "run_start"]);

    assert_eq!(rendered(dir.path(), "STATUS.md"), "Run: 1\nTemplate: run\n");
}

#[test]
fn on_event_render_names_the_ledger_the_marker_resolved() {
    let dir = setup_run_template_dir();
    sahjhan(
        dir.path(),
        &["ledger", "create", "--from", "run", "1", "--activate"],
    );

    sahjhan(dir.path(), &["event", "finding", "--field", "id=F1"]);

    assert_eq!(
        rendered(dir.path(), "FINDINGS.md"),
        "Run: 1\nTemplate: run\n"
    );
}

#[test]
fn sahjhan_render_names_the_ledger_the_marker_resolved() {
    let dir = setup_run_template_dir();
    sahjhan(
        dir.path(),
        &["ledger", "create", "--from", "run", "1", "--activate"],
    );
    sahjhan(dir.path(), &["event", "finding", "--field", "id=F1"]);
    std::fs::remove_file(dir.path().join("output/FINDINGS.md")).unwrap();

    sahjhan(dir.path(), &["render"]);

    assert_eq!(
        rendered(dir.path(), "FINDINGS.md"),
        "Run: 1\nTemplate: run\n"
    );
    assert_eq!(rendered(dir.path(), "STATUS.md"), "Run: 1\nTemplate: run\n");
}

#[test]
fn dump_context_names_the_ledger_the_marker_resolved() {
    let dir = setup_run_template_dir();
    sahjhan(
        dir.path(),
        &["ledger", "create", "--from", "run", "1", "--activate"],
    );

    let output = Command::cargo_bin("sahjhan")
        .unwrap()
        .args(["--config-dir", "enforcement", "render", "--dump-context"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    let ctx: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(ctx["template_instance_id"], "1");
    assert_eq!(ctx["template_name"], "run");
}

#[test]
fn the_flag_and_the_marker_name_the_same_run() {
    // The flag was the one path that worked; it must keep working, and a
    // second run activated over the first must be the one the render names.
    let dir = setup_run_template_dir();
    sahjhan(
        dir.path(),
        &["ledger", "create", "--from", "run", "1", "--activate"],
    );
    sahjhan(
        dir.path(),
        &["ledger", "create", "--from", "run", "2", "--activate"],
    );

    sahjhan(dir.path(), &["event", "finding", "--field", "id=F1"]);
    assert_eq!(
        rendered(dir.path(), "FINDINGS.md"),
        "Run: 2\nTemplate: run\n"
    );

    sahjhan(
        dir.path(),
        &["--ledger", "run-1", "event", "finding", "--field", "id=F2"],
    );
    assert_eq!(
        rendered(dir.path(), "FINDINGS.md"),
        "Run: 1\nTemplate: run\n"
    );
}

#[test]
fn a_render_with_its_own_ledger_names_that_ledger() {
    // `ledger = "run-1"` renders run-1 whatever the command targeted, so its
    // run is 1 — not the run the marker points at.
    let dir = setup_run_template_dir_with(
        r#"
[[renders]]
target = "RUN1.md"
template = "templates/run.md.tera"
trigger = "on_event"
event_types = ["finding"]
ledger = "run-1"
"#,
    );
    sahjhan(dir.path(), &["ledger", "create", "--from", "run", "1"]);
    sahjhan(
        dir.path(),
        &["ledger", "create", "--from", "run", "2", "--activate"],
    );

    sahjhan(dir.path(), &["event", "finding", "--field", "id=F1"]);

    assert_eq!(rendered(dir.path(), "RUN1.md"), "Run: 1\nFindings: 0\n");
    assert_eq!(
        rendered(dir.path(), "FINDINGS.md"),
        "Run: 2\nTemplate: run\n"
    );
}

#[test]
fn a_ledger_template_render_names_the_run_it_rendered() {
    // With no run targeted, `ledger_template = "run"` renders the newest run.
    // The run it names is that one, not the ledger the event went to.
    let dir = setup_run_template_dir_with(
        r#"
[[renders]]
target = "LATEST.md"
template = "templates/run.md.tera"
trigger = "on_event"
event_types = ["finding"]
ledger_template = "run"
"#,
    );
    sahjhan(dir.path(), &["ledger", "create", "--from", "run", "1"]);
    sahjhan(
        dir.path(),
        &["--ledger", "run-1", "event", "finding", "--field", "id=F1"],
    );

    sahjhan(dir.path(), &["event", "finding", "--field", "id=F2"]);

    assert_eq!(rendered(dir.path(), "LATEST.md"), "Run: 1\nFindings: 1\n");
}

#[test]
fn ledger_create_from_a_subdirectory_lands_the_run_in_the_project() {
    // `path_template` is config, so it resolves against the project root —
    // an agent that has `cd`ed must not grow a second `output/` where it
    // stands. `--path` is typed, so it stays where the user typed it.
    let dir = setup_run_template_dir();
    let sub = dir.path().join("src/deep");
    std::fs::create_dir_all(&sub).unwrap();
    let from_sub = |args: &[&str]| {
        Command::cargo_bin("sahjhan")
            .unwrap()
            .args(["--config-dir", "../../enforcement"])
            .args(args)
            .current_dir(&sub)
            .assert()
            .success();
    };

    from_sub(&["ledger", "create", "--from", "run", "3"]);
    from_sub(&["ledger", "create", "--name", "side", "--path", "side.jsonl"]);

    assert!(dir.path().join("output/runs/3/ledger.jsonl").exists());
    assert!(
        !sub.join("output").exists(),
        "a second output/ grew in the cwd"
    );
    assert!(sub.join("side.jsonl").exists());
    let registry =
        std::fs::read_to_string(dir.path().join("output/.sahjhan/ledgers.toml")).unwrap();
    let run_3 = registry
        .lines()
        .skip_while(|l| !l.contains("\"run-3\""))
        .find(|l| l.starts_with("path = "))
        .unwrap();
    assert!(
        run_3.ends_with("/output/runs/3/ledger.jsonl\"") && !run_3.contains("src/deep"),
        "{}",
        run_3
    );
}

#[test]
fn a_ledger_no_template_made_renders_without_a_run() {
    // The default ledger came from `init`, not from `[ledgers.run]`: there is
    // no instance to name, and the render must not borrow one.
    let dir = setup_run_template_dir();
    sahjhan(dir.path(), &["ledger", "create", "--from", "run", "1"]);

    sahjhan(dir.path(), &["event", "finding", "--field", "id=F1"]);

    assert_eq!(rendered(dir.path(), "FINDINGS.md"), "Run: ?\nTemplate: ?\n");
}
