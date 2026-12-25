//! The views of `system backups`.

use bazarr_catalog::NoArgs;
use bazarr_catalog::ops::system::{self, BackupFilenameParams};
use bazarr_core::models::{AsSent, Backup};

use crate::output::Outcome;
use crate::output::{self, ListView};
use crate::views::{View, receipt_views};

const BACKUP_HEADERS: [&str; 3] = ["Filename", "Date", "Size"];

const BACKUP_VIEW: ListView<[AsSent<Backup>], 3> = ListView {
    headers: BACKUP_HEADERS,
    rows: backup_rows,
    empty: "No backups.",
};

impl View for system::ListSystemBackups {
    fn outcome(output: Vec<AsSent<Backup>>, _params: &NoArgs) -> Outcome {
        Outcome::list(&BACKUP_VIEW, output, |items| items)
    }
}

receipt_views!(
    system::CreateSystemBackup,
    system::DeleteSystemBackup => |params: &BackupFilenameParams| format!("delete backup {}", params.filename),
);

fn backup_rows(backups: &[AsSent<Backup>]) -> Vec<[String; 3]> {
    backups
        .iter()
        .map(|b| {
            [
                output::cell(b.filename.as_ref()),
                output::cell(b.date.as_ref()),
                output::cell(b.size.as_ref()),
            ]
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::test_support::sent;

    fn backups() -> Vec<AsSent<Backup>> {
        sent(&[
            Backup {
                kind: Some("backup".to_string()),
                filename: Some("bazarr_backup_v1.6.2.2026.10.20.zip".to_string()),
                size: Some("12.3 MB".to_string()),
                date: Some("Oct 20 2026".to_string()),
            },
            Backup {
                kind: Some("backup".to_string()),
                filename: Some("bazarr_backup_v1.6.2.2026.10.18.zip".to_string()),
                size: Some(String::new()),
                date: Some(String::new()),
            },
        ])
    }

    #[test]
    fn list_rows_keep_empty_and_absent_fields_as_empty_cells() {
        assert_eq!(
            backup_rows(&backups()),
            vec![
                [
                    "bazarr_backup_v1.6.2.2026.10.20.zip",
                    "Oct 20 2026",
                    "12.3 MB"
                ],
                ["bazarr_backup_v1.6.2.2026.10.18.zip", "", ""],
            ]
        );
    }
}
