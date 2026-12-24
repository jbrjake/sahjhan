// src/ledger/import.rs
//
// Import bare JSONL events into a hash-chained ledger.
//
// ## Index
// - [import-jsonl]           import_jsonl()  — wrap bare JSONL in hash-chained ledger, or leave no file
// - [append-rows]            append_rows()   — one ledger entry per JSONL line

use std::collections::BTreeMap;
use std::io::BufRead;
use std::path::Path;

use super::chain::Ledger;
use super::entry::LedgerError;

// [import-jsonl]
/// Import bare JSONL events from `reader` into a new ledger at `output_path`.
///
/// Each input line must be a JSON object with at minimum a `"type"` key.
/// Optional keys:
/// - `"fields"` — a JSON object whose values are all strings.
/// - `"ts"` — an RFC 3339 timestamp string; preserved verbatim if present.
///
/// Blank lines are silently skipped. The output ledger starts with a genesis
/// entry followed by one entry per imported event, each recorded as
/// `import:<source>`. It carries no config seal: the rows were written under
/// rules this engine never saw, so there is no config to hold them to.
///
/// A line that cannot be imported fails the whole import, which takes back the
/// file it started: the retry needs the path.
pub fn import_jsonl(
    reader: &mut dyn BufRead,
    output_path: &Path,
    protocol_name: &str,
    protocol_version: &str,
    source: &str,
) -> Result<(), LedgerError> {
    // Every imported row is marked as imported, naming where it came from.
    // Import validates nothing and knows nothing about the original writer, so
    // the honest claim is "this arrived from outside" — not a provenance the
    // engine observed (#50).
    let recorder = crate::provenance::Recorder::Import(source.to_string());
    let mut ledger = Ledger::init(output_path, protocol_name, protocol_version)?;

    // `init` refuses a file that is already there, so this one is ours.
    let appended = append_rows(reader, &mut ledger, &recorder);
    if appended.is_err() {
        let _ = std::fs::remove_file(output_path);
    }
    appended
}

// [append-rows]
/// Append one entry per JSONL line of `reader`, stopping at the first line
/// that is not an event.
fn append_rows(
    reader: &mut dyn BufRead,
    ledger: &mut Ledger,
    recorder: &crate::provenance::Recorder,
) -> Result<(), LedgerError> {
    let mut line_buf = String::new();
    loop {
        line_buf.clear();
        let bytes_read = reader.read_line(&mut line_buf).map_err(LedgerError::Io)?;

        // EOF
        if bytes_read == 0 {
            break;
        }

        let trimmed = line_buf.trim();

        // Skip blank lines
        if trimmed.is_empty() {
            continue;
        }

        // Parse as a generic JSON object
        let obj: serde_json::Value = serde_json::from_str(trimmed)
            .map_err(|e| LedgerError::ParseError(format!("import line parse error: {e}")))?;

        // Extract event type (required)
        let event_type = obj.get("type").and_then(|v| v.as_str()).ok_or_else(|| {
            LedgerError::ParseError("import line missing required \"type\" field".to_string())
        })?;

        // Extract fields (optional — default to empty map)
        let fields: BTreeMap<String, String> = match obj.get("fields") {
            Some(serde_json::Value::Object(map)) => map
                .iter()
                .map(|(k, v)| {
                    let s = match v {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    (k.clone(), s)
                })
                .collect(),
            Some(_) => {
                return Err(LedgerError::ParseError(
                    "import line \"fields\" must be a JSON object".to_string(),
                ))
            }
            None => BTreeMap::new(),
        };

        // Extract optional timestamp
        let ts_opt = obj.get("ts").and_then(|v| v.as_str()).map(String::from);

        match ts_opt {
            Some(ts) => ledger.append_with_ts(event_type, fields, ts, recorder)?,
            None => ledger.append(event_type, fields, recorder)?,
        }
    }

    Ok(())
}
