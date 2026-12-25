use super::*;
use crate::Error;
use crate::models::ProviderSubtitle;
use crate::models::{MovieId, SeriesId};
use crate::pagination::Paging;
use crate::test_support::*;
use std::assert_matches;

#[test]
fn blacklist_selector_accepts_all() {
    assert_eq!(
        BlacklistSelector::from_parts(true, None, None).unwrap(),
        BlacklistSelector::All
    );
}

#[test]
fn blacklist_selector_accepts_a_complete_entry() {
    assert_eq!(
        BlacklistSelector::from_parts(false, Some("prov".into()), Some("id".into())).unwrap(),
        BlacklistSelector::Entry(ProviderSubtitle {
            provider: "prov".into(),
            subs_id: "id".into()
        })
    );
}

#[test]
fn blacklist_selector_rejects_none() {
    let err = BlacklistSelector::from_parts(false, None, None).unwrap_err();
    assert_matches!(
        err,
        Error::InvalidInput {
            field: "selector",
            ..
        }
    );
    assert_eq!(
        err.to_string(),
        "invalid selector: specify either all, or both a provider and a subtitle id"
    );
}

#[test]
fn blacklist_selector_rejects_all_with_any_part_of_an_entry() {
    for (provider, subs_id) in [
        (Some("prov"), Some("id")),
        (Some("prov"), None),
        (None, Some("id")),
    ] {
        let err =
            BlacklistSelector::from_parts(true, provider.map(Into::into), subs_id.map(Into::into))
                .unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid selector: specify either all, or both a provider and a subtitle id",
            "{provider:?} {subs_id:?}"
        );
    }
}

#[test]
fn blacklist_selector_rejects_partial() {
    BlacklistSelector::from_parts(false, Some("prov".into()), None).unwrap_err();
    BlacklistSelector::from_parts(false, None, Some("id".into())).unwrap_err();
}

#[test]
fn decodes_blacklists_with_nested_language() {
    let episode_rows = decode(
        &build::episodes_blacklist(Paging::default()),
        "episodes_blacklist",
    );
    assert_eq!(episode_rows.len(), 1);
    assert_eq!(
        episode_rows[0].series_title.as_deref(),
        Some("Breaking Bad")
    );
    assert_eq!(
        episode_rows[0].sonarr_series_id,
        Some(SeriesId::new(1).unwrap())
    );
    assert_eq!(episode_rows[0].subs_id.as_deref(), Some("abc"));
    assert_eq!(
        episode_rows[0].language.as_ref().unwrap().code2.as_deref(),
        Some("en")
    );

    let movie_rows = decode(
        &build::movies_blacklist(Paging::default()),
        "movies_blacklist",
    );
    assert_eq!(movie_rows[0].radarr_id, Some(MovieId::new(7).unwrap()));
    assert_eq!(movie_rows[0].title.as_deref(), Some("Inception"));
    assert_eq!(movie_rows[0].language.as_ref().unwrap().forced, Some(true));
}
