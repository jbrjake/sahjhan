use sahjhan::config::ProtocolConfig;
use std::path::Path;

#[test]
fn test_gate_config_nested_gates_deserialize() {
    let toml_str = r#"
[[transitions]]
from = "idle"
to = "done"
command = "go"
gates = [
    { type = "any_of", gates = [
        { type = "file_exists", path = "a.txt" },
        { type = "file_exists", path = "b.txt" },
    ]},
]
"#;
    let tf: sahjhan::config::transitions::TransitionsFile = toml::from_str(toml_str).unwrap();
    let gate = &tf.transitions[0].gates[0];
    assert_eq!(gate.gate_type, "any_of");
    assert_eq!(gate.gates.len(), 2);
    assert_eq!(gate.gates[0].gate_type, "file_exists");
    assert_eq!(gate.gates[1].gate_type, "file_exists");
}

#[test]
fn test_event_field_optional_defaults_false() {
    let toml_str = r#"
[events.test_event]
description = "Test"
fields = [
    { name = "required_field", type = "string" },
]
"#;
    let events_file: sahjhan::config::events::EventsFile = toml::from_str(toml_str).unwrap();
    let event = &events_file.events["test_event"];
    assert!(!event.fields[0].optional);
}

#[test]
fn test_event_field_optional_true() {
    let toml_str = r#"
[events.test_event]
description = "Test"
fields = [
    { name = "opt_field", type = "string", optional = true },
]
"#;
    let events_file: sahjhan::config::events::EventsFile = toml::from_str(toml_str).unwrap();
    let event = &events_file.events["test_event"];
    assert!(event.fields[0].optional);
}

#[test]
fn test_event_field_set_deserializes() {
    let toml_str = r#"
[events.finding]
description = "Test"
fields = [
    { name = "perspective", type = "string", set = "perspective" },
    { name = "id", type = "string" },
]
"#;
    let events_file: sahjhan::config::events::EventsFile = toml::from_str(toml_str).unwrap();
    let event = &events_file.events["finding"];
    assert_eq!(event.fields[0].set.as_deref(), Some("perspective"));
    assert_eq!(event.fields[1].set, None);
}

#[test]
fn test_event_field_unknown_key_is_a_load_error() {
    // On 0.28.3 `set = …` parsed clean and did nothing. A misspelling of it —
    // or of any key — must not get the same treatment.
    let toml_str = r#"
[events.finding]
description = "Test"
fields = [
    { name = "perspective", type = "string", sets = "perspective" },
]
"#;
    let err = toml::from_str::<sahjhan::config::events::EventsFile>(toml_str)
        .expect_err("an unknown field key must not parse");
    assert!(err.to_string().contains("sets"), "{}", err);
}

/// The minimal example with `events.toml` replaced and `extra_protocol`
/// appended to its protocol.toml.
fn minimal_with_events(extra_protocol: &str, events_toml: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let src = Path::new("examples/minimal");
    for file in ["states.toml", "transitions.toml", "hooks.toml"] {
        std::fs::copy(src.join(file), dir.path().join(file)).unwrap();
    }
    let protocol = std::fs::read_to_string(src.join("protocol.toml")).unwrap();
    std::fs::write(
        dir.path().join("protocol.toml"),
        format!("{}\n{}", protocol, extra_protocol),
    )
    .unwrap();
    std::fs::write(dir.path().join("events.toml"), events_toml).unwrap();
    dir
}

#[test]
fn test_validate_rejects_a_field_naming_an_undeclared_set() {
    let dir = minimal_with_events(
        "",
        r#"
[events.finding]
description = "A finding"
fields = [{ name = "perspective", type = "string", set = "perspectives" }]
"#,
    );
    let errors = sahjhan::config::ProtocolConfig::load(dir.path())
        .unwrap()
        .validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("event 'finding' field 'perspective'")
                && e.contains("set 'perspectives'")
                && e.contains("check")),
        "an undeclared set must be refused, naming the declared ones: {:?}",
        errors
    );
}

#[test]
fn test_validate_accepts_a_field_naming_a_declared_set() {
    let dir = minimal_with_events(
        "[sets.perspective]\ndescription = \"Lens\"\nvalues = [\"security\"]\n",
        r#"
[events.finding]
description = "A finding"
fields = [{ name = "perspective", type = "string", set = "perspective" }]
"#,
    );
    let errors = sahjhan::config::ProtocolConfig::load(dir.path())
        .unwrap()
        .validate();
    assert!(errors.is_empty(), "{:?}", errors);
}

#[test]
fn test_validate_rejects_a_field_pattern_that_does_not_compile() {
    // `event` used to skip a pattern it could not compile, so a typo'd
    // pattern was a field nothing validated.
    let dir = minimal_with_events(
        "",
        r#"
[events.finding]
description = "A finding"
fields = [{ name = "id", type = "string", pattern = "^F-(\\d+$" }]
"#,
    );
    let errors = sahjhan::config::ProtocolConfig::load(dir.path())
        .unwrap()
        .validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("event 'finding' field 'id'") && e.contains("pattern")),
        "a pattern that does not compile must be refused: {:?}",
        errors
    );
}

#[test]
fn test_validate_event_fields_refuses_rather_than_skips_a_broken_constraint() {
    // `[validate]` keeps both of these out of a sealed config; a writer that
    // meets one anyway refuses the value instead of waving it through.
    use sahjhan::cli::transition::validate_event_fields;
    let events: sahjhan::config::events::EventsFile = toml::from_str(
        r#"
[events.e]
description = "e"
fields = [
    { name = "id", type = "string", pattern = "^F-(\\d+$" },
    { name = "lens", type = "string", set = "nowhere", optional = true },
]
"#,
    )
    .unwrap();
    let event = &events.events["e"];
    let sets = std::collections::HashMap::new();
    let fields = |pairs: &[(&str, &str)]| {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<std::collections::HashMap<_, _>>()
    };

    let (_, msg) = validate_event_fields(event, &sets, &fields(&[("id", "F-1")]), "e").unwrap_err();
    assert!(msg.contains("does not compile"), "{}", msg);

    let event_ok_pattern: sahjhan::config::events::EventsFile = toml::from_str(
        r#"
[events.e]
description = "e"
fields = [{ name = "lens", type = "string", set = "nowhere" }]
"#,
    )
    .unwrap();
    let (_, msg) = validate_event_fields(
        &event_ok_pattern.events["e"],
        &sets,
        &fields(&[("lens", "security")]),
        "e",
    )
    .unwrap_err();
    assert!(
        msg.contains("set 'nowhere', which is not declared"),
        "{}",
        msg
    );
}

#[test]
fn test_event_config_restricted_field() {
    use tempfile::tempdir;

    let dir = tempdir().unwrap();
    let p = dir.path();

    std::fs::write(
        p.join("protocol.toml"),
        r#"
[protocol]
name = "test"
version = "1.0.0"
description = "test"

[paths]
managed = []
data_dir = ".data"
render_dir = "."
"#,
    )
    .unwrap();

    std::fs::write(
        p.join("states.toml"),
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
        p.join("transitions.toml"),
        r#"
[[transitions]]
from = "idle"
to = "done"
command = "finish"
"#,
    )
    .unwrap();

    std::fs::write(
        p.join("events.toml"),
        r#"
[events.audit_logged]
description = "An auditable event requiring HMAC proof"
restricted = true
fields = []

[events.normal_note]
description = "An ordinary unrestricted event"
fields = []
"#,
    )
    .unwrap();

    let config = ProtocolConfig::load(p).unwrap();

    let audit = config
        .events
        .get("audit_logged")
        .expect("audit_logged event should exist");
    assert_eq!(
        audit.restricted,
        Some(true),
        "audit_logged should have restricted = Some(true)"
    );

    let note = config
        .events
        .get("normal_note")
        .expect("normal_note event should exist");
    assert_eq!(
        note.restricted, None,
        "normal_note should have restricted = None when field is absent"
    );
}

#[test]
fn test_validate_ledger_template_both_path_and_template() {
    use sahjhan::config::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.ledgers.insert(
        "bad".to_string(),
        LedgerTemplateConfig {
            description: "bad".to_string(),
            path: Some("a.jsonl".to_string()),
            path_template: Some("b/{template.instance_id}.jsonl".to_string()),
        },
    );
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("bad") && e.contains("both")),
        "Expected error about both path and path_template: {:?}",
        errors
    );
}

#[test]
fn test_validate_ledger_template_neither_path_nor_template() {
    use sahjhan::config::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.ledgers.insert(
        "empty".to_string(),
        LedgerTemplateConfig {
            description: "empty".to_string(),
            path: None,
            path_template: None,
        },
    );
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("empty") && e.contains("must have")),
        "Expected error about missing path: {:?}",
        errors
    );
}

#[test]
fn test_validate_ledger_template_missing_instance_id_var() {
    use sahjhan::config::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.ledgers.insert(
        "novar".to_string(),
        LedgerTemplateConfig {
            description: "novar".to_string(),
            path: None,
            path_template: Some("runs/ledger.jsonl".to_string()),
        },
    );
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("novar") && e.contains("{template.instance_id}")),
        "Expected error about missing {{template.instance_id}}: {:?}",
        errors
    );
}

#[test]
fn test_ledger_templates_loaded() {
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    // minimal has no [ledgers] section — should default to empty
    assert!(config.ledgers.is_empty());
}

#[test]
fn test_ledger_template_fields() {
    let toml_str = r#"
        [protocol]
        name = "test"
        version = "1.0.0"
        description = "test"

        [paths]
        managed = []
        data_dir = ".data"
        render_dir = "."

        [ledgers.run]
        description = "Per-run ledger"
        path_template = "runs/{template.instance_id}/ledger.jsonl"

        [ledgers.project]
        description = "Project ledger"
        path = "project.jsonl"
    "#;

    let proto_file: sahjhan::config::protocol::ProtocolFile = toml::from_str(toml_str).unwrap();

    assert_eq!(proto_file.ledgers.len(), 2);

    let run = &proto_file.ledgers["run"];
    assert_eq!(run.description, "Per-run ledger");
    assert!(run.path_template.is_some());
    assert!(run.path.is_none());
    assert_eq!(
        run.path_template.as_ref().unwrap(),
        "runs/{template.instance_id}/ledger.jsonl"
    );

    let project = &proto_file.ledgers["project"];
    assert!(project.path.is_some());
    assert!(project.path_template.is_none());
}

#[test]
fn test_load_minimal_protocol() {
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    assert_eq!(config.protocol.name, "minimal");
    assert_eq!(config.states.len(), 3);
    assert_eq!(config.transitions.len(), 2);
    // set_member_complete + check_done (the event the hooks.toml gate reads)
    assert_eq!(config.events.len(), 2);
    assert!(config.sets.contains_key("check"));
    assert_eq!(config.sets["check"].values.len(), 2);
}

#[test]
fn test_initial_state_exists() {
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    assert!(config.initial_state().is_some());
    assert_eq!(config.initial_state().unwrap(), "idle");
}

#[test]
fn test_transitions_reference_valid_states() {
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let errors = config.validate();
    assert!(errors.is_empty(), "Validation errors: {:?}", errors);
}

#[test]
fn test_renders_loaded() {
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    assert_eq!(config.renders.len(), 2);
}

#[test]
fn test_aliases_loaded() {
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    assert_eq!(config.aliases.len(), 2);
    assert_eq!(config.aliases["start"], "transition begin");
}

#[test]
fn test_paths_loaded() {
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    assert_eq!(config.paths.managed, vec!["output"]);
    assert_eq!(config.paths.data_dir, "output/.sahjhan");
}

#[test]
fn test_validate_catches_invalid_transition_state() {
    // Create a config programmatically with a bad transition
    use sahjhan::config::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.transitions.push(TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "nonexistent".to_string(),
        to: "also_nonexistent".to_string(),
        command: "bad".to_string(),
        args: vec![],
        gates: vec![],
    });
    let errors = config.validate();
    assert!(!errors.is_empty());
}

#[test]
fn test_render_config_ledger_template_field() {
    use sahjhan::config::renders::RendersFile;

    let toml_str = r#"
[[renders]]
target = "STATUS.md"
template = "templates/status.md.tera"
trigger = "on_transition"
ledger_template = "run"
"#;

    let rf: RendersFile = toml::from_str(toml_str).unwrap();
    assert_eq!(rf.renders.len(), 1);
    assert_eq!(rf.renders[0].ledger_template.as_deref(), Some("run"));
    assert!(rf.renders[0].ledger.is_none());
}

#[test]
fn test_validate_render_both_ledger_and_ledger_template() {
    use sahjhan::config::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.renders.push(RenderConfig {
        target: "bad.md".to_string(),
        template: "templates/status.md.tera".to_string(),
        trigger: "on_transition".to_string(),
        event_types: None,
        ledger: Some("default".to_string()),
        ledger_template: Some("run".to_string()),
        unknown: Default::default(),
    });
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("bad.md") && e.contains("both")),
        "Expected error about both ledger and ledger_template: {:?}",
        errors
    );
}

#[test]
fn test_validate_render_ledger_template_references_valid_template() {
    use sahjhan::config::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.renders.push(RenderConfig {
        target: "ref.md".to_string(),
        template: "templates/status.md.tera".to_string(),
        trigger: "on_transition".to_string(),
        event_types: None,
        ledger: None,
        ledger_template: Some("nonexistent".to_string()),
        unknown: Default::default(),
    });
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("ref.md") && e.contains("nonexistent")),
        "Expected error about unknown ledger template: {:?}",
        errors
    );
}

#[test]
fn test_validate_any_of_empty_gates_is_error() {
    use sahjhan::config::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.transitions.push(TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "start_empty_any_of".to_string(),
        args: vec![],
        gates: vec![GateConfig {
            gate_type: "any_of".to_string(),
            intent: None,
            gates: vec![],
            params: std::collections::HashMap::new(),
        }],
    });
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("any_of") && e.contains("empty")),
        "Expected error about any_of with empty gates list: {:?}",
        errors
    );
}

#[test]
fn test_validate_not_wrong_child_count_is_error() {
    use sahjhan::config::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.transitions.push(TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "start_bad_not".to_string(),
        args: vec![],
        gates: vec![GateConfig {
            gate_type: "not".to_string(),
            intent: None,
            gates: vec![
                GateConfig {
                    gate_type: "no_violations".to_string(),
                    intent: None,
                    gates: vec![],
                    params: std::collections::HashMap::new(),
                },
                GateConfig {
                    gate_type: "no_violations".to_string(),
                    intent: None,
                    gates: vec![],
                    params: std::collections::HashMap::new(),
                },
            ],
            params: std::collections::HashMap::new(),
        }],
    });
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("not") && e.contains("exactly 1")),
        "Expected error about not gate requiring exactly 1 child: {:?}",
        errors
    );
}

#[test]
fn test_validate_k_of_n_missing_k_is_error() {
    use sahjhan::config::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.transitions.push(TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "start_bad_k_of_n".to_string(),
        args: vec![],
        gates: vec![GateConfig {
            gate_type: "k_of_n".to_string(),
            intent: None,
            gates: vec![GateConfig {
                gate_type: "no_violations".to_string(),
                intent: None,
                gates: vec![],
                params: std::collections::HashMap::new(),
            }],
            params: std::collections::HashMap::new(),
        }],
    });
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("k_of_n") && e.contains("'k'")),
        "Expected error about k_of_n missing 'k' parameter: {:?}",
        errors
    );
}

#[test]
fn test_validate_composite_validates_children_recursively() {
    use sahjhan::config::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.transitions.push(TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "start_bad_child".to_string(),
        args: vec![],
        gates: vec![GateConfig {
            gate_type: "any_of".to_string(),
            intent: None,
            gates: vec![GateConfig {
                gate_type: "bogus_type".to_string(),
                intent: None,
                gates: vec![],
                params: std::collections::HashMap::new(),
            }],
            params: std::collections::HashMap::new(),
        }],
    });
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors.iter().any(|e| e.contains("bogus_type")),
        "Expected error about unknown gate type 'bogus_type' in child: {:?}",
        errors
    );
}

#[test]
fn test_validate_branching_no_fallback_warning() {
    use sahjhan::config::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.transitions.push(TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "go".to_string(),
        args: vec![],
        gates: vec![GateConfig {
            gate_type: "file_exists".to_string(),
            intent: None,
            gates: vec![],
            params: vec![("path".to_string(), toml::Value::String("a.txt".to_string()))]
                .into_iter()
                .collect(),
        }],
    });
    config.transitions.push(TransitionConfig {
        integrity: None,
        boundary: None,
        emits: Vec::new(),
        from: "idle".to_string(),
        to: "done".to_string(),
        command: "go".to_string(),
        args: vec![],
        gates: vec![GateConfig {
            gate_type: "file_exists".to_string(),
            intent: None,
            gates: vec![],
            params: vec![("path".to_string(), toml::Value::String("b.txt".to_string()))]
                .into_iter()
                .collect(),
        }],
    });
    let (_, warnings) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("go") && w.contains("no fallback")),
        "Expected warning about no fallback: {:?}",
        warnings
    );
}

#[test]
fn test_hooks_toml_deserialization() {
    let toml_str = r#"
[[hooks]]
event = "PreToolUse"
tools = ["Write", "Edit"]
states = ["coding"]
action = "block"
message = "Cannot write in this state"

[hooks.filter]
path_matches = "src/**/*.rs"

[hooks.check]
type = "query"
sql = "SELECT COUNT(*) as cnt FROM ledger WHERE event_type = 'violation'"
compare = "lt"
threshold = 3

[hooks.auto_record]
event_type = "tool_usage"

[hooks.auto_record.fields]
tool = "write"

[[hooks]]
event = "PostToolUse"
tools = ["Bash"]
action = "warn"
message = "Bash command executed"

[[hooks]]
event = "Stop"
action = "block"
message = "Cannot stop yet"

[hooks.gate]
type = "no_violations"

[[monitors]]
name = "violation_count"
states = ["active"]
action = "block"
message = "Too many violations"

[monitors.trigger]
type = "threshold"
threshold = 5
"#;

    let hf: sahjhan::config::hooks::HooksFile = toml::from_str(toml_str).unwrap();

    assert_eq!(hf.hooks.len(), 3, "should have 3 hooks");
    assert_eq!(hf.monitors.len(), 1, "should have 1 monitor");

    // First hook — PreToolUse with all optional fields
    let h0 = &hf.hooks[0];
    assert_eq!(h0.event, sahjhan::config::HookEvent::PreToolUse);
    assert_eq!(h0.tools.as_ref().unwrap(), &["Write", "Edit"]);
    assert_eq!(h0.states.as_ref().unwrap(), &["coding"]);
    assert_eq!(h0.action.as_deref(), Some("block"));
    assert_eq!(h0.message.as_deref(), Some("Cannot write in this state"));

    let filter = h0.filter.as_ref().unwrap();
    assert_eq!(filter.path_matches.as_deref(), Some("src/**/*.rs"));
    assert!(filter.path_not_matches.is_none());

    let check = h0.check.as_ref().unwrap();
    assert_eq!(check.check_type, "query");
    assert!(check.sql.is_some());
    assert_eq!(check.compare.as_deref(), Some("lt"));
    assert_eq!(check.threshold, Some(3));

    let auto = h0.auto_record.as_ref().unwrap();
    assert_eq!(auto.event_type, "tool_usage");
    assert_eq!(auto.fields.get("tool").map(|s| s.as_str()), Some("write"));

    // Second hook — PostToolUse, minimal
    let h1 = &hf.hooks[1];
    assert_eq!(h1.event, sahjhan::config::HookEvent::PostToolUse);
    assert!(h1.gate.is_none());

    // Third hook — Stop with a gate
    let h2 = &hf.hooks[2];
    assert_eq!(h2.event, sahjhan::config::HookEvent::Stop);
    let gate = h2.gate.as_ref().unwrap();
    assert_eq!(gate.gate_type, "no_violations");

    // Monitor
    let m0 = &hf.monitors[0];
    assert_eq!(m0.name, "violation_count");
    assert_eq!(m0.states.as_ref().unwrap(), &["active"]);
    assert_eq!(m0.action, "block");
    assert_eq!(m0.trigger.trigger_type, "threshold");
    assert_eq!(m0.trigger.threshold, 5);
}

#[test]
fn test_write_gated_guards_deserialization() {
    let toml_str = r#"
[protocol]
name = "test"
version = "1.0.0"
description = "test"

[paths]
managed = []
data_dir = ".data"
render_dir = "."

[[guards.write_gated]]
path = "src/main.rs"
writable_in = ["coding", "review"]
message = "Source files are only writable during coding and review states"

[[guards.write_gated]]
path = "docs/**/*.md"
writable_in = ["documentation"]
message = "Docs only writable in documentation state"
"#;

    let proto_file: sahjhan::config::protocol::ProtocolFile = toml::from_str(toml_str).unwrap();
    let guards = proto_file.guards.unwrap();

    assert_eq!(guards.write_gated.len(), 2);

    assert_eq!(guards.write_gated[0].path, "src/main.rs");
    assert_eq!(guards.write_gated[0].writable_in, vec!["coding", "review"]);
    assert_eq!(
        guards.write_gated[0].message,
        "Source files are only writable during coding and review states"
    );

    assert_eq!(guards.write_gated[1].path, "docs/**/*.md");
    assert_eq!(guards.write_gated[1].writable_in, vec!["documentation"]);
}

#[test]
fn test_protocol_config_loads_hooks_toml() {
    // Load from minimal example which now has hooks.toml
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    assert!(
        !config.hooks.is_empty(),
        "hooks should be loaded from hooks.toml"
    );
    assert!(
        !config.monitors.is_empty(),
        "monitors should be loaded from hooks.toml"
    );
}

#[test]
fn test_validate_hook_states_reference_existing() {
    use sahjhan::config::hooks::*;
    use sahjhan::config::GateConfig;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.hooks.push(HookConfig {
        event: HookEvent::PreToolUse,
        tools: None,
        states: Some(vec!["nonexistent_state".to_string()]),
        states_not: None,
        action: Some("block".to_string()),
        message: Some("test".to_string()),
        gate: Some(GateConfig {
            gate_type: "no_violations".to_string(),
            intent: None,
            gates: vec![],
            params: std::collections::HashMap::new(),
        }),
        check: None,
        auto_record: None,
        filter: None,
    });
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("nonexistent_state") && e.contains("unknown state")),
        "Expected error about unknown state: {:?}",
        errors
    );
}

#[test]
fn test_validate_auto_record_requires_post_tool_use() {
    use sahjhan::config::hooks::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.hooks.push(HookConfig {
        event: HookEvent::PreToolUse,
        tools: None,
        states: None,
        states_not: None,
        action: None,
        message: None,
        gate: None,
        check: None,
        auto_record: Some(AutoRecordConfig {
            event_type: "note".to_string(),
            fields: std::collections::HashMap::new(),
        }),
        filter: None,
    });
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("auto_record") && e.contains("PostToolUse")),
        "Expected error about auto_record requiring PostToolUse: {:?}",
        errors
    );
}

#[test]
fn test_validate_monitor_names_unique() {
    use sahjhan::config::hooks::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    let monitor = MonitorConfig {
        name: "dup_monitor".to_string(),
        states: None,
        action: "warn".to_string(),
        message: "test".to_string(),
        trigger: MonitorTrigger {
            trigger_type: "event_count_since_last_transition".to_string(),
            threshold: 5,
            event_types: None,
        },
    };
    config.monitors.push(monitor.clone());
    config.monitors.push(monitor);
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("dup_monitor") && e.contains("duplicate")),
        "Expected error about duplicate monitor name: {:?}",
        errors
    );
}

#[test]
fn test_minimal_example_loads_with_hooks() {
    let config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    assert!(
        !config.hooks.is_empty(),
        "minimal example should have hooks"
    );
    assert!(
        !config.monitors.is_empty(),
        "minimal example should have monitors"
    );

    let (errors, _warnings) = config.validate_deep(Path::new("examples/minimal"));
    let hook_errors: Vec<_> = errors.iter().filter(|e| e.contains("hooks.toml")).collect();
    assert!(
        hook_errors.is_empty(),
        "hooks should validate. Errors: {:?}",
        hook_errors
    );
}

#[test]
fn test_validate_write_gated_states_exist() {
    use sahjhan::config::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.guards = Some(GuardsConfig {
        write_gated: vec![WriteGatedConfig {
            path: "src/main.rs".to_string(),
            writable_in: vec!["nonexistent_state".to_string()],
            message: "test".to_string(),
        }],
    });
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("nonexistent_state") && e.contains("unknown state")),
        "Expected error about write_gated referencing unknown state: {:?}",
        errors
    );
}

// ---------------------------------------------------------------------------
// Named queries ([queries.<name>], issue #32)
// ---------------------------------------------------------------------------

/// Load examples/minimal and replace its transitions with a single one
/// carrying `gate`, so validate_deep exercises exactly that gate.
fn config_with_gate(gate: sahjhan::config::GateConfig) -> sahjhan::config::ProtocolConfig {
    use sahjhan::config::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.transitions = vec![TransitionConfig {
        integrity: None,
        boundary: None,
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "begin".to_string(),
        gates: vec![gate],
        ..Default::default()
    }];
    config
}

fn query_gate(params: Vec<(&str, &str)>) -> sahjhan::config::GateConfig {
    sahjhan::config::GateConfig {
        gate_type: "query".to_string(),
        intent: None,
        gates: vec![],
        params: params
            .into_iter()
            .map(|(k, v)| (k.to_string(), toml::Value::String(v.to_string())))
            .collect(),
    }
}

#[test]
fn test_named_queries_parse_from_protocol_toml() {
    let toml_str = r#"
[protocol]
name = "t"
version = "1.0.0"
description = "t"

[paths]
managed = []
data_dir = ".data"
render_dir = "."

[queries.budget_exhausted]
sql = "SELECT count(*) >= 3 as result FROM events"
intent = "3 fixes is the budget"

[queries.no_intent]
sql = "SELECT 1"
"#;
    let pf: sahjhan::config::protocol::ProtocolFile = toml::from_str(toml_str).unwrap();
    assert_eq!(pf.queries.len(), 2);
    assert_eq!(
        pf.queries["budget_exhausted"].intent.as_deref(),
        Some("3 fixes is the budget")
    );
    assert!(pf.queries["no_intent"].intent.is_none());
}

#[test]
fn test_validate_query_gate_with_named_reference_is_valid() {
    let mut config = config_with_gate(query_gate(vec![("query", "budget")]));
    config.queries.insert(
        "budget".to_string(),
        sahjhan::config::NamedQuery {
            sql: "SELECT 1".to_string(),
            intent: None,
        },
    );
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        !errors.iter().any(|e| e.contains("query")),
        "declared named query should validate cleanly: {:?}",
        errors
    );
}

#[test]
fn test_validate_query_gate_undeclared_named_query_is_error() {
    let config = config_with_gate(query_gate(vec![("query", "missing")]));
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("undeclared query 'missing'")),
        "Expected error about undeclared query: {:?}",
        errors
    );
}

#[test]
fn test_validate_query_gate_both_sql_and_query_is_error() {
    let mut config = config_with_gate(query_gate(vec![("query", "budget"), ("sql", "SELECT 1")]));
    config.queries.insert(
        "budget".to_string(),
        sahjhan::config::NamedQuery {
            sql: "SELECT 1".to_string(),
            intent: None,
        },
    );
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors.iter().any(|e| e.contains("both 'sql' and 'query'")),
        "Expected error about both forms: {:?}",
        errors
    );
}

#[test]
fn test_validate_query_gate_neither_sql_nor_query_is_error() {
    let config = config_with_gate(query_gate(vec![]));
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("missing required parameter 'sql' or 'query'")),
        "Expected error about missing predicate: {:?}",
        errors
    );
}

#[test]
fn test_validate_named_query_with_empty_sql_is_error() {
    let mut config = sahjhan::config::ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.queries.insert(
        "blank".to_string(),
        sahjhan::config::NamedQuery {
            sql: "   ".to_string(),
            intent: None,
        },
    );
    let (errors, _) = config.validate_deep(Path::new("examples/minimal"));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("query 'blank'") && e.contains("empty sql")),
        "Expected error about empty sql: {:?}",
        errors
    );
}

// ---------------------------------------------------------------------------
// `since` anchors on ledger_has_event_since gates (sahjhan #34)
//
// An unrecognized anchor used to resolve to seq 0 — the same baseline as a
// recognized anchor whose event has not happened yet — so a typo widened the
// gate's window to the whole run and nothing said so. These run in `validate()`
// rather than `validate_deep()` because that is the check every command makes,
// including the two that seal the config.
// ---------------------------------------------------------------------------

/// A `ledger_has_event_since` gate anchored on `since`.
fn since_gate(since: &str) -> sahjhan::config::GateConfig {
    let mut params = std::collections::HashMap::new();
    params.insert(
        "event".to_string(),
        toml::Value::String("resolved".to_string()),
    );
    params.insert("since".to_string(), toml::Value::String(since.to_string()));
    sahjhan::config::GateConfig {
        gate_type: "ledger_has_event_since".to_string(),
        intent: None,
        gates: vec![],
        params,
    }
}

#[test]
fn test_validate_rejects_unrecognized_since_anchor() {
    // The table from sahjhan #34, plus the bare event-type form that made every
    // one of them look like a legitimate spelling.
    for since in [
        "totally_not_a_real_anchor",
        "",
        "LAST_TRANSITION",
        "last transition",
        "42",
        "last_event_of_type:",
        "check_done",
    ] {
        let errors = config_with_gate(since_gate(since)).validate();
        assert!(
            errors
                .iter()
                .any(|e| e.contains("unrecognized since anchor")
                    && e.contains("transitions.toml")
                    && e.contains("transition 'begin'")),
            "since = {:?} must be a config error naming the file and transition: {:?}",
            since,
            errors
        );
    }
}

#[test]
fn test_validate_rejects_since_anchor_on_undeclared_event_type() {
    let errors =
        config_with_gate(since_gate("last_event_of_type:nonexistent_event_type")).validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("undeclared event type") && e.contains("nonexistent_event_type")),
        "an anchor on an undeclared event type is indistinguishable from a typo: {:?}",
        errors
    );
}

#[test]
fn test_validate_accepts_recognized_since_anchors() {
    for since in [
        "last_transition",
        // Declared in examples/minimal/events.toml.
        "last_event_of_type:check_done",
        // Written by the engine, so never declared anywhere.
        "last_event_of_type:set_member_complete",
    ] {
        let errors = config_with_gate(since_gate(since)).validate();
        assert!(
            errors.is_empty(),
            "since = {:?} is a recognized anchor: {:?}",
            since,
            errors
        );
    }
}

#[test]
fn test_validate_since_anchor_on_the_engine_checkpoint_uses_its_written_name() {
    // `sahjhan ledger checkpoint` writes `_checkpoint`, undeclared, the way the
    // engine writes `state_transition` (#33).
    let errors = config_with_gate(since_gate("last_event_of_type:_checkpoint")).validate();
    assert!(
        errors.is_empty(),
        "the engine writes _checkpoint, so an anchor on it needs no declaration: {:?}",
        errors
    );

    // Nothing writes `checkpoint`. An anchor on it would never find a baseline,
    // and its window would be the whole ledger.
    let errors = config_with_gate(since_gate("last_event_of_type:checkpoint")).validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("undeclared event type") && e.contains("'checkpoint'")),
        "an anchor on a name nothing writes must be refused: {:?}",
        errors
    );
    // Declaring `checkpoint` would make the anchor load again and still never
    // match, so the refusal names the spelling the engine writes.
    assert!(
        errors
            .iter()
            .any(|e| e.contains("the engine writes '_checkpoint'")),
        "the refusal points at the engine's own event: {:?}",
        errors
    );
}

#[test]
fn test_validate_checks_since_anchor_nested_in_composite_gate() {
    let mut params = std::collections::HashMap::new();
    params.insert("k".to_string(), toml::Value::Integer(1));
    let nested = sahjhan::config::GateConfig {
        gate_type: "k_of_n".to_string(),
        intent: None,
        gates: vec![sahjhan::config::GateConfig {
            gate_type: "any_of".to_string(),
            intent: None,
            gates: vec![since_gate("last transition")],
            params: std::collections::HashMap::new(),
        }],
        params,
    };
    let errors = config_with_gate(nested).validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("unrecognized since anchor") && e.contains("last transition")),
        "a bad anchor buried in a composite gate is the same defect: {:?}",
        errors
    );
}

#[test]
fn test_validate_rejects_non_string_since_anchor() {
    // TOML is typed, so `since = 42` is not the string "42": it misses
    // `as_str()` entirely and used to read as an *absent* `since`, silently
    // taking the `last_transition` default. That narrows rather than widens,
    // but it is the same silent reinterpretation — and it sealed clean.
    for value in [
        toml::Value::Integer(42),
        toml::Value::Boolean(true),
        toml::Value::Float(1.5),
        toml::Value::Array(vec![toml::Value::String("last_transition".to_string())]),
    ] {
        let mut gate = since_gate("last_transition");
        let found = value.type_str();
        gate.params.insert("since".to_string(), value.clone());
        let errors = config_with_gate(gate).validate();
        assert!(
            errors.iter().any(|e| e.contains("non-string since anchor")
                && e.contains(found)
                && e.contains("transitions.toml")),
            "since = {:?} must be a config error naming the type it found: {:?}",
            value,
            errors
        );
    }
}

#[test]
fn test_validate_accepts_absent_since_anchor() {
    // Absent is not the same defect: the gate documents `last_transition` as its
    // default, and validate_deep reports the missing required param.
    let mut gate = since_gate("last_transition");
    gate.params.remove("since");
    assert!(
        config_with_gate(gate).validate().is_empty(),
        "an absent `since` takes the documented default, which is a valid anchor"
    );
}

#[test]
fn test_validate_checks_since_anchor_in_hook_gate() {
    use sahjhan::config::hooks::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.hooks.push(HookConfig {
        event: HookEvent::PreToolUse,
        tools: Some(vec!["Edit".to_string()]),
        states: None,
        states_not: None,
        action: Some("block".to_string()),
        message: Some("blocked".to_string()),
        gate: Some(since_gate("last transition")),
        check: None,
        auto_record: None,
        filter: None,
    });
    let label = format!("hooks.toml: hook[{}]", config.hooks.len() - 1);
    let errors = config.validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains(&label) && e.contains("unrecognized since anchor")),
        "a hook gate's anchor is checked too, and reported against hooks.toml: {:?}",
        errors
    );
}

// ---------------------------------------------------------------------------
// `since_filter` on ledger_has_event_since gates (sahjhan #35)
//
// The anchor-side filter is the one that fails *open*: a candidate-side
// `filter` naming a field nothing carries matches no event and blocks the gate,
// but an anchor filter that matches no baseline resolves to seq 0 — the same
// value as "the baseline has not happened yet" — and widens the window to the
// whole run. The gate cannot tell a typo from an actor's first turn. The config
// can, so it is checked in `validate()`, which is what `init` and `reseal` run.
// ---------------------------------------------------------------------------

/// `examples/minimal` plus the concurrent-TDD vocabulary, with declared fields.
fn tdd_vocab_config() -> sahjhan::config::ProtocolConfig {
    let mut config = sahjhan::config::ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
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
"#,
    )
    .unwrap();
    config.events.extend(declared.events);
    config
}

/// A `ledger_has_event_since` gate over `tdd_evidence`, anchored on `since`.
fn scoped_since_gate(since: &str, params: Vec<(&str, toml::Value)>) -> sahjhan::config::GateConfig {
    let mut all = std::collections::HashMap::new();
    all.insert(
        "event".to_string(),
        toml::Value::String("tdd_evidence".to_string()),
    );
    all.insert("since".to_string(), toml::Value::String(since.to_string()));
    for (k, v) in params {
        all.insert(k.to_string(), v);
    }
    sahjhan::config::GateConfig {
        gate_type: "ledger_has_event_since".to_string(),
        intent: None,
        gates: vec![],
        params: all,
    }
}

fn filter_value(pairs: &[(&str, &str)]) -> toml::Value {
    let mut t = toml::map::Map::new();
    for (k, v) in pairs {
        t.insert(k.to_string(), toml::Value::String(v.to_string()));
    }
    toml::Value::Table(t)
}

/// Replace the config's transitions with one carrying `gate`.
fn with_gate(
    mut config: sahjhan::config::ProtocolConfig,
    gate: sahjhan::config::GateConfig,
) -> sahjhan::config::ProtocolConfig {
    config.transitions = vec![sahjhan::config::TransitionConfig {
        integrity: None,
        boundary: None,
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "begin".to_string(),
        gates: vec![gate],
        ..Default::default()
    }];
    config
}

#[test]
fn test_validate_accepts_a_since_filter_over_declared_fields() {
    let config = with_gate(
        tdd_vocab_config(),
        scoped_since_gate(
            "last_event_of_type:fix_commit",
            vec![
                ("filter", filter_value(&[("agent_id", "{{agent_id}}")])),
                (
                    "since_filter",
                    filter_value(&[("agent_id", "{{agent_id}}")]),
                ),
            ],
        ),
    );
    let errors = config.validate();
    assert!(
        errors.is_empty(),
        "a per-actor window over declared fields is valid: {:?}",
        errors
    );
}

#[test]
fn test_validate_rejects_since_filter_field_the_baseline_does_not_declare() {
    let config = with_gate(
        tdd_vocab_config(),
        scoped_since_gate(
            "last_event_of_type:fix_commit",
            vec![(
                "since_filter",
                filter_value(&[("agnet_id", "{{agent_id}}")]),
            )],
        ),
    );
    let errors = config.validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("agnet_id") && e.contains("fix_commit")),
        "a typo'd anchor field must name the field and the baseline event: {:?}",
        errors
    );
}

#[test]
fn test_validate_rejects_since_filter_correlation_on_an_undeclared_field() {
    let config = with_gate(
        tdd_vocab_config(),
        scoped_since_gate(
            "last_event_of_type:fix_commit",
            vec![(
                "since_filter",
                filter_value(&[("agent_id", "{{event.finding}}")]),
            )],
        ),
    );
    let errors = config.validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("finding") && e.contains("tdd_evidence")),
        "a correlation must name a field of the event being counted: {:?}",
        errors
    );
}

#[test]
fn test_validate_rejects_a_correlation_with_no_field_name() {
    let config = with_gate(
        tdd_vocab_config(),
        scoped_since_gate(
            "last_event_of_type:fix_commit",
            vec![("since_filter", filter_value(&[("agent_id", "{{event.}}")]))],
        ),
    );
    let errors = config.validate();
    assert!(
        errors.iter().any(|e| e.contains("no field name")),
        "`{{{{event.}}}}` names nothing and resolves to nothing: {:?}",
        errors
    );
}

#[test]
fn test_validate_is_silent_on_a_since_filter_over_an_engine_event() {
    // `state_transition` is written by the engine and declared nowhere, so what
    // it carries is not decidable from config. Undecidable stays silent rather
    // than guessing.
    let config = with_gate(
        tdd_vocab_config(),
        scoped_since_gate(
            "last_transition",
            vec![(
                "since_filter",
                filter_value(&[("agent_id", "{{agent_id}}")]),
            )],
        ),
    );
    let errors = config.validate();
    assert!(
        errors.is_empty(),
        "an engine event declares no fields to check against: {:?}",
        errors
    );
}

#[test]
fn test_validate_rejects_a_since_filter_that_is_not_a_table() {
    let config = with_gate(
        tdd_vocab_config(),
        scoped_since_gate(
            "last_event_of_type:fix_commit",
            vec![("since_filter", toml::Value::String("agent_id".to_string()))],
        ),
    );
    let errors = config.validate();
    assert!(
        errors.iter().any(|e| e.contains("must be a table")),
        "a scalar since_filter is silently ignored otherwise: {:?}",
        errors
    );
}

#[test]
fn test_validate_rejects_the_correlation_prefix_in_a_candidate_filter() {
    // `filter` is matched against the counted event itself, so a correlation
    // there is a tautology at best and an unresolvable placeholder in practice.
    let config = with_gate(
        tdd_vocab_config(),
        scoped_since_gate(
            "last_event_of_type:fix_commit",
            vec![(
                "filter",
                filter_value(&[("agent_id", "{{event.agent_id}}")]),
            )],
        ),
    );
    let errors = config.validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("only resolves in since_filter")),
        "a correlation in a candidate-side filter must be refused: {:?}",
        errors
    );
}

#[test]
fn test_validate_checks_a_since_filter_nested_in_a_composite_gate() {
    let nested = sahjhan::config::GateConfig {
        gate_type: "any_of".to_string(),
        intent: None,
        gates: vec![scoped_since_gate(
            "last_event_of_type:fix_commit",
            vec![("since_filter", filter_value(&[("agnet_id", "x")]))],
        )],
        params: std::collections::HashMap::new(),
    };
    let errors = with_gate(tdd_vocab_config(), nested).validate();
    assert!(
        errors.iter().any(|e| e.contains("agnet_id")),
        "a defect buried in an any_of is the same defect: {:?}",
        errors
    );
}

#[test]
fn test_since_filter_round_trips_through_transitions_toml() {
    // The param is flattened into `GateConfig.params`, so nothing declares it
    // in a struct — this is the only place the TOML surface is pinned.
    let file: sahjhan::config::transitions::TransitionsFile = toml::from_str(
        r#"
[[transitions]]
from = "fixing"
to = "fixing"
command = "edit"
gates = [
    { type = "ledger_has_event_since", event = "tdd_evidence", since = "last_event_of_type:finding_resolved", filter = { agent_id = "{{agent_id}}" }, since_filter = { id = "{{event.finding_id}}" } },
]
"#,
    )
    .unwrap();
    let gate = &file.transitions[0].gates[0];
    let spec = gate.params.get("since_filter").unwrap().as_table().unwrap();
    assert_eq!(
        spec.get("id").and_then(|v| v.as_str()),
        Some("{{event.finding_id}}")
    );
}

// ---------------------------------------------------------------------------
// `anchor` on command gates (sahjhan #46)
//
// A gate may declare `anchor = "caller"` to be evaluated in the caller's own
// tree instead of at the project root. Every unreadable spelling of that
// parameter used to be indistinguishable from a gate that never mentioned it,
// because both end up at the project root — so these run in `validate()`, the
// check every command makes, including the two that seal the config.
// ---------------------------------------------------------------------------

/// A `command_succeeds` gate carrying an `anchor`.
fn anchored_gate(gate_type: &str, anchor: toml::Value) -> sahjhan::config::GateConfig {
    let mut params = std::collections::HashMap::new();
    params.insert("cmd".to_string(), toml::Value::String("true".to_string()));
    params.insert("anchor".to_string(), anchor);
    sahjhan::config::GateConfig {
        gate_type: gate_type.to_string(),
        intent: None,
        gates: vec![],
        params,
    }
}

#[test]
fn test_validate_accepts_the_two_anchors() {
    for anchor in ["project", "caller"] {
        let errors = config_with_gate(anchored_gate(
            "command_succeeds",
            toml::Value::String(anchor.to_string()),
        ))
        .validate();
        assert!(
            errors.is_empty(),
            "anchor = {:?} is valid: {:?}",
            anchor,
            errors
        );
    }
}

#[test]
fn test_validate_accepts_a_gate_with_no_anchor() {
    let errors = config_with_gate(query_gate(vec![("sql", "SELECT 1")])).validate();
    assert!(errors.is_empty(), "{:?}", errors);
}

#[test]
fn test_validate_rejects_an_unrecognized_anchor() {
    // Every one of these is a plausible typo, and every one of them used to
    // read as "anchor at the project" — the same thing saying nothing does.
    for anchor in ["callr", "", "CALLER", "cwd", "caller_dir"] {
        let errors = config_with_gate(anchored_gate(
            "command_succeeds",
            toml::Value::String(anchor.to_string()),
        ))
        .validate();
        assert!(
            errors.iter().any(|e| e.contains("unrecognized anchor")
                && e.contains("transitions.toml")
                && e.contains("transition 'begin'")),
            "anchor = {:?} must be a config error naming the file and transition: {:?}",
            anchor,
            errors
        );
    }
}

#[test]
fn test_validate_rejects_a_non_string_anchor() {
    // TOML is typed: `anchor = 1` is not the string "1". It misses as_str() and
    // would read as an absent anchor — #34's failure mode on a new parameter.
    for anchor in [
        toml::Value::Integer(1),
        toml::Value::Boolean(true),
        toml::Value::Array(vec![toml::Value::String("caller".to_string())]),
    ] {
        let errors = config_with_gate(anchored_gate("command_succeeds", anchor.clone())).validate();
        assert!(
            errors.iter().any(|e| e.contains("non-string anchor")),
            "anchor = {:?} must be a config error: {:?}",
            anchor,
            errors
        );
    }
}

#[test]
fn test_validate_rejects_an_anchor_on_a_gate_that_runs_no_command() {
    // Nothing reads it there. A `file_exists` gate wearing an anchor looks
    // anchored and is not.
    let errors = config_with_gate(anchored_gate(
        "file_exists",
        toml::Value::String("caller".to_string()),
    ))
    .validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("gate 'file_exists' sets anchor")
                && e.contains("command_succeeds")),
        "the error must name the gate types anchoring applies to: {:?}",
        errors
    );
}

#[test]
fn test_validate_rejects_an_anchor_on_a_composite_gate() {
    // The dangerous one: `anchor = "caller"` on an all_of reads as scoping the
    // subtree, but anchoring is per leaf — the children would silently keep the
    // project anchor while the config looks like it opted out.
    use sahjhan::config::GateConfig;
    let mut params = std::collections::HashMap::new();
    params.insert(
        "anchor".to_string(),
        toml::Value::String("caller".to_string()),
    );
    let composite = GateConfig {
        gate_type: "all_of".to_string(),
        intent: None,
        gates: vec![anchored_gate(
            "command_succeeds",
            toml::Value::String("caller".to_string()),
        )],
        params,
    };
    let errors = config_with_gate(composite).validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("gate 'all_of' sets anchor")),
        "an anchor on a composite must be refused: {:?}",
        errors
    );
    assert_eq!(errors.len(), 1, "the valid child must not be flagged too");
}

#[test]
fn test_validate_checks_the_anchor_of_a_gate_nested_in_a_composite() {
    use sahjhan::config::GateConfig;
    let composite = GateConfig {
        gate_type: "any_of".to_string(),
        intent: None,
        gates: vec![
            anchored_gate(
                "command_succeeds",
                toml::Value::String("caller".to_string()),
            ),
            anchored_gate("command_output", toml::Value::String("nope".to_string())),
        ],
        params: std::collections::HashMap::new(),
    };
    let errors = config_with_gate(composite).validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("unrecognized anchor") && e.contains("'nope'")),
        "a defect buried in an any_of is the same defect: {:?}",
        errors
    );
}

#[test]
fn test_validate_checks_the_anchor_of_a_hook_gate() {
    use sahjhan::config::hooks::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.hooks.push(HookConfig {
        event: HookEvent::PreToolUse,
        tools: Some(vec!["Edit".to_string()]),
        states: None,
        states_not: None,
        action: Some("block".to_string()),
        message: Some("blocked".to_string()),
        gate: Some(anchored_gate(
            "command_succeeds",
            toml::Value::String("callr".to_string()),
        )),
        check: None,
        auto_record: None,
        filter: None,
    });
    let label = format!("hooks.toml: hook[{}]", config.hooks.len() - 1);
    let errors = config.validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains(&label) && e.contains("unrecognized anchor")),
        "a hook gate's anchor is checked too, and reported against hooks.toml: {:?}",
        errors
    );
}

// ---------------------------------------------------------------------------
// `anchor` on a transition's emits (sahjhan #48)
//
// A transition runs two kinds of command: its gates', and its emits' value
// derivations. #46 gave the first an anchor and left the second at the project
// root, so a caller-anchored gate could attest that the caller's tree carries
// the fix while its own emit recorded the project's unrelated HEAD as the
// commit that resolved it — a false record, which is worse than the block #46
// removed. These run in `validate()` for the same reason the gate checks do.
// ---------------------------------------------------------------------------

/// A transition whose emit derives `commit_hash` from a command, carrying
/// `anchor` as written.
fn config_with_emit(
    anchor: Option<toml::Value>,
    commands: bool,
) -> sahjhan::config::ProtocolConfig {
    use sahjhan::config::*;
    let mut config = ProtocolConfig::load(Path::new("examples/minimal")).unwrap();
    config.transitions = vec![TransitionConfig {
        from: "idle".to_string(),
        to: "working".to_string(),
        command: "begin".to_string(),
        emits: vec![EmitConfig {
            event: "check_done".to_string(),
            commands: if commands {
                std::collections::HashMap::from([(
                    "commit_hash".to_string(),
                    "git rev-parse --short=7 HEAD".to_string(),
                )])
            } else {
                std::collections::HashMap::new()
            },
            fields: std::collections::HashMap::from([(
                "commit_hash".to_string(),
                "{{commit_hash}}".to_string(),
            )]),
            anchor,
        }],
        ..Default::default()
    }];
    config
}

#[test]
fn test_validate_accepts_the_two_anchors_on_an_emit() {
    for anchor in ["project", "caller"] {
        let errors =
            config_with_emit(Some(toml::Value::String(anchor.to_string())), true).validate();
        assert!(
            errors.is_empty(),
            "emit anchor = {:?} is valid: {:?}",
            anchor,
            errors
        );
    }
}

#[test]
fn test_validate_accepts_an_emit_with_no_anchor() {
    // Every emit written before #48 has this shape, and it keeps meaning what
    // it always meant: derive at the project root.
    let errors = config_with_emit(None, true).validate();
    assert!(errors.is_empty(), "{:?}", errors);
}

#[test]
fn test_validate_rejects_an_unrecognized_anchor_on_an_emit() {
    for anchor in ["callr", "", "CALLER", "cwd", "caller_dir"] {
        let errors =
            config_with_emit(Some(toml::Value::String(anchor.to_string())), true).validate();
        assert!(
            errors.iter().any(|e| e.contains("unrecognized anchor")
                && e.contains("emit 'check_done'")
                && e.contains("transitions.toml")
                && e.contains("transition 'begin'")),
            "emit anchor = {:?} must be a config error naming the file, transition and event: {:?}",
            anchor,
            errors
        );
    }
}

#[test]
fn test_validate_rejects_a_non_string_anchor_on_an_emit() {
    // The `anchor` field is a toml::Value rather than a String precisely so
    // this reports the same defect, in the same words, as a gate's would.
    for anchor in [
        toml::Value::Integer(1),
        toml::Value::Boolean(true),
        toml::Value::Array(vec![toml::Value::String("caller".to_string())]),
    ] {
        let errors = config_with_emit(Some(anchor.clone()), true).validate();
        assert!(
            errors
                .iter()
                .any(|e| e.contains("non-string anchor") && e.contains("emit 'check_done'")),
            "emit anchor = {:?} must be a config error: {:?}",
            anchor,
            errors
        );
    }
}

#[test]
fn test_validate_rejects_an_anchor_on_an_emit_that_runs_no_command() {
    // Nothing reads it there: an emit with no commands resolves its fields from
    // the ledger and the transition's args, neither of which has a directory.
    let errors =
        config_with_emit(Some(toml::Value::String("caller".to_string())), false).validate();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("emit 'check_done' sets anchor but declares no commands")),
        "an inert anchor on an emit must be refused: {:?}",
        errors
    );
}

#[test]
fn test_an_unknown_key_on_an_emit_is_a_load_error() {
    // The #48 report itself: `anchor` was inert because EmitConfig swallowed
    // any key it did not know. It is a real key now, but the next one — a typo
    // of it, or of `commands` — must not be inert either.
    let toml_str = r#"
[[transitions]]
from = "idle"
to = "working"
command = "begin"
emits = [
    { event = "check_done", anchour = "caller", commands = { h = "git rev-parse HEAD" } },
]
"#;
    let err = toml::from_str::<sahjhan::config::transitions::TransitionsFile>(toml_str)
        .expect_err("an unknown emit key must not parse");
    assert!(
        err.to_string().contains("anchour"),
        "the parse error must name the key that did nothing: {}",
        err
    );
}

// ---------------------------------------------------------------------------
// trusted-callers.toml as loaded config (#50)
//
// The daemon has always read this file; lint L8 needs it too, to answer
// whether a `hook:<path>` provenance filter names a script anything can be.
// One parse, so the two cannot disagree about who is listed.
// ---------------------------------------------------------------------------

fn minimal_config_dir_with(callers: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let src = Path::new("examples/minimal");
    for name in [
        "protocol.toml",
        "states.toml",
        "transitions.toml",
        "events.toml",
        "hooks.toml",
    ] {
        std::fs::copy(src.join(name), dir.path().join(name)).unwrap();
    }
    if let Some(body) = callers {
        std::fs::write(dir.path().join("trusted-callers.toml"), body).unwrap();
    }
    dir
}

#[test]
fn test_absent_trusted_callers_is_none_not_empty() {
    // Absent means caller auth was never configured, which is not the same
    // claim as "no caller is trusted" — the daemon treats them differently and
    // so must anything reading the config.
    let dir = minimal_config_dir_with(None);
    let config = sahjhan::config::ProtocolConfig::load(dir.path()).unwrap();
    assert!(config.trusted_callers.is_none());
}

#[test]
fn test_present_trusted_callers_loads_its_entries() {
    let dir = minimal_config_dir_with(Some(
        r#"
[callers]
"hooks/courier.py" = "sha256:abc"
"#,
    ));
    let config = sahjhan::config::ProtocolConfig::load(dir.path()).unwrap();
    let manifest = config.trusted_callers.expect("present file loads");
    assert_eq!(manifest.callers.len(), 1);
    assert!(manifest.callers.contains_key("hooks/courier.py"));

    let empty = minimal_config_dir_with(Some("[callers]\n"));
    let config = sahjhan::config::ProtocolConfig::load(empty.path()).unwrap();
    assert!(
        config
            .trusted_callers
            .expect("an empty table still loads")
            .callers
            .is_empty(),
        "a present-but-empty manifest denies everyone; it is not an absent one"
    );
}

#[test]
fn test_unparseable_trusted_callers_is_a_load_error() {
    // The daemon refuses to start on this file. Reading it as "no callers"
    // would let lint call a protocol clean that the daemon will not serve.
    let dir = minimal_config_dir_with(Some("callers = not toml ["));
    let err = sahjhan::config::ProtocolConfig::load(dir.path())
        .expect_err("a malformed manifest must not read as absent");
    assert!(err.contains("trusted-callers.toml"), "{}", err);
}

#[test]
fn test_validate_rejects_a_field_colliding_with_an_entry_column() {
    // `sahjhan query` puts the entry's own keys and the declared fields in one
    // table, so a collision is two columns of one name and *every* query then
    // fails with a schema error — a long way from the declaration that caused
    // it. `recorded_by` is the one a reader reaches for after learning about
    // provenance; it is the engine's record of the append, not a field.
    for name in ["recorded_by", "ts", "seq", "type", "hash"] {
        let dir = tempfile::tempdir().unwrap();
        let src = Path::new("examples/minimal");
        for file in [
            "protocol.toml",
            "states.toml",
            "transitions.toml",
            "hooks.toml",
        ] {
            std::fs::copy(src.join(file), dir.path().join(file)).unwrap();
        }
        std::fs::write(
            dir.path().join("events.toml"),
            format!(
                r#"
[events.check_done]
description = "A check was completed"
fields = [
    {{ name = "{}", type = "string" }},
]
"#,
                name
            ),
        )
        .unwrap();
        let errors = sahjhan::config::ProtocolConfig::load(dir.path())
            .unwrap()
            .validate();
        assert!(
            errors
                .iter()
                .any(|e| e.contains(&format!("declares field '{}'", name))),
            "'{}' collides with an entry column and must be refused: {:?}",
            name,
            errors
        );
    }
}

#[test]
fn test_validate_accepts_ordinary_field_names() {
    let dir = tempfile::tempdir().unwrap();
    let src = Path::new("examples/minimal");
    for file in [
        "protocol.toml",
        "states.toml",
        "transitions.toml",
        "hooks.toml",
    ] {
        std::fs::copy(src.join(file), dir.path().join(file)).unwrap();
    }
    std::fs::write(
        dir.path().join("events.toml"),
        r#"
[events.check_done]
description = "A check was completed"
fields = [
    { name = "id", type = "string" },
    { name = "reason", type = "string" },
    { name = "recorder", type = "string" },
]
"#,
    )
    .unwrap();
    let errors = sahjhan::config::ProtocolConfig::load(dir.path())
        .unwrap()
        .validate();
    assert!(errors.is_empty(), "{:?}", errors);
}
