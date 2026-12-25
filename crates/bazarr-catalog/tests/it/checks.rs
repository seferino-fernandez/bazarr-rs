//! Checks that an operation refuses parameters that do not fit together
//! before it runs, and with the words its call would use.

use bazarr_catalog::ops::{blacklist, history, library, providers, subtitles};
use bazarr_catalog::{Result, Run};
use bazarr_core::models::{EpisodeId, LibraryKind, MediaKind, MovieId, Paging};
use bazarr_core::testing::{InMemory, Recorded};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// The refusal of `params` by `O`'s check and by its call, which must send
/// nothing.
fn refusal<O: Run<Params: Clone>>(params: &O::Params) -> String {
    let upstream = InMemory::new();
    let called = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a current-thread runtime")
        .block_on(O::call(&upstream.client(), params.clone()));
    let text = |result: Result<()>| result.unwrap_err().to_string();
    let refusal = text(O::check(params));
    assert_eq!(text(called.map(drop)), refusal, "{}", O::SPEC.name);
    assert_eq!(upstream.requests(), [] as [Recorded; 0]);
    refusal
}

/// [`refusal`] of parameters decoded from `json`.
fn refusal_of<O: Run<Params: Clone + DeserializeOwned>>(json: Value) -> String {
    refusal::<O>(&serde_json::from_value(json).unwrap())
}

#[test]
fn an_episode_needs_its_series_id() {
    let episode = |mut fields: Value| {
        fields["media_type"] = json!("episode");
        fields["id"] = json!(10);
        fields["language"] = json!("en");
        fields
    };
    for refusal in [
        refusal_of::<subtitles::DownloadSubtitles>(episode(json!({}))),
        refusal_of::<subtitles::DeleteSubtitles>(episode(json!({ "path": "/tv/ep.en.srt" }))),
        refusal_of::<subtitles::UploadSubtitles>(episode(json!({ "file_path": "/tmp/en.srt" }))),
        refusal_of::<blacklist::AddBlacklist>(episode(json!({
            "provider": "opensubtitlescom", "subs_id": "1", "subtitles_path": "/tv/ep.en.srt"
        }))),
        refusal_of::<providers::GrabSubtitles>(json!({
            "media_type": "episode", "id": 10, "provider": "opensubtitlescom", "subtitle": "x"
        })),
    ] {
        assert_eq!(refusal, "invalid series_id: an episode needs its series id");
    }
}

#[test]
fn ids_of_the_other_media_type_are_refused() {
    let movie = json!({ "media_type": "series", "series_id": 1, "movie_id": 7 });
    let movies = json!({ "media_type": "series", "movie_ids": [7], "profile_id": 1 });
    let mut without_profile = movies.clone();
    without_profile
        .as_object_mut()
        .unwrap()
        .remove("profile_id");
    for (refusal, field) in [
        (refusal_of::<library::ScanDisk>(movie.clone()), "movie_id"),
        (
            refusal_of::<library::SearchMissing>(movie.clone()),
            "movie_id",
        ),
        (refusal_of::<library::SyncMetadata>(movie), "movie_id"),
        (refusal_of::<library::SetProfile>(movies), "movie_ids"),
        (
            refusal_of::<library::ClearProfile>(without_profile),
            "movie_ids",
        ),
        (
            refusal::<library::ListLibrary>(&library::ListLibraryParams {
                media_type: LibraryKind::Series,
                paging: Paging::default(),
                series_ids: None,
                movie_ids: Some(vec![MovieId::new(7).unwrap()]),
                sort_by: None,
                sort_order: None,
                monitored: None,
                profile_id: None,
                no_profile: false,
                missing: None,
                audio_language: None,
                tags: Vec::new(),
            }),
            "movie_ids",
        ),
    ] {
        assert_eq!(
            refusal,
            format!("invalid {field}: media_type series takes no {field}")
        );
    }
    assert_eq!(
        refusal::<history::ListHistory>(&history::ListHistoryParams {
            media_type: MediaKind::Movie,
            paging: Paging::default(),
            episode_id: Some(EpisodeId::new(10).unwrap()),
            movie_id: None,
        }),
        "invalid episode_id: media_type movie takes no episode_id"
    );
    assert_eq!(
        refusal::<library::ListWanted>(&library::ListWantedParams {
            media_type: MediaKind::Movie,
            paging: Paging::default(),
            episode_ids: Some(vec![EpisodeId::new(10).unwrap()]),
            movie_ids: None,
        }),
        "invalid episode_ids: media_type movie takes no episode_ids"
    );
}

#[test]
fn a_choice_left_open_or_made_twice_is_refused() {
    assert_eq!(
        refusal_of::<blacklist::DeleteBlacklist>(
            json!({ "media_type": "movie", "all": true, "provider": "x" })
        ),
        "invalid selector: specify either all, or both a provider and a subtitle id"
    );
    assert_eq!(
        refusal_of::<subtitles::TranslateSubtitles>(json!({
            "media_type": "movie", "id": 7, "target_language": "es"
        })),
        "invalid source: exactly one of path or subtitles_id is required"
    );
    assert_eq!(
        refusal_of::<subtitles::ListMediaTracks>(json!({
            "subtitles_path": "/tv/ep.en.srt", "sonarr_episode_id": 10, "radarr_movie_id": 7
        })),
        "give at most one of sonarr_episode_id and radarr_movie_id"
    );
}

#[test]
fn a_number_outside_its_range_is_refused() {
    assert_eq!(
        refusal_of::<subtitles::SyncSubtitles>(json!({
            "media_type": "movie", "id": 7, "language": "en", "path": "/movies/film.en.srt",
            "quality_max_framerate_deviation": 1.5
        })),
        "invalid quality_max_framerate_deviation: must be between 0.0 and 1.0"
    );
    assert_eq!(
        refusal_of::<subtitles::ListSubtitlesCues>(json!({
            "subtitle_path": "/tv/ep.en.srt", "length": 0
        })),
        "length must be between 1 and 1000"
    );
}
