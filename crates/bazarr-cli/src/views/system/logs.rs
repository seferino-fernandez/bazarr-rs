//! The views of `system logs`.

use bazarr_catalog::NoArgs;
use bazarr_catalog::ops::system;
use bazarr_core::models::SystemLogEntry;

use crate::output::Outcome;
use crate::output::{self, ListView};
use crate::views::{View, receipt_views};

const LOG_HEADERS: [&str; 3] = ["Timestamp", "Type", "Message"];

const LOG_VIEW: ListView<[SystemLogEntry], 3> = ListView {
    headers: LOG_HEADERS,
    rows: log_rows,
    empty: "No log entries.",
};

impl View for system::ListSystemLogs {
    fn outcome(output: Vec<SystemLogEntry>, _params: &NoArgs) -> Outcome {
        Outcome::list(&LOG_VIEW, output, |items| items, None)
    }
}

receipt_views!(system::ClearSystemLogs => |_params: &NoArgs| "clear the Bazarr log".to_owned());

/// Table/CSV rows: timestamp, level, and message. The `exception` trace is
/// elided from the table (kept scannable) and shown only in `--output json`.
fn log_rows(entries: &[SystemLogEntry]) -> Vec<[String; 3]> {
    entries
        .iter()
        .map(|e| {
            [
                output::cell(e.timestamp.as_ref()),
                output::cell(e.kind.as_ref()),
                output::cell(e.message.as_ref()),
            ]
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn log_entries() -> Vec<SystemLogEntry> {
        vec![SystemLogEntry {
            timestamp: Some("2026-07-12 10:00:00".to_string()),
            kind: Some("INFO".to_string()),
            message: Some(String::new()),
            exception: None,
        }]
    }

    #[test]
    fn log_rows_elide_exception() {
        let entries = vec![SystemLogEntry {
            timestamp: Some("2026-07-12 10:00:00".to_string()),
            kind: Some("ERROR".to_string()),
            message: Some("Boom".to_string()),
            exception: Some("Traceback".to_string()),
        }];
        let rows = log_rows(&entries);
        assert_eq!(rows[0], ["2026-07-12 10:00:00", "ERROR", "Boom"]);
        assert_eq!(rows[0].len(), 3);
    }

    #[test]
    fn every_format_renders_from_redacted_data() {
        use crate::output::{OutputFormat, Presentation, Redactor, TableWidth, emit};
        use bazarr_core::{BazarrClient, Config, SecretString};

        let client = BazarrClient::from_config(&Config {
            api_key: Some(SecretString::from("live-key-5e1f")),
            ..Config::default()
        })
        .unwrap();
        let entries = vec![SystemLogEntry {
            timestamp: Some("t".to_string()),
            kind: Some("ERROR".to_string()),
            message: Some("GET /api?apikey=abc used live-key-5e1f".to_string()),
            exception: Some("password=hunter2".to_string()),
        }];
        let outcome = Outcome::list(&LOG_VIEW, entries, |items| items, None);
        let render = |format| {
            let mut out = Vec::new();
            let presentation = Presentation {
                redactor: Redactor::new(Some(&client)),
                format,
                width: TableWidth::Fixed(200),
                color: false,
            };
            emit(&outcome, presentation, &mut out).unwrap();
            String::from_utf8(out).unwrap()
        };
        assert_eq!(
            render(OutputFormat::Json),
            concat!(
                "[\n",
                "  {\n",
                "    \"exception\": \"password=********\",\n",
                "    \"message\": \"GET /api?apikey=******** used ********\",\n",
                "    \"timestamp\": \"t\",\n",
                "    \"type\": \"ERROR\"\n",
                "  }\n",
                "]\n",
            )
        );
        assert_eq!(
            render(OutputFormat::Csv),
            "Timestamp,Type,Message\nt,ERROR,GET /api?apikey=******** used ********\n"
        );
        let table = render(OutputFormat::Table);
        assert!(
            table.contains("| GET /api?apikey=******** used ******** |"),
            "{table}"
        );
        assert!(
            !table.contains("abc") && !table.contains("live-key"),
            "{table}"
        );
    }

    #[test]
    fn list_rows_keep_empty_and_absent_fields_as_empty_cells() {
        assert_eq!(
            log_rows(&log_entries()),
            vec![["2026-07-12 10:00:00", "INFO", ""]]
        );
    }
}
