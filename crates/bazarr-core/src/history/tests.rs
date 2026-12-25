use super::*;
use crate::Error;
use crate::models::{EpisodeId, MovieId};
use crate::pagination::Paging;
use crate::test_support::*;
use serde_json::json;
use std::assert_matches;

#[test]
fn history_time_frame_display_matches_every_wire_value() {
    use super::HistoryTimeFrame;

    for value in [
        HistoryTimeFrame::Week,
        HistoryTimeFrame::Month,
        HistoryTimeFrame::Trimester,
        HistoryTimeFrame::Year,
    ] {
        assert_eq!(value.to_string(), value.as_str());
    }
}

#[test]
fn history_action_serializes_every_code_as_code_and_label() {
    for (code, label) in [
        (0, "Delete"),
        (1, "Download"),
        (2, "Manual"),
        (3, "Upgrade"),
        (4, "Upload"),
        (5, "Sync"),
        (6, "Translated"),
        (99, "Unknown"),
        (-1, "Unknown"),
    ] {
        let action: HistoryAction = serde_json::from_value(json!(code)).unwrap();
        assert_eq!(
            serde_json::to_value(action).unwrap(),
            json!({ "code": code, "label": label })
        );
    }
    assert_eq!(HistoryAction::from_code(99), HistoryAction::Other(99));
}

#[test]
fn history_action_parses_each_label_case_insensitively() {
    for (label, code) in [
        ("delete", 0),
        ("download", 1),
        ("manual", 2),
        ("upgrade", 3),
        ("upload", 4),
        ("sync", 5),
        ("translated", 6),
    ] {
        assert_eq!(label.parse::<HistoryAction>().unwrap().code(), code);
        let action = HistoryAction::from_code(code);
        assert_eq!(action.label().parse::<HistoryAction>().unwrap(), action);
    }
    assert_eq!(
        "download".parse::<HistoryAction>().unwrap(),
        HistoryAction::Download
    );
    assert_eq!(
        "Download".parse::<HistoryAction>().unwrap(),
        HistoryAction::Download
    );
}

#[test]
fn history_action_rejects_an_unknown_label() {
    let err = "nope".parse::<HistoryAction>().unwrap_err();
    assert_matches!(
        err,
        Error::InvalidInput {
            field: "action",
            ..
        }
    );
    assert_eq!(
        err.to_string(),
        "invalid action: unknown action label 'nope' (expected one of: delete, download, manual, \
         upgrade, upload, sync, translated)"
    );
    // `Unknown` is an output-only label, never a filter.
    "unknown".parse::<HistoryAction>().unwrap_err();
}

#[test]
fn decodes_episode_history_and_action_labels() {
    let page = decode(
        &build::episodes_history(Paging::default(), None),
        "episodes_history_page",
    );
    assert_eq!(page.total, 137);
    let row = &page.data[0];
    assert_eq!(row.action, Some(HistoryAction::Download));
    assert_eq!(row.series_title.as_deref(), Some("Breaking Bad"));
    assert_eq!(row.sonarr_episode_id, Some(EpisodeId::new(42).unwrap()));
    assert_eq!(row.score.as_deref(), Some("98.5%"));
    assert_eq!(
        row.matches.as_deref(),
        Some(&["season".to_owned(), "episode".to_owned()][..])
    );
    assert_eq!(row.upgradable, Some(true));
    assert_eq!(row.language.as_ref().unwrap().code2.as_deref(), Some("en"));

    let unknown = decode(
        &build::episodes_history(Paging::default(), None),
        "episodes_history_unknown_action",
    );
    assert_eq!(unknown.data[0].action, Some(HistoryAction::Other(99)));

    let null = decode(
        &build::episodes_history(Paging::default(), None),
        "episodes_history_null_action",
    );
    assert_eq!(null.data[0].action, None);
}

#[test]
fn decodes_movie_history() {
    let page = decode(
        &build::movies_history(Paging::default(), None),
        "movies_history_page",
    );
    assert_eq!(page.total, 3);
    let row = &page.data[0];
    assert_eq!(row.action, Some(HistoryAction::Upload));
    assert_eq!(row.radarr_id, Some(MovieId::new(7).unwrap()));
    assert_eq!(row.title.as_deref(), Some("Inception"));
}

#[test]
fn decodes_history_stats_as_a_bare_object() {
    let stats = decode(
        &build::history_stats(&HistoryStatsOptions::default()),
        "history_stats",
    );
    assert_eq!(stats.series.as_deref().map(<[_]>::len), Some(2));
    assert_eq!(
        stats.series.as_deref().unwrap()[0].date.as_deref(),
        Some("2026-07-01")
    );
    assert_eq!(stats.series.as_deref().unwrap()[0].count, Some(3));
    assert_eq!(stats.movies.as_deref().unwrap()[0].count, Some(1));
}
