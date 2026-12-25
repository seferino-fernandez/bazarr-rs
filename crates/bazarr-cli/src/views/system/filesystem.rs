//! The view of `system filesystem browse`.

use bazarr_catalog::ops::system::{self, BrowseFilesystemParams};
use bazarr_core::models::{AsSent, DirectoryEntry};

use crate::output::Outcome;
use crate::output::{self, ListView};
use crate::views::View;

const DIRECTORY_HEADERS: [&str; 2] = ["Name", "Path"];

const DIRECTORY_VIEW: ListView<[AsSent<DirectoryEntry>], 2> = ListView {
    headers: DIRECTORY_HEADERS,
    rows: directory_rows,
    empty: "No directories. Bazarr also returns an empty list on any error (path missing or \
            unreadable, Sonarr or Radarr unreachable or misconfigured), so this may be an error.",
};

impl View for system::BrowseSystemFilesystem {
    fn outcome(output: Vec<AsSent<DirectoryEntry>>, _params: &BrowseFilesystemParams) -> Outcome {
        Outcome::list(&DIRECTORY_VIEW, output, |items| items)
    }
}

fn directory_rows(entries: &[AsSent<DirectoryEntry>]) -> Vec<[String; 2]> {
    entries
        .iter()
        .map(|e| [output::cell(e.name.as_ref()), output::cell(e.path.as_ref())])
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::output::OutputFormat;
    use crate::output::emit;
    use crate::test_support::{plain, sent};

    fn directories() -> Vec<AsSent<DirectoryEntry>> {
        sent(&[
            DirectoryEntry {
                name: Some("movies".to_string()),
                path: Some("/media/movies/".to_string()),
                children: Some(true),
            },
            DirectoryEntry {
                name: Some("tv".to_string()),
                path: Some("/media/tv/".to_string()),
                children: Some(true),
            },
        ])
    }

    #[test]
    fn directory_rows_show_name_and_path() {
        assert_eq!(
            directory_rows(&directories()),
            vec![["movies", "/media/movies/"], ["tv", "/media/tv/"],]
        );
    }

    #[test]
    fn empty_directory_table_warns_that_it_may_be_an_error_and_json_stays_plain() {
        let entries: Vec<AsSent<DirectoryEntry>> = Vec::new();

        let mut table = Vec::new();
        let outcome = Outcome::list(&DIRECTORY_VIEW, entries, |items| items);
        emit(&outcome, plain(OutputFormat::Table), &mut table).unwrap();
        let table = String::from_utf8(table).unwrap();
        assert!(
            table.contains(
                "No directories. Bazarr also returns an empty list on any error (path missing \
                 or unreadable, Sonarr or Radarr unreachable or misconfigured), so this may be \
                 an error."
            ),
            "{table}"
        );

        let mut json = Vec::new();
        emit(&outcome, plain(OutputFormat::Json), &mut json).unwrap();
        assert_eq!(String::from_utf8(json).unwrap(), "[]\n");
    }
}
