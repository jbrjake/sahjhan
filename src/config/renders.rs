// src/config/renders.rs
//
// Deserialization structs for renders.toml.
//
// ## Index
// - RendersFile             — top-level wrapper
// - ON_TRANSITION, ON_EVENT — each trigger the engine fires, named once for the code that fires it and the check
// - RENDER_TRIGGERS         — those two; a `trigger` that is neither never renders
// - RenderConfig            — target, template, trigger, event_types, ledger, ledger_template; keys it lacks kept for `[check-render]`
// - RENDER_KEYS             — the keys an entry can have, for the error that names one it cannot

use serde::Deserialize;
use std::collections::BTreeMap;

/// Fired once by every transition.
pub const ON_TRANSITION: &str = "on_transition";
/// Fired by every recorded event, a transition's emits included.
pub const ON_EVENT: &str = "on_event";

/// Every trigger the engine fires. `render_triggered` compares an entry's
/// `trigger` with the one it is called for, so any other value is a file that
/// no transition and no event writes (holtz#ho-1xz2eb6).
pub const RENDER_TRIGGERS: &[&str] = &[ON_TRANSITION, ON_EVENT];

/// The keys a `[[renders]]` entry can have.
pub const RENDER_KEYS: &[&str] = &[
    "target",
    "template",
    "trigger",
    "event_types",
    "ledger",
    "ledger_template",
];

/// Wrapper for the full renders.toml file.
#[derive(Debug, Deserialize)]
pub struct RendersFile {
    pub renders: Vec<RenderConfig>,
}

/// A single render definition.
#[derive(Debug, Deserialize, Clone)]
pub struct RenderConfig {
    pub target: String,
    pub template: String,
    pub trigger: String,
    pub event_types: Option<Vec<String>>,
    /// Optional: which named ledger (from ledgers.toml) to read from.
    /// If absent, the default ledger is used.
    pub ledger: Option<String>,
    /// Optional: which ledger template (from protocol.toml [ledgers]) to resolve.
    /// Resolves to the active (targeted) ledger if its template matches.
    pub ledger_template: Option<String>,
    /// Every key the entry has that is not one of the above, for `[validate]`
    /// to refuse. Kept rather than refused at parse with `deny_unknown_fields`,
    /// which stops at the first and names neither the target nor the trigger:
    /// `trigger = "on_state"` and `state = "converged"` are one mistake, and
    /// the author needs to be told about the trigger.
    #[serde(flatten)]
    pub unknown: BTreeMap<String, toml::Value>,
}
