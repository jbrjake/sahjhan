// src/config/events.rs
//
// Deserialization structs for events.toml.
//
// ## Index
// - EventsFile              — top-level wrapper
// - EventConfig             — single event type definition; `restricted` marks HMAC-only events; `attestation` names its evidence strength
// - EventFieldConfig        — field name, type, pattern, allowed values, the declared set its values come from, optional flag; unknown keys refused
// - ProducerConfig          — a declared producer of an event, with an optional state window
// - GENESIS … CONFIG_RESEAL — each engine event type, named once for its writer, its readers and the list
// - ENGINE_EVENTS           — event types the engine itself writes; part of the vocabulary without being declared
// - is_engine_event()       — whether an event type is one of those
// - engine_record_writer()  — for one only the engine may write, the command that writes it

use serde::Deserialize;
use std::collections::HashMap;

// Each engine event type is named here and nowhere else in `src/`. The code
// that appends one, the code that reads it back, and `ENGINE_EVENTS` all use
// the constant, so the list cannot name an event the engine never writes. A
// `since` anchor validated against a name like that never matches, and its
// window silently becomes the whole ledger (#33).
pub const GENESIS: &str = "genesis";
pub const STATE_TRANSITION: &str = "state_transition";
pub const GATE_ATTESTATION: &str = "gate_attestation";
pub const SET_MEMBER_COMPLETE: &str = "set_member_complete";
pub const CHECKPOINT: &str = "_checkpoint";
pub const CONFIG_RESEAL: &str = "config_reseal";

/// Event types the engine writes on its own behalf. Nothing in a consumer's
/// config produces these, they are never declared in events.toml, and their
/// absence from it is not a defect — so anything asking "is this a real event
/// type" has to admit them alongside the declared ones.
pub const ENGINE_EVENTS: &[&str] = &[
    GENESIS,
    STATE_TRANSITION,
    GATE_ATTESTATION,
    SET_MEMBER_COMPLETE,
    CHECKPOINT,
    CONFIG_RESEAL,
];

/// Whether `event` is written by the engine itself.
pub fn is_engine_event(event: &str) -> bool {
    ENGINE_EVENTS.contains(&event)
}

/// The command that writes `event`, when `event` is one only the engine may
/// write; `None` for every type `sahjhan event` can record.
///
/// The current state, the config seal and an attestation are read straight out
/// of these rows, so a caller who could append one would hold what the row
/// stands for: a state no gate let it into, or a reseal with no proof. No
/// events.toml declares them, so `restricted` cannot be what covers them.
///
/// The other two engine events are not here because their commands are the
/// caller's to run, so writing the row by hand gains nothing. That is not true
/// of `set_member_complete` for a set a transition completes, which only the
/// config can say: see `ProtocolConfig::completion_command`.
pub fn engine_record_writer(event: &str) -> Option<&'static str> {
    match event {
        GENESIS => Some("sahjhan init"),
        STATE_TRANSITION | GATE_ATTESTATION => Some("sahjhan transition <command>"),
        CONFIG_RESEAL => Some("sahjhan reseal"),
        _ => None,
    }
}

/// Wrapper for the full events.toml file.
#[derive(Debug, Deserialize)]
pub struct EventsFile {
    pub events: HashMap<String, EventConfig>,
}

/// A single event definition.
#[derive(Debug, Deserialize, Clone)]
pub struct EventConfig {
    pub description: String,
    #[serde(default)]
    pub restricted: Option<bool>,
    /// Who can record this event. Optional; absent means the engine only knows
    /// about producers it can infer (transition `emits`, hook `auto_record`).
    /// Consumed by `lint` checks L1 and L2 — see [`ProducerConfig`].
    #[serde(default)]
    pub producers: Vec<ProducerConfig>,
    /// How strong this event's evidence is, as a level from the consumer's
    /// `[attestation] levels` ordering. Opaque to the engine: lint check L7 only
    /// compares it against what a transition or gate requires.
    #[serde(default)]
    pub attestation: Option<String>,
    pub fields: Vec<EventFieldConfig>,
}

/// A declared producer of an event.
///
/// ```toml
/// [[events.context_reset.producers]]
/// id = "hook:session-start"
/// available_in_states = ["awaiting_clear"]
/// ```
///
/// `id` is opaque: the engine never interprets it, it only reports it. The
/// declaration is what makes "can anything actually record this event, and
/// could it have run before the gate that needs it?" decidable at rest.
/// Verifying that the declared producer is the *real* one — that the hook is
/// registered, that its script is hash-pinned — stays with the consumer.
#[derive(Debug, Deserialize, Clone)]
pub struct ProducerConfig {
    pub id: String,
    /// States in which this producer can run. Absent means unconstrained; the
    /// engine then makes no temporal claim about it (L2 stays silent).
    #[serde(default)]
    pub available_in_states: Option<Vec<String>>,
}

/// One field within an event.
///
/// Every entry here is a slot a writer fills. Provenance deliberately is *not*
/// one: "which write path recorded this" is the engine's record of the append,
/// so it lives on the ledger entry beside `seq` and `ts` and is queryable as
/// `recorded_by`, rather than as a field nobody may write (#50).
///
/// `pattern`, `values` and `set` each constrain the value a writer supplies,
/// and a value must pass every one the field declares.
///
/// `deny_unknown_fields`: a key this struct cannot act on is a load error, not
/// an inert line. Before `set` existed, `set = "perspective"` parsed clean and
/// validated nothing, which is the outcome a misspelling of any key here would
/// otherwise still get.
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct EventFieldConfig {
    pub name: String,
    #[serde(rename = "type")]
    pub field_type: String,
    pub pattern: Option<String>,
    pub values: Option<Vec<String>>,
    /// A declared `[sets.<name>]` whose `values` this field's value must be one
    /// of — one list for every event that carries the field, rather than a
    /// `values` copy in each (holtz#ho-j0j2a5k).
    pub set: Option<String>,
    #[serde(default)]
    pub optional: bool,
}
