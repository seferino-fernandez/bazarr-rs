//! The view of `languages list`.

use bazarr_catalog::ops::system::{self, ListLanguagesParams};
use bazarr_core::models::{AsSent, Language};

use super::View;
use crate::output::Outcome;
use crate::output::{self, ListView};

/// Column headers, shared by table and CSV output.
const HEADERS: [&str; 4] = ["Name", "Code2", "Code3", "Enabled"];

const VIEW: ListView<[AsSent<Language>], 4> = ListView {
    headers: HEADERS,
    rows,
    empty: "No languages configured.",
};

impl View for system::ListLanguages {
    fn outcome(output: Vec<AsSent<Language>>, _params: &ListLanguagesParams) -> Outcome {
        Outcome::list(&VIEW, output, |items| items)
    }
}

fn rows(languages: &[AsSent<Language>]) -> Vec<[String; 4]> {
    languages
        .iter()
        .map(|l| {
            [
                output::cell(l.name.as_ref()),
                output::cell(l.code2.as_ref()),
                output::cell(l.code3.as_ref()),
                output::bool_label(l.enabled).to_string(),
            ]
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::test_support::{plain, sent};

    use crate::output::{OutputFormat, emit};

    fn languages() -> Vec<AsSent<Language>> {
        sent(&[
            Language {
                name: Some("English".to_string()),
                code2: Some("en".to_string()),
                code3: Some("eng".to_string()),
                enabled: Some(true),
            },
            Language::default(),
        ])
    }

    fn render(format: OutputFormat, languages: &[AsSent<Language>]) -> String {
        let mut out = Vec::new();
        let outcome = Outcome::list(&VIEW, languages.to_vec(), |items| items);
        emit(&outcome, plain(format), &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn renders_every_format_exactly() {
        let languages = &languages()[..1];
        assert_eq!(
            render(OutputFormat::Json, languages),
            concat!(
                "[\n",
                "  {\n",
                "    \"name\": \"English\",\n",
                "    \"code2\": \"en\",\n",
                "    \"code3\": \"eng\",\n",
                "    \"enabled\": true\n",
                "  }\n",
                "]\n",
            )
        );
        assert_eq!(
            render(OutputFormat::Csv, languages),
            "Name,Code2,Code3,Enabled\nEnglish,en,eng,Yes\n"
        );
        assert_eq!(
            render(OutputFormat::Table, languages),
            concat!(
                "+---------+-------+-------+---------+\n",
                "| Name    | Code2 | Code3 | Enabled |\n",
                "+===================================+\n",
                "| English | en    | eng   | Yes     |\n",
                "+---------+-------+-------+---------+\n",
            )
        );
    }

    #[test]
    fn renders_every_format_exactly_when_empty() {
        assert_eq!(render(OutputFormat::Json, &[]), "[]\n");
        assert_eq!(render(OutputFormat::Csv, &[]), "Name,Code2,Code3,Enabled\n");
        assert_eq!(
            render(OutputFormat::Table, &[]),
            "No languages configured.\n"
        );
    }

    #[test]
    fn rows_leave_absent_fields_empty() {
        assert_eq!(
            rows(&languages()),
            vec![["English", "en", "eng", "Yes"], ["", "", "", ""]]
        );
    }
}
