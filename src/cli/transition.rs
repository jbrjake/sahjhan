// src/cli/transition.rs
//
// Transition, gate check, and event recording commands.
//
// ## Index
// - [render-after-transitions] render_after_transitions() — on_transition + on_event renders; shared with batch
// - [cmd-transition] cmd_transition() — execute a named transition: gates outside the manifest lock, appends + renders inside it
// - report_transition_error() — print a blocked or failed transition; GateBlocked + AllCandidatesBlocked
// - [cmd-gate-check] cmd_gate_check() — dry-run gate evaluation; multi-candidate aware
// - [record-and-render] record_and_render() — shared event recording + render triggering logic
// - validate_event_fields() — validate event fields against an EventConfig: required, pattern, values, set (shared by cmd_event, cmd_authed_event, the daemon's record_event)
// - [cmd-event] cmd_event() — record a protocol event

use std::collections::HashMap;

use crate::config::events::{engine_record_writer, EventConfig, SET_MEMBER_COMPLETE};
use crate::config::renders::{ON_EVENT, ON_TRANSITION};
use crate::config::SetConfig;
use crate::gates::evaluator::{evaluate_gates, GateContext};
use crate::manifest::lock::ManifestLock;
use crate::state::machine::{completing_member, StateError, StateMachine};

use super::commands::{
    build_state_params, guard_event_only, load_config, load_manifest, lock_manifest,
    open_targeted_ledger, render_engine_for, resolve_config_dir, resolve_data_dir,
    resolve_project_root, save_manifest, track_ledger_in_manifest, write_status_cache,
    LedgerTargeting, ResolvedLedger, EXIT_GATE_FAILED, EXIT_INTEGRITY_ERROR, EXIT_SUCCESS,
    EXIT_USAGE_ERROR,
};
use super::output::{CandidateData, CommandOutput, CommandResult, GateCheckData, GateResultData};

// ---------------------------------------------------------------------------
// transition
// ---------------------------------------------------------------------------

// [render-after-transitions]
/// Run the renders a transition triggers, and return how many files were
/// written.
///
/// Two triggers, in order: `on_transition`, then `on_event` for every event
/// the transition emitted — `finding_resolved` from `fix_commit` is what keeps
/// PUNCHLIST current in the same command that recorded the resolution.
///
/// `emitted_events` is a list rather than one transition's outcome so a batch
/// can render once for a run of transitions instead of once per item.
///
/// `lock` is held by the caller across this call and the appends `ledger`
/// reflects, so what is rendered is the ledger on disk.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_after_transitions(
    config: &crate::config::ProtocolConfig,
    config_path: &std::path::Path,
    target: &ResolvedLedger,
    ledger: &crate::ledger::chain::Ledger,
    manifest: &mut crate::manifest::tracker::Manifest,
    lock: &ManifestLock,
    emitted_events: &[String],
) -> usize {
    if config.renders.is_empty() {
        return 0;
    }
    let Ok(engine) = render_engine_for(config, config_path, target) else {
        return 0;
    };
    let render_dir = resolve_data_dir(&config.paths.render_dir);
    let ledger_seq = ledger.entries().last().map(|e| e.seq).unwrap_or(0);

    let mut render_count = 0usize;
    let mut run = |trigger: &str,
                   event_type: Option<&str>,
                   manifest: &mut crate::manifest::tracker::Manifest| {
        match engine.render_triggered(
            trigger,
            event_type,
            ledger,
            &render_dir,
            manifest,
            ledger_seq,
        ) {
            Ok(rendered) => {
                render_count += rendered.len();
                if !rendered.is_empty() {
                    let _ = save_manifest(manifest, lock);
                }
            }
            Err(e) => {
                eprintln!("error: render: {}", e);
            }
        }
    };

    run(ON_TRANSITION, None, manifest);
    for event_type in emitted_events {
        run(ON_EVENT, Some(event_type), manifest);
    }

    render_count
}

// [cmd-transition]
pub fn cmd_transition(
    config_dir: &str,
    name: &str,
    args: &[String],
    targeting: &LedgerTargeting,
) -> i32 {
    let config_path = resolve_config_dir(config_dir);
    let config = match load_config(&config_path) {
        Ok(c) => c,
        Err((code, msg)) => {
            eprintln!("{}", msg);
            return code;
        }
    };

    let (ledger, target) = match open_targeted_ledger(&config, targeting, &config_path) {
        Ok(lm) => lm,
        Err((code, msg)) => {
            eprintln!("{}", msg);
            return code;
        }
    };

    // Guard: event-only ledgers cannot transition
    if let Err((code, msg)) = guard_event_only(&target.mode, "execute a transition") {
        eprintln!("{}", msg);
        return code;
    }

    let data_dir = resolve_data_dir(&config.paths.data_dir);
    let mut machine = StateMachine::new(&config, ledger);

    // Gates and emit commands run before the lock is taken: a gate command
    // may run `sahjhan event`, which takes it.
    let prepared = match machine.prepare_transition(name, args) {
        Ok(p) => p,
        Err(e) => return report_transition_error(e),
    };

    let lock = match lock_manifest(&data_dir) {
        Ok(l) => l,
        Err((code, msg)) => {
            eprintln!("{}", msg);
            return code;
        }
    };
    let mut manifest = match load_manifest(&lock) {
        Ok(m) => m,
        Err((code, msg)) => {
            eprintln!("{}", msg);
            return code;
        }
    };

    let outcome = match machine.commit_transition(prepared) {
        Ok(o) => o,
        Err(e) => return report_transition_error(e),
    };

    // Update manifest with ledger
    if let Err((code, msg)) = track_ledger_in_manifest(&mut manifest, machine.ledger(), &config) {
        eprintln!("{}", msg);
        return code;
    }
    if let Err((code, msg)) = save_manifest(&mut manifest, &lock) {
        eprintln!("{}", msg);
        return code;
    }

    let render_count = render_after_transitions(
        &config,
        &config_path,
        &target,
        machine.ledger(),
        &mut manifest,
        &lock,
        &outcome.emitted_events,
    );
    drop(lock);

    // Update status cache with new state
    write_status_cache(&data_dir, &config, &config_path, &outcome.to);

    if render_count > 0 {
        println!(
            "{} \u{2192} {} ({} rendered)",
            outcome.from, outcome.to, render_count
        );
    } else {
        println!("{} \u{2192} {}", outcome.from, outcome.to);
    }
    if let Some((set, member)) = &outcome.completed {
        let status = machine.set_status(set);
        println!(
            "set {}: {} done ({}/{})",
            set, member, status.completed, status.total
        );
    }

    EXIT_SUCCESS
}

/// Print why a transition did not happen, and return its exit code.
fn report_transition_error(e: crate::state::machine::StateError) -> i32 {
    match e {
        crate::state::machine::StateError::GateBlocked {
            gate_type,
            reason,
            intent,
        } => {
            eprintln!(
                "\u{2717} {}",
                crate::cli::output::gate_failure_line(&gate_type, &reason, intent.as_deref())
            );
            EXIT_GATE_FAILED
        }
        crate::state::machine::StateError::AllCandidatesBlocked {
            command: _,
            state: _,
            candidates,
        } => {
            for c in &candidates {
                eprintln!(
                    "\u{2717} \u{2192} {} blocked by {}",
                    c.target,
                    crate::cli::output::gate_failure_line(
                        &c.gate_type,
                        &c.reason,
                        c.intent.as_deref()
                    )
                );
            }
            EXIT_GATE_FAILED
        }
        crate::state::machine::StateError::NoTransition { command, state } => {
            eprintln!("error: no transition '{}' from state '{}'", command, state);
            EXIT_USAGE_ERROR
        }
        e @ (StateError::MemberMissing { .. } | StateError::UnknownMember { .. }) => {
            eprintln!("error: {}", e);
            EXIT_USAGE_ERROR
        }
        // Blocked, not failed: it did not happen, and running it again checks
        // its gates in the state the machine is actually in.
        e @ crate::state::machine::StateError::StateMoved { .. } => {
            eprintln!("\u{2717} {}", e);
            EXIT_GATE_FAILED
        }
        e => {
            eprintln!("error: transition failed: {}", e);
            EXIT_INTEGRITY_ERROR
        }
    }
}

// ---------------------------------------------------------------------------
// gate check (dry-run)
// ---------------------------------------------------------------------------

// [cmd-gate-check]
pub fn cmd_gate_check(
    config_dir: &str,
    transition_name: &str,
    args: &[String],
    targeting: &LedgerTargeting,
) -> Box<dyn CommandOutput> {
    let config_path = resolve_config_dir(config_dir);
    let config = match load_config(&config_path) {
        Ok(c) => c,
        Err((code, msg)) => {
            return Box::new(CommandResult::<GateCheckData>::err(
                "gate_check",
                code,
                "config_error",
                msg,
            ));
        }
    };

    let (ledger, target) = match open_targeted_ledger(&config, targeting, &config_path) {
        Ok(lm) => lm,
        Err((code, msg)) => {
            let error_code = if code == EXIT_INTEGRITY_ERROR {
                "integrity_error"
            } else {
                "config_error"
            };
            return Box::new(CommandResult::<GateCheckData>::err(
                "gate_check",
                code,
                error_code,
                msg,
            ));
        }
    };

    // Guard: event-only ledgers cannot check gates
    if let Err((code, msg)) = guard_event_only(&target.mode, "check gates") {
        return Box::new(CommandResult::<GateCheckData>::err(
            "gate_check",
            code,
            "usage_error",
            msg,
        ));
    }

    let machine = StateMachine::new(&config, ledger);
    let current_state = machine.current_state().to_string();

    // Collect ALL candidates matching this command + current state.
    let candidates: Vec<_> = config
        .transitions
        .iter()
        .filter(|t| t.command == transition_name && t.from == current_state)
        .cloned()
        .collect();

    if candidates.is_empty() {
        return Box::new(CommandResult::<GateCheckData>::err(
            "gate_check",
            EXIT_USAGE_ERROR,
            "usage_error",
            format!(
                "no transition '{}' from state '{}'",
                transition_name, current_state
            ),
        ));
    }

    let multi = candidates.len() > 1;
    // Gate commands run from the project root, not the caller's cwd (#85) —
    // unless the gate itself asks for the caller's tree (#46). `gate check` is
    // the dry run for `transition`, so it must resolve both the same way.
    let cwd = resolve_project_root(&config.paths.data_dir);
    let caller_dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let mut would_take: Option<String> = None;
    let mut candidate_data: Vec<CandidateData> = Vec::new();

    for transition in candidates.iter() {
        let mut state_params = build_state_params(&config, &transition.to, machine.ledger());

        // Map CLI args into state_params.
        // - key=value args are inserted directly (override state params)
        // - Positional args (no '=') are mapped to declared transition.args names
        let mut positional_idx = 0;
        for arg in args {
            if let Some((key, value)) = arg.split_once('=') {
                state_params.insert(key.to_string(), value.to_string());
            } else if positional_idx < transition.args.len() {
                state_params.insert(transition.args[positional_idx].clone(), arg.clone());
                positional_idx += 1;
            }
        }

        // The run refuses a member its set does not have. One left out stays a
        // dry run of the gates that can be read without it.
        if let Err(e @ StateError::UnknownMember { .. }) =
            completing_member(&config, transition, &state_params)
        {
            return Box::new(CommandResult::<GateCheckData>::err(
                "gate_check",
                EXIT_USAGE_ERROR,
                "usage_error",
                e.to_string(),
            ));
        }

        if transition.gates.is_empty() {
            if would_take.is_none() {
                would_take = Some(transition.to.clone());
            }
            candidate_data.push(CandidateData {
                from: transition.from.clone(),
                to: transition.to.clone(),
                gates: vec![],
                all_passed: true,
            });
            // Single candidate with no gates: short-circuit
            if !multi {
                let data = GateCheckData {
                    transition: transition_name.to_string(),
                    current_state: current_state.clone(),
                    candidates: candidate_data,
                    result: "ready (no gates)".to_string(),
                    would_take,
                };
                return Box::new(CommandResult::ok("gate_check", data));
            }
            continue;
        }

        let ctx = GateContext {
            ledger: machine.ledger(),
            config: &config,
            current_state: &current_state,
            state_params,
            working_dir: cwd.clone(),
            caller_dir: caller_dir.clone(),
            event_fields: None,
        };

        let results = evaluate_gates(&transition.gates, &ctx);
        let all_passed = results.iter().all(|r| r.passed);

        let gates: Vec<GateResultData> = results
            .iter()
            .map(|r| GateResultData {
                passed: r.passed,
                evaluable: r.evaluable,
                gate_type: r.gate_type.clone(),
                description: r.description.clone(),
                reason: r.reason.clone(),
                intent: r.intent.clone(),
            })
            .collect();

        if all_passed && would_take.is_none() {
            would_take = Some(transition.to.clone());
        }

        candidate_data.push(CandidateData {
            from: transition.from.clone(),
            to: transition.to.clone(),
            gates,
            all_passed,
        });
    }

    let result_str = if multi {
        if let Some(ref target) = would_take {
            format!("would take \u{2192} {}", target)
        } else {
            "blocked".to_string()
        }
    } else if would_take.is_some() {
        "ready".to_string()
    } else {
        "blocked".to_string()
    };

    let data = GateCheckData {
        transition: transition_name.to_string(),
        current_state,
        candidates: candidate_data,
        result: result_str,
        would_take,
    };

    Box::new(CommandResult::ok("gate_check", data))
    // dry-run always returns 0
}

// ---------------------------------------------------------------------------
// shared event recording + render triggering
// ---------------------------------------------------------------------------

// [record-and-render]
/// Shared event recording + render triggering logic.
///
/// Used by `cmd_event`, `cmd_authed_event`, and the daemon's `record_event`
/// after their respective validations. `recorder` names which of those this
/// call is; it reaches the ledger entry's `recorded_by` (#50). `target` is the
/// resolution that opened `machine`'s ledger, so the renders name the ledger
/// the event landed in (holtz#ho-whmfx2g).
///
/// The manifest is loaded here, under the lock, and the lock is held through
/// the append, the seal, and every render the event triggers — so no verify
/// reads between a render and its seal, and no other writer's seal is saved
/// over with hashes loaded before it (holtz#ho-0mvwg8q).
#[allow(clippy::too_many_arguments)]
pub fn record_and_render(
    config: &crate::config::ProtocolConfig,
    config_path: &std::path::Path,
    machine: &mut StateMachine,
    data_dir: &std::path::Path,
    event_type: &str,
    fields: HashMap<String, String>,
    target: &ResolvedLedger,
    recorder: &crate::provenance::Recorder,
) -> i32 {
    let lock = match lock_manifest(data_dir) {
        Ok(l) => l,
        Err((code, msg)) => {
            eprintln!("{}", msg);
            return code;
        }
    };
    let mut manifest = match load_manifest(&lock) {
        Ok(m) => m,
        Err((code, msg)) => {
            eprintln!("{}", msg);
            return code;
        }
    };
    let manifest = &mut manifest;

    match machine.record_event(event_type, fields, recorder) {
        Ok(()) => {
            if let Err((code, msg)) = track_ledger_in_manifest(manifest, machine.ledger(), config) {
                eprintln!("{}", msg);
                return code;
            }
            if let Err((code, msg)) = save_manifest(manifest, &lock) {
                eprintln!("{}", msg);
                return code;
            }

            let mut render_count = 0usize;

            if !config.renders.is_empty() {
                if let Ok(engine) = render_engine_for(config, config_path, target) {
                    let render_dir = resolve_data_dir(&config.paths.render_dir);
                    let ledger_seq = machine
                        .ledger()
                        .entries()
                        .last()
                        .map(|e| e.seq)
                        .unwrap_or(0);
                    match engine.render_triggered(
                        ON_EVENT,
                        Some(event_type),
                        machine.ledger(),
                        &render_dir,
                        manifest,
                        ledger_seq,
                    ) {
                        Ok(rendered) => {
                            render_count = rendered.len();
                            if !rendered.is_empty() {
                                let _ = save_manifest(manifest, &lock);
                            }
                        }
                        Err(e) => {
                            eprintln!("error: render: {}", e);
                        }
                    }
                }
            }
            drop(lock);

            if render_count > 0 {
                println!("recorded: {} ({} rendered)", event_type, render_count);
            } else {
                println!("recorded: {}", event_type);
            }

            EXIT_SUCCESS
        }
        Err(e) => {
            eprintln!("error: cannot record event: {}", e);
            EXIT_INTEGRITY_ERROR
        }
    }
}

// ---------------------------------------------------------------------------
// event
// ---------------------------------------------------------------------------

/// Validate event fields against an event definition.
///
/// Checks that required fields are present, and validates pattern/values
/// constraints on all provided fields (including optional ones).
pub fn validate_event_fields(
    event_config: &EventConfig,
    sets: &HashMap<String, SetConfig>,
    fields: &HashMap<String, String>,
    event_type: &str,
) -> Result<(), (i32, String)> {
    // Check required fields are present (skip optional fields)
    for field_def in &event_config.fields {
        if !field_def.optional && !fields.contains_key(&field_def.name) {
            return Err((
                EXIT_USAGE_ERROR,
                format!(
                    "error: missing field '{}' for event '{}'",
                    field_def.name, event_type
                ),
            ));
        }
    }

    // Validate provided field values against patterns, allowed values and sets.
    // `[validate]` refuses a pattern that does not compile and a set nobody
    // declared, so neither should reach here; if one does, the value is
    // refused rather than the constraint skipped.
    for field_def in &event_config.fields {
        if let Some(value) = fields.get(&field_def.name) {
            if let Some(pattern) = &field_def.pattern {
                let matches = regex::Regex::new(pattern)
                    .map(|re| re.is_match(value))
                    .map_err(|e| {
                        (
                            EXIT_USAGE_ERROR,
                            format!(
                                "error: field '{}' pattern '{}' does not compile: {}",
                                field_def.name, pattern, e
                            ),
                        )
                    })?;
                if !matches {
                    return Err((
                        EXIT_USAGE_ERROR,
                        format!(
                            "error: field '{}' value '{}' doesn't match pattern '{}'",
                            field_def.name, value, pattern
                        ),
                    ));
                }
            }
            if let Some(set_name) = &field_def.set {
                let members = sets.get(set_name).map(|s| &s.values).ok_or_else(|| {
                    (
                        EXIT_USAGE_ERROR,
                        format!(
                            "error: field '{}' names set '{}', which is not declared",
                            field_def.name, set_name
                        ),
                    )
                })?;
                if !members.contains(value) {
                    return Err((
                        EXIT_USAGE_ERROR,
                        format!(
                            "error: field '{}' value '{}' is not a member of set '{}' ({})",
                            field_def.name,
                            value,
                            set_name,
                            members.join(", ")
                        ),
                    ));
                }
            }
            if let Some(allowed) = &field_def.values {
                if !allowed.contains(value) {
                    return Err((
                        EXIT_USAGE_ERROR,
                        format!(
                            "error: field '{}' value '{}' not in allowed values {:?}",
                            field_def.name, value, allowed
                        ),
                    ));
                }
            }
        }
    }

    Ok(())
}

// [cmd-event]
pub fn cmd_event(
    config_dir: &str,
    event_type: &str,
    field_strs: &[String],
    targeting: &LedgerTargeting,
) -> i32 {
    let config_path = resolve_config_dir(config_dir);
    let config = match load_config(&config_path) {
        Ok(c) => c,
        Err((code, msg)) => {
            eprintln!("{}", msg);
            return code;
        }
    };

    let (ledger, target) = match open_targeted_ledger(&config, targeting, &config_path) {
        Ok(lm) => lm,
        Err((code, msg)) => {
            eprintln!("{}", msg);
            return code;
        }
    };

    // Check if event type is restricted.
    // Undefined event types are allowed through cmd_event (they just won't
    // have field validation). Only explicitly restricted types are blocked.
    if let Some(event_config) = config.events.get(event_type) {
        if event_config.restricted == Some(true) {
            eprintln!(
                "error: event type '{}' is restricted. Use 'sahjhan authed-event' with a valid proof.",
                event_type
            );
            return EXIT_USAGE_ERROR;
        }
    }

    // The engine reads its own state and seal out of these rows, and nothing
    // declares them, so the check above cannot be what stops one.
    if let Some(writer) = engine_record_writer(event_type) {
        eprintln!(
            "error: '{}' is the engine's own record, which '{}' writes and 'sahjhan event' cannot.",
            event_type, writer
        );
        return EXIT_USAGE_ERROR;
    }

    let data_dir = resolve_data_dir(&config.paths.data_dir);

    // Parse --field key=value pairs
    let mut fields: HashMap<String, String> = HashMap::new();
    for f in field_strs {
        if let Some((key, value)) = f.split_once('=') {
            fields.insert(key.to_string(), value.to_string());
        } else {
            eprintln!("error: invalid field '{}': expected key=value", f);
            return EXIT_USAGE_ERROR;
        }
    }

    // A set completed by a transition is not completed around it.
    if event_type == SET_MEMBER_COMPLETE {
        if let Some(command) = fields.get("set").and_then(|s| config.completion_command(s)) {
            eprintln!(
                "error: a transition completes members of this set, with its gates. Use 'sahjhan {} <member>'.",
                command
            );
            return EXIT_USAGE_ERROR;
        }
    }

    // Validate fields against events.toml definitions (E11)
    if let Some(event_config) = config.events.get(event_type) {
        if let Err((code, msg)) =
            validate_event_fields(event_config, &config.sets, &fields, event_type)
        {
            eprintln!("{}", msg);
            return code;
        }
    }

    let mut machine = StateMachine::new(&config, ledger);

    record_and_render(
        &config,
        &config_path,
        &mut machine,
        &data_dir,
        event_type,
        fields,
        &target,
        &crate::provenance::Recorder::AgentCli,
    )
}
