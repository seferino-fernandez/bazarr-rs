//! The shared shape of a CLI list view and its paging footer helper.

use bazarr_core::models::{Page, Paging};

use super::paging_footer;

/// A list view: its column headers, the pure row shaping from its model to
/// table/CSV cells, and the message table mode prints when there are no rows.
///
/// `M` is the model the rows are shaped from, usually a slice of records
/// (`[Series]`). The shared column count `N` makes a row with a different
/// number of cells than headers a compile error.
pub(crate) struct ListView<M: ?Sized, const N: usize> {
    /// Column headers, shared by table and CSV output.
    pub headers: [&'static str; N],
    /// Shapes the model into rows of cells, one cell per header.
    pub rows: fn(&M) -> Vec<[String; N]>,
    /// Table-mode output when the model shapes no rows.
    pub empty: &'static str,
}

/// The paging footer for a paged list: shown only when the page has a `total`
/// (core leaves it unset when an id filter made Bazarr ignore paging) and has
/// rows. `paging` is the request the page answers.
pub(crate) fn page_footer<T>(page: &Page<T>, paging: Paging) -> Option<String> {
    page.total
        .filter(|_| !page.data.is_empty())
        .map(|total| paging_footer(paging, total))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Outcome, OutputFormat, emit};
    use crate::test_support::plain;

    fn render(
        format: OutputFormat,
        view: &'static ListView<[String], 2>,
        items: &[String],
        footer: Option<&str>,
    ) -> String {
        let mut out = Vec::new();
        let outcome = Outcome::list(
            view,
            items.to_vec(),
            |items| items,
            footer.map(str::to_owned),
        );
        emit(&outcome, plain(format), &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    const NAMES: ListView<[String], 2> = ListView {
        headers: ["Name", "Length"],
        rows: |names| {
            names
                .iter()
                .map(|n| [n.clone(), n.len().to_string()])
                .collect()
        },
        empty: "No names.",
    };

    fn names() -> Vec<String> {
        vec!["Ann".to_string(), "Bo, Jr".to_string()]
    }

    #[test]
    fn renders_json_from_the_model_not_the_rows() {
        assert_eq!(
            render(OutputFormat::Json, &NAMES, &names(), None),
            "[\n  \"Ann\",\n  \"Bo, Jr\"\n]\n"
        );
        assert_eq!(render(OutputFormat::Json, &NAMES, &[], None), "[]\n");
    }

    #[test]
    fn renders_csv_with_header_row() {
        assert_eq!(
            render(OutputFormat::Csv, &NAMES, &names(), None),
            "Name,Length\nAnn,3\n\"Bo, Jr\",6\n"
        );
        assert_eq!(
            render(OutputFormat::Csv, &NAMES, &[], None),
            "Name,Length\n"
        );
    }

    #[test]
    fn renders_table_or_the_empty_message() {
        assert_eq!(
            render(OutputFormat::Table, &NAMES, &names(), None),
            concat!(
                "+--------+--------+\n",
                "| Name   | Length |\n",
                "+=================+\n",
                "| Ann    | 3      |\n",
                "|--------+--------|\n",
                "| Bo, Jr | 6      |\n",
                "+--------+--------+\n",
            )
        );
        assert_eq!(
            render(OutputFormat::Table, &NAMES, &[], None),
            "No names.\n"
        );
    }

    #[test]
    fn footer_follows_the_table_and_only_in_table_mode() {
        let footer = Some("Page 1 of 5 (9 records)");
        let table = render(OutputFormat::Table, &NAMES, &names(), None);
        assert_eq!(
            render(OutputFormat::Table, &NAMES, &names(), footer),
            format!("{table}Page 1 of 5 (9 records)\n")
        );
        assert_eq!(
            render(OutputFormat::Csv, &NAMES, &names(), footer),
            render(OutputFormat::Csv, &NAMES, &names(), None)
        );
        assert_eq!(
            render(OutputFormat::Json, &NAMES, &names(), footer),
            render(OutputFormat::Json, &NAMES, &names(), None)
        );
    }

    #[test]
    fn page_footer_needs_a_total_and_rows() {
        let page = Page {
            data: vec![1, 2],
            total: Some(9),
        };
        let third = Paging {
            start: Some(4),
            length: Some(2),
        };
        assert_eq!(
            page_footer(&page, third).as_deref(),
            Some("Page 3 of 5 (9 records)")
        );
        let unpaged = Page {
            data: vec![1, 2],
            total: None,
        };
        assert_eq!(page_footer(&unpaged, third), None);
        let empty: Page<i32> = Page {
            data: Vec::new(),
            total: Some(9),
        };
        assert_eq!(page_footer(&empty, third), None);
    }
}
