// src/render/engine.rs
//
// Tera template rendering engine — generates read-only markdown views from ledger state.
//
// ## Index
// - EventSummary             — event data for templates
// - MemberSummary            — set member status for templates
// - SetSummary               — set completion status for templates
// - filter_where_eq          — Tera filter: keep array items where attribute == value (dot-notation supported)
// - filter_unique_by         — Tera filter: deduplicate array by field, keeping last occurrence (dot-notation supported)
// - RenderEngine             — Tera-based renderer with config + templates + active_ledger_name
// - with_active_ledger_name  — the registry name of the ledger the command resolved
// - resolve_render_ledger    — a render's own ledger, by name or by template, with the entry name it opened
// - resolve_ledger_by_name   — literal registry lookup
// - resolve_ledger_by_template — template metadata lookup (active first, then most recent)
// - open_registry_entry      — shared helper to open ledger from registry entry; returns the entry's name beside it
// - [build-context]          build_context()        — build template vars from ledger + config; injects template_instance_id/template_name of the entry it renders
// - [render-triggered]       render_triggered()     — render on_transition / on_event
// - [dump-context]           dump_context()         — export render context as JSON

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;
use serde_json::json;
use tera::Tera;
use tera::Value;

use crate::config::renders::ON_EVENT;
use crate::config::ProtocolConfig;
use crate::ledger::chain::Ledger;
use crate::ledger::registry::LedgerRegistry;
use crate::manifest::tracker::{write_atomic, Manifest};

/// A single event formatted for template rendering.
#[derive(Debug, Clone, Serialize)]
pub struct EventSummary {
    pub seq: u64,
    pub event_type: String,
    pub timestamp: String,
    pub fields: HashMap<String, String>,
}

/// Status of a single set member for template rendering.
#[derive(Debug, Clone, Serialize)]
pub struct MemberSummary {
    pub name: String,
    pub done: bool,
}

/// Aggregated status of a set for template rendering.
#[derive(Debug, Clone, Serialize)]
pub struct SetSummary {
    pub completed: usize,
    pub total: usize,
    pub members: Vec<MemberSummary>,
}

// ---------------------------------------------------------------------------
// Custom Tera filters
// ---------------------------------------------------------------------------

/// Filter an array of objects, keeping only those where `attribute` equals `value`.
///
/// Usage: `{{ events | where_eq(attribute="event_type", value="finding") }}`
fn filter_where_eq(value: &Value, args: &HashMap<String, Value>) -> tera::Result<Value> {
    let arr = value
        .as_array()
        .ok_or_else(|| tera::Error::msg("where_eq: input must be an array"))?;

    let attribute = args
        .get("attribute")
        .and_then(|v| v.as_str())
        .ok_or_else(|| tera::Error::msg("where_eq: missing 'attribute' argument"))?;

    let target = args
        .get("value")
        .and_then(|v| v.as_str())
        .ok_or_else(|| tera::Error::msg("where_eq: missing 'value' argument"))?;

    let filtered: Vec<Value> = arr
        .iter()
        .filter(|item| {
            let resolved = attribute
                .split('.')
                .try_fold((*item).clone(), |acc, key| acc.get(key).cloned());
            resolved
                .and_then(|v| v.as_str().map(|s| s == target))
                .unwrap_or(false)
        })
        .cloned()
        .collect();

    Ok(Value::Array(filtered))
}

/// Deduplicate an array of objects by a field, keeping the last occurrence.
///
/// Usage: `{{ events | unique_by(attribute="fields.id") }}`
fn filter_unique_by(value: &Value, args: &HashMap<String, Value>) -> tera::Result<Value> {
    let arr = value
        .as_array()
        .ok_or_else(|| tera::Error::msg("unique_by: input must be an array"))?;

    let attribute = args
        .get("attribute")
        .and_then(|v| v.as_str())
        .ok_or_else(|| tera::Error::msg("unique_by: missing 'attribute' argument"))?;

    // Walk forward, tracking last-seen index per key. Last occurrence wins.
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (i, item) in arr.iter().enumerate() {
        let key = attribute
            .split('.')
            .try_fold(item.clone(), |acc, k| acc.get(k).cloned())
            .map(|v| match v {
                Value::String(s) => s,
                other => other.to_string(),
            })
            .unwrap_or_default();
        seen.insert(key, i);
    }

    // Collect in original order, keeping only last-seen entries.
    let mut keep: Vec<usize> = seen.values().copied().collect();
    keep.sort_unstable();

    let result: Vec<Value> = keep.iter().map(|&i| arr[i].clone()).collect();

    Ok(Value::Array(result))
}

/// Template rendering engine powered by Tera.
pub struct RenderEngine {
    tera: Tera,
    config: ProtocolConfig,
    /// Path to `ledgers.toml`, used to resolve per-render ledger overrides.
    registry_path: Option<std::path::PathBuf>,
    /// Name of the active (targeted) ledger, used for template resolution.
    active_ledger_name: Option<String>,
}

impl RenderEngine {
    /// Create a new `RenderEngine` by loading templates from the config directory.
    ///
    /// Templates are resolved relative to `config_dir` (the directory containing
    /// protocol.toml, renders.toml, etc.).
    pub fn new(config: &ProtocolConfig, config_dir: &Path) -> Result<Self, String> {
        let mut tera = Tera::default();

        for render_cfg in &config.renders {
            let template_path = config_dir.join(&render_cfg.template);
            let template_src = std::fs::read_to_string(&template_path).map_err(|e| {
                format!("cannot read template '{}': {}", template_path.display(), e)
            })?;
            tera.add_raw_template(&render_cfg.template, &template_src)
                .map_err(|e| format!("cannot parse template '{}': {}", render_cfg.template, e))?;
        }

        tera.register_filter("where_eq", filter_where_eq);
        tera.register_filter("unique_by", filter_unique_by);

        Ok(RenderEngine {
            tera,
            config: config.clone(),
            registry_path: None,
            active_ledger_name: None,
        })
    }

    /// Set the path to `ledgers.toml` so per-render ledger overrides can be resolved.
    pub fn with_registry(mut self, registry_path: std::path::PathBuf) -> Self {
        self.registry_path = Some(registry_path);
        self
    }

    /// Set the name of the active (targeted) ledger for template resolution.
    pub fn with_active_ledger_name(mut self, name: String) -> Self {
        self.active_ledger_name = Some(name);
        self
    }

    // [project-root]
    /// The directory every manifest key this engine writes is spelled against.
    ///
    /// Derived from the config's own `data_dir`, not the process cwd — a render
    /// triggered from a subdirectory must key the file it writes exactly as a
    /// render from the project root would (holtz #85).
    fn project_root(&self) -> std::path::PathBuf {
        let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
        crate::paths::project_root_from(&self.config.paths.data_dir, &cwd)
    }

    /// Resolve the ledger for a render config, with the registry name it was
    /// opened under.
    ///
    /// If the render has a `ledger` field, attempt to load that ledger from the
    /// registry by name. If it has a `ledger_template` field, resolve via
    /// template metadata (active ledger first, then most recent match).
    /// Falls back to the default ledger (return `Ok(None)`) with a warning
    /// on stderr when resolution fails.
    fn resolve_render_ledger(
        &self,
        render_cfg: &crate::config::RenderConfig,
    ) -> Result<Option<(Ledger, String)>, String> {
        if let Some(ref ledger_name) = render_cfg.ledger {
            return self.resolve_ledger_by_name(ledger_name, &render_cfg.target);
        }
        if let Some(ref tmpl_name) = render_cfg.ledger_template {
            return self.resolve_ledger_by_template(tmpl_name, &render_cfg.target);
        }
        Ok(None)
    }

    /// Resolve a ledger by literal name from the registry.
    fn resolve_ledger_by_name(
        &self,
        ledger_name: &str,
        render_target: &str,
    ) -> Result<Option<(Ledger, String)>, String> {
        let reg_path = match self.registry_path.as_ref() {
            Some(p) => p,
            None => {
                eprintln!(
                    "  Render '{}': ledger '{}' requested but no registry configured; using default ledger",
                    render_target, ledger_name
                );
                return Ok(None);
            }
        };

        let registry = match LedgerRegistry::new(reg_path) {
            Ok(r) => r,
            Err(_) => {
                eprintln!(
                    "  Render '{}': cannot load registry; using default ledger for '{}'",
                    render_target, ledger_name
                );
                return Ok(None);
            }
        };

        let entry = match registry.resolve(Some(ledger_name)) {
            Ok(e) => e.clone(),
            Err(_) => {
                eprintln!(
                    "  Render '{}': ledger '{}' not found in registry; using default ledger",
                    render_target, ledger_name
                );
                return Ok(None);
            }
        };

        self.open_registry_entry(&entry, render_target)
    }

    /// Resolve a ledger by template metadata.
    ///
    /// First checks if the active (targeted) ledger's template matches; if so,
    /// uses that ledger. Otherwise falls back to the most recently created
    /// registry entry with the matching template.
    fn resolve_ledger_by_template(
        &self,
        tmpl_name: &str,
        render_target: &str,
    ) -> Result<Option<(Ledger, String)>, String> {
        let reg_path = match self.registry_path.as_ref() {
            Some(p) => p,
            None => {
                eprintln!(
                    "  Render '{}': ledger_template '{}' requested but no registry configured; using default ledger",
                    render_target, tmpl_name
                );
                return Ok(None);
            }
        };

        let registry = match LedgerRegistry::new(reg_path) {
            Ok(r) => r,
            Err(_) => {
                eprintln!(
                    "  Render '{}': cannot load registry; using default ledger",
                    render_target
                );
                return Ok(None);
            }
        };

        // First: check if the active ledger matches this template
        if let Some(ref active_name) = self.active_ledger_name {
            if let Ok(entry) = registry.resolve(Some(active_name)) {
                if entry.template.as_deref() == Some(tmpl_name) {
                    return self.open_registry_entry(entry, render_target);
                }
            }
        }

        // Fallback: most recently created ledger with this template
        let matches = registry.resolve_by_template(tmpl_name);
        if let Some(entry) = matches.last() {
            return self.open_registry_entry(entry, render_target);
        }

        eprintln!(
            "  Render '{}': no ledger found for template '{}'; using default ledger",
            render_target, tmpl_name
        );
        Ok(None)
    }

    /// Open a ledger from a registry entry, resolving relative paths against
    /// the registry file's parent directory.
    fn open_registry_entry(
        &self,
        entry: &crate::ledger::registry::LedgerRegistryEntry,
        render_target: &str,
    ) -> Result<Option<(Ledger, String)>, String> {
        let reg_path = self
            .registry_path
            .as_ref()
            .expect("open_registry_entry called without registry_path");

        let ledger_path = {
            let p = std::path::PathBuf::from(&entry.path);
            if p.is_absolute() {
                p
            } else {
                reg_path
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new("."))
                    .join(p)
            }
        };

        let ledger = match Ledger::open(&ledger_path) {
            Ok(l) => l,
            Err(_) => {
                eprintln!(
                    "  Render '{}': cannot open ledger '{}' at {}; using default ledger",
                    render_target,
                    entry.name,
                    ledger_path.display()
                );
                return Ok(None);
            }
        };

        Ok(Some((ledger, entry.name.clone())))
    }

    /// Render all configured templates and write them to `render_dir`.
    ///
    /// Each rendered file is tracked in the manifest with `ledger_seq`.
    /// Returns a list of target file paths that were rendered.
    pub fn render_all(
        &self,
        ledger: &Ledger,
        render_dir: &Path,
        manifest: &mut Manifest,
        ledger_seq: u64,
    ) -> Result<Vec<String>, String> {
        let default_ctx = self.build_context(ledger, self.active_ledger_name.as_deref())?;
        let mut rendered = Vec::new();

        for render_cfg in &self.config.renders {
            // Use per-render ledger override if specified, otherwise use default.
            let override_ledger = self.resolve_render_ledger(render_cfg)?;
            let ctx = if let Some((ref ol, ref name)) = override_ledger {
                self.build_context(ol, Some(name))?
            } else {
                default_ctx.clone()
            };

            let output = self
                .tera
                .render(&render_cfg.template, &ctx)
                .map_err(|e| format!("render error for '{}': {}", render_cfg.template, e))?;

            let target_path = render_dir.join(&render_cfg.target);

            // Ensure parent directory exists
            if let Some(parent) = target_path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("cannot create directory {}: {}", parent.display(), e))?;
            }

            write_atomic(&target_path, output.as_bytes()).map_err(|e| {
                format!(
                    "cannot write rendered file '{}': {}",
                    target_path.display(),
                    e
                )
            })?;

            // Track in manifest
            let rel = crate::paths::manifest_key(&target_path, &self.project_root());
            manifest
                .track(&rel, &target_path, "render", ledger_seq)
                .map_err(|e| format!("cannot track rendered file: {}", e))?;

            rendered.push(render_cfg.target.clone());
        }

        Ok(rendered)
    }

    // [render-triggered]
    /// Render only templates that match a specific trigger type.
    ///
    /// - `trigger` is one of `RENDER_TRIGGERS`.
    /// - For `ON_EVENT`, `event_type` is checked against the render config's
    ///   `event_types` list; an entry without one renders on every event.
    pub fn render_triggered(
        &self,
        trigger: &str,
        event_type: Option<&str>,
        ledger: &Ledger,
        render_dir: &Path,
        manifest: &mut Manifest,
        ledger_seq: u64,
    ) -> Result<Vec<String>, String> {
        // Built on the first render that matches, not up front: most events
        // render nothing, and every caller runs this holding the manifest lock.
        let mut default_ctx: Option<tera::Context> = None;
        let mut rendered = Vec::new();

        for render_cfg in &self.config.renders {
            if render_cfg.trigger != trigger {
                continue;
            }

            // For on_event triggers, check if the event type matches
            if trigger == ON_EVENT {
                if let Some(et) = event_type {
                    if let Some(allowed) = &render_cfg.event_types {
                        if !allowed.iter().any(|a| a == et) {
                            continue;
                        }
                    }
                } else {
                    // No event type provided but trigger requires it
                    continue;
                }
            }

            // Use per-render ledger override if specified, otherwise use default.
            let override_ledger = self.resolve_render_ledger(render_cfg)?;
            let ctx = if let Some((ref ol, ref name)) = override_ledger {
                self.build_context(ol, Some(name))?
            } else {
                match &default_ctx {
                    Some(ctx) => ctx.clone(),
                    None => default_ctx
                        .insert(self.build_context(ledger, self.active_ledger_name.as_deref())?)
                        .clone(),
                }
            };

            let output = self
                .tera
                .render(&render_cfg.template, &ctx)
                .map_err(|e| format!("render error for '{}': {}", render_cfg.template, e))?;

            let target_path = render_dir.join(&render_cfg.target);

            if let Some(parent) = target_path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("cannot create directory {}: {}", parent.display(), e))?;
            }

            write_atomic(&target_path, output.as_bytes()).map_err(|e| {
                format!(
                    "cannot write rendered file '{}': {}",
                    target_path.display(),
                    e
                )
            })?;

            let rel = crate::paths::manifest_key(&target_path, &self.project_root());
            manifest
                .track(&rel, &target_path, "render", ledger_seq)
                .map_err(|e| format!("cannot track rendered file: {}", e))?;

            rendered.push(render_cfg.target.clone());
        }

        Ok(rendered)
    }

    // [dump-context]
    /// Return the template render context as a JSON value.
    ///
    /// This is the complete set of variables available to Tera templates.
    /// Useful for template authors to discover what's available without
    /// trial-and-error.
    pub fn dump_context(&self, ledger: &Ledger) -> Result<serde_json::Value, String> {
        let ctx = self.build_context(ledger, self.active_ledger_name.as_deref())?;
        serde_json::to_value(ctx.into_json())
            .map_err(|e| format!("failed to serialize render context: {}", e))
    }

    // [build-context]
    /// Build the Tera context from ledger state and config.
    ///
    /// `entry_name` is the registry entry `ledger` was opened under: a render's
    /// own `ledger` / `ledger_template` entry when it has one, else the
    /// command's. Its `template_instance_id` and `template_name` go in the
    /// context, so the run a template names is the run whose events it shows.
    fn build_context(
        &self,
        ledger: &Ledger,
        entry_name: Option<&str>,
    ) -> Result<tera::Context, String> {
        let current_state = derive_current_state(&self.config, ledger);

        let state_label = self
            .config
            .states
            .get(&current_state)
            .map(|s| s.label.clone())
            .unwrap_or_else(|| current_state.clone());

        let mut ctx = tera::Context::new();

        ctx.insert(
            "protocol",
            &json!({
                "name": self.config.protocol.name,
                "version": self.config.protocol.version,
                "description": self.config.protocol.description,
            }),
        );

        ctx.insert(
            "state",
            &json!({
                "name": current_state,
                "label": state_label,
            }),
        );

        // Build events list
        let events: Vec<EventSummary> = ledger
            .entries()
            .iter()
            .map(|entry| EventSummary {
                seq: entry.seq,
                event_type: entry.event_type.clone(),
                timestamp: entry.ts.clone(),
                fields: entry
                    .fields
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            })
            .collect();
        ctx.insert("events", &events);

        // Build sets status
        let mut sets: HashMap<String, SetSummary> = HashMap::new();
        for (set_name, set_config) in &self.config.sets {
            let completed_members = completed_members_for_set(ledger, set_name);
            let members: Vec<MemberSummary> = set_config
                .values
                .iter()
                .map(|v| MemberSummary {
                    name: v.clone(),
                    done: completed_members.contains(v),
                })
                .collect();
            let completed = members.iter().filter(|m| m.done).count();

            sets.insert(
                set_name.clone(),
                SetSummary {
                    completed,
                    total: set_config.values.len(),
                    members,
                },
            );
        }
        ctx.insert("sets", &sets);

        ctx.insert("ledger_len", &ledger.len());

        let violations = ledger.events_of_type("protocol_violation").len();
        ctx.insert("violations", &violations);

        // The run this ledger belongs to, when a template made it
        if let (Some(name), Some(ref reg_path)) = (entry_name, &self.registry_path) {
            if let Ok(registry) = LedgerRegistry::new(reg_path) {
                if let Ok(entry) = registry.resolve(Some(name)) {
                    if let Some(ref id) = entry.instance_id {
                        ctx.insert("template_instance_id", id);
                    }
                    if let Some(ref tmpl) = entry.template {
                        ctx.insert("template_name", tmpl);
                    }
                }
            }
        }

        Ok(ctx)
    }
}

// ---------------------------------------------------------------------------
// Helpers — derive state and set status directly from ledger without
// requiring ownership (StateMachine::new takes Ledger by value).
// ---------------------------------------------------------------------------

/// Derive current state by scanning ledger for the most recent state_transition.
fn derive_current_state(config: &ProtocolConfig, ledger: &Ledger) -> String {
    let transitions = ledger.events_of_type(crate::config::events::STATE_TRANSITION);
    if let Some(last) = transitions.last() {
        if let Some(to) = last.fields.get("to") {
            return to.clone();
        }
    }
    config.initial_state().unwrap_or("idle").to_string()
}

/// Find all completed members for a given set by scanning set_member_complete events.
fn completed_members_for_set(ledger: &Ledger, set_name: &str) -> Vec<String> {
    let mut covered = Vec::new();
    for entry in ledger.events_of_type(crate::config::events::SET_MEMBER_COMPLETE) {
        let set_matches = entry
            .fields
            .get("set")
            .map(|v| v.as_str() == set_name)
            .unwrap_or(false);
        if set_matches {
            if let Some(member) = entry.fields.get("member") {
                if !covered.contains(member) {
                    covered.push(member.clone());
                }
            }
        }
    }
    covered
}
