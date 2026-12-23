//! Write-command output tests run the CLI against an in-memory Bazarr
//! and check the typed core call and confirmation it prints.
//!
//! Under `--output json` a write command prints its receipt object, under
//! `csv` a header and one row, and under `table` a one-line card.
//!
//! The shared harness lives in `common`; see `tests/it/common.rs`.

use bazarr_core::models::{
    BlacklistAddOptions, BlacklistSelector, EpisodeId, MediaKind, MediaRef, MediaTarget, MovieId,
    ProfileId, ProviderSubtitle, SeriesId, SubtitleDeleteOptions, SubtitleFlags,
    SubtitleSyncOptions,
};
use bazarr_core::testing::{Canned, Recorded, request_of};

use crate::common::MemoryBazarr;
use serde_json::{Value, json};

/// Asserts the command succeeded and printed exactly the pretty-printed
/// `receipt` on stdout, then that the expected write request was recorded.
async fn assert_json_receipt(
    bazarr: &MemoryBazarr,
    expected: Recorded,
    args: &[&str],
    receipt: &Value,
) {
    bazarr.run("json", args).await.assert_receipt(receipt);
    assert_eq!(bazarr.single_request(), expected);
}

/// Asserts the command succeeded and printed exactly `line` on stdout, then
/// that the expected write request was recorded.
async fn assert_text_line(
    bazarr: &MemoryBazarr,
    expected: Recorded,
    format: &str,
    args: &[&str],
    line: &str,
) {
    bazarr.run(format, args).await.assert_line(line);
    assert_eq!(bazarr.single_request(), expected);
}

#[tokio::test(flavor = "multi_thread")]
async fn system_logs_clear_prints_json_ack() {
    let expected = request_of(async |c| c.logs().clear().await).await;
    let bazarr = MemoryBazarr::answering(&expected, Canned::no_content());
    assert_json_receipt(
        &bazarr,
        expected,
        &["system", "logs", "clear", "--yes"],
        &json!({"operation": "clear_system_logs", "count": 0, "queued": false}),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn series_set_profile_prints_json_ack() {
    let expected = request_of(async |c| {
        c.series()
            .set_profile(
                &const { [SeriesId::new(5).unwrap()] },
                Some(ProfileId::new(2).unwrap()),
            )
            .await
    })
    .await;
    let bazarr = MemoryBazarr::answering(&expected, Canned::no_content());
    assert_json_receipt(
        &bazarr,
        expected,
        &["series", "set-profile", "5", "--profile-id", "2"],
        &json!({"operation": "set_profile", "seriesIds": [5], "count": 1, "queued": false}),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_download_subtitles_prints_json_ack() {
    let expected = request_of(async |c| {
        c.subtitles()
            .download(
                MediaTarget::Episode {
                    series: SeriesId::new(5).unwrap(),
                    episode: EpisodeId::new(7).unwrap(),
                },
                "en",
                SubtitleFlags::default(),
            )
            .await
    })
    .await;
    let bazarr = MemoryBazarr::answering(&expected, Canned::no_content());
    assert_json_receipt(
        &bazarr,
        expected,
        &[
            "episodes",
            "subtitles",
            "download",
            "--series-id",
            "5",
            "7",
            "--language",
            "en",
        ],
        &json!({"operation": "download_subtitles", "episodeIds": [7], "count": 1, "queued": false}),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_delete_subtitles_prints_json_ack() {
    let expected = request_of(async |c| {
        c.subtitles()
            .delete(
                MediaTarget::Movie(MovieId::new(9).unwrap()),
                &SubtitleDeleteOptions {
                    language: "en".to_owned(),
                    flags: SubtitleFlags::default(),
                    path: "/movies/Film.en.srt".to_owned(),
                },
            )
            .await
    })
    .await;
    let bazarr = MemoryBazarr::answering(&expected, Canned::no_content());
    assert_json_receipt(
        &bazarr,
        expected,
        &[
            "movies",
            "subtitles",
            "delete",
            "--yes",
            "9",
            "--language",
            "en",
            "--path",
            "/movies/Film.en.srt",
        ],
        &json!({"operation": "delete_subtitles", "movieIds": [9], "count": 1, "queued": false}),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_sync_prints_json_ack() {
    let expected = request_of(async |c| {
        c.subtitles()
            .sync(
                MediaRef::Episode(EpisodeId::new(7).unwrap()),
                "en",
                "/tv/Show.S01E01.en.srt",
                &SubtitleSyncOptions::default(),
            )
            .await
    })
    .await;
    let bazarr = MemoryBazarr::answering(&expected, Canned::no_content());
    assert_json_receipt(
        &bazarr,
        expected,
        &[
            "subtitles",
            "sync",
            "--yes",
            "--type",
            "episode",
            "--id",
            "7",
            "--language",
            "en",
            "--path",
            "/tv/Show.S01E01.en.srt",
        ],
        &json!({"operation": "sync_subtitles", "episodeIds": [7], "count": 1, "queued": true}),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn providers_reset_prints_json_ack() {
    let expected = request_of(async |c| c.providers().reset().await).await;
    let bazarr = MemoryBazarr::answering(&expected, Canned::no_content());
    assert_json_receipt(
        &bazarr,
        expected,
        &["providers", "reset"],
        &json!({"operation": "reset_providers", "count": 0, "queued": false}),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_blacklist_add_prints_json_ack() {
    let expected = request_of(async |c| {
        c.blacklist()
            .add(
                MediaTarget::Episode {
                    series: SeriesId::new(5).unwrap(),
                    episode: EpisodeId::new(7).unwrap(),
                },
                &ProviderSubtitle {
                    provider: "opensubtitles".to_owned(),
                    subs_id: "abc".to_owned(),
                },
                &BlacklistAddOptions {
                    language: "en".to_owned(),
                    subtitles_path: "/tv/Show.S01E01.en.srt".to_owned(),
                },
            )
            .await
    })
    .await;
    let bazarr = MemoryBazarr::answering(&expected, Canned::no_content());
    assert_json_receipt(
        &bazarr,
        expected,
        &[
            "episodes",
            "blacklist",
            "add",
            "--yes",
            "--series-id",
            "5",
            "7",
            "--provider",
            "opensubtitles",
            "--subs-id",
            "abc",
            "--language",
            "en",
            "--path",
            "/tv/Show.S01E01.en.srt",
        ],
        &json!({"operation": "add_blacklist", "episodeIds": [7], "count": 1, "queued": false}),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_blacklist_delete_prints_json_ack() {
    let expected = request_of(async |c| {
        c.blacklist()
            .delete(MediaKind::Movie, &BlacklistSelector::All)
            .await
    })
    .await;
    let bazarr = MemoryBazarr::answering(&expected, Canned::no_content());
    assert_json_receipt(
        &bazarr,
        expected,
        &["movies", "blacklist", "delete", "--yes", "--all"],
        &json!({"operation": "delete_blacklist", "count": 0, "queued": false}),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn system_logs_clear_prints_a_done_card_in_table_mode() {
    let expected = request_of(async |c| c.logs().clear().await).await;
    let bazarr = MemoryBazarr::answering(&expected, Canned::no_content());
    assert_text_line(
        &bazarr,
        expected,
        "table",
        &["system", "logs", "clear", "--yes"],
        "Done clear_system_logs",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn providers_reset_prints_a_csv_header_and_row() {
    let expected = request_of(async |c| c.providers().reset().await).await;
    let bazarr = MemoryBazarr::answering(&expected, Canned::no_content());
    assert_text_line(
        &bazarr,
        expected,
        "csv",
        &["providers", "reset"],
        "operation,ids,count,queued\nreset_providers,,0,false",
    )
    .await;
}
