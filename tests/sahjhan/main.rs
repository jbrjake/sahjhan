// tests/sahjhan/main.rs
//
// The one integration-test target. Cargo builds every `.rs` directly under
// `tests/` into a binary of its own, and on macOS each new binary's first exec
// stalls while Gatekeeper validates it, so the suite is one target with each
// topic a module. A new topic is a file here and a `mod` line below, never a
// file directly under `tests/`.
//
// Every module runs in this one process. A test that changes process-global
// state (the cwd, an environment variable) races every other module's tests,
// not only its own file's: drive the built binary with `.current_dir()` /
// `.env()` instead, as the CLI tests here do.

mod active_ledger_tests;
mod auth_tests;
mod batch_tests;
mod chain_integrity_tests;
mod checkpoint_tests;
mod concurrent_append_tests;
mod config_integrity_tests;
mod config_tests;
mod daemon_auth_tests;
mod daemon_enforcement_tests;
mod daemon_fuse_tests;
mod daemon_platform_tests;
mod daemon_protocol_tests;
mod daemon_record_event_tests;
mod daemon_signing_tests;
mod daemon_vault_e2e_tests;
mod daemon_vault_tests;
mod gate_tests;
mod hook_eval_tests;
mod hook_generation_tests;
mod horizons1_tests;
mod import_tests;
mod integration_tests;
mod json_output_tests;
mod ledger_tests;
mod lint_tests;
mod manifest_tests;
mod mermaid_tests;
mod paths_tests;
mod query_tests;
mod registry_tests;
mod render_filter_tests;
mod set_completion_tests;
mod state_machine_tests;
mod template_security_tests;
mod template_tests;
mod vault_policy_tests;
