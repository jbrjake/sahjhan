// tests/sahjhan/gate_tests.rs
//
// Integration tests for the gate evaluator — one test per gate type,
// plus additional tests for timeout enforcement, snapshot resolution,
// violation resolution, and field validation.

use sahjhan::config::{GateConfig, ProtocolConfig, StateParam, TransitionConfig};
use sahjhan::gates::evaluator::{evaluate_gate, evaluate_gates, GateContext};
use sahjhan::ledger::chain::Ledger;
use sahjhan::provenance::Recorder;
use sahjhan::state::machine::StateMachine;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use tempfile::tempdir;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn make_gate(gate_type: &str, params: Vec<(&str, toml::Value)>) -> GateConfig {
    GateConfig {
        gate_type: gate_type.to_string(),
        intent: None,
        gates: vec![],
        params: params
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    }
}

// ---------------------------------------------------------------------------
// file_exists
// ---------------------------------------------------------------------------

#[test]
fn test_file_exists_pass() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let test_file = dir.path().join("existing.txt");
    std::fs::write(&test_file, "content").unwrap();

    let gate = make_gate(
        "file_exists",
        vec![(
            "path",
            toml::Value::String(test_file.to_str().unwrap().to_string()),
        )],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.passed,
        "expected pass but reason: {:?}",
        result.reason
    );
}

#[test]
fn test_file_exists_fail() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "file_exists",
        vec![(
            "path",
            toml::Value::String("/nonexistent/path/xyz123".to_string()),
        )],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed);
}

// ---------------------------------------------------------------------------
// files_exist
// ---------------------------------------------------------------------------

#[test]
fn test_files_exist_pass() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    std::fs::write(dir.path().join("a.txt"), "").unwrap();
    std::fs::write(dir.path().join("b.txt"), "").unwrap();

    let gate = make_gate(
        "files_exist",
        vec![(
            "paths",
            toml::Value::Array(vec![
                toml::Value::String(dir.path().join("a.txt").to_str().unwrap().to_string()),
                toml::Value::String(dir.path().join("b.txt").to_str().unwrap().to_string()),
            ]),
        )],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_files_exist_fail_missing_one() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    std::fs::write(dir.path().join("a.txt"), "").unwrap();
    // b.txt intentionally missing

    let gate = make_gate(
        "files_exist",
        vec![(
            "paths",
            toml::Value::Array(vec![
                toml::Value::String(dir.path().join("a.txt").to_str().unwrap().to_string()),
                toml::Value::String(dir.path().join("b.txt").to_str().unwrap().to_string()),
            ]),
        )],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(!evaluate_gate(&gate, &ctx).passed);
}

// ---------------------------------------------------------------------------
// command_succeeds
// ---------------------------------------------------------------------------

#[test]
fn test_command_succeeds_pass() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "command_succeeds",
        vec![("cmd", toml::Value::String("true".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_command_succeeds_fail() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "command_succeeds",
        vec![("cmd", toml::Value::String("false".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(!evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_command_succeeds_fail_surfaces_stderr() {
    // A failing gate command must surface its stderr in the reason, so a missing
    // interpreter/dep (`No module named pytest`) is distinguishable from a real
    // test failure instead of both looking like a bare "exited with status 1"
    // (holtz #63 / #70.5).
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "command_succeeds",
        vec![(
            "cmd",
            toml::Value::String("echo 'No module named pytest' >&2; exit 1".to_string()),
        )],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed);
    let reason = result.reason.unwrap();
    assert!(
        reason.contains("exited with status 1"),
        "reason should keep the exit status: {reason}"
    );
    assert!(
        reason.contains("No module named pytest") && reason.contains("stderr"),
        "reason should surface the captured stderr tail: {reason}"
    );
}

#[test]
fn test_command_succeeds_fail_stdout_fallback() {
    // When a failing command wrote nothing to stderr, fall back to surfacing its
    // stdout tail (some tools report errors on stdout).
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "command_succeeds",
        vec![(
            "cmd",
            toml::Value::String("echo DIAGNOSTIC_ON_STDOUT; exit 3".to_string()),
        )],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let reason = evaluate_gate(&gate, &ctx).reason.unwrap();
    assert!(
        reason.contains("DIAGNOSTIC_ON_STDOUT") && reason.contains("stdout"),
        "reason should fall back to stdout when stderr is empty: {reason}"
    );
}

// ---------------------------------------------------------------------------
// command_succeeds — timeout enforcement (Issue #1)
// ---------------------------------------------------------------------------

#[test]
fn test_command_succeeds_timeout() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // Command that sleeps for 30 seconds, but timeout is 1 second.
    let gate = make_gate(
        "command_succeeds",
        vec![
            ("cmd", toml::Value::String("sleep 30".to_string())),
            ("timeout", toml::Value::Integer(1)),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };

    let start = std::time::Instant::now();
    let result = evaluate_gate(&gate, &ctx);
    let elapsed = start.elapsed();

    assert!(!result.passed, "timed-out command should not pass");
    assert!(
        result.reason.as_ref().unwrap().contains("timed out"),
        "reason should mention timeout: {:?}",
        result.reason
    );
    // Should complete in roughly 1-3 seconds, not 30.
    assert!(
        elapsed.as_secs() < 5,
        "timeout should have been enforced, but took {:?}",
        elapsed
    );
}

// ---------------------------------------------------------------------------
// command_output
// ---------------------------------------------------------------------------

#[test]
fn test_command_output_match() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "command_output",
        vec![
            ("cmd", toml::Value::String("echo hello".to_string())),
            ("expect", toml::Value::String("hello".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_command_output_mismatch() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "command_output",
        vec![
            ("cmd", toml::Value::String("echo hello".to_string())),
            ("expect", toml::Value::String("world".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(!evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_command_output_mismatch_surfaces_stderr() {
    // command_output mismatch must also surface stderr (holtz #63 / #70.5).
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "command_output",
        vec![
            (
                "cmd",
                toml::Value::String("echo 'ruff: not found' >&2; echo oops".to_string()),
            ),
            ("expect", toml::Value::String("world".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let reason = evaluate_gate(&gate, &ctx).reason.unwrap();
    assert!(
        reason.contains("ruff: not found") && reason.contains("stderr"),
        "command_output mismatch should surface stderr tail: {reason}"
    );
}

// ---------------------------------------------------------------------------
// command_output — timeout enforcement (Issue #6)
// ---------------------------------------------------------------------------

#[test]
fn test_command_output_timeout() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "command_output",
        vec![
            (
                "cmd",
                toml::Value::String("sleep 30 && echo done".to_string()),
            ),
            ("expect", toml::Value::String("done".to_string())),
            ("timeout", toml::Value::Integer(1)),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };

    let start = std::time::Instant::now();
    let result = evaluate_gate(&gate, &ctx);
    let elapsed = start.elapsed();

    assert!(!result.passed, "timed-out command should not pass");
    assert!(
        result.reason.as_ref().unwrap().contains("timed out"),
        "reason should mention timeout: {:?}",
        result.reason
    );
    assert!(
        elapsed.as_secs() < 5,
        "timeout should have been enforced, but took {:?}",
        elapsed
    );
}

// ---------------------------------------------------------------------------
// ledger_has_event
// ---------------------------------------------------------------------------

#[test]
fn test_ledger_has_event_pass() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();
    ledger
        .append("my_event", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("my_event", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "ledger_has_event",
        vec![
            ("event", toml::Value::String("my_event".to_string())),
            ("min_count", toml::Value::Integer(2)),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_ledger_has_event_fail_count() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();
    ledger
        .append("my_event", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "ledger_has_event",
        vec![
            ("event", toml::Value::String("my_event".to_string())),
            ("min_count", toml::Value::Integer(2)),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(!evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_ledger_has_event_with_filter_pass() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut payload = BTreeMap::new();
    payload.insert("status".to_string(), "ok".to_string());
    ledger
        .append("my_event", payload, &Recorder::AgentCli)
        .unwrap();

    let mut filter = toml::value::Table::new();
    filter.insert("status".to_string(), toml::Value::String("ok".to_string()));

    let gate = make_gate(
        "ledger_has_event",
        vec![
            ("event", toml::Value::String("my_event".to_string())),
            ("min_count", toml::Value::Integer(1)),
            ("filter", toml::Value::Table(filter)),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_ledger_has_event_with_filter_fail() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut payload = BTreeMap::new();
    payload.insert("status".to_string(), "error".to_string());
    ledger
        .append("my_event", payload, &Recorder::AgentCli)
        .unwrap();

    let mut filter = toml::value::Table::new();
    filter.insert("status".to_string(), toml::Value::String("ok".to_string()));

    let gate = make_gate(
        "ledger_has_event",
        vec![
            ("event", toml::Value::String("my_event".to_string())),
            ("min_count", toml::Value::Integer(1)),
            ("filter", toml::Value::Table(filter)),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(!evaluate_gate(&gate, &ctx).passed);
}

// ---------------------------------------------------------------------------
// ledger_has_event max_count
// ---------------------------------------------------------------------------

#[test]
fn test_ledger_has_event_max_count_pass() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();
    ledger
        .append("fix_commit", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("fix_commit", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "ledger_has_event",
        vec![
            ("event", toml::Value::String("fix_commit".to_string())),
            ("max_count", toml::Value::Integer(5)),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(result.passed);
    assert!(result.description.contains("< 5"));
}

#[test]
fn test_ledger_has_event_max_count_exceeded() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();
    for _ in 0..5 {
        ledger
            .append("fix_commit", BTreeMap::new(), &Recorder::AgentCli)
            .unwrap();
    }

    let gate = make_gate(
        "ledger_has_event",
        vec![
            ("event", toml::Value::String("fix_commit".to_string())),
            ("max_count", toml::Value::Integer(5)),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed);
    assert!(result.reason.unwrap().contains("budget exhausted"));
}

#[test]
fn test_ledger_has_event_max_count_with_min_count() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();
    ledger
        .append("fix_commit", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("fix_commit", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("fix_commit", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    // 3 events, min_count=2, max_count=5 → passes (2 <= 3 < 5)
    let gate = make_gate(
        "ledger_has_event",
        vec![
            ("event", toml::Value::String("fix_commit".to_string())),
            ("min_count", toml::Value::Integer(2)),
            ("max_count", toml::Value::Integer(5)),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_ledger_has_event_max_count_with_filter() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // 3 events for perspective "security", 2 for "performance"
    for _ in 0..3 {
        let mut fields = BTreeMap::new();
        fields.insert("perspective".to_string(), "security".to_string());
        ledger
            .append("fix_commit", fields, &Recorder::AgentCli)
            .unwrap();
    }
    for _ in 0..2 {
        let mut fields = BTreeMap::new();
        fields.insert("perspective".to_string(), "performance".to_string());
        ledger
            .append("fix_commit", fields, &Recorder::AgentCli)
            .unwrap();
    }

    let mut filter = toml::value::Table::new();
    filter.insert(
        "perspective".to_string(),
        toml::Value::String("security".to_string()),
    );

    // max_count=3 for "security" → fails (3 not < 3)
    let gate = make_gate(
        "ledger_has_event",
        vec![
            ("event", toml::Value::String("fix_commit".to_string())),
            ("max_count", toml::Value::Integer(3)),
            ("filter", toml::Value::Table(filter.clone())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(!evaluate_gate(&gate, &ctx).passed);

    // max_count=4 for "security" → passes (3 < 4)
    let gate2 = make_gate(
        "ledger_has_event",
        vec![
            ("event", toml::Value::String("fix_commit".to_string())),
            ("max_count", toml::Value::Integer(4)),
            ("filter", toml::Value::Table(filter)),
        ],
    );
    assert!(evaluate_gate(&gate2, &ctx).passed);
}

// ---------------------------------------------------------------------------
// ledger_has_event_since
// ---------------------------------------------------------------------------

#[test]
fn test_ledger_has_event_since_pass() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // Record a transition, then the event we want to detect.
    let mut trans_fields = BTreeMap::new();
    trans_fields.insert("from".to_string(), "idle".to_string());
    trans_fields.insert("to".to_string(), "working".to_string());
    trans_fields.insert("command".to_string(), "begin".to_string());
    ledger
        .append("state_transition", trans_fields, &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("check_done", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("check_done".to_string())),
            ("since", toml::Value::String("last_transition".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "working",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_ledger_has_event_since_fail() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // Record the event BEFORE the transition — should not count.
    ledger
        .append("check_done", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    let mut trans_fields = BTreeMap::new();
    trans_fields.insert("from".to_string(), "idle".to_string());
    trans_fields.insert("to".to_string(), "working".to_string());
    trans_fields.insert("command".to_string(), "begin".to_string());
    ledger
        .append("state_transition", trans_fields, &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("check_done".to_string())),
            ("since", toml::Value::String("last_transition".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "working",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(!evaluate_gate(&gate, &ctx).passed);
}

// ledger_has_event_since: `last_event_of_type:<type>` prefix + min_count
// (holtz #65 follow-up / sahjhan #31). Previously the prefix was treated as a
// literal event type (never matched → silently fell back to last_transition),
// and min_count was ignored.

fn _since_ctx<'a>(ledger: &'a Ledger, config: &'a ProtocolConfig, dir: &Path) -> GateContext<'a> {
    GateContext {
        ledger,
        config,
        current_state: "working",
        state_params: HashMap::new(),
        working_dir: dir.to_path_buf(),
        caller_dir: dir.to_path_buf(),
        event_fields: None,
    }
}

#[test]
fn test_ledger_has_event_since_last_event_of_type_prefix() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // A `resolved` BEFORE the baseline must not count; one AFTER must.
    ledger
        .append("resolved", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("set_member_complete", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("resolved", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("resolved".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:set_member_complete".to_string()),
            ),
        ],
    );
    let ctx = _since_ctx(&ledger, &config, dir.path());
    // Baseline = the set_member_complete; exactly one `resolved` after it.
    assert!(evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_ledger_has_event_since_prefix_baseline_scopes_out_earlier_events() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // Two `resolved` events, THEN the baseline — none after it.
    ledger
        .append("resolved", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("resolved", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("set_member_complete", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("resolved".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:set_member_complete".to_string()),
            ),
        ],
    );
    let ctx = _since_ctx(&ledger, &config, dir.path());
    // No `resolved` after the baseline — must fail (before the fix this
    // silently counted since last_transition and would have passed).
    assert!(!evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_ledger_has_event_since_honors_min_count() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    ledger
        .append("set_member_complete", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("resolved", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("resolved", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    // min_count = 3 with only 2 resolved after baseline → fail.
    let gate_fail = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("resolved".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:set_member_complete".to_string()),
            ),
            ("min_count", toml::Value::Integer(3)),
        ],
    );
    let ctx = _since_ctx(&ledger, &config, dir.path());
    assert!(!evaluate_gate(&gate_fail, &ctx).passed);

    // min_count = 2 → pass.
    let gate_pass = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("resolved".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:set_member_complete".to_string()),
            ),
            ("min_count", toml::Value::Integer(2)),
        ],
    );
    assert!(evaluate_gate(&gate_pass, &ctx).passed);
}

#[test]
fn test_ledger_has_event_since_anchor_on_a_checkpoint_bounds_the_window() {
    // The checkpoint comes from the engine's own writer, so the anchor is
    // tested against the name the engine writes rather than a spelling of it
    // (#33).
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    ledger
        .append("resolved", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger.write_checkpoint("phase-1", "after-first").unwrap();

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("resolved".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:_checkpoint".to_string()),
            ),
        ],
    );

    // The only `resolved` precedes the checkpoint.
    let result = evaluate_gate(&gate, &_since_ctx(&ledger, &config, dir.path()));
    assert!(
        !result.passed,
        "an event before the checkpoint is outside the window: {:?}",
        result.reason
    );
    // The default intent is printed beside the reason, so it must hold for
    // every anchor, not only `last_transition`.
    let intent = result.intent.as_deref().unwrap_or_default();
    assert!(
        !intent.contains("last transition"),
        "the intent names an anchor this gate does not use: {:?}",
        intent
    );

    ledger
        .append("resolved", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    let result = evaluate_gate(&gate, &_since_ctx(&ledger, &config, dir.path()));
    assert!(
        result.passed,
        "one `resolved` follows the checkpoint: {:?}",
        result.reason
    );
}

#[test]
fn test_ledger_has_event_since_honors_field_filter() {
    // The live holtz `set complete perspective` gate counts `lens_sweep_started`
    // events since the last set_member_complete, filtered to the current
    // perspective. A sweep for a DIFFERENT perspective must not satisfy it.
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    ledger
        .append("set_member_complete", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    let mut other = BTreeMap::new();
    other.insert("perspective".to_string(), "security".to_string());
    ledger
        .append("lens_sweep_started", other, &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            (
                "event",
                toml::Value::String("lens_sweep_started".to_string()),
            ),
            (
                "since",
                toml::Value::String("last_event_of_type:set_member_complete".to_string()),
            ),
            (
                "filter",
                toml::Value::Table({
                    let mut t = toml::map::Map::new();
                    t.insert(
                        "perspective".to_string(),
                        toml::Value::String("integration".to_string()),
                    );
                    t
                }),
            ),
        ],
    );
    let ctx = _since_ctx(&ledger, &config, dir.path());
    // Only a `security` sweep exists — the `integration` filter must fail it.
    assert!(!evaluate_gate(&gate, &ctx).passed);

    // Now add the matching-perspective sweep → passes.
    let mut mine = BTreeMap::new();
    mine.insert("perspective".to_string(), "integration".to_string());
    ledger
        .append("lens_sweep_started", mine, &Recorder::AgentCli)
        .unwrap();
    let ctx2 = _since_ctx(&ledger, &config, dir.path());
    assert!(evaluate_gate(&gate, &ctx2).passed);
}

#[test]
fn test_ledger_has_event_since_missing_baseline_counts_from_start() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // No baseline event of the named type exists yet → count from run start.
    ledger
        .append("resolved", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("resolved".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:set_member_complete".to_string()),
            ),
        ],
    );
    let ctx = _since_ctx(&ledger, &config, dir.path());
    // Missing baseline → seq 0 → the one `resolved` counts.
    assert!(evaluate_gate(&gate, &ctx).passed);
}

// ledger_has_event_since: an anchor the engine cannot read fails the gate
// (sahjhan #34). Every value below used to resolve to seq 0 — the same baseline
// as a recognized-but-not-yet-recorded anchor — which widened the window from
// "since <anchor>" to "since the start of the run" with nothing said.

/// A ledger where the two readings disagree: with the window scoped to the last
/// transition there is no `resolved` after it, but counting from the run start
/// finds one. A gate that passes here has widened its window.
fn _widening_ledger(path: &Path) -> Ledger {
    let mut ledger = Ledger::init(path, "test", "1.0.0").unwrap();
    ledger
        .append("resolved", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    let mut trans_fields = BTreeMap::new();
    trans_fields.insert("from".to_string(), "idle".to_string());
    trans_fields.insert("to".to_string(), "working".to_string());
    trans_fields.insert("command".to_string(), "begin".to_string());
    ledger
        .append("state_transition", trans_fields, &Recorder::AgentCli)
        .unwrap();
    ledger
}

#[test]
fn test_ledger_has_event_since_unrecognized_anchor_fails_closed() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger = _widening_ledger(&dir.path().join("ledger.jsonl"));

    // The table from sahjhan #34: a typo'd anchor, an empty one, the wrong
    // case, a space for the underscore, a number, and the bare event-type form
    // that made all of them look plausible.
    for since in [
        "totally_not_a_real_anchor",
        "",
        "LAST_TRANSITION",
        "last transition",
        "42",
        "last_event_of_type:",
        "resolved",
    ] {
        let gate = make_gate(
            "ledger_has_event_since",
            vec![
                ("event", toml::Value::String("resolved".to_string())),
                ("since", toml::Value::String(since.to_string())),
            ],
        );
        let ctx = _since_ctx(&ledger, &config, dir.path());
        let result = evaluate_gate(&gate, &ctx);
        assert!(
            !result.passed,
            "since = {:?} must fail the gate, not widen its window",
            since
        );
        let reason = result.reason.unwrap_or_default();
        assert!(
            reason.contains(since) || since.is_empty(),
            "the failure must name the value it could not read; got: {}",
            reason
        );
    }
}

#[test]
fn test_ledger_has_event_since_undeclared_anchor_type_fails_closed() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger = _widening_ledger(&dir.path().join("ledger.jsonl"));

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("resolved".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:nonexistent_event_type".to_string()),
            ),
        ],
    );
    let ctx = _since_ctx(&ledger, &config, dir.path());
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        !result.passed,
        "an undeclared anchor type is indistinguishable from a typo — fail closed"
    );
    assert!(
        result
            .reason
            .unwrap_or_default()
            .contains("nonexistent_event_type"),
        "the failure must name the undeclared type"
    );
}

#[test]
fn test_ledger_has_event_since_non_string_anchor_fails_closed() {
    // A ledger where the *default* anchor passes, so silently falling back to it
    // is observable. `_widening_ledger` cannot show this: it blocks under
    // `last_transition`, which is the same verdict as failing closed.
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&path, "test", "1.0.0").unwrap();
    let mut trans_fields = BTreeMap::new();
    trans_fields.insert("from".to_string(), "idle".to_string());
    trans_fields.insert("to".to_string(), "working".to_string());
    trans_fields.insert("command".to_string(), "begin".to_string());
    ledger
        .append("state_transition", trans_fields, &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("resolved", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    let ctx = _since_ctx(&ledger, &config, dir.path());

    // Baseline: the default anchor passes on this ledger.
    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("resolved".to_string())),
            ("since", toml::Value::String("last_transition".to_string())),
        ],
    );
    assert!(
        evaluate_gate(&gate, &ctx).passed,
        "fixture is only meaningful if the default anchor passes"
    );

    // TOML is typed: `since = 42` is not the string "42". It misses `as_str()`
    // and used to read as an absent `since`, taking that default without a word.
    for value in [
        toml::Value::Integer(42),
        toml::Value::Boolean(true),
        toml::Value::Float(1.5),
        toml::Value::Array(vec![toml::Value::String("last_transition".to_string())]),
    ] {
        let found = value.type_str();
        let gate = make_gate(
            "ledger_has_event_since",
            vec![
                ("event", toml::Value::String("resolved".to_string())),
                ("since", value.clone()),
            ],
        );
        let result = evaluate_gate(&gate, &ctx);
        assert!(
            !result.passed,
            "since = {:?} must fail the gate, not quietly take the default",
            value
        );
        assert!(
            result.reason.unwrap_or_default().contains(found),
            "the failure must name the type it found instead of a string: {:?}",
            value
        );
    }
}

#[test]
fn test_ledger_has_event_since_recognized_anchors_still_resolve() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger = _widening_ledger(&dir.path().join("ledger.jsonl"));
    let ctx = _since_ctx(&ledger, &config, dir.path());

    // last_transition: the `resolved` precedes the transition, so nothing counts.
    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("resolved".to_string())),
            ("since", toml::Value::String("last_transition".to_string())),
        ],
    );
    assert!(!evaluate_gate(&gate, &ctx).passed);

    // A declared type with no rows yet still resolves to the run start, so the
    // `resolved` at seq 1 counts. Same seq 0 as a typo used to produce, but now
    // only reachable through an anchor the engine recognizes (sahjhan #31).
    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("resolved".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:check_done".to_string()),
            ),
        ],
    );
    assert!(evaluate_gate(&gate, &ctx).passed);

    // An engine-written type is part of the vocabulary without being declared.
    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("resolved".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:state_transition".to_string()),
            ),
        ],
    );
    assert!(!evaluate_gate(&gate, &ctx).passed);
}

// ---------------------------------------------------------------------------
// set_covered
// ---------------------------------------------------------------------------

#[test]
fn test_set_covered_pass() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    for member in &["tests", "lint"] {
        let mut fields = BTreeMap::new();
        fields.insert("set".to_string(), "check".to_string());
        fields.insert("member".to_string(), member.to_string());
        ledger
            .append("set_member_complete", fields, &Recorder::AgentCli)
            .unwrap();
    }

    let gate = make_gate(
        "set_covered",
        vec![("set", toml::Value::String("check".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_set_covered_fail_partial() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // Only record "tests", not "lint".
    let mut fields = BTreeMap::new();
    fields.insert("set".to_string(), "check".to_string());
    fields.insert("member".to_string(), "tests".to_string());
    ledger
        .append("set_member_complete", fields, &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "set_covered",
        vec![("set", toml::Value::String("check".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed);
    assert!(result.reason.unwrap().contains("lint"));
}

// ---------------------------------------------------------------------------
// min_elapsed
// ---------------------------------------------------------------------------

#[test]
fn test_min_elapsed_pass_no_event() {
    // No event of the given type has occurred — elapsed is "infinite", should pass.
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "min_elapsed",
        vec![
            ("event", toml::Value::String("my_event".to_string())),
            ("seconds", toml::Value::Integer(3600)),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_min_elapsed_fail_just_happened() {
    // We record an event right now — 3600s have NOT elapsed.
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();
    ledger
        .append("my_event", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "min_elapsed",
        vec![
            ("event", toml::Value::String("my_event".to_string())),
            ("seconds", toml::Value::Integer(3600)),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(!evaluate_gate(&gate, &ctx).passed);
}

// ---------------------------------------------------------------------------
// no_violations (Issue #3: Resolved violations are accounted for)
// ---------------------------------------------------------------------------

#[test]
fn test_no_violations_clean() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate("no_violations", vec![]);
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_no_violations_with_violation() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();
    ledger
        .append("protocol_violation", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate("no_violations", vec![]);
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(!evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_no_violations_with_resolved_violation() {
    // A violation that has been resolved should not block.
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    ledger
        .append("protocol_violation", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("violation_resolved", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate("no_violations", vec![]);
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.passed,
        "resolved violation should not block: {:?}",
        result.reason
    );
}

#[test]
fn test_no_violations_partial_resolution() {
    // Two violations, one resolved — still one unresolved.
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    ledger
        .append("protocol_violation", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("protocol_violation", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("violation_resolved", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate("no_violations", vec![]);
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed, "should still have 1 unresolved violation");
    assert!(result.reason.as_ref().unwrap().contains("1 unresolved"));
}

// ---------------------------------------------------------------------------
// field_not_empty
// ---------------------------------------------------------------------------

#[test]
fn test_field_not_empty_pass() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut fields = HashMap::new();
    fields.insert("summary".to_string(), "not empty".to_string());

    let gate = make_gate(
        "field_not_empty",
        vec![("field", toml::Value::String("summary".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: Some(&fields),
    };
    assert!(evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_field_not_empty_fail_empty_value() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut fields = HashMap::new();
    fields.insert("summary".to_string(), "".to_string());

    let gate = make_gate(
        "field_not_empty",
        vec![("field", toml::Value::String("summary".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: Some(&fields),
    };
    assert!(!evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_field_not_empty_fail_missing_field() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let fields = HashMap::new();

    let gate = make_gate(
        "field_not_empty",
        vec![("field", toml::Value::String("summary".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: Some(&fields),
    };
    assert!(!evaluate_gate(&gate, &ctx).passed);
}

// ---------------------------------------------------------------------------
// snapshot_compare
// ---------------------------------------------------------------------------

#[test]
fn test_snapshot_compare_gt_pass() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // Command outputs JSON; we extract "count" and compare > 5.
    let gate = make_gate(
        "snapshot_compare",
        vec![
            (
                "cmd",
                toml::Value::String(r#"echo '{"count": 10}'"#.to_string()),
            ),
            ("extract", toml::Value::String("count".to_string())),
            ("compare", toml::Value::String("gt".to_string())),
            ("reference", toml::Value::String("5".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_snapshot_compare_eq_pass() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "snapshot_compare",
        vec![
            (
                "cmd",
                toml::Value::String(r#"echo '{"value": 42}'"#.to_string()),
            ),
            ("extract", toml::Value::String("value".to_string())),
            ("compare", toml::Value::String("eq".to_string())),
            ("reference", toml::Value::String("42".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_snapshot_compare_fail() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "snapshot_compare",
        vec![
            (
                "cmd",
                toml::Value::String(r#"echo '{"count": 3}'"#.to_string()),
            ),
            ("extract", toml::Value::String("count".to_string())),
            ("compare", toml::Value::String("gt".to_string())),
            ("reference", toml::Value::String("5".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(!evaluate_gate(&gate, &ctx).passed);
}

#[test]
fn test_snapshot_compare_failed_command_reports_exit_status_and_stderr() {
    // A command that exits non-zero (a missing interpreter, an unset $VAR
    // expanding to a bad path) must surface the exit status and stderr — not
    // the opaque "stdout is not valid JSON" that made an env failure read like
    // a data problem (holtz #59).
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "snapshot_compare",
        vec![
            (
                "cmd",
                toml::Value::String("echo 'boom: not found' >&2; exit 3".to_string()),
            ),
            ("extract", toml::Value::String("edges".to_string())),
            ("compare", toml::Value::String("gt".to_string())),
            ("reference", toml::Value::String("0".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed);
    let reason = result.reason.unwrap_or_default();
    assert!(
        reason.contains("exited with status 3"),
        "expected exit status in reason, got: {reason}"
    );
    assert!(
        reason.contains("boom: not found"),
        "expected stderr in reason, got: {reason}"
    );
    assert!(
        !reason.contains("not valid JSON"),
        "a non-zero exit must not be reported as a JSON parse problem: {reason}"
    );
}

#[test]
fn test_snapshot_compare_exit_zero_nonjson_output_is_clear() {
    // Exit 0 but non-JSON output: keep reporting the JSON problem, but make
    // clear the command *did* run (exited 0) so it's distinguishable from the
    // non-zero case above.
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "snapshot_compare",
        vec![
            (
                "cmd",
                toml::Value::String("echo not-json-at-all".to_string()),
            ),
            ("extract", toml::Value::String("edges".to_string())),
            ("compare", toml::Value::String("gt".to_string())),
            ("reference", toml::Value::String("0".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed);
    let reason = result.reason.unwrap_or_default();
    assert!(
        reason.contains("exited 0") && reason.contains("not valid JSON"),
        "expected a clear exit-0 + JSON message, got: {reason}"
    );
}

// ---------------------------------------------------------------------------
// snapshot_compare — resolve "snapshot:key" from ledger (Issue #2)
// ---------------------------------------------------------------------------

#[test]
fn test_snapshot_compare_with_ledger_reference() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // Store a snapshot in the ledger with key "baseline" and value "5".
    let mut snapshot_fields = BTreeMap::new();
    snapshot_fields.insert("key".to_string(), "baseline".to_string());
    snapshot_fields.insert("value".to_string(), "5".to_string());
    ledger
        .append("snapshot", snapshot_fields, &Recorder::AgentCli)
        .unwrap();

    // Command outputs count=10, compare > snapshot:baseline (which resolves to 5).
    let gate = make_gate(
        "snapshot_compare",
        vec![
            (
                "cmd",
                toml::Value::String(r#"echo '{"count": 10}'"#.to_string()),
            ),
            ("extract", toml::Value::String("count".to_string())),
            ("compare", toml::Value::String("gt".to_string())),
            (
                "reference",
                toml::Value::String("snapshot:baseline".to_string()),
            ),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.passed,
        "should resolve snapshot:baseline to 5 and pass: {:?}",
        result.reason
    );
}

#[test]
fn test_snapshot_compare_missing_snapshot_fails() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // Reference a snapshot that does not exist.
    let gate = make_gate(
        "snapshot_compare",
        vec![
            (
                "cmd",
                toml::Value::String(r#"echo '{"count": 10}'"#.to_string()),
            ),
            ("extract", toml::Value::String("count".to_string())),
            ("compare", toml::Value::String("gt".to_string())),
            (
                "reference",
                toml::Value::String("snapshot:nonexistent".to_string()),
            ),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed, "missing snapshot should fail");
    assert!(
        result
            .reason
            .as_ref()
            .unwrap()
            .contains("no snapshot found"),
        "reason should explain missing snapshot: {:?}",
        result.reason
    );
}

#[test]
fn test_snapshot_compare_uses_most_recent_snapshot() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // Two snapshots with the same key — should use the more recent one.
    let mut snap1 = BTreeMap::new();
    snap1.insert("key".to_string(), "baseline".to_string());
    snap1.insert("value".to_string(), "100".to_string());
    ledger
        .append("snapshot", snap1, &Recorder::AgentCli)
        .unwrap();

    let mut snap2 = BTreeMap::new();
    snap2.insert("key".to_string(), "baseline".to_string());
    snap2.insert("value".to_string(), "5".to_string());
    ledger
        .append("snapshot", snap2, &Recorder::AgentCli)
        .unwrap();

    // count=10 > snapshot:baseline. If it uses the first snapshot (100), it would fail.
    // If it uses the most recent (5), it should pass.
    let gate = make_gate(
        "snapshot_compare",
        vec![
            (
                "cmd",
                toml::Value::String(r#"echo '{"count": 10}'"#.to_string()),
            ),
            ("extract", toml::Value::String("count".to_string())),
            ("compare", toml::Value::String("gt".to_string())),
            (
                "reference",
                toml::Value::String("snapshot:baseline".to_string()),
            ),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.passed,
        "should use most recent snapshot (value=5): {:?}",
        result.reason
    );
}

// ---------------------------------------------------------------------------
// field validation before template interpolation (Issue #4)
// ---------------------------------------------------------------------------

#[test]
fn test_field_validation_rejects_invalid_pattern() {
    let dir = tempdir().unwrap();

    // Build a config that has a field pattern for "member".
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();

    // Add an event definition with a pattern-validated field.
    use sahjhan::config::{EventConfig, EventFieldConfig};
    config.events.insert(
        "test_event".to_string(),
        EventConfig {
            attestation: None,
            producers: vec![],
            description: "test".to_string(),
            restricted: None,
            fields: vec![EventFieldConfig {
                name: "member".to_string(),
                field_type: "string".to_string(),
                pattern: Some(r"^[a-zA-Z0-9_-]+$".to_string()),
                values: None,
                set: None,
                optional: false,
            }],
        },
    );

    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // state_params contains "member" with a value that violates the pattern.
    let mut state_params = HashMap::new();
    state_params.insert("member".to_string(), "'; rm -rf /".to_string());

    let gate = make_gate(
        "command_succeeds",
        vec![("cmd", toml::Value::String("echo {{member}}".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params,
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed, "invalid field value should be rejected");
    assert!(
        result
            .reason
            .as_ref()
            .unwrap()
            .contains("does not match pattern"),
        "reason should explain pattern mismatch: {:?}",
        result.reason
    );
}

#[test]
fn test_field_validation_accepts_valid_pattern() {
    let dir = tempdir().unwrap();

    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();

    use sahjhan::config::{EventConfig, EventFieldConfig};
    config.events.insert(
        "test_event".to_string(),
        EventConfig {
            attestation: None,
            producers: vec![],
            description: "test".to_string(),
            restricted: None,
            fields: vec![EventFieldConfig {
                name: "member".to_string(),
                field_type: "string".to_string(),
                pattern: Some(r"^[a-zA-Z0-9_-]+$".to_string()),
                values: None,
                set: None,
                optional: false,
            }],
        },
    );

    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut state_params = HashMap::new();
    state_params.insert("member".to_string(), "valid-value_123".to_string());

    let gate = make_gate(
        "command_succeeds",
        vec![("cmd", toml::Value::String("echo {{member}}".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params,
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.passed,
        "valid field value should pass: {:?}",
        result.reason
    );
}

// ---------------------------------------------------------------------------
// evaluate_gates (batch)
// ---------------------------------------------------------------------------

#[test]
fn test_evaluate_gates_all_pass() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gates = vec![
        make_gate(
            "command_succeeds",
            vec![("cmd", toml::Value::String("true".to_string()))],
        ),
        make_gate("no_violations", vec![]),
    ];
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let results = evaluate_gates(&gates, &ctx);
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|r| r.passed));
}

#[test]
fn test_evaluate_gates_continues_after_failure() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gates = vec![
        make_gate(
            "command_succeeds",
            vec![("cmd", toml::Value::String("false".to_string()))],
        ),
        make_gate(
            "command_succeeds",
            vec![("cmd", toml::Value::String("true".to_string()))],
        ),
    ];
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let results = evaluate_gates(&gates, &ctx);
    assert_eq!(results.len(), 2);
    assert!(!results[0].passed);
    assert!(results[1].passed);
}

// ---------------------------------------------------------------------------
// query gate
// ---------------------------------------------------------------------------

#[test]
fn test_query_gate_pass() {
    // Ledger with a few events — count(*) < 10 should be true.
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    for _ in 0..3 {
        ledger
            .append("some_event", BTreeMap::new(), &Recorder::AgentCli)
            .unwrap();
    }

    let gate = make_gate(
        "query",
        vec![
            (
                "sql",
                toml::Value::String("SELECT count(*) < 10 as result FROM events".to_string()),
            ),
            ("expect", toml::Value::String("true".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.passed,
        "expected pass but reason: {:?}",
        result.reason
    );
}

#[test]
fn test_query_gate_fail() {
    // Ledger with many events — count(*) < 2 should be false.
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    for _ in 0..5 {
        ledger
            .append("some_event", BTreeMap::new(), &Recorder::AgentCli)
            .unwrap();
    }

    let gate = make_gate(
        "query",
        vec![
            (
                "sql",
                toml::Value::String("SELECT count(*) < 2 as result FROM events".to_string()),
            ),
            ("expect", toml::Value::String("true".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        !result.passed,
        "expected fail (5 events, count < 2 = false)"
    );
    assert!(
        result.reason.as_ref().unwrap().contains("expected 'true'"),
        "reason should mention expected value: {:?}",
        result.reason
    );
}

#[test]
fn test_query_gate_missing_sql() {
    // Gate with no sql param — should return a failed result with an error message.
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate("query", vec![]);
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed, "missing sql param should fail");
    assert!(
        result.reason.as_ref().unwrap().contains("sql"),
        "reason should mention 'sql': {:?}",
        result.reason
    );
}

// ---------------------------------------------------------------------------
// transition args as template variables (Issue #6)
// ---------------------------------------------------------------------------

#[test]
fn test_transition_args_interpolated_in_gate_command() {
    let dir = tempdir().unwrap();

    // Build a config with a command_succeeds gate that uses {{item_id}}.
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();

    // Add a transition from idle->working with a gate that checks {{item_id}}.
    config.transitions = vec![TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "begin".to_string(),
        args: vec![],
        gates: vec![make_gate(
            "command_succeeds",
            vec![(
                "cmd",
                toml::Value::String("test {{item_id}} = 'BH-019'".to_string()),
            )],
        )],
    }];

    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut machine = StateMachine::new(&config, ledger);

    // Pass item_id=BH-019 as a transition arg.
    let result = machine.transition("begin", &["item_id=BH-019".to_string()]);
    assert!(
        result.is_ok(),
        "transition should succeed with interpolated arg: {:?}",
        result.err()
    );
}

#[test]
fn test_transition_args_override_state_params() {
    let dir = tempdir().unwrap();

    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();

    // Add a state param that maps "targets" to set "check"
    config.states.get_mut("working").unwrap().params = Some(vec![StateParam {
        name: "targets".to_string(),
        set: "check".to_string(),
        source: None,
    }]);

    config.transitions = vec![TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "begin".to_string(),
        args: vec![],
        gates: vec![make_gate(
            "command_succeeds",
            vec![(
                "cmd",
                toml::Value::String("test {{targets}} = 'override_val'".to_string()),
            )],
        )],
    }];

    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut machine = StateMachine::new(&config, ledger);

    // CLI arg should override the state_param value
    let result = machine.transition("begin", &["targets=override_val".to_string()]);
    assert!(
        result.is_ok(),
        "CLI arg should override state param: {:?}",
        result.err()
    );
}

// ---------------------------------------------------------------------------
// StateParam source: "current" — derives first incomplete set member
// ---------------------------------------------------------------------------

#[test]
fn test_state_param_source_current() {
    let dir = tempdir().unwrap();
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();

    // Set up: "check" set has ["tests", "lint"].
    // Mark "tests" as complete in the ledger.
    // State param with source = "current" should resolve to "lint" (first incomplete).
    config.states.get_mut("working").unwrap().params = Some(vec![StateParam {
        name: "current_item".to_string(),
        set: "check".to_string(),
        source: Some("current".to_string()),
    }]);

    // Gate: test that {{current_item}} equals 'lint' (the first incomplete member)
    config.transitions = vec![TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "begin".to_string(),
        args: vec![],
        gates: vec![make_gate(
            "command_succeeds",
            vec![(
                "cmd",
                toml::Value::String("test {{current_item}} = 'lint'".to_string()),
            )],
        )],
    }];

    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // Mark "tests" as complete
    let mut fields = BTreeMap::new();
    fields.insert("set".to_string(), "check".to_string());
    fields.insert("member".to_string(), "tests".to_string());
    ledger
        .append("set_member_complete", fields, &Recorder::AgentCli)
        .unwrap();

    let mut machine = StateMachine::new(&config, ledger);
    let result = machine.transition("begin", &[]);
    assert!(
        result.is_ok(),
        "source=current should resolve to 'lint': {:?}",
        result.err()
    );
}

// ---------------------------------------------------------------------------
// StateParam source: "last_completed" — derives last completed set member
// ---------------------------------------------------------------------------

#[test]
fn test_state_param_source_last_completed() {
    let dir = tempdir().unwrap();
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();

    // Mark "tests" then "lint" as complete. last_completed should be "lint".
    config.states.get_mut("working").unwrap().params = Some(vec![StateParam {
        name: "completed_item".to_string(),
        set: "check".to_string(),
        source: Some("last_completed".to_string()),
    }]);

    config.transitions = vec![TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "begin".to_string(),
        args: vec![],
        gates: vec![make_gate(
            "command_succeeds",
            vec![(
                "cmd",
                toml::Value::String("test {{completed_item}} = 'lint'".to_string()),
            )],
        )],
    }];

    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // Complete "tests" first, then "lint"
    let mut fields = BTreeMap::new();
    fields.insert("set".to_string(), "check".to_string());
    fields.insert("member".to_string(), "tests".to_string());
    ledger
        .append("set_member_complete", fields, &Recorder::AgentCli)
        .unwrap();

    let mut fields = BTreeMap::new();
    fields.insert("set".to_string(), "check".to_string());
    fields.insert("member".to_string(), "lint".to_string());
    ledger
        .append("set_member_complete", fields, &Recorder::AgentCli)
        .unwrap();

    let mut machine = StateMachine::new(&config, ledger);
    let result = machine.transition("begin", &[]);
    assert!(
        result.is_ok(),
        "source=last_completed should resolve to 'lint': {:?}",
        result.err()
    );
}

// ---------------------------------------------------------------------------
// StateParam source: default (None) — backwards-compatible comma-joined values
// ---------------------------------------------------------------------------

#[test]
fn test_state_param_source_default_unchanged() {
    let dir = tempdir().unwrap();
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();

    // No source field — should produce comma-joined set values ("tests,lint").
    config.states.get_mut("working").unwrap().params = Some(vec![StateParam {
        name: "all_items".to_string(),
        set: "check".to_string(),
        source: None,
    }]);

    config.transitions = vec![TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "begin".to_string(),
        args: vec![],
        gates: vec![make_gate(
            "command_succeeds",
            vec![(
                "cmd",
                toml::Value::String("test {{all_items}} = 'tests,lint'".to_string()),
            )],
        )],
    }];

    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut machine = StateMachine::new(&config, ledger);
    let result = machine.transition("begin", &[]);
    assert!(
        result.is_ok(),
        "default source should produce comma-joined values: {:?}",
        result.err()
    );
}

// ---------------------------------------------------------------------------
// query gate — template interpolation
// ---------------------------------------------------------------------------

#[test]
fn test_query_gate_interpolates_template_vars() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // Append events of a specific type
    ledger
        .append("tagged_event", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("tagged_event", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    // Query using {{target_type}} template var — should be interpolated
    let gate = make_gate(
        "query",
        vec![
            (
                "sql",
                toml::Value::String(
                    "SELECT count(*) >= 2 as result FROM events WHERE type = '{{target_type}}'"
                        .to_string(),
                ),
            ),
            ("expect", toml::Value::String("true".to_string())),
        ],
    );

    let mut state_params = HashMap::new();
    state_params.insert("target_type".to_string(), "tagged_event".to_string());

    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params,
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };

    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.passed,
        "query with interpolated template var should pass: {:?}",
        result.reason
    );
}

// ---------------------------------------------------------------------------
// Config validation: StateParam source
// ---------------------------------------------------------------------------

#[test]
fn test_validate_rejects_invalid_source() {
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();

    config.states.get_mut("working").unwrap().params = Some(vec![StateParam {
        name: "item".to_string(),
        set: "check".to_string(),
        source: Some("bogus".to_string()),
    }]);

    let errors = config.validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("source") && e.contains("bogus")),
        "should reject invalid source value, got: {:?}",
        errors
    );
}

// ---------------------------------------------------------------------------
// Positional args mapped to declared transition args (Issue #9)
// ---------------------------------------------------------------------------

#[test]
fn test_positional_arg_mapped_to_declared_transition_arg() {
    let dir = tempdir().unwrap();
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();

    // Transition declares args = ["item_id"] — first positional arg maps to item_id.
    config.transitions = vec![TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "begin".to_string(),
        args: vec!["item_id".to_string()],
        gates: vec![make_gate(
            "command_succeeds",
            vec![(
                "cmd",
                toml::Value::String("test {{item_id}} = 'BH-029'".to_string()),
            )],
        )],
    }];

    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut machine = StateMachine::new(&config, ledger);

    // Pass BH-029 as a positional arg (no '=' sign).
    let result = machine.transition("begin", &["BH-029".to_string()]);
    assert!(
        result.is_ok(),
        "positional arg should be mapped to declared arg name: {:?}",
        result.err()
    );
}

#[test]
fn test_positional_arg_mixed_with_key_value() {
    let dir = tempdir().unwrap();
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();

    // Transition declares args = ["item_id"].
    // Gate checks both {{item_id}} (positional) and {{severity}} (key=value).
    config.transitions = vec![TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "begin".to_string(),
        args: vec!["item_id".to_string()],
        gates: vec![make_gate(
            "command_succeeds",
            vec![(
                "cmd",
                toml::Value::String(
                    "test {{item_id}} = 'BH-029' && test {{severity}} = 'high'".to_string(),
                ),
            )],
        )],
    }];

    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut machine = StateMachine::new(&config, ledger);

    // Mix positional and key=value args.
    let result = machine.transition(
        "begin",
        &["BH-029".to_string(), "severity=high".to_string()],
    );
    assert!(
        result.is_ok(),
        "mixed positional and key=value args should work: {:?}",
        result.err()
    );
}

#[test]
fn test_positional_arg_overrides_state_param() {
    let dir = tempdir().unwrap();
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();

    // State param with source="current" would resolve to "tests" (first incomplete).
    // But positional arg should override it with "lint".
    config.states.get_mut("working").unwrap().params = Some(vec![StateParam {
        name: "current_item".to_string(),
        set: "check".to_string(),
        source: Some("current".to_string()),
    }]);

    config.transitions = vec![TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "begin".to_string(),
        args: vec!["current_item".to_string()],
        gates: vec![make_gate(
            "command_succeeds",
            vec![(
                "cmd",
                toml::Value::String("test {{current_item}} = 'lint'".to_string()),
            )],
        )],
    }];

    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut machine = StateMachine::new(&config, ledger);

    // Positional arg "lint" should override state_param "tests"
    let result = machine.transition("begin", &["lint".to_string()]);
    assert!(
        result.is_ok(),
        "positional arg should override state_param: {:?}",
        result.err()
    );
}

#[test]
fn test_excess_positional_args_ignored() {
    let dir = tempdir().unwrap();
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();

    // Only one declared arg — extra positional args should be silently ignored.
    config.transitions = vec![TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "begin".to_string(),
        args: vec!["item_id".to_string()],
        gates: vec![make_gate(
            "command_succeeds",
            vec![(
                "cmd",
                toml::Value::String("test {{item_id}} = 'BH-029'".to_string()),
            )],
        )],
    }];

    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut machine = StateMachine::new(&config, ledger);

    // Two positional args, but only one declared — second is ignored.
    let result = machine.transition("begin", &["BH-029".to_string(), "extra".to_string()]);
    assert!(
        result.is_ok(),
        "excess positional args should be ignored: {:?}",
        result.err()
    );
}

#[test]
fn test_no_declared_args_positional_ignored() {
    let dir = tempdir().unwrap();
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();

    // No declared args — positional args should be silently ignored (backward compat).
    config.transitions = vec![TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "begin".to_string(),
        args: vec![],
        gates: vec![],
    }];

    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut machine = StateMachine::new(&config, ledger);

    // Positional arg with no declared args — should not break anything.
    let result = machine.transition("begin", &["BH-029".to_string()]);
    assert!(
        result.is_ok(),
        "positional args with no declared args should be ignored: {:?}",
        result.err()
    );
}

// ---------------------------------------------------------------------------
// intent field on GateConfig and GateResult
// ---------------------------------------------------------------------------

#[test]
fn test_gate_result_has_intent_from_config() {
    // A GateConfig with an explicit intent should propagate it to GateResult.intent.
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let test_file = dir.path().join("existing.txt");
    std::fs::write(&test_file, "content").unwrap();

    let gate = GateConfig {
        gate_type: "file_exists".to_string(),
        intent: Some("spec must have real content".to_string()),
        gates: vec![],
        params: vec![(
            "path".to_string(),
            toml::Value::String(test_file.to_str().unwrap().to_string()),
        )]
        .into_iter()
        .collect(),
    };
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(result.passed, "gate should pass: {:?}", result.reason);
    assert_eq!(
        result.intent.as_deref(),
        Some("spec must have real content"),
        "intent should be taken from GateConfig"
    );
}

#[test]
fn test_gate_result_has_default_intent_when_missing() {
    // A GateConfig with intent=None should have a default intent filled in.
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let test_file = dir.path().join("existing.txt");
    std::fs::write(&test_file, "content").unwrap();

    let gate = GateConfig {
        gate_type: "file_exists".to_string(),
        intent: None,
        gates: vec![],
        params: vec![(
            "path".to_string(),
            toml::Value::String(test_file.to_str().unwrap().to_string()),
        )]
        .into_iter()
        .collect(),
    };
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(result.passed, "gate should pass: {:?}", result.reason);
    assert_eq!(
        result.intent.as_deref(),
        Some("required files must exist before proceeding"),
        "intent should be the default for file_exists"
    );
}

#[test]
fn test_validate_accepts_valid_sources() {
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();

    config.states.get_mut("working").unwrap().params = Some(vec![
        StateParam {
            name: "a".to_string(),
            set: "check".to_string(),
            source: Some("values".to_string()),
        },
        StateParam {
            name: "b".to_string(),
            set: "check".to_string(),
            source: Some("current".to_string()),
        },
        StateParam {
            name: "c".to_string(),
            set: "check".to_string(),
            source: Some("last_completed".to_string()),
        },
        StateParam {
            name: "d".to_string(),
            set: "check".to_string(),
            source: None,
        },
    ]);

    let errors = config.validate();
    let source_errors: Vec<_> = errors.iter().filter(|e| e.contains("source")).collect();
    assert!(
        source_errors.is_empty(),
        "valid sources should not produce errors: {:?}",
        source_errors
    );
}

// ---------------------------------------------------------------------------
// ledger_lacks_event
// ---------------------------------------------------------------------------

#[test]
fn test_ledger_lacks_event_pass_when_no_events() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "ledger_lacks_event",
        vec![("event", toml::Value::String("finding".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.passed,
        "expected pass (no findings) but reason: {:?}",
        result.reason
    );
}

#[test]
fn test_ledger_lacks_event_fail_when_event_exists() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut payload = BTreeMap::new();
    payload.insert("detail".to_string(), "something bad".to_string());
    ledger
        .append("finding", payload, &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "ledger_lacks_event",
        vec![("event", toml::Value::String("finding".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed, "expected gate to fail");
    let reason = result.reason.expect("expected a reason string");
    assert!(
        reason.contains('1'),
        "expected reason to contain '1', got: {}",
        reason
    );
}

#[test]
fn test_ledger_lacks_event_with_filter() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // Append a recon finding — should NOT match the audit filter.
    let mut recon_payload = BTreeMap::new();
    recon_payload.insert("detail".to_string(), "recon finding".to_string());
    recon_payload.insert("phase".to_string(), "recon".to_string());
    ledger
        .append("finding", recon_payload, &Recorder::AgentCli)
        .unwrap();

    let mut filter = toml::value::Table::new();
    filter.insert(
        "phase".to_string(),
        toml::Value::String("audit".to_string()),
    );

    let gate = make_gate(
        "ledger_lacks_event",
        vec![
            ("event", toml::Value::String("finding".to_string())),
            ("filter", toml::Value::Table(filter.clone())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.passed,
        "recon finding should not match audit filter; reason: {:?}",
        result.reason
    );

    // Now append an audit finding — gate should fail.
    let mut audit_payload = BTreeMap::new();
    audit_payload.insert("detail".to_string(), "audit finding".to_string());
    audit_payload.insert("phase".to_string(), "audit".to_string());
    ledger
        .append("finding", audit_payload, &Recorder::AgentCli)
        .unwrap();

    let gate2 = make_gate(
        "ledger_lacks_event",
        vec![
            ("event", toml::Value::String("finding".to_string())),
            ("filter", toml::Value::Table(filter)),
        ],
    );
    let ctx2 = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result2 = evaluate_gate(&gate2, &ctx2);
    assert!(!result2.passed, "audit finding should cause gate to fail");
}

// ---------------------------------------------------------------------------
// any_of (composite)
// ---------------------------------------------------------------------------

#[test]
fn test_any_of_passes_when_one_child_passes() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    // Create one file that exists
    let existing = dir.path().join("exists.txt");
    std::fs::write(&existing, "content").unwrap();

    let gate = GateConfig {
        gate_type: "any_of".to_string(),
        intent: None,
        gates: vec![
            make_gate(
                "file_exists",
                vec![("path", toml::Value::String("/nonexistent/xyz".to_string()))],
            ),
            make_gate(
                "file_exists",
                vec![(
                    "path",
                    toml::Value::String(existing.to_str().unwrap().to_string()),
                )],
            ),
        ],
        params: HashMap::new(),
    };
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.passed,
        "any_of should pass when one child passes, reason: {:?}",
        result.reason
    );
}

#[test]
fn test_any_of_fails_when_no_child_passes() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = GateConfig {
        gate_type: "any_of".to_string(),
        intent: None,
        gates: vec![
            make_gate(
                "file_exists",
                vec![("path", toml::Value::String("/nonexistent/abc".to_string()))],
            ),
            make_gate(
                "file_exists",
                vec![("path", toml::Value::String("/nonexistent/def".to_string()))],
            ),
        ],
        params: HashMap::new(),
    };
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed, "any_of should fail when no child passes");
}

// ---------------------------------------------------------------------------
// all_of (composite)
// ---------------------------------------------------------------------------

#[test]
fn test_all_of_passes_when_all_children_pass() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let file_a = dir.path().join("a.txt");
    let file_b = dir.path().join("b.txt");
    std::fs::write(&file_a, "a").unwrap();
    std::fs::write(&file_b, "b").unwrap();

    let gate = GateConfig {
        gate_type: "all_of".to_string(),
        intent: None,
        gates: vec![
            make_gate(
                "file_exists",
                vec![(
                    "path",
                    toml::Value::String(file_a.to_str().unwrap().to_string()),
                )],
            ),
            make_gate(
                "file_exists",
                vec![(
                    "path",
                    toml::Value::String(file_b.to_str().unwrap().to_string()),
                )],
            ),
        ],
        params: HashMap::new(),
    };
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.passed,
        "all_of should pass when all children pass, reason: {:?}",
        result.reason
    );
}

#[test]
fn test_all_of_fails_when_one_child_fails() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let file_a = dir.path().join("a.txt");
    std::fs::write(&file_a, "a").unwrap();

    let gate = GateConfig {
        gate_type: "all_of".to_string(),
        intent: None,
        gates: vec![
            make_gate(
                "file_exists",
                vec![(
                    "path",
                    toml::Value::String(file_a.to_str().unwrap().to_string()),
                )],
            ),
            make_gate(
                "file_exists",
                vec![("path", toml::Value::String("/nonexistent/xyz".to_string()))],
            ),
        ],
        params: HashMap::new(),
    };
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed, "all_of should fail when one child fails");
}

// ---------------------------------------------------------------------------
// not (composite)
// ---------------------------------------------------------------------------

#[test]
fn test_not_inverts_passing_child() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let existing = dir.path().join("exists.txt");
    std::fs::write(&existing, "content").unwrap();

    let gate = GateConfig {
        gate_type: "not".to_string(),
        intent: None,
        gates: vec![make_gate(
            "file_exists",
            vec![(
                "path",
                toml::Value::String(existing.to_str().unwrap().to_string()),
            )],
        )],
        params: HashMap::new(),
    };
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed, "not should invert a passing child to fail");
}

#[test]
fn test_not_inverts_failing_child() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = GateConfig {
        gate_type: "not".to_string(),
        intent: None,
        gates: vec![make_gate(
            "file_exists",
            vec![("path", toml::Value::String("/nonexistent/xyz".to_string()))],
        )],
        params: HashMap::new(),
    };
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.passed,
        "not should invert a failing child to pass, reason: {:?}",
        result.reason
    );
}

// ---------------------------------------------------------------------------
// k_of_n (composite)
// ---------------------------------------------------------------------------

#[test]
fn test_k_of_n_passes_at_threshold() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let file_a = dir.path().join("a.txt");
    let file_b = dir.path().join("b.txt");
    std::fs::write(&file_a, "a").unwrap();
    std::fs::write(&file_b, "b").unwrap();

    let gate = GateConfig {
        gate_type: "k_of_n".to_string(),
        intent: None,
        gates: vec![
            make_gate(
                "file_exists",
                vec![(
                    "path",
                    toml::Value::String(file_a.to_str().unwrap().to_string()),
                )],
            ),
            make_gate(
                "file_exists",
                vec![(
                    "path",
                    toml::Value::String(file_b.to_str().unwrap().to_string()),
                )],
            ),
            make_gate(
                "file_exists",
                vec![("path", toml::Value::String("/nonexistent/xyz".to_string()))],
            ),
        ],
        params: vec![("k".to_string(), toml::Value::Integer(2))]
            .into_iter()
            .collect(),
    };
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.passed,
        "k_of_n should pass when passed_count >= k, reason: {:?}",
        result.reason
    );
}

#[test]
fn test_k_of_n_fails_below_threshold() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let file_a = dir.path().join("a.txt");
    std::fs::write(&file_a, "a").unwrap();

    let gate = GateConfig {
        gate_type: "k_of_n".to_string(),
        intent: None,
        gates: vec![
            make_gate(
                "file_exists",
                vec![(
                    "path",
                    toml::Value::String(file_a.to_str().unwrap().to_string()),
                )],
            ),
            make_gate(
                "file_exists",
                vec![("path", toml::Value::String("/nonexistent/abc".to_string()))],
            ),
            make_gate(
                "file_exists",
                vec![("path", toml::Value::String("/nonexistent/def".to_string()))],
            ),
        ],
        params: vec![("k".to_string(), toml::Value::Integer(2))]
            .into_iter()
            .collect(),
    };
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed, "k_of_n should fail when passed_count < k");
}

// ---------------------------------------------------------------------------
// evaluable field
// ---------------------------------------------------------------------------

#[test]
fn test_gate_result_evaluable_default_true() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let test_file = dir.path().join("existing.txt");
    std::fs::write(&test_file, "content").unwrap();

    let gate = make_gate(
        "file_exists",
        vec![(
            "path",
            toml::Value::String(test_file.to_str().unwrap().to_string()),
        )],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(result.evaluable, "normal gates should be evaluable");
}

// ---------------------------------------------------------------------------
// Unevaluable gate tests — missing template vars
// ---------------------------------------------------------------------------

#[test]
fn test_query_gate_unevaluable_on_missing_template_var() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "query",
        vec![(
            "sql",
            toml::Value::String(
                "SELECT count(*) >= 1 FROM events WHERE perspective='{{current_perspective}}'"
                    .to_string(),
            ),
        )],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.evaluable, "gate should be unevaluable");
    assert!(!result.passed, "unevaluable gate should not pass");
    assert!(
        result
            .reason
            .as_ref()
            .unwrap()
            .contains("current_perspective"),
        "reason should mention the missing variable: {:?}",
        result.reason
    );
}

#[test]
fn test_command_gate_unevaluable_on_missing_template_var() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "command_succeeds",
        vec![("cmd", toml::Value::String("echo {{some_arg}}".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.evaluable, "gate should be unevaluable");
    assert!(!result.passed);
    assert!(result.reason.as_ref().unwrap().contains("some_arg"));
}

#[test]
fn test_file_exists_unevaluable_on_missing_template_var() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "file_exists",
        vec![(
            "path",
            toml::Value::String("{{data_root}}/file.txt".to_string()),
        )],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.evaluable, "gate should be unevaluable");
    assert!(!result.passed);
    assert!(result.reason.as_ref().unwrap().contains("data_root"));
}

#[test]
fn test_query_gate_evaluable_when_var_provided() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "query",
        vec![
            (
                "sql",
                toml::Value::String(
                    "SELECT count(*) >= 1 FROM events WHERE type='{{my_type}}'".to_string(),
                ),
            ),
            ("expect", toml::Value::String("false".to_string())),
        ],
    );
    let mut state_params = HashMap::new();
    state_params.insert("my_type".to_string(), "nonexistent".to_string());
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params,
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.evaluable,
        "gate should be evaluable when var provided"
    );
}

// ---------------------------------------------------------------------------
// attestation — command gates produce attestation data
// ---------------------------------------------------------------------------

#[test]
fn test_command_succeeds_produces_attestation() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "command_succeeds",
        vec![("cmd", toml::Value::String("echo hello".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(result.passed);
    let att = result
        .attestation
        .expect("command_succeeds should produce attestation");
    assert_eq!(att.gate_type, "command_succeeds");
    assert_eq!(att.exit_code, 0);
    assert!(!att.stdout_hash.is_empty());
    assert!(att.wall_time_ms < 10_000);
    assert!(!att.executed_at.is_empty());
}

#[test]
fn test_command_output_produces_attestation() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "command_output",
        vec![
            ("cmd", toml::Value::String("echo hello".to_string())),
            ("expect", toml::Value::String("hello".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(result.passed);
    let att = result
        .attestation
        .expect("command_output should produce attestation");
    assert_eq!(att.gate_type, "command_output");
    assert_eq!(att.exit_code, 0);

    use sha2::{Digest, Sha256};
    let expected_hash = format!("{:x}", Sha256::digest(b"hello\n"));
    assert_eq!(att.stdout_hash, expected_hash);
}

// ---------------------------------------------------------------------------
// snapshot_compare attestation
// ---------------------------------------------------------------------------

#[test]
fn test_snapshot_compare_produces_attestation() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "snapshot_compare",
        vec![
            (
                "cmd",
                toml::Value::String(r#"echo '{"count": 42}'"#.to_string()),
            ),
            ("extract", toml::Value::String("count".to_string())),
            ("compare", toml::Value::String("eq".to_string())),
            ("reference", toml::Value::String("42".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(result.passed);
    let att = result
        .attestation
        .expect("snapshot_compare should produce attestation");
    assert_eq!(att.gate_type, "snapshot_compare");
    assert_eq!(att.exit_code, 0);
    assert!(!att.stdout_hash.is_empty());
}

// ---------------------------------------------------------------------------
// attest=false opt-out + non-command gates produce no attestation
// ---------------------------------------------------------------------------

#[test]
fn test_attest_false_suppresses_attestation() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "command_succeeds",
        vec![
            ("cmd", toml::Value::String("true".to_string())),
            ("attest", toml::Value::Boolean(false)),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(result.passed);
    assert!(
        result.attestation.is_none(),
        "attest=false should suppress attestation"
    );
}

#[test]
fn test_non_command_gates_have_no_attestation() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let test_file = dir.path().join("exists.txt");
    std::fs::write(&test_file, "content").unwrap();

    let gate = make_gate(
        "file_exists",
        vec![(
            "path",
            toml::Value::String(test_file.to_str().unwrap().to_string()),
        )],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(result.passed);
    assert!(
        result.attestation.is_none(),
        "file_exists should never produce attestation"
    );
}

// ---------------------------------------------------------------------------
// Attestation stdout hash determinism
// ---------------------------------------------------------------------------

#[test]
fn test_attestation_stdout_hash_is_deterministic() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "command_succeeds",
        vec![("cmd", toml::Value::String("echo hello".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };

    use sha2::{Digest, Sha256};
    let expected_hash = format!("{:x}", Sha256::digest(b"hello\n"));

    let result = evaluate_gate(&gate, &ctx);
    let att = result.attestation.unwrap();
    assert_eq!(
        att.stdout_hash, expected_hash,
        "stdout hash should match sha256 of 'hello\\n'"
    );
}

// ---------------------------------------------------------------------------
// ledger_has_event_since — custom since parameter
// ---------------------------------------------------------------------------

#[test]
fn test_ledger_has_event_since_custom_event() {
    // transition → check_done → failing_test
    // Gate: has "failing_test" since the last "check_done" → should PASS
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut trans_fields = BTreeMap::new();
    trans_fields.insert("from".to_string(), "idle".to_string());
    trans_fields.insert("to".to_string(), "working".to_string());
    trans_fields.insert("command".to_string(), "begin".to_string());
    ledger
        .append("state_transition", trans_fields, &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("check_done", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("failing_test", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("failing_test".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:check_done".to_string()),
            ),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "working",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(
        evaluate_gate(&gate, &ctx).passed,
        "should pass: failing_test exists after check_done"
    );
}

#[test]
fn test_ledger_has_event_since_custom_event_fail() {
    // transition → failing_test → check_done
    // Gate: has "failing_test" since the last "check_done" → should FAIL
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut trans_fields = BTreeMap::new();
    trans_fields.insert("from".to_string(), "idle".to_string());
    trans_fields.insert("to".to_string(), "working".to_string());
    trans_fields.insert("command".to_string(), "begin".to_string());
    ledger
        .append("state_transition", trans_fields, &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("failing_test", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    ledger
        .append("check_done", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("failing_test".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:check_done".to_string()),
            ),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "working",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(
        !evaluate_gate(&gate, &ctx).passed,
        "should fail: failing_test is before check_done"
    );
}

#[test]
fn test_ledger_has_event_since_custom_event_fallback() {
    // No "check_done" baseline exists → count from the run start (seq 0), NOT
    // from the last transition. failing_test recorded BEFORE the transition
    // must still count. (Before the fix this fell back to last_transition and
    // would have FAILED here — the removed quirk.)
    //
    // This is the case sahjhan #34 had to preserve while rejecting typos: a
    // declared event type that has not been recorded yet still resolves.
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    ledger
        .append("failing_test", BTreeMap::new(), &Recorder::AgentCli)
        .unwrap();
    let mut trans_fields = BTreeMap::new();
    trans_fields.insert("from".to_string(), "idle".to_string());
    trans_fields.insert("to".to_string(), "working".to_string());
    trans_fields.insert("command".to_string(), "begin".to_string());
    ledger
        .append("state_transition", trans_fields, &Recorder::AgentCli)
        .unwrap();

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("failing_test".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:check_done".to_string()),
            ),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "working",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert!(
        evaluate_gate(&gate, &ctx).passed,
        "missing baseline must count from run start (seq 0), so a failing_test \
         before the last transition still counts"
    );
}

// ---------------------------------------------------------------------------
// query gate — named queries ([queries.<name>], issue #32)
// ---------------------------------------------------------------------------

/// Build a config from examples/minimal with one named query declared.
fn config_with_query(name: &str, sql: &str, intent: Option<&str>) -> ProtocolConfig {
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.queries.insert(
        name.to_string(),
        sahjhan::config::NamedQuery {
            sql: sql.to_string(),
            intent: intent.map(|s| s.to_string()),
        },
    );
    config
}

#[test]
fn test_query_gate_named_reference_resolves() {
    let dir = tempdir().unwrap();
    let config = config_with_query(
        "few_events",
        "SELECT count(*) < 10 as result FROM events",
        None,
    );
    let ledger_path = dir.path().join("ledger.jsonl");
    let mut ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();
    for _ in 0..3 {
        ledger
            .append("some_event", BTreeMap::new(), &Recorder::AgentCli)
            .unwrap();
    }

    let gate = make_gate(
        "query",
        vec![
            ("query", toml::Value::String("few_events".to_string())),
            ("expect", toml::Value::String("true".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(
        result.passed,
        "named query should resolve and pass: {:?}",
        result.reason
    );
    assert!(
        result.description.contains("few_events"),
        "description should name the query: {}",
        result.description
    );
}

#[test]
fn test_query_gate_named_intent_used_as_gate_intent() {
    let dir = tempdir().unwrap();
    let config = config_with_query(
        "few_events",
        "SELECT count(*) < 10 as result FROM events",
        Some("the run must stay under the event budget"),
    );
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "query",
        vec![("query", toml::Value::String("few_events".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert_eq!(
        result.intent.as_deref(),
        Some("the run must stay under the event budget"),
        "named query intent should become the gate intent"
    );
}

#[test]
fn test_query_gate_own_intent_beats_named_query_intent() {
    let dir = tempdir().unwrap();
    let config = config_with_query(
        "few_events",
        "SELECT count(*) < 10 as result FROM events",
        Some("named intent"),
    );
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let mut gate = make_gate(
        "query",
        vec![("query", toml::Value::String("few_events".to_string()))],
    );
    gate.intent = Some("gate intent".to_string());
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    assert_eq!(
        evaluate_gate(&gate, &ctx).intent.as_deref(),
        Some("gate intent")
    );
}

#[test]
fn test_query_gate_unknown_named_query_fails() {
    let dir = tempdir().unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "query",
        vec![("query", toml::Value::String("nope".to_string()))],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed);
    assert!(
        result
            .reason
            .as_ref()
            .unwrap()
            .contains("undeclared query 'nope'"),
        "reason should name the missing query: {:?}",
        result.reason
    );
}

#[test]
fn test_query_gate_sql_and_named_query_conflict_fails() {
    let dir = tempdir().unwrap();
    let config = config_with_query("few_events", "SELECT 1", None);
    let ledger_path = dir.path().join("ledger.jsonl");
    let ledger = Ledger::init(&ledger_path, "test", "1.0.0").unwrap();

    let gate = make_gate(
        "query",
        vec![
            ("query", toml::Value::String("few_events".to_string())),
            ("sql", toml::Value::String("SELECT 2".to_string())),
        ],
    );
    let ctx = GateContext {
        ledger: &ledger,
        config: &config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: dir.path().to_path_buf(),
        caller_dir: dir.path().to_path_buf(),
        event_fields: None,
    };
    let result = evaluate_gate(&gate, &ctx);
    assert!(!result.passed, "a gate may not carry both forms");
    assert!(
        result.reason.as_ref().unwrap().contains("both"),
        "reason should explain the conflict: {:?}",
        result.reason
    );
}

// ---------------------------------------------------------------------------
// ledger_has_event_since: `since_filter` scopes the window (sahjhan #35)
//
// `filter` scopes which events count; the anchor was always global. With N
// concurrent actors that makes a per-actor gate a per-run gate wearing a
// filter — whichever actor moves first resets everyone's window, and the
// others lose an authorization they legitimately hold.
// ---------------------------------------------------------------------------

/// `examples/minimal` plus the event vocabulary the concurrent-TDD case needs.
/// The declarations matter: `since` only resolves against a declared type, and
/// the declared field lists are what `validate()` checks a `since_filter`
/// against.
fn _tdd_config() -> ProtocolConfig {
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let declared: sahjhan::config::events::EventsFile = toml::from_str(
        r#"
[events.tdd_evidence]
description = "An agent recorded a failing test before editing source"
fields = [
    { name = "agent_id", type = "string" },
    { name = "finding_id", type = "string", optional = true },
]

[events.fix_commit]
description = "An agent's fix landed"
fields = [{ name = "agent_id", type = "string" }]

[events.finding_resolved]
description = "A finding was closed out"
fields = [{ name = "id", type = "string" }]
"#,
    )
    .unwrap();
    config.events.extend(declared.events);
    config
}

fn _entry(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// A gate context standing in for one actor: `agent_id` is the template var
/// `hook eval --agent-id` binds.
fn _actor_ctx<'a>(
    ledger: &'a Ledger,
    config: &'a ProtocolConfig,
    dir: &Path,
    agent_id: &str,
) -> GateContext<'a> {
    let mut state_params = HashMap::new();
    state_params.insert("agent_id".to_string(), agent_id.to_string());
    GateContext {
        ledger,
        config,
        current_state: "working",
        state_params,
        working_dir: dir.to_path_buf(),
        caller_dir: dir.to_path_buf(),
        event_fields: None,
    }
}

fn _filter(pairs: &[(&str, &str)]) -> toml::Value {
    let mut t = toml::map::Map::new();
    for (k, v) in pairs {
        t.insert(k.to_string(), toml::Value::String(v.to_string()));
    }
    toml::Value::Table(t)
}

#[test]
fn test_since_filter_scopes_the_window_to_the_actor() {
    // The holtz reproduction: two agents each record evidence, then agent-a's
    // fix lands. Agent-b still holds the evidence it recorded, and must keep
    // its authorization; agent-a has consumed its own and must lose it.
    let dir = tempdir().unwrap();
    let config = _tdd_config();
    let mut ledger = Ledger::init(&dir.path().join("ledger.jsonl"), "test", "1.0.0").unwrap();
    ledger
        .append(
            "tdd_evidence",
            _entry(&[("agent_id", "agent-a")]),
            &Recorder::AgentCli,
        )
        .unwrap();
    ledger
        .append(
            "tdd_evidence",
            _entry(&[("agent_id", "agent-b")]),
            &Recorder::AgentCli,
        )
        .unwrap();
    ledger
        .append(
            "fix_commit",
            _entry(&[("agent_id", "agent-a")]),
            &Recorder::AgentCli,
        )
        .unwrap();

    let params = vec![
        ("event", toml::Value::String("tdd_evidence".to_string())),
        (
            "since",
            toml::Value::String("last_event_of_type:fix_commit".to_string()),
        ),
        ("filter", _filter(&[("agent_id", "{{agent_id}}")])),
    ];

    // Without a since_filter the anchor is global: agent-a's fix_commit ends
    // agent-b's window too. This is the bug, pinned.
    let unscoped = make_gate("ledger_has_event_since", params.clone());
    assert!(
        !evaluate_gate(
            &unscoped,
            &_actor_ctx(&ledger, &config, dir.path(), "agent-b")
        )
        .passed,
        "a global anchor lets a sibling's event close agent-b's window"
    );

    // With one, each actor gets its own window over the same ledger.
    let mut scoped_params = params;
    scoped_params.push(("since_filter", _filter(&[("agent_id", "{{agent_id}}")])));
    let scoped = make_gate("ledger_has_event_since", scoped_params);
    assert!(
        evaluate_gate(
            &scoped,
            &_actor_ctx(&ledger, &config, dir.path(), "agent-b")
        )
        .passed,
        "agent-b holds evidence recorded after its own last fix_commit (it has none)"
    );
    assert!(
        !evaluate_gate(
            &scoped,
            &_actor_ctx(&ledger, &config, dir.path(), "agent-a")
        )
        .passed,
        "agent-a's own fix_commit consumed its own evidence — the window still closes"
    );
}

#[test]
fn test_since_filter_correlates_on_a_field_of_the_counted_event() {
    // The window holtz could only write as raw SQL: evidence authorizes until a
    // `finding_resolved` naming *that finding* lands after it. The correlation
    // is between two event streams keyed on a field they share.
    let dir = tempdir().unwrap();
    let config = _tdd_config();
    let mut ledger = Ledger::init(&dir.path().join("ledger.jsonl"), "test", "1.0.0").unwrap();
    ledger
        .append(
            "tdd_evidence",
            _entry(&[("agent_id", "agent-a"), ("finding_id", "f1")]),
            &Recorder::AgentCli,
        )
        .unwrap();
    ledger
        .append(
            "tdd_evidence",
            _entry(&[("agent_id", "agent-a"), ("finding_id", "f2")]),
            &Recorder::AgentCli,
        )
        .unwrap();
    ledger
        .append(
            "finding_resolved",
            _entry(&[("id", "f1")]),
            &Recorder::AgentCli,
        )
        .unwrap();

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("tdd_evidence".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:finding_resolved".to_string()),
            ),
            ("filter", _filter(&[("agent_id", "{{agent_id}}")])),
            ("since_filter", _filter(&[("id", "{{event.finding_id}}")])),
        ],
    );

    // f1 is consumed; f2 is not. One live piece of evidence is enough.
    assert!(
        evaluate_gate(&gate, &_actor_ctx(&ledger, &config, dir.path(), "agent-a")).passed,
        "resolving f1 must not consume the evidence for f2"
    );

    // Resolve f2 as well and every window closes.
    ledger
        .append(
            "finding_resolved",
            _entry(&[("id", "f2")]),
            &Recorder::AgentCli,
        )
        .unwrap();
    assert!(
        !evaluate_gate(&gate, &_actor_ctx(&ledger, &config, dir.path(), "agent-a")).passed,
        "with both findings resolved the actor holds no live evidence"
    );
}

#[test]
fn test_since_filter_does_not_count_a_candidate_it_cannot_scope() {
    // A candidate carrying no value for a correlated field has no window to be
    // tested against. Counting it would be an authorization the gate cannot
    // place, so it does not count — and the failure says which field is missing
    // rather than reporting an absence of evidence.
    let dir = tempdir().unwrap();
    let config = _tdd_config();
    let mut ledger = Ledger::init(&dir.path().join("ledger.jsonl"), "test", "1.0.0").unwrap();
    ledger
        .append(
            "tdd_evidence",
            _entry(&[("agent_id", "agent-a")]),
            &Recorder::AgentCli,
        )
        .unwrap();

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("tdd_evidence".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:finding_resolved".to_string()),
            ),
            ("since_filter", _filter(&[("id", "{{event.finding_id}}")])),
        ],
    );
    let result = evaluate_gate(&gate, &_actor_ctx(&ledger, &config, dir.path(), "agent-a"));
    assert!(
        !result.passed,
        "evidence with no finding_id cannot be scoped, so it cannot authorize"
    );
    let reason = result.reason.unwrap_or_default();
    assert!(
        reason.contains("finding_id") && reason.contains("could not be scoped"),
        "the failure must name the field the window is keyed on: {}",
        reason
    );
}

#[test]
fn test_since_filter_matching_no_baseline_measures_from_the_run_start() {
    // An actor's first turn: nothing matches the anchor filter yet. That is the
    // same seq 0 a not-yet-recorded anchor resolves to, and it is why a
    // since_filter naming a field nothing carries is a config error rather than
    // a gate-time diagnostic — here the two are indistinguishable.
    let dir = tempdir().unwrap();
    let config = _tdd_config();
    let mut ledger = Ledger::init(&dir.path().join("ledger.jsonl"), "test", "1.0.0").unwrap();
    ledger
        .append(
            "fix_commit",
            _entry(&[("agent_id", "agent-a")]),
            &Recorder::AgentCli,
        )
        .unwrap();
    ledger
        .append(
            "tdd_evidence",
            _entry(&[("agent_id", "agent-b")]),
            &Recorder::AgentCli,
        )
        .unwrap();

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("tdd_evidence".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:fix_commit".to_string()),
            ),
            ("filter", _filter(&[("agent_id", "{{agent_id}}")])),
            ("since_filter", _filter(&[("agent_id", "{{agent_id}}")])),
        ],
    );
    assert!(
        evaluate_gate(&gate, &_actor_ctx(&ledger, &config, dir.path(), "agent-b")).passed,
        "agent-b has never committed a fix, so its whole run is the window"
    );
}

#[test]
fn test_since_filter_appears_in_the_gate_description() {
    // `gate check` and a blocked transition print the description; an operator
    // reading "since last 'fix_commit' event" with no scoping shown cannot tell
    // whose window they are looking at.
    let dir = tempdir().unwrap();
    let config = _tdd_config();
    let ledger = Ledger::init(&dir.path().join("ledger.jsonl"), "test", "1.0.0").unwrap();

    let gate = make_gate(
        "ledger_has_event_since",
        vec![
            ("event", toml::Value::String("tdd_evidence".to_string())),
            (
                "since",
                toml::Value::String("last_event_of_type:fix_commit".to_string()),
            ),
            ("since_filter", _filter(&[("agent_id", "{{agent_id}}")])),
        ],
    );
    let result = evaluate_gate(&gate, &_actor_ctx(&ledger, &config, dir.path(), "agent-a"));
    assert!(
        result.description.contains("scoped to")
            && result.description.contains("agent_id={{agent_id}}"),
        "the description must show what the window keys on: {}",
        result.description
    );
}

// ---------------------------------------------------------------------------
// anchor — which directory a command gate is evaluated at (#46)
// ---------------------------------------------------------------------------

/// Two trees that disagree. `marker` says which one a command is standing in,
/// so a gate that reads it reports its own anchor rather than being taken on
/// trust. Returns (project_root, caller_dir) — the caller's tree is nested
/// inside the project, which is where Claude Code puts a subagent's worktree.
fn _two_trees(dir: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let project = dir.join("project");
    let caller = project.join(".worktrees/fix-1");
    std::fs::create_dir_all(&caller).unwrap();
    std::fs::write(project.join("marker"), "project\n").unwrap();
    std::fs::write(caller.join("marker"), "caller\n").unwrap();
    (project, caller)
}

fn _anchored_ctx<'a>(
    ledger: &'a Ledger,
    config: &'a ProtocolConfig,
    project: &Path,
    caller: &Path,
) -> GateContext<'a> {
    GateContext {
        ledger,
        config,
        current_state: "idle",
        state_params: HashMap::new(),
        working_dir: project.to_path_buf(),
        caller_dir: caller.to_path_buf(),
        event_fields: None,
    }
}

/// A `command_succeeds` gate reading the marker of whichever tree it runs in.
fn _marker_gate(expect: &str, anchor: Option<&str>) -> GateConfig {
    let mut params = vec![(
        "cmd",
        toml::Value::String(format!("grep -q {} marker", expect)),
    )];
    if let Some(a) = anchor {
        params.push(("anchor", toml::Value::String(a.to_string())));
    }
    make_gate("command_succeeds", params)
}

#[test]
fn test_command_gate_defaults_to_the_project_anchor() {
    // The default must not move: a gate that says nothing about anchoring runs
    // at the project root, which is the whole of holtz #85.
    let dir = tempdir().unwrap();
    let (project, caller) = _two_trees(dir.path());
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger = Ledger::init(&dir.path().join("ledger.jsonl"), "test", "1.0.0").unwrap();
    let ctx = _anchored_ctx(&ledger, &config, &project, &caller);

    assert!(evaluate_gate(&_marker_gate("project", None), &ctx).passed);
    assert!(
        !evaluate_gate(&_marker_gate("caller", None), &ctx).passed,
        "an un-anchored gate must not see the caller's tree"
    );
}

#[test]
fn test_command_gate_anchor_project_is_the_default_spelled_out() {
    let dir = tempdir().unwrap();
    let (project, caller) = _two_trees(dir.path());
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger = Ledger::init(&dir.path().join("ledger.jsonl"), "test", "1.0.0").unwrap();
    let ctx = _anchored_ctx(&ledger, &config, &project, &caller);

    assert!(evaluate_gate(&_marker_gate("project", Some("project")), &ctx).passed);
    assert!(!evaluate_gate(&_marker_gate("caller", Some("project")), &ctx).passed);
}

#[test]
fn test_command_gate_anchor_caller_reads_the_callers_tree() {
    // The reproduction in #46: an actor working in its own worktree can now
    // pass a gate that is true of *its* tree, which the project anchor calls
    // false for every actor but one.
    let dir = tempdir().unwrap();
    let (project, caller) = _two_trees(dir.path());
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger = Ledger::init(&dir.path().join("ledger.jsonl"), "test", "1.0.0").unwrap();
    let ctx = _anchored_ctx(&ledger, &config, &project, &caller);

    assert!(
        evaluate_gate(&_marker_gate("caller", Some("caller")), &ctx).passed,
        "anchor = \"caller\" must evaluate in the caller's tree"
    );
    assert!(
        !evaluate_gate(&_marker_gate("project", Some("caller")), &ctx).passed,
        "and must not fall back to the project's"
    );
}

#[test]
fn test_command_output_gate_honours_the_caller_anchor() {
    let dir = tempdir().unwrap();
    let (project, caller) = _two_trees(dir.path());
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger = Ledger::init(&dir.path().join("ledger.jsonl"), "test", "1.0.0").unwrap();
    let ctx = _anchored_ctx(&ledger, &config, &project, &caller);

    let gate = make_gate(
        "command_output",
        vec![
            ("cmd", toml::Value::String("cat marker".to_string())),
            ("expect", toml::Value::String("caller".to_string())),
            ("anchor", toml::Value::String("caller".to_string())),
        ],
    );
    let result = evaluate_gate(&gate, &ctx);
    assert!(result.passed, "reason: {:?}", result.reason);
}

#[test]
fn test_snapshot_compare_gate_honours_the_caller_anchor() {
    let dir = tempdir().unwrap();
    let (project, caller) = _two_trees(dir.path());
    std::fs::write(project.join("count.json"), r#"{"n": 1}"#).unwrap();
    std::fs::write(caller.join("count.json"), r#"{"n": 7}"#).unwrap();
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger = Ledger::init(&dir.path().join("ledger.jsonl"), "test", "1.0.0").unwrap();
    let ctx = _anchored_ctx(&ledger, &config, &project, &caller);

    let gate = make_gate(
        "snapshot_compare",
        vec![
            ("cmd", toml::Value::String("cat count.json".to_string())),
            ("extract", toml::Value::String("n".to_string())),
            ("compare", toml::Value::String("eq".to_string())),
            ("reference", toml::Value::String("7".to_string())),
            ("anchor", toml::Value::String("caller".to_string())),
        ],
    );
    let result = evaluate_gate(&gate, &ctx);
    assert!(result.passed, "reason: {:?}", result.reason);
}

#[test]
fn test_unreadable_anchor_fails_the_gate_closed() {
    // Config validation rejects these before a config can seal. If one reaches
    // evaluation anyway, the gate must fail rather than quietly fall back to
    // the project root — a gate evaluated somewhere its author did not mean is
    // evidence of nothing, and the fallback is spelled exactly like a correct
    // config that never mentioned `anchor`.
    let dir = tempdir().unwrap();
    let (project, caller) = _two_trees(dir.path());
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger = Ledger::init(&dir.path().join("ledger.jsonl"), "test", "1.0.0").unwrap();
    let ctx = _anchored_ctx(&ledger, &config, &project, &caller);

    // A command that passes in *either* tree, so only the anchor can fail it.
    let always = |anchor: toml::Value| {
        make_gate(
            "command_succeeds",
            vec![
                ("cmd", toml::Value::String("true".to_string())),
                ("anchor", anchor),
            ],
        )
    };

    for bad in [
        toml::Value::String("callr".to_string()),
        toml::Value::String("".to_string()),
        toml::Value::Integer(1),
        toml::Value::Boolean(true),
    ] {
        let result = evaluate_gate(&always(bad.clone()), &ctx);
        assert!(
            !result.passed,
            "anchor {:?} must fail the gate, not take the default",
            bad
        );
        assert!(
            result.reason.unwrap_or_default().contains("anchor"),
            "the reason must name the anchor as the problem"
        );
    }
}

#[test]
fn test_attestation_records_the_directory_the_command_ran_in() {
    // Once the same cmd can be true in one tree and false in another, "exited
    // 0" is only evidence if the record says where.
    let dir = tempdir().unwrap();
    let (project, caller) = _two_trees(dir.path());
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let ledger = Ledger::init(&dir.path().join("ledger.jsonl"), "test", "1.0.0").unwrap();
    let ctx = _anchored_ctx(&ledger, &config, &project, &caller);

    let at_project = evaluate_gate(&_marker_gate("project", None), &ctx)
        .attestation
        .expect("a passing command gate attests");
    assert_eq!(at_project.working_dir, project.display().to_string());

    let at_caller = evaluate_gate(&_marker_gate("caller", Some("caller")), &ctx)
        .attestation
        .expect("a passing command gate attests");
    assert_eq!(at_caller.working_dir, caller.display().to_string());
}
