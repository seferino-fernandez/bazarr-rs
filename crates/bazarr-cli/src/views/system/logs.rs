//! The views of `system logs`.

use bazarr_catalog::NoArgs;
use bazarr_catalog::ops::system::{self, ListLogsParams};
use bazarr_core::models::{AsSent, Page, SystemLogEntry};

use crate::output::Outcome;
use crate::output::{self, ListView};
use crate::views::{View, receipt_views};

const LOG_HEADERS: [&str; 3] = ["Timestamp", "Type", "Message"];

const LOG_VIEW: ListView<[AsSent<SystemLogEntry>], 3> = ListView {
    headers: LOG_HEADERS,
    rows: log_rows,
    empty: "No log entries.",
};

impl View for system::ListSystemLogs {
    fn outcome(output: Page<AsSent<SystemLogEntry>>, _params: &ListLogsParams) -> Outcome {
        Outcome::list(&LOG_VIEW, output.data, |items| items)
    }
}

receipt_views!(system::ClearSystemLogs => |_params: &NoArgs| "clear the Bazarr log".to_owned());

/// Table/CSV rows: timestamp, level, and message. The `exception` trace is
/// elided from the table (kept scannable) and shown only in `--output json`.
fn log_rows(entries: &[AsSent<SystemLogEntry>]) -> Vec<[String; 3]> {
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
    use crate::test_support::sent;

    fn log_entries() -> Vec<AsSent<SystemLogEntry>> {
        sent(&[SystemLogEntry {
            timestamp: Some("2026-07-12 10:00:00".to_string()),
            kind: Some("INFO".to_string()),
            message: Some(String::new()),
            exception: None,
        }])
    }

    #[test]
    fn log_rows_elide_exception() {
        let entries: Vec<AsSent<SystemLogEntry>> = sent(&[SystemLogEntry {
            timestamp: Some("2026-07-12 10:00:00".to_string()),
            kind: Some("ERROR".to_string()),
            message: Some("Boom".to_string()),
            exception: Some("Traceback".to_string()),
        }]);
        let rows = log_rows(&entries);
        assert_eq!(rows[0], ["2026-07-12 10:00:00", "ERROR", "Boom"]);
        assert_eq!(rows[0].len(), 3);
    }

    #[test]
    fn every_format_shows_the_message_as_bazarr_sent_it() {
        use crate::output::{OutputFormat, emit};
        use crate::test_support::plain;

        let entries: Vec<AsSent<SystemLogEntry>> = sent(&[SystemLogEntry {
            timestamp: Some("t".to_string()),
            kind: Some("ERROR".to_string()),
            message: Some("Secret: /media/tv/Secret/Season 01".to_string()),
            exception: Some("password: swordfish".to_string()),
        }]);
        let outcome = Outcome::list(&LOG_VIEW, entries, |items| items);
        let render = |format| {
            let mut out = Vec::new();
            emit(&outcome, plain(format), &mut out).unwrap();
            String::from_utf8(out).unwrap()
        };
        assert_eq!(
            render(OutputFormat::Json),
            concat!(
                "[\n",
                "  {\n",
                "    \"timestamp\": \"t\",\n",
                "    \"type\": \"ERROR\",\n",
                "    \"message\": \"Secret: /media/tv/Secret/Season 01\",\n",
                "    \"exception\": \"password: swordfish\"\n",
                "  }\n",
                "]\n",
            )
        );
        assert_eq!(
            render(OutputFormat::Csv),
            "Timestamp,Type,Message\nt,ERROR,Secret: /media/tv/Secret/Season 01\n"
        );
        let table = render(OutputFormat::Table);
        assert!(
            table.contains("| Secret: /media/tv/Secret/Season 01 |"),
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
