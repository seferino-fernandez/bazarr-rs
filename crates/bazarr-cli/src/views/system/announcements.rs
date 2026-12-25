//! The views of `system announcements`.

use bazarr_catalog::NoArgs;
use bazarr_catalog::ops::system;
use bazarr_core::models::{Announcement, AsSent};

use crate::output::Outcome;
use crate::output::{self, ListView};
use crate::views::{View, receipt_views};

const ANNOUNCEMENT_HEADERS: [&str; 5] = ["When", "Dismissible", "Text", "Link", "Hash"];

const ANNOUNCEMENT_VIEW: ListView<[AsSent<Announcement>], 5> = ListView {
    headers: ANNOUNCEMENT_HEADERS,
    rows: announcement_rows,
    empty: "No announcements.",
};

impl View for system::ListSystemAnnouncements {
    fn outcome(output: Vec<AsSent<Announcement>>, _params: &NoArgs) -> Outcome {
        Outcome::list(&ANNOUNCEMENT_VIEW, output, |items| items)
    }
}

receipt_views!(system::DismissSystemAnnouncement);

fn announcement_rows(announcements: &[AsSent<Announcement>]) -> Vec<[String; 5]> {
    announcements
        .iter()
        .map(|a| {
            [
                output::cell(a.timestamp.as_ref()),
                output::bool_label(a.dismissible).to_string(),
                output::cell(a.text.as_ref()),
                output::cell(a.link.as_ref()),
                output::cell(a.hash.as_ref()),
            ]
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::test_support::sent;

    fn announcements() -> Vec<AsSent<Announcement>> {
        sent(&[
            Announcement {
                text: Some("Bazarr v1.6.2 is out.".to_string()),
                link: Some("https://www.bazarr.media/".to_string()),
                dismissible: Some(true),
                enabled: Some(true),
                timestamp: Some("2 days ago".to_string()),
                hash: Some(
                    "79fa36b4da826cdfa5c6ac4645d7f30bee2a421202212f6386b2262b75ee843f".to_string(),
                ),
            },
            Announcement {
                text: Some("Python 3.8 support ends soon.".to_string()),
                link: Some(String::new()),
                dismissible: Some(false),
                enabled: Some(true),
                timestamp: Some("a month ago".to_string()),
                hash: Some(
                    "b5b48c39cf396db0ebb565fbcfd36c7336058051698b0dbbbf1b1c9687fc8889".to_string(),
                ),
            },
        ])
    }

    #[test]
    fn list_rows_keep_empty_and_absent_fields_as_empty_cells() {
        assert_eq!(
            announcement_rows(&announcements()),
            vec![
                [
                    "2 days ago",
                    "Yes",
                    "Bazarr v1.6.2 is out.",
                    "https://www.bazarr.media/",
                    "79fa36b4da826cdfa5c6ac4645d7f30bee2a421202212f6386b2262b75ee843f",
                ],
                [
                    "a month ago",
                    "No",
                    "Python 3.8 support ends soon.",
                    "",
                    "b5b48c39cf396db0ebb565fbcfd36c7336058051698b0dbbbf1b1c9687fc8889",
                ],
            ]
        );
    }
}
