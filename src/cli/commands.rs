// src/cli/commands.rs
//
// Shared types, exit codes, and helper functions used by all command modules.
//
// ## Index
// - [exit-codes] EXIT_SUCCESS, EXIT_GATE_FAILED, etc. — process exit codes
// - [ledger-targeting] LedgerTargeting — global --ledger / --ledger-path flags
// - [load-config] load_config() — load and validate protocol config
// - [resolve-config-dir] resolve_config_dir() — resolve config path relative to cwd
// - [resolve-data-dir] resolve_data_dir() — resolve data path relative to project root
// - [resolve-project-root] resolve_project_root() — anchor for system-owned paths
// - [ledger-path] ledger_path() — canonical ledger file path
// - [manifest-path] manifest_path() — canonical manifest file path
// - [open-ledger] open_ledger() — open ledger from data_dir
// - [seal-refusal] seal_refusal() — config-off-its-seal error, naming reseal or restoring the files; every refusing command uses it
// - [reseal-command] reseal_command() — the `sahjhan reseal` that reaches the ledger the flags picked
// - [lock-manifest] lock_manifest() — exclusive manifest lock on data_dir, for a writer
// - [lock-manifest-shared] lock_manifest_shared() — shared manifest lock, for a reader
// - [load-manifest] load_manifest() — load the manifest the held lock covers
// - [save-manifest] save_manifest() — save it, which only an exclusive holder can
// - [track-ledger] track_ledger_in_manifest() — seal the ledger an append grew, when it is managed
// - [ledger-source] LedgerSource — which rule of the resolution order picked the ledger; `label()` for status
// - [resolved-ledger] ResolvedLedger — path, mode, registry name and source of the targeted ledger; `display_name()` for status
// - [resolve-ledger] resolve_ledger_from_targeting() — resolve the targeted ledger from flags, marker, registry; the one derivation
// - [open-targeted] open_targeted_ledger() — open the targeted ledger, returning its resolution beside it
// - [render-engine-for] render_engine_for() — the render engine for a resolved ledger, its registry name included; every render site uses it
// - [registry-path] registry_path_from_config() — registry path from config
// - [resolve-registry] resolve_registry_path() — resolve registry entry path
// - [guard-event-only] guard_event_only() — block stateful ops on event-only ledgers
// - [build-state-params] build_state_params() — build state params for gate context
// - [compute-registry-path] compute_registry_path() — compute registry-storable path for a ledger file
// - [active-ledger-path] active_ledger_path() — canonical active-ledger marker file path
// - [read-active-ledger] read_active_ledger() — read active ledger name from marker file
// - [write-active-ledger] write_active_ledger() — write active ledger name to marker file
// - [remove-active-ledger] remove_active_ledger() — remove active-ledger marker file
// - [status-cache-path] status_cache_path() — canonical status cache file path
// - [write-status-cache] write_status_cache() — write protocol state cache to data_dir

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::config::ProtocolConfig;
use crate::ledger::chain::Ledger;
use crate::ledger::registry::{LedgerMode, LedgerRegistry};
use crate::manifest::lock::{ManifestGuard, ManifestLock, ManifestReadLock};
use crate::manifest::tracker::Manifest;
use crate::render::engine::RenderEngine;

// ---------------------------------------------------------------------------
// Exit codes (E18)
// ---------------------------------------------------------------------------

// [exit-codes]
pub const EXIT_SUCCESS: i32 = 0;
pub const EXIT_GATE_FAILED: i32 = 1;
pub const EXIT_INTEGRITY_ERROR: i32 = 2;
pub const EXIT_CONFIG_ERROR: i32 = 3;
pub const EXIT_USAGE_ERROR: i32 = 4;

// ---------------------------------------------------------------------------
// Ledger targeting (Task 14)
// ---------------------------------------------------------------------------

// [ledger-targeting]
/// Captures global --ledger / --ledger-path flags for ledger resolution.
pub struct LedgerTargeting {
    pub ledger_name: Option<String>,
    pub ledger_path: Option<String>,
}

// ---------------------------------------------------------------------------
// Helper: load config with validation
// ---------------------------------------------------------------------------

// [load-config]
pub(crate) fn load_config(config_dir: &Path) -> Result<ProtocolConfig, (i32, String)> {
    let config = ProtocolConfig::load(config_dir)
        .map_err(|e| (EXIT_CONFIG_ERROR, format!("Configuration error: {}", e)))?;

    let errors = config.validate();
    if !errors.is_empty() {
        return Err((
            EXIT_CONFIG_ERROR,
            format!(
                "Configuration validation failed:\n{}",
                errors
                    .iter()
                    .map(|e| format!("  - {}", e))
                    .collect::<Vec<_>>()
                    .join("\n")
            ),
        ));
    }

    Ok(config)
}

// [resolve-config-dir]
/// Resolve config_dir relative to cwd.
pub(crate) fn resolve_config_dir(config_dir: &str) -> PathBuf {
    let p = PathBuf::from(config_dir);
    if p.is_absolute() {
        p
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(p)
    }
}

// [resolve-data-dir]
/// Resolve data_dir relative to the project root.
///
/// An absolute `data_dir` is used verbatim. A relative one (e.g.
/// `docs/holtz/.sahjhan`) is resolved by walking UP from the current
/// directory to the nearest ancestor that already contains it — so a `cd`
/// into a subdirectory does not break ledger access (holtz #70 item 4). When
/// no ancestor contains it (e.g. a fresh `init`), it falls back to the
/// cwd-relative path, preserving directory-creation semantics.
pub(crate) fn resolve_data_dir(data_dir: &str) -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    resolve_data_dir_from(data_dir, &cwd)
}

/// cwd-parameterized core of [`resolve_data_dir`] (pure, for tests).
pub(crate) fn resolve_data_dir_from(data_dir: &str, cwd: &Path) -> PathBuf {
    crate::paths::data_dir_from(data_dir, cwd)
}

// [resolve-project-root]
/// Resolve the project root — the anchor manifest keys and gate commands use.
///
/// The walk-up in [`resolve_data_dir`] already finds this directory; naming it
/// is what stops a second derivation from drifting off it (holtz #85).
pub(crate) fn resolve_project_root(data_dir: &str) -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    crate::paths::project_root_from(data_dir, &cwd)
}

// [ledger-path]
pub(crate) fn ledger_path(data_dir: &Path) -> PathBuf {
    data_dir.join("ledger.jsonl")
}

// [manifest-path]
pub(crate) fn manifest_path(data_dir: &Path) -> PathBuf {
    data_dir.join("manifest.json")
}

// [open-ledger]
pub(crate) fn open_ledger(data_dir: &Path, config_dir: &Path) -> Result<Ledger, (i32, String)> {
    let path = ledger_path(data_dir);
    let ledger = Ledger::open(&path)
        .map_err(|e| (EXIT_INTEGRITY_ERROR, format!("Cannot open ledger: {}", e)))?;
    // Named by path: this is the default ledger whatever the marker says.
    let targeting = LedgerTargeting {
        ledger_name: None,
        ledger_path: Some(path.display().to_string()),
    };
    ledger
        .verify_config_seal(config_dir)
        .map_err(|e| seal_refusal(e, &targeting))?;
    Ok(ledger)
}

// [seal-refusal]
/// The refusal for a config that no longer matches its seal, and the only two
/// ways past it. `reseal` is the one command that opens the ledger without
/// this check. `init` refuses whenever a ledger exists, and `reset` opens the
/// ledger through this check, so neither is offered. Every command that
/// refuses on a broken seal answers with this, including `ledger checkpoint`,
/// which opens its ledger itself. `targeting` is what picks the refused ledger.
pub(crate) fn seal_refusal(
    e: crate::ledger::entry::LedgerError,
    targeting: &LedgerTargeting,
) -> (i32, String) {
    (
        EXIT_INTEGRITY_ERROR,
        format!(
            "{}\n\nRun '{}' with a valid session key to update the seal,\nor restore the files above to their sealed contents.",
            e,
            reseal_command(targeting)
        ),
    )
}

// [reseal-command]
/// The `reseal` that reaches the ledger `targeting` picks. Every ledger has a
/// seal of its own and `reseal` updates one, so a hint that left the flag off
/// would reseal the active ledger and leave the refused one refused.
pub(crate) fn reseal_command(targeting: &LedgerTargeting) -> String {
    match (&targeting.ledger_path, &targeting.ledger_name) {
        (Some(path), _) => format!("sahjhan reseal --ledger-path {}", path),
        (None, Some(name)) => format!("sahjhan reseal --ledger {}", name),
        (None, None) => "sahjhan reseal".to_string(),
    }
}

// [lock-manifest]
/// Take the exclusive manifest lock for `data_dir`, for a writer.
///
/// Held from the manifest load to the last save, and across everything those
/// seal: the ledger append, and every render the append triggers. Never across
/// a gate or emit command, or a daemon round trip — a gate may run `sahjhan
/// event` itself, which would wait on its own parent (holtz#ho-0mvwg8q).
pub(crate) fn lock_manifest(data_dir: &Path) -> Result<ManifestLock, (i32, String)> {
    ManifestLock::exclusive(data_dir)
        .map_err(|e| (EXIT_INTEGRITY_ERROR, format!("Cannot lock manifest: {}", e)))
}

// [lock-manifest-shared]
/// Take a shared manifest lock for `data_dir`, for a reader. Readers do not
/// block each other; each waits only for a writer to reach its last save.
pub(crate) fn lock_manifest_shared(data_dir: &Path) -> Result<ManifestReadLock, (i32, String)> {
    ManifestReadLock::shared(data_dir)
        .map_err(|e| (EXIT_INTEGRITY_ERROR, format!("Cannot lock manifest: {}", e)))
}

// [load-manifest]
/// Load the manifest of the data dir `lock` holds.
///
/// Taking the lock rather than a path is what makes "loaded outside the lock"
/// unrepresentable. A writer that loaded before another sealed would save the
/// old hashes back over that seal.
pub(crate) fn load_manifest(lock: &impl ManifestGuard) -> Result<Manifest, (i32, String)> {
    Manifest::load(&manifest_path(lock.data_dir()))
        .map_err(|e| (EXIT_INTEGRITY_ERROR, format!("Cannot load manifest: {}", e)))
}

// [save-manifest]
/// Save the manifest of the data dir `lock` holds exclusively.
pub(crate) fn save_manifest(
    manifest: &mut Manifest,
    lock: &ManifestLock,
) -> Result<(), (i32, String)> {
    manifest
        .save(&manifest_path(lock.data_dir()))
        .map_err(|e| (EXIT_INTEGRITY_ERROR, format!("Cannot save manifest: {}", e)))
}

// [track-ledger]
/// Seal the ledger an append grew: `ledger`, whichever one it is — the
/// default, a named or active one, or a file `--ledger-path` named.
///
/// The hash chain catches a rewritten entry but not a ledger truncated by its
/// last entries, which still chains. The manifest catches that, for every
/// ledger it seals. A ledger outside every managed path is not the manifest's
/// to seal and stays untracked; tracking it would fail every append with E13.
///
/// The key is spelled against the project root — never the process cwd — so
/// the ledger has one spelling regardless of which directory the command was
/// run from (holtz #85). A registered ledger's path is absolute; a
/// `--ledger-path` is as typed, relative to the cwd and free to climb with
/// `..`. `project_relative` spells either against the root and applies `..`
/// lexically, since a key that keeps one is never managed.
pub(crate) fn track_ledger_in_manifest(
    manifest: &mut Manifest,
    ledger: &Ledger,
    config: &ProtocolConfig,
) -> Result<(), (i32, String)> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let root = resolve_project_root(&config.paths.data_dir);
    let key = crate::paths::project_relative(ledger.path(), &cwd, &root);
    if key.is_absolute() {
        return Ok(());
    }
    let key = key.to_string_lossy().replace('\\', "/");
    if !crate::paths::is_managed(&key, &manifest.managed_paths) {
        return Ok(());
    }
    manifest
        .track(
            &key,
            &root.join(&key),
            "ledger_append",
            ledger.entries().last().unwrap().seq,
        )
        .map_err(|e| (EXIT_INTEGRITY_ERROR, format!("Cannot track ledger: {}", e)))
}

// ---------------------------------------------------------------------------
// Ledger resolution (Task 14)
// ---------------------------------------------------------------------------

// [ledger-source]
/// Which rule of the resolution order picked a command's ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedgerSource {
    /// `--ledger-path <file>`
    LedgerPathFlag,
    /// `--ledger <name>`
    LedgerFlag,
    /// The active-ledger marker in `data_dir`
    ActiveMarker,
    /// The registry's first entry (the one `init` registers as `default`)
    RegistryDefault,
    /// `data_dir/ledger.jsonl`, with no registry to name it
    DataDirDefault,
}

impl LedgerSource {
    /// How `status` describes the rule.
    pub fn label(self) -> &'static str {
        match self {
            LedgerSource::LedgerPathFlag => "explicit --ledger-path flag",
            LedgerSource::LedgerFlag => "explicit --ledger flag",
            LedgerSource::ActiveMarker => "active-ledger marker",
            LedgerSource::RegistryDefault | LedgerSource::DataDirDefault => {
                "no active-ledger marker"
            }
        }
    }
}

// [resolved-ledger]
/// The ledger a command's targeting resolved to, and what it goes by.
///
/// Only `[resolve-ledger]` builds one, so everything that has to name the
/// targeted ledger — a render's `template_instance_id`, `status`'s ledger
/// line — reads the resolution that opened it rather than re-deriving it from
/// the flags. A render that read `--ledger` alone never learned which ledger
/// the active-ledger marker had picked (holtz#ho-whmfx2g).
#[derive(Clone, Debug)]
pub struct ResolvedLedger {
    pub path: PathBuf,
    pub mode: Option<LedgerMode>,
    /// The registry entry's name, when a registry entry picked the ledger:
    /// `--ledger`, the marker, or the registry's default. `None` for
    /// `--ledger-path` and for a bare `data_dir/ledger.jsonl`.
    pub name: Option<String>,
    pub source: LedgerSource,
}

impl ResolvedLedger {
    /// The name `status` shows: the registry name, else the path the flag
    /// gave, else `default`.
    pub fn display_name(&self) -> String {
        match (&self.name, self.source) {
            (Some(name), _) => name.clone(),
            (None, LedgerSource::LedgerPathFlag) => self.path.display().to_string(),
            (None, _) => "default".to_string(),
        }
    }
}

// [resolve-ledger]
/// Resolve the ledger a command targets, in this order:
///
/// 1. `--ledger-path <file>`, used directly.
/// 2. `--ledger <name>`, from the registry; an unknown name is an error.
/// 3. The active-ledger marker, when it names a registered ledger. One that
///    does not is warned about and skipped.
/// 4. The registry's first entry; else `data_dir/ledger.jsonl`.
pub(crate) fn resolve_ledger_from_targeting(
    config: &ProtocolConfig,
    targeting: &LedgerTargeting,
) -> Result<ResolvedLedger, (i32, String)> {
    // 1. Direct path
    if let Some(ref lp) = targeting.ledger_path {
        return Ok(ResolvedLedger {
            path: PathBuf::from(lp),
            mode: None,
            name: None,
            source: LedgerSource::LedgerPathFlag,
        });
    }

    // 2. Named ledger from registry
    if let Some(ref name) = targeting.ledger_name {
        let reg_path = registry_path_from_config(config);
        let registry = LedgerRegistry::new(&reg_path).map_err(|e| {
            (
                EXIT_CONFIG_ERROR,
                format!("Cannot load ledger registry: {}", e),
            )
        })?;
        let entry = registry.resolve(Some(name)).map_err(|e| {
            (
                EXIT_CONFIG_ERROR,
                format!("Ledger resolution failed: {}", e),
            )
        })?;
        return Ok(ResolvedLedger {
            path: resolve_registry_path(&entry.path, config),
            mode: Some(entry.mode.clone()),
            name: Some(entry.name.clone()),
            source: LedgerSource::LedgerFlag,
        });
    }

    // 3. Active-ledger marker
    let data_dir = resolve_data_dir(&config.paths.data_dir);
    if let Some(active_name) = read_active_ledger(&data_dir) {
        let reg_path = registry_path_from_config(config);
        if let Ok(registry) = LedgerRegistry::new(&reg_path) {
            if let Ok(entry) = registry.resolve(Some(&active_name)) {
                return Ok(ResolvedLedger {
                    path: resolve_registry_path(&entry.path, config),
                    mode: Some(entry.mode.clone()),
                    name: Some(entry.name.clone()),
                    source: LedgerSource::ActiveMarker,
                });
            }
        }
        // Marker names an unregistered ledger — warn and fall through to default
        eprintln!(
            "warning: active-ledger '{}' is not registered in ledgers.toml; falling back to default",
            active_name
        );
    }

    // 4. Default: try registry first, else fall back to data_dir/ledger.jsonl
    let reg_path = registry_path_from_config(config);
    if reg_path.exists() {
        if let Ok(registry) = LedgerRegistry::new(&reg_path) {
            if let Ok(entry) = registry.resolve(None) {
                return Ok(ResolvedLedger {
                    path: resolve_registry_path(&entry.path, config),
                    mode: Some(entry.mode.clone()),
                    name: Some(entry.name.clone()),
                    source: LedgerSource::RegistryDefault,
                });
            }
        }
    }

    // Fall back to default ledger path
    Ok(ResolvedLedger {
        path: ledger_path(&data_dir),
        mode: None,
        name: None,
        source: LedgerSource::DataDirDefault,
    })
}

// [open-targeted]
/// Open the ledger a command targets, refusing one whose config is off its
/// seal. Returns the resolution alongside it, for whatever has to name it.
pub(crate) fn open_targeted_ledger(
    config: &ProtocolConfig,
    targeting: &LedgerTargeting,
    config_dir: &Path,
) -> Result<(Ledger, ResolvedLedger), (i32, String)> {
    let target = resolve_ledger_from_targeting(config, targeting)?;
    let ledger = Ledger::open(&target.path)
        .map_err(|e| (EXIT_INTEGRITY_ERROR, format!("Cannot open ledger: {}", e)))?;
    ledger
        .verify_config_seal(config_dir)
        .map_err(|e| seal_refusal(e, targeting))?;
    Ok((ledger, target))
}

// [render-engine-for]
/// The render engine for the ledger `target` resolved to: the registry wired
/// in, and the entry's name, so `template_instance_id` and `template_name`
/// reach the templates whichever rule picked the ledger. Every render site
/// builds its engine here, so none can name the ledger from the flags alone
/// (holtz#ho-whmfx2g).
pub(crate) fn render_engine_for(
    config: &ProtocolConfig,
    config_dir: &Path,
    target: &ResolvedLedger,
) -> Result<RenderEngine, String> {
    let mut engine =
        RenderEngine::new(config, config_dir)?.with_registry(registry_path_from_config(config));
    if let Some(ref name) = target.name {
        engine = engine.with_active_ledger_name(name.clone());
    }
    Ok(engine)
}

// [registry-path]
/// Compute the registry path relative to the config's data_dir.
pub(crate) fn registry_path_from_config(config: &ProtocolConfig) -> PathBuf {
    let data_dir = resolve_data_dir(&config.paths.data_dir);
    data_dir.join("ledgers.toml")
}

// [resolve-registry]
/// Resolve a registry entry path (relative to data_dir) to an absolute path.
pub(crate) fn resolve_registry_path(entry_path: &str, config: &ProtocolConfig) -> PathBuf {
    let p = PathBuf::from(entry_path);
    if p.is_absolute() {
        p
    } else {
        let data_dir = resolve_data_dir(&config.paths.data_dir);
        data_dir.join(p)
    }
}

// [guard-event-only]
/// Guard: check if a ledger mode is event-only and block stateful operations.
pub(crate) fn guard_event_only(
    mode: &Option<LedgerMode>,
    operation: &str,
) -> Result<(), (i32, String)> {
    if let Some(LedgerMode::EventOnly) = mode {
        Err((
            EXIT_CONFIG_ERROR,
            format!(
                "Cannot {} on an event-only ledger. This ledger has no state machine.",
                operation
            ),
        ))
    } else {
        Ok(())
    }
}

// [build-state-params]
/// Build state_params for a target state (mirrors StateMachine::build_state_params).
///
/// Supports `StateParam.source`:
/// - `"values"` (default): comma-joined set values
/// - `"current"`: first incomplete member of the set (requires ledger scan)
/// - `"last_completed"`: most recently completed member (requires ledger scan)
pub(crate) fn build_state_params(
    config: &ProtocolConfig,
    state_name: &str,
    ledger: &crate::ledger::chain::Ledger,
) -> HashMap<String, String> {
    let mut params = HashMap::new();
    if let Some(state_config) = config.states.get(state_name) {
        if let Some(state_params) = &state_config.params {
            for param in state_params {
                let source = param.source.as_deref().unwrap_or("values");
                match source {
                    "current" => {
                        if let Some(set_config) = config.sets.get(&param.set) {
                            let completed = completed_members_for_set(ledger, &param.set);
                            if let Some(current) =
                                set_config.values.iter().find(|v| !completed.contains(v))
                            {
                                params.insert(param.name.clone(), current.clone());
                            }
                        }
                    }
                    "last_completed" => {
                        let completed = completed_members_for_set(ledger, &param.set);
                        if let Some(last) = completed.last() {
                            params.insert(param.name.clone(), last.clone());
                        }
                    }
                    _ => {
                        if let Some(set_config) = config.sets.get(&param.set) {
                            params.insert(param.name.clone(), set_config.values.join(","));
                        }
                    }
                }
            }
        }
    }
    params
}

/// Scan ledger for completed members of a set.
fn completed_members_for_set(ledger: &crate::ledger::chain::Ledger, set_name: &str) -> Vec<String> {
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

// [compute-registry-path]
/// Compute the path to store in the registry for a ledger file.
///
/// If `file` is under `data_dir`, returns the relative sub-path so that
/// `resolve_registry_path` (which joins relative paths with `data_dir`) will
/// round-trip correctly. Otherwise returns the absolute path.
pub(crate) fn compute_registry_path(file: &Path, data_dir: &Path) -> String {
    match file.strip_prefix(data_dir) {
        Ok(rel) => rel.to_string_lossy().to_string(),
        Err(_) => file.to_string_lossy().to_string(),
    }
}

// ---------------------------------------------------------------------------
// Active-ledger marker (#25)
// ---------------------------------------------------------------------------

// [active-ledger-path]
/// Canonical path to the active-ledger marker file within data_dir.
pub(crate) fn active_ledger_path(data_dir: &Path) -> PathBuf {
    data_dir.join("active-ledger")
}

// [read-active-ledger]
/// Read the active ledger name from the marker file. Returns None if absent or empty.
pub(crate) fn read_active_ledger(data_dir: &Path) -> Option<String> {
    let path = active_ledger_path(data_dir);
    match std::fs::read_to_string(&path) {
        Ok(content) => {
            let trimmed = content.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        }
        Err(_) => None,
    }
}

// [write-active-ledger]
/// Write the active ledger name to the marker file.
pub(crate) fn write_active_ledger(data_dir: &Path, name: &str) -> Result<(), String> {
    let path = active_ledger_path(data_dir);
    std::fs::write(&path, format!("{}\n", name))
        .map_err(|e| format!("cannot write active-ledger marker: {}", e))
}

// [remove-active-ledger]
/// Remove the active-ledger marker file. Returns true if it existed.
pub(crate) fn remove_active_ledger(data_dir: &Path) -> bool {
    let path = active_ledger_path(data_dir);
    std::fs::remove_file(&path).is_ok()
}

// [status-cache-path]
/// Canonical path to the status cache file within data_dir.
pub(crate) fn status_cache_path(data_dir: &Path) -> PathBuf {
    data_dir.join("status-cache.json")
}

// [write-status-cache]
/// Write a lightweight state cache to data_dir for fast hook lookups.
///
/// The cache contains the current protocol state plus directory paths,
/// allowing downstream hooks to read state without re-deriving from the ledger.
pub(crate) fn write_status_cache(
    data_dir: &Path,
    config: &ProtocolConfig,
    config_dir: &Path,
    current_state: &str,
) {
    let cache = serde_json::json!({
        "protocol_name": config.protocol.name,
        "protocol_version": config.protocol.version,
        "current_state": current_state,
        "data_dir": data_dir.canonicalize().unwrap_or_else(|_| data_dir.to_path_buf()),
        "config_dir": config_dir.canonicalize().unwrap_or_else(|_| config_dir.to_path_buf()),
        "last_updated": chrono::Utc::now().to_rfc3339(),
    });
    let cache_path = status_cache_path(data_dir);
    if let Err(e) = std::fs::write(
        &cache_path,
        serde_json::to_string_pretty(&cache).unwrap_or_default(),
    ) {
        eprintln!("warning: cannot write status cache: {}", e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_compute_registry_path_under_data_dir() {
        let data_dir = PathBuf::from("/project/.sahjhan");
        let file = PathBuf::from("/project/.sahjhan/runs/25/ledger.jsonl");
        let result = compute_registry_path(&file, &data_dir);
        assert_eq!(result, "runs/25/ledger.jsonl");
    }

    #[test]
    fn test_compute_registry_path_outside_data_dir() {
        let data_dir = PathBuf::from("/project/.sahjhan");
        let file = PathBuf::from("/project/docs/runs/25/ledger.jsonl");
        let result = compute_registry_path(&file, &data_dir);
        assert_eq!(result, "/project/docs/runs/25/ledger.jsonl");
    }

    #[test]
    fn test_compute_registry_path_absolute_preserved() {
        let data_dir = PathBuf::from("/project/.sahjhan");
        let file = PathBuf::from("/tmp/ledger.jsonl");
        let result = compute_registry_path(&file, &data_dir);
        assert_eq!(result, "/tmp/ledger.jsonl");
    }

    // holtz #70 item 4: cwd-relative ledger resolution must walk up to the
    // project root so a `cd` into a subdir doesn't break ledger access.

    #[test]
    fn test_resolve_data_dir_absolute_passthrough() {
        let cwd = PathBuf::from("/somewhere/deep");
        let got = resolve_data_dir_from("/abs/data", &cwd);
        assert_eq!(got, PathBuf::from("/abs/data"));
    }

    #[test]
    fn test_resolve_data_dir_found_at_cwd() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("docs/holtz/.sahjhan");
        std::fs::create_dir_all(&data).unwrap();
        // canonicalize both sides: macOS /tmp -> /private/tmp symlink.
        let got = resolve_data_dir_from("docs/holtz/.sahjhan", root.path());
        assert_eq!(got.canonicalize().unwrap(), data.canonicalize().unwrap());
    }

    #[test]
    fn test_resolve_data_dir_walks_up_from_subdir() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("docs/holtz/.sahjhan");
        std::fs::create_dir_all(&data).unwrap();
        let subdir = root.path().join("src/deep/nested");
        std::fs::create_dir_all(&subdir).unwrap();
        // From a subdir, the relative data_dir must resolve to the root's.
        let got = resolve_data_dir_from("docs/holtz/.sahjhan", &subdir);
        assert_eq!(got.canonicalize().unwrap(), data.canonicalize().unwrap());
    }

    #[test]
    fn test_resolve_data_dir_falls_back_to_cwd_when_absent() {
        // Fresh init: nothing exists up the tree — resolve cwd-relative so the
        // caller can create it here.
        let root = tempfile::tempdir().unwrap();
        let cwd = root.path().join("proj");
        std::fs::create_dir_all(&cwd).unwrap();
        let got = resolve_data_dir_from("docs/holtz/.sahjhan", &cwd);
        assert_eq!(got, cwd.join("docs/holtz/.sahjhan"));
    }
}
