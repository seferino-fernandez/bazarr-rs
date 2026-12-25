//! The view of `profiles list`, and the description of clearing a profile.

use bazarr_catalog::NoArgs;
use bazarr_catalog::ops::library;
use bazarr_core::models::{AsSent, LanguageProfile};

use super::View;
use crate::output::Outcome;
use crate::output::{self, ListView};

/// Column headers, shared by table and CSV output.
const HEADERS: [&str; 6] = ["ID", "Name", "Cutoff", "Languages", "Must-Contain", "Tag"];

const VIEW: ListView<[AsSent<LanguageProfile>], 6> = ListView {
    headers: HEADERS,
    rows,
    empty: "No language profiles configured.",
};

impl View for library::ListLanguageProfiles {
    fn outcome(output: Vec<AsSent<LanguageProfile>>, _params: &NoArgs) -> Outcome {
        Outcome::list(&VIEW, output, |items| items)
    }
}

/// Returns the confirmation description for clearing the language profile of
/// `ids`, naming them after the `singular` or `plural` noun.
pub(super) fn clear_profile_description<I: std::fmt::Display>(
    singular: &str,
    plural: &str,
    ids: &[I],
) -> String {
    let noun = if ids.len() == 1 { singular } else { plural };
    let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
    format!("clear the language profile of {noun} {}", ids.join(", "))
}

fn rows(profiles: &[AsSent<LanguageProfile>]) -> Vec<[String; 6]> {
    profiles
        .iter()
        .map(|p| {
            let languages = p
                .items
                .iter()
                .flatten()
                .filter_map(|item| item.language.clone())
                .collect::<Vec<_>>()
                .join(", ");
            [
                p.profile_id.to_string(),
                output::cell(p.name.as_ref()),
                output::cell(p.cutoff.as_ref()),
                languages,
                p.must_contain.as_deref().unwrap_or_default().join(", "),
                output::cell(p.tag.as_ref()),
            ]
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use bazarr_core::models::ProfileItem;

    use super::*;
    use crate::test_support::{bare, sent};
    use serde_json::json;

    fn item(language: Option<&str>) -> ProfileItem {
        ProfileItem {
            language: language.map(str::to_string),
            ..ProfileItem::default()
        }
    }

    fn profiles() -> Vec<AsSent<LanguageProfile>> {
        sent(&[
            LanguageProfile {
                profile_id: bazarr_core::models::ProfileId::new(1).unwrap(),
                name: Some("Default".to_string()),
                cutoff: Some(2),
                items: Some(vec![item(Some("en")), item(None), item(Some("fr"))]),
                must_contain: Some(vec!["720p".to_string(), "x264".to_string()]),
                tag: Some("anime".to_string()),
                ..bare::<LanguageProfile>(json!({ "profileId": 1 }))
            },
            bare::<LanguageProfile>(json!({ "profileId": 1 })),
        ])
    }

    #[test]
    fn rows_skip_languageless_items_and_leave_absent_fields_empty() {
        assert_eq!(
            rows(&profiles()),
            vec![
                ["1", "Default", "2", "en, fr", "720p, x264", "anime"],
                ["1", "", "", "", "", ""],
            ]
        );
    }
}
