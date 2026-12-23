// src/state/machine.rs
//
// Core state machine: derives state from ledger, executes transitions with gate checks.
//
// ## Index
// - StateError               — NoTransition, GateBlocked, AllCandidatesBlocked, Ledger, Serialization, UnknownSet,
//                              MemberMissing, UnknownMember, EmitFailed, StateMoved (blocked variants carry the gate's intent for CLI display)
// - BlockedCandidate         — per-candidate failure detail (target, gate_type, reason, intent)
// - TransitionOutcome        — result of a successful transition (from, to, attestations, emitted_events, completed)
// - PreparedTransition       — a candidate whose gates passed and emits resolved, nothing appended yet
// - [completing-member]      completing_member()       — the (set, member) a `set complete <set>` transition completes; shared with `gate check`
// - StateMachine             — owns config + ledger, executes transitions
// - [transition]             transition()              — prepare + commit, for a caller that seals nothing
// - [prepare-transition]     prepare_transition()      — pick the candidate, run its gates and emit commands; appends nothing
// - [commit-transition]      commit_transition()       — append what a prepared transition records; runs no command; refuses if the state moved
// - [reload-ledger]          reload_ledger()           — re-read the ledger and re-derive the current state
// - [record-event]           record_event()            — append event to ledger
// - [set-status]             set_status()              — completion status of a named set
// - [build-state-params]     build_state_params()      — derive params from state config + source field
// - [derive-state]           derive_state_from_ledger() — find current state from ledger
// - [evaluate-gate]          evaluate_gate()           — evaluate single gate with context
// - [completed-members]      completed_members_for_set() — scan ledger for completed set members

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use thiserror::Error;

use super::sets::{MemberStatus, SetStatus};
use crate::config::events::{GATE_ATTESTATION, SET_MEMBER_COMPLETE, STATE_TRANSITION};
use crate::config::transitions::{completed_set, TransitionConfig};
use crate::config::ProtocolConfig;
use crate::gates::evaluator::{evaluate_gate, evaluate_gates, GateAttestation, GateContext};
use crate::ledger::chain::Ledger;
use crate::ledger::entry::LedgerError;

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

#[derive(Debug, Error)]
pub enum StateError {
    #[error("no transition '{command}' available from state '{state}'")]
    NoTransition { command: String, state: String },

    #[error("gate '{gate_type}' blocked transition: {reason}")]
    GateBlocked {
        gate_type: String,
        reason: String,
        /// Why the gate exists, surfaced to the blocked caller so the agent
        /// is told what to fix and why — not just that something failed.
        intent: Option<String>,
    },

    #[error("all transition candidates for '{command}' from '{state}' were blocked")]
    AllCandidatesBlocked {
        command: String,
        state: String,
        candidates: Vec<BlockedCandidate>,
    },

    #[error("ledger error: {0}")]
    Ledger(#[from] LedgerError),

    #[error("serialization error: {0}")]
    Serialization(String),

    #[error("unknown set '{0}'")]
    UnknownSet(String),

    #[error("'{command}' completes a member of its set, and none was given — pass it as '{arg}'")]
    MemberMissing { command: String, arg: String },

    #[error("'{member}' is not a member of set '{set}' ({members})")]
    UnknownMember {
        set: String,
        member: String,
        /// The set's members, for a message that can be acted on.
        members: String,
    },

    #[error("transition emit of event '{event}' failed: {reason}")]
    EmitFailed { event: String, reason: String },

    #[error(
        "the state moved from '{expected}' to '{actual}' while '{command}' was being checked; nothing was recorded"
    )]
    StateMoved {
        command: String,
        /// The state the transition's gates were checked in.
        expected: String,
        /// The state the ledger is in now.
        actual: String,
    },
}

/// A transition candidate that was gate-blocked, kept for error reporting.
#[derive(Debug, Clone)]
pub struct BlockedCandidate {
    /// The `to` state of the candidate.
    pub target: String,
    /// Gate type that failed.
    pub gate_type: String,
    /// Why the gate failed.
    pub reason: String,
    /// Why the gate exists (declared or per-type default).
    pub intent: Option<String>,
}

/// The result of a successful transition, including machine-attested gate evidence.
#[derive(Debug)]
pub struct TransitionOutcome {
    /// State before the transition.
    pub from: String,
    /// State after the transition.
    pub to: String,
    /// Attestation evidence from command/snapshot gates that passed.
    pub attestations: Vec<GateAttestation>,
    /// Event types auto-emitted by this transition (see `EmitConfig`), in the
    /// order appended. Empty for transitions with no `emits`. Callers use this
    /// to fire `on_event` renders for the emitted events.
    pub emitted_events: Vec<String>,
    /// The `(set, member)` this transition completed, for one whose command is
    /// `set complete <set>`.
    pub completed: Option<(String, String)>,
}

/// A transition whose gates passed and whose emits resolved, with nothing yet
/// appended. Only [`StateMachine::prepare_transition`] makes one.
///
/// The split exists so a caller can take the manifest lock between the two
/// halves: everything that runs a command — gates, emit `commands` — is in the
/// first, and a gate command may itself run `sahjhan event`, which takes that
/// lock. Everything that writes is in the second.
#[derive(Debug)]
pub struct PreparedTransition {
    command: String,
    from: String,
    to: String,
    attestations: Vec<GateAttestation>,
    emits: Vec<(String, BTreeMap<String, String>)>,
    completed: Option<(String, String)>,
}

// [completing-member]
/// The `(set, member)` that `transition` completes, or `None` for a transition
/// that completes nothing.
///
/// The member is whatever the transition's first declared arg was given. A
/// member outside the set is refused here, because the row would otherwise land
/// and count towards nothing. `gate check` asks this too, so the dry run does
/// not call ready what the run refuses.
pub fn completing_member(
    config: &ProtocolConfig,
    transition: &TransitionConfig,
    state_params: &HashMap<String, String>,
) -> Result<Option<(String, String)>, StateError> {
    let Some(set) = completed_set(&transition.command) else {
        return Ok(None);
    };
    let members = &config
        .sets
        .get(set)
        .ok_or_else(|| StateError::UnknownSet(set.to_string()))?
        .values;
    let arg = transition.args.first().map_or("member", |a| a.as_str());
    let member = state_params
        .get(arg)
        .ok_or_else(|| StateError::MemberMissing {
            command: transition.command.clone(),
            arg: arg.to_string(),
        })?;
    if !members.contains(member) {
        return Err(StateError::UnknownMember {
            set: set.to_string(),
            member: member.clone(),
            members: members.join(", "),
        });
    }
    Ok(Some((set.to_string(), member.clone())))
}

// ---------------------------------------------------------------------------
// StateMachine
// ---------------------------------------------------------------------------

pub struct StateMachine {
    config: ProtocolConfig,
    ledger: Ledger,
    current_state: String,
    /// Working directory for shell command gates — the project anchor.
    working_dir: PathBuf,
    /// The directory the caller invoked sahjhan from, for a gate that opts in
    /// with `anchor = "caller"` (sahjhan #46).
    caller_dir: PathBuf,
}

impl StateMachine {
    /// Create a new `StateMachine`.
    ///
    /// The current state is determined by scanning the ledger for the most
    /// recent `state_transition` event.  If none exists, the config's initial
    /// state is used.
    ///
    /// `working_dir` defaults to the **project root** — the anchor derived from
    /// the config's `data_dir`, not the process cwd. A gate `cmd` is written
    /// relative to the project (`python3 enforcement/scripts/verify_suite.py`),
    /// so running it from whichever subdirectory the caller happened to be in
    /// is the same defect as keying a manifest entry there (holtz #85).
    ///
    /// `caller_dir` keeps the cwd that walk-up started from, so a gate that
    /// declares `anchor = "caller"` can ask about the tree the caller is
    /// actually in — the one question the project anchor cannot express
    /// (sahjhan #46). Nothing reads it unless a gate says so.
    pub fn new(config: &ProtocolConfig, ledger: Ledger) -> Self {
        let current_state = Self::derive_state_from_ledger(config, &ledger);
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let working_dir = crate::paths::project_root_from(&config.paths.data_dir, &cwd);
        StateMachine {
            config: config.clone(),
            ledger,
            current_state,
            working_dir,
            caller_dir: cwd,
        }
    }

    /// Set the working directory for shell command execution.
    pub fn set_working_dir(&mut self, dir: PathBuf) {
        self.working_dir = dir;
    }

    /// Return the current working directory.
    pub fn working_dir(&self) -> &PathBuf {
        &self.working_dir
    }

    /// Set the directory `anchor = "caller"` gates are evaluated at.
    pub fn set_caller_dir(&mut self, dir: PathBuf) {
        self.caller_dir = dir;
    }

    /// Return the directory `anchor = "caller"` gates are evaluated at.
    pub fn caller_dir(&self) -> &PathBuf {
        &self.caller_dir
    }

    /// Return the name of the current state.
    pub fn current_state(&self) -> &str {
        &self.current_state
    }

    /// Immutable access to the underlying ledger.
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    // -----------------------------------------------------------------------
    // Transitions
    // -----------------------------------------------------------------------

    // [transition]
    /// Attempt to execute a named command from the current state.
    ///
    /// Collects all transitions matching `command + from` (preserving TOML
    /// declaration order) and tries each in turn.  The first candidate whose
    /// gates all pass wins — its `state_transition` event is appended to the
    /// ledger and the current state is updated.
    ///
    /// If a single candidate is blocked, the backward-compatible `GateBlocked`
    /// error is returned.  If multiple candidates all fail,
    /// `AllCandidatesBlocked` is returned with per-candidate failure details.
    ///
    /// A caller that seals the ledger in a manifest uses the two halves
    /// instead, with the manifest lock taken between them.
    pub fn transition(
        &mut self,
        command: &str,
        args: &[String],
    ) -> Result<TransitionOutcome, StateError> {
        let prepared = self.prepare_transition(command, args)?;
        self.commit_transition(prepared)
    }

    // [prepare-transition]
    /// Pick the first candidate whose gates pass and resolve its emits:
    /// every command the transition runs, and no write.
    ///
    /// Errors are the ones [`StateMachine::transition`] documents; the ledger
    /// is untouched on every one of them.
    pub fn prepare_transition(
        &mut self,
        command: &str,
        args: &[String],
    ) -> Result<PreparedTransition, StateError> {
        // Collect ALL matching candidates (preserving TOML order).
        let candidates: Vec<_> = self
            .config
            .transitions
            .iter()
            .filter(|t| t.command == command && t.from == self.current_state)
            .cloned()
            .collect();

        if candidates.is_empty() {
            return Err(StateError::NoTransition {
                command: command.to_string(),
                state: self.current_state.clone(),
            });
        }

        // Track failures so we can report them if every candidate is blocked.
        let mut failures: Vec<BlockedCandidate> = Vec::new();

        for candidate in &candidates {
            // Build state_params from the target state's param definitions.
            let mut state_params = self.build_state_params(&candidate.to);

            // Map CLI args into state_params.
            let mut positional_idx = 0;
            for arg in args {
                if let Some((key, value)) = arg.split_once('=') {
                    state_params.insert(key.to_string(), value.to_string());
                } else if positional_idx < candidate.args.len() {
                    state_params.insert(candidate.args[positional_idx].clone(), arg.clone());
                    positional_idx += 1;
                }
            }

            // Before the gates: a mistyped member fails them for a reason that
            // has nothing to do with the typo.
            let completed = completing_member(&self.config, candidate, &state_params)?;

            // Evaluate all gates for this candidate via the evaluator module.
            let ctx = GateContext {
                ledger: &self.ledger,
                config: &self.config,
                current_state: &self.current_state,
                state_params: state_params.clone(),
                working_dir: self.working_dir.clone(),
                caller_dir: self.caller_dir.clone(),
                event_fields: None,
            };

            let results = evaluate_gates(&candidate.gates, &ctx);
            let first_failure = results.iter().find(|r| !r.passed);

            if let Some(failed) = first_failure {
                // Stash the first failure for this candidate and try the next.
                failures.push(BlockedCandidate {
                    target: candidate.to.clone(),
                    gate_type: failed.gate_type.clone(),
                    reason: failed
                        .reason
                        .clone()
                        .unwrap_or_else(|| "gate failed".to_string()),
                    intent: failed.intent.clone(),
                });
                continue;
            }

            // All gates passed — commit this candidate.

            // Reload ledger from disk in case gate commands (e.g. command_succeeds
            // running `sahjhan event ...`) appended entries via a subprocess.
            // Without this, our in-memory seq/prev_hash would be stale. (Issue #3)
            self.ledger.reload().map_err(StateError::Ledger)?;

            // Resolve auto-emitted events BEFORE appending anything, so a
            // misconfigured or failed emit blocks the whole transition
            // atomically — the ledger is left untouched. Emits let a transition
            // record the domain-state event it implies (e.g. fix_commit ->
            // finding_resolved) without a second, redundant agent command.
            let mut pending_emits: Vec<(String, BTreeMap<String, String>)> =
                Vec::with_capacity(candidate.emits.len());
            for emit in &candidate.emits {
                // Defense in depth: config validation already rejects this, but
                // never let an emit write a restricted event — that would bypass
                // the HMAC proof `authed-event` requires for those types.
                if self
                    .config
                    .events
                    .get(&emit.event)
                    .and_then(|e| e.restricted)
                    == Some(true)
                {
                    return Err(StateError::EmitFailed {
                        event: emit.event.clone(),
                        reason: "restricted events cannot be emitted by a transition".to_string(),
                    });
                }
                // Both anchors, for the same reason gates get both: an emit
                // that derives a value from a tree has to be able to say
                // *which* tree, or a caller-anchored gate and its own emit
                // disagree about what the transition is a record of (#48).
                let fields = crate::state::emit::resolve_emit(
                    emit,
                    &state_params,
                    &self.ledger,
                    &self.working_dir,
                    &self.caller_dir,
                )
                .map_err(|reason| StateError::EmitFailed {
                    event: emit.event.clone(),
                    reason,
                })?;
                pending_emits.push((emit.event.clone(), fields));
            }

            // Taking a `set complete <set>` transition completes the member,
            // with no emit declared for it. A config that declares one, to put
            // more on the row, has written the completion itself.
            if let Some((set, member)) = &completed {
                let declared = pending_emits.iter().any(|(event, fields)| {
                    event == SET_MEMBER_COMPLETE
                        && fields.get("set") == Some(set)
                        && fields.get("member") == Some(member)
                });
                if !declared {
                    pending_emits.push((
                        SET_MEMBER_COMPLETE.to_string(),
                        BTreeMap::from([
                            ("set".to_string(), set.clone()),
                            ("member".to_string(), member.clone()),
                        ]),
                    ));
                }
            }

            return Ok(PreparedTransition {
                command: command.to_string(),
                from: self.current_state.clone(),
                to: candidate.to.clone(),
                // Collect attestation from passing gates.
                attestations: results.into_iter().filter_map(|r| r.attestation).collect(),
                emits: pending_emits,
                completed,
            });
        }

        // No candidate passed. Choose error style based on candidate count.
        if candidates.len() == 1 {
            // Backward-compatible: single candidate returns GateBlocked.
            let blocked = failures.into_iter().next().unwrap();
            Err(StateError::GateBlocked {
                gate_type: blocked.gate_type,
                reason: blocked.reason,
                intent: blocked.intent,
            })
        } else {
            Err(StateError::AllCandidatesBlocked {
                command: command.to_string(),
                state: self.current_state.clone(),
                candidates: failures,
            })
        }
    }

    // [commit-transition]
    /// Append what a prepared transition records: its `state_transition`, a
    /// `gate_attestation` per attested gate, then its emits. Runs no command.
    ///
    /// Refuses with `StateMoved`, appending nothing, when the ledger's state
    /// is no longer the one the gates were checked in — another actor, or a
    /// gate command itself, moved the machine in between. Committing anyway
    /// would record a `from` that is false, and take a target chosen and gated
    /// from a state the machine has left. A CLI caller holds the manifest lock
    /// here, so nothing moves it between this check and the append.
    pub fn commit_transition(
        &mut self,
        prepared: PreparedTransition,
    ) -> Result<TransitionOutcome, StateError> {
        let PreparedTransition {
            command,
            from,
            to,
            attestations,
            emits,
            completed,
        } = prepared;

        self.reload_ledger()?;
        if self.current_state != from {
            return Err(StateError::StateMoved {
                command,
                expected: from,
                actual: self.current_state.clone(),
            });
        }

        // Record the transition event.
        let mut fields = BTreeMap::new();
        fields.insert("from".to_string(), from.clone());
        fields.insert("to".to_string(), to.clone());
        fields.insert("command".to_string(), command.clone());

        self.ledger
            .append(
                STATE_TRANSITION,
                fields,
                &crate::provenance::Recorder::Transition(command.clone()),
            )
            .map_err(StateError::Ledger)?;

        self.current_state = to;

        // Emit gate_attestation events for each attestation.
        for att in &attestations {
            let mut att_fields = BTreeMap::new();
            att_fields.insert("gate_type".to_string(), att.gate_type.clone());
            att_fields.insert("command".to_string(), att.command.clone());
            att_fields.insert("exit_code".to_string(), att.exit_code.to_string());
            att_fields.insert("stdout_hash".to_string(), att.stdout_hash.clone());
            att_fields.insert("wall_time_ms".to_string(), att.wall_time_ms.to_string());
            att_fields.insert("executed_at".to_string(), att.executed_at.clone());
            // Where it ran. A gate may be anchored at the caller rather
            // than the project (#46), so the exit code alone no longer
            // identifies which tree the claim is about.
            att_fields.insert("working_dir".to_string(), att.working_dir.clone());
            att_fields.insert("transition_command".to_string(), command.clone());
            self.ledger
                .append(
                    GATE_ATTESTATION,
                    att_fields,
                    &crate::provenance::Recorder::Transition(command.clone()),
                )
                .map_err(StateError::Ledger)?;
        }

        // Append the pre-resolved emit events (state_transition is now on
        // the ledger, so these land immediately after it).
        let mut emitted_events: Vec<String> = Vec::with_capacity(emits.len());
        for (event_type, event_fields) in emits {
            self.ledger
                .append(
                    &event_type,
                    event_fields,
                    &crate::provenance::Recorder::Emit(command.clone()),
                )
                .map_err(StateError::Ledger)?;
            emitted_events.push(event_type);
        }

        Ok(TransitionOutcome {
            from,
            to: self.current_state.clone(),
            attestations,
            emitted_events,
            completed,
        })
    }

    // [reload-ledger]
    /// Re-read the ledger from disk and re-derive the current state from it.
    ///
    /// For a caller about to render after other processes may have appended:
    /// a render built from an older copy would seal a view of a ledger that is
    /// no longer the one on disk.
    pub fn reload_ledger(&mut self) -> Result<(), StateError> {
        self.ledger.reload().map_err(StateError::Ledger)?;
        self.current_state = Self::derive_state_from_ledger(&self.config, &self.ledger);
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Event recording
    // -----------------------------------------------------------------------

    // [record-event]
    /// Append an event to the ledger with the given fields.
    pub fn record_event(
        &mut self,
        event_type: &str,
        fields: HashMap<String, String>,
        recorder: &crate::provenance::Recorder,
    ) -> Result<(), StateError> {
        let btree_fields: BTreeMap<String, String> = fields.into_iter().collect();
        self.ledger
            .append(event_type, btree_fields, recorder)
            .map_err(StateError::Ledger)
    }

    // -----------------------------------------------------------------------
    // Set status
    // -----------------------------------------------------------------------

    // [set-status]
    /// Return the completion status of the named set.
    pub fn set_status(&self, set_name: &str) -> SetStatus {
        let set_config = self
            .config
            .sets
            .get(set_name)
            .expect("set_status called with unknown set name");

        let completed_members =
            self.completed_members_for_set(set_name, SET_MEMBER_COMPLETE, "member");

        let members: Vec<MemberStatus> = set_config
            .values
            .iter()
            .map(|v| MemberStatus {
                name: v.clone(),
                done: completed_members.contains(v),
            })
            .collect();

        let completed = members.iter().filter(|m| m.done).count();

        SetStatus {
            name: set_name.to_string(),
            total: set_config.values.len(),
            completed,
            members,
        }
    }

    // -----------------------------------------------------------------------
    // Internal helpers
    // -----------------------------------------------------------------------

    // [derive-state]
    /// Read the ledger to find the most recent `state_transition` event and
    /// extract the `"to"` field.  Falls back to the config initial state.
    fn derive_state_from_ledger(config: &ProtocolConfig, ledger: &Ledger) -> String {
        let transitions = ledger.events_of_type(STATE_TRANSITION);
        if let Some(last) = transitions.last() {
            if let Some(to) = last.fields.get("to") {
                return to.clone();
            }
        }
        config.initial_state().unwrap_or("idle").to_string()
    }

    // [build-state-params]
    /// Build state_params from a state's param definitions.
    ///
    /// For each `StateParam` in the target state config, the param name is
    /// mapped to a value derived from the set according to `source`:
    /// - `"values"` (default): comma-joined set values
    /// - `"current"`: first incomplete member of the set
    /// - `"last_completed"`: most recently completed member of the set
    fn build_state_params(&self, state_name: &str) -> HashMap<String, String> {
        let mut params = HashMap::new();

        if let Some(state_config) = self.config.states.get(state_name) {
            if let Some(state_params) = &state_config.params {
                for param in state_params {
                    let source = param.source.as_deref().unwrap_or("values");
                    match source {
                        "current" => {
                            if let Some(set_config) = self.config.sets.get(&param.set) {
                                let completed = self.completed_members_for_set(
                                    &param.set,
                                    SET_MEMBER_COMPLETE,
                                    "member",
                                );
                                if let Some(current) =
                                    set_config.values.iter().find(|v| !completed.contains(v))
                                {
                                    params.insert(param.name.clone(), current.clone());
                                }
                            }
                        }
                        "last_completed" => {
                            let completed = self.completed_members_for_set(
                                &param.set,
                                SET_MEMBER_COMPLETE,
                                "member",
                            );
                            if let Some(last) = completed.last() {
                                params.insert(param.name.clone(), last.clone());
                            }
                        }
                        _ => {
                            // Default: comma-joined set values
                            if let Some(set_config) = self.config.sets.get(&param.set) {
                                params.insert(param.name.clone(), set_config.values.join(","));
                            }
                        }
                    }
                }
            }
        }

        params
    }

    // [evaluate-gate]
    /// Evaluate a single gate using the full gate evaluator.
    ///
    /// Retained for reference; the `transition()` method now uses
    /// `evaluate_gates()` directly for multi-candidate branching.
    #[allow(dead_code)]
    fn evaluate_gate(
        &self,
        gate: &crate::config::GateConfig,
        state_params: &HashMap<String, String>,
    ) -> Result<(), StateError> {
        let ctx = GateContext {
            ledger: &self.ledger,
            config: &self.config,
            current_state: &self.current_state,
            state_params: state_params.clone(),
            working_dir: self.working_dir.clone(),
            caller_dir: self.caller_dir.clone(),
            event_fields: None,
        };

        let result = evaluate_gate(gate, &ctx);

        if !result.passed {
            return Err(StateError::GateBlocked {
                gate_type: result.gate_type,
                reason: result.reason.unwrap_or_else(|| "gate failed".to_string()),
                intent: result.intent,
            });
        }

        Ok(())
    }

    // [completed-members]
    /// Scan ledger events of `event_type` and collect unique values of
    /// `field_name` where the entry also contains `"set" == set_name`.
    fn completed_members_for_set(
        &self,
        set_name: &str,
        event_type: &str,
        field_name: &str,
    ) -> Vec<String> {
        let mut covered = Vec::new();
        for entry in self.ledger.events_of_type(event_type) {
            let set_matches = entry
                .fields
                .get("set")
                .map(|v| v.as_str() == set_name)
                .unwrap_or(false);
            if set_matches {
                if let Some(member) = entry.fields.get(field_name) {
                    if !covered.contains(member) {
                        covered.push(member.clone());
                    }
                }
            }
        }
        covered
    }
}
