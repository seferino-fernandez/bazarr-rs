//! The shared shape of a CLI list view.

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
    /// Table-mode output when the model shapes no rows and nothing narrowed
    /// the list.
    pub empty: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Outcome, OutputFormat, emit};
    use crate::test_support::plain;
    use bazarr_core::models::{Page, Paging};

    fn emitted(format: OutputFormat, outcome: &Outcome) -> String {
        let mut out = Vec::new();
        emit(outcome, plain(format), &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    fn render(format: OutputFormat, items: &[String]) -> String {
        emitted(
            format,
            &Outcome::list(&NAMES, items.to_vec(), |items| items),
        )
    }

    /// Renders `items` as the third page of two rows of a list of `total`.
    fn render_page(format: OutputFormat, items: &[String], total: u64, filtered: bool) -> String {
        let page = Page {
            data: items.to_vec(),
            total,
        };
        let outcome = Outcome::page(&NAMES, page, Paging::window(4, 2), filtered);
        emitted(format, &outcome)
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
            render(OutputFormat::Json, &names()),
            "[\n  \"Ann\",\n  \"Bo, Jr\"\n]\n"
        );
        assert_eq!(render(OutputFormat::Json, &[]), "[]\n");
    }

    #[test]
    fn renders_csv_with_header_row() {
        assert_eq!(
            render(OutputFormat::Csv, &names()),
            "Name,Length\nAnn,3\n\"Bo, Jr\",6\n"
        );
        assert_eq!(render(OutputFormat::Csv, &[]), "Name,Length\n");
    }

    #[test]
    fn renders_table_or_the_empty_message() {
        assert_eq!(
            render(OutputFormat::Table, &names()),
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
        assert_eq!(render(OutputFormat::Table, &[]), "No names.\n");
    }

    #[test]
    fn a_page_ends_with_its_footer_only_in_table_mode() {
        let table = render(OutputFormat::Table, &names());
        assert_eq!(
            render_page(OutputFormat::Table, &names(), 9, false),
            format!("{table}Page 3 of 5 (9 records)\n")
        );
        assert_eq!(
            render_page(OutputFormat::Csv, &names(), 9, false),
            render(OutputFormat::Csv, &names())
        );
        assert_eq!(
            render_page(OutputFormat::Json, &[], 9, false),
            "{\n  \"data\": [],\n  \"total\": 9\n}\n"
        );
    }

    #[test]
    fn a_page_without_rows_says_why() {
        for (total, filtered, message) in [
            (0, false, "No names.\n"),
            (0, true, "Nothing matches the filters.\n"),
            // A total that does not count the filters.
            (5, true, "Nothing matches the filters.\n"),
            (
                1,
                false,
                "Page 3 is past the end; the last page is 1 (1 record).\n",
            ),
            (
                4,
                true,
                "Page 3 is past the end; the last page is 2 (4 records).\n",
            ),
        ] {
            assert_eq!(
                render_page(OutputFormat::Table, &[], total, filtered),
                message,
                "total {total}, filtered {filtered}"
            );
        }
    }
}
