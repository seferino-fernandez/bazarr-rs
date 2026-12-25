use super::*;
use crate::Error;
use crate::models::LibraryKind;
use crate::models::{EpisodeId, MovieId, ProfileId, SeriesId};
use crate::pagination::Paging;
use crate::test_support::*;
use std::assert_matches;

#[test]
fn series_sort_display_matches_every_wire_value() {
    use super::SeriesSort;

    for value in [
        SeriesSort::Title,
        SeriesSort::Year,
        SeriesSort::EpisodeFileCount,
        SeriesSort::EpisodeMissingCount,
        SeriesSort::ProfileId,
        SeriesSort::CreatedAt,
    ] {
        assert_eq!(value.to_string(), value.as_str());
    }
}

#[test]
fn movie_sort_display_matches_every_wire_value() {
    use super::MovieSort;

    for value in [
        MovieSort::Title,
        MovieSort::Year,
        MovieSort::ProfileId,
        MovieSort::AudioLanguage,
        MovieSort::CreatedAt,
    ] {
        assert_eq!(value.to_string(), value.as_str());
    }
}

#[test]
fn sort_order_display_matches_every_wire_value() {
    use super::SortOrder;

    for value in [SortOrder::Asc, SortOrder::Desc] {
        assert_eq!(value.to_string(), value.as_str());
    }
}

#[test]
fn targeted_action_display_matches_every_wire_value() {
    use super::TargetedAction;

    for value in [
        TargetedAction::ScanDisk,
        TargetedAction::SearchMissing,
        TargetedAction::Sync,
    ] {
        assert_eq!(value.to_string(), value.as_str());
    }
}

#[test]
fn library_sort_columns_map_to_upstream_wire_values() {
    let series = [
        (SeriesSort::Title, "title"),
        (SeriesSort::Year, "year"),
        (SeriesSort::EpisodeFileCount, "episodeFileCount"),
        (SeriesSort::EpisodeMissingCount, "episodeMissingCount"),
        (SeriesSort::ProfileId, "profileId"),
        (SeriesSort::CreatedAt, "createdAtTimestamp"),
    ];
    for (sort, wire) in series {
        assert_eq!(sort.as_str(), wire, "{sort:?}");
    }
    let movies = [
        (MovieSort::Title, "title"),
        (MovieSort::Year, "year"),
        (MovieSort::ProfileId, "profileId"),
        (MovieSort::AudioLanguage, "audio_language"),
        (MovieSort::CreatedAt, "createdAtTimestamp"),
    ];
    for (sort, wire) in movies {
        assert_eq!(sort.as_str(), wire, "{sort:?}");
    }
    assert_eq!(SortOrder::Asc.as_str(), "asc");
    assert_eq!(SortOrder::Desc.as_str(), "desc");
}

#[test]
fn profile_filter_parses_an_id_or_none_and_rejects_anything_else() {
    assert_eq!(
        "3".parse::<ProfileFilter>().ok(),
        Some(ProfileFilter::Id(ProfileId::new(3).unwrap()))
    );
    assert_eq!(
        "none".parse::<ProfileFilter>().ok(),
        Some(ProfileFilter::NoProfile)
    );
    for bad in ["abc", ""] {
        let err = bad.parse::<ProfileFilter>().unwrap_err();
        assert_matches!(
            &err,
            Error::InvalidInput {
                field: "profile",
                ..
            },
            "{bad:?}"
        );
        assert_eq!(
            err.to_string(),
            format!("invalid profile: `{bad}` is not a numeric profile id or `none`")
        );
    }
}

#[test]
fn episode_selector_holds_one_kind_of_id() {
    let series = vec![SeriesId::new(1).unwrap()];
    let episodes = vec![EpisodeId::new(10).unwrap()];
    assert_eq!(
        EpisodeSelector::from_parts(series.clone(), Vec::new()).unwrap(),
        EpisodeSelector::series(series.clone()).unwrap()
    );
    assert_eq!(
        EpisodeSelector::from_parts(Vec::new(), episodes.clone()).unwrap(),
        EpisodeSelector::episodes(episodes.clone()).unwrap()
    );
    let err = EpisodeSelector::from_parts(series, episodes).unwrap_err();
    assert_eq!(
        err.to_string(),
        "invalid selector: specify series ids or episode ids, not both"
    );
}

#[test]
fn episode_selector_rejects_an_empty_list() {
    for (kind, err) in [
        ("series", EpisodeSelector::series(Vec::new()).unwrap_err()),
        (
            "episodes",
            EpisodeSelector::episodes(Vec::new()).unwrap_err(),
        ),
    ] {
        assert_eq!(
            err.to_string(),
            "invalid selector: specify at least one series id or episode id",
            "{kind}"
        );
    }
}

#[test]
fn profile_filter_maps_a_profile_id() {
    assert_eq!(
        ProfileFilter::from_parts(Some(ProfileId::new(3).unwrap()), false).unwrap(),
        Some(ProfileFilter::Id(ProfileId::new(3).unwrap()))
    );
}

#[test]
fn profile_filter_maps_no_profile() {
    assert_eq!(
        ProfileFilter::from_parts(None, true).unwrap(),
        Some(ProfileFilter::NoProfile)
    );
}

#[test]
fn profile_filter_is_absent_when_unset() {
    assert_eq!(ProfileFilter::from_parts(None, false).unwrap(), None);
}

#[test]
fn profile_filter_rejects_both() {
    let err = ProfileFilter::from_parts(Some(ProfileId::new(3).unwrap()), true).unwrap_err();
    assert_matches!(
        err,
        Error::InvalidInput {
            field: "profile",
            ..
        }
    );
    assert_eq!(
        err.to_string(),
        "invalid profile: set either profile_id or no_profile, not both"
    );
}

#[test]
fn language_profile_original_format_accepts_bool_int_and_null() {
    use super::LanguageProfile;

    // Bazarr 1.6.0 sends originalFormat as an integer; older versions send a
    // boolean. Both, plus null and absence, must deserialize.
    let cases = [
        (
            r#"{"profileId":1,"name":"a","originalFormat":0}"#,
            Some(false),
        ),
        (
            r#"{"profileId":1,"name":"a","originalFormat":1}"#,
            Some(true),
        ),
        (
            r#"{"profileId":1,"name":"a","originalFormat":true}"#,
            Some(true),
        ),
        (
            r#"{"profileId":1,"name":"a","originalFormat":false}"#,
            Some(false),
        ),
        (
            r#"{"profileId":1,"name":"a","originalFormat":"True"}"#,
            Some(true),
        ),
        (r#"{"profileId":1,"name":"a","originalFormat":null}"#, None),
        (r#"{"profileId":1,"name":"a"}"#, None),
    ];
    for (json, expected) in cases {
        let profile: LanguageProfile =
            serde_json::from_str(json).expect("profile should deserialize");
        assert_eq!(profile.original_format, expected, "input: {json}");
    }
}

#[test]
fn decodes_language_profiles() {
    let profiles = decode(&build::language_profiles(), "language_profiles");
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].profile_id, ProfileId::new(1).unwrap());
    assert_eq!(profiles[0].name.as_deref(), Some("English"));
    assert!(profiles[0].cutoff.is_none());
    assert_eq!(
        profiles[0].items.as_deref().unwrap()[0].language.as_deref(),
        Some("en")
    );
    assert_eq!(profiles[0].original_format, None);
}

#[test]
fn decodes_language_profile_original_format_as_bool_int_or_string() {
    for name in [
        "language_profiles_original_format_bool",
        "language_profiles_original_format_int",
        "language_profiles_original_format_string",
    ] {
        let profiles = decode(&build::language_profiles(), name);
        assert_eq!(profiles[0].original_format, Some(true), "{name}");
    }
}

#[test]
fn decodes_series_page_and_its_total() {
    let page = decode(&build::series_list(&LibraryQuery::default()), "series_page");
    assert_eq!(page.total, 137);
    assert_eq!(page.data.len(), 1);
    let series = &page.data[0];
    assert_eq!(series.sonarr_series_id, SeriesId::new(1).unwrap());
    assert_eq!(series.title.as_deref(), Some("Breaking Bad"));
    assert_eq!(series.episode_file_count, Some(62));
    assert_eq!(series.episode_missing_count, Some(3));
    assert_eq!(series.year.as_deref(), Some("2008"));
    assert_eq!(series.tvdb_id, Some(81_189));
    assert_eq!(
        series.audio_language.as_deref().unwrap()[0]
            .code2
            .as_deref(),
        Some("en")
    );

    let filtered = decode(
        &build::series_list(&LibraryQuery::default()),
        "series_page_filtered",
    );
    assert_eq!(filtered.total, 2);
    assert_eq!(filtered.data.len(), 1);
}

#[test]
fn decodes_tags_in_server_order() {
    for kind in [LibraryKind::Series, LibraryKind::Movie] {
        let tags = decode(&build::library_tags(kind), "tags");
        let names: Vec<&str> = tags.iter().map(|tag| tag.tag.as_str()).collect();
        assert_eq!(names, ["4k", "anime"]);
    }
}

#[test]
fn decodes_episodes_and_their_subtitles() {
    let episodes = decode(&build::episodes_list(&episodes(&[1], &[])), "episodes");
    assert_eq!(episodes.len(), 1);
    let episode = &episodes[0];
    assert_eq!(episode.sonarr_episode_id, EpisodeId::new(10).unwrap());
    assert_eq!(episode.season, Some(1));
    assert_eq!(episode.episode, Some(2));
    assert_eq!(episode.subtitles.as_deref().map(<[_]>::len), Some(2));
    // A null `path` marks a subtitle embedded in the container.
    let subtitles = episode.subtitles.as_deref().unwrap();
    let embedded = subtitles.iter().find(|s| s.path.is_none()).unwrap();
    assert_eq!(embedded.embedded_track_id, Some(3));
    let missing = &episode.missing_subtitles.as_deref().unwrap()[0];
    assert_eq!(missing.code2.as_deref(), Some("fr"));
    assert_eq!(missing.hi, Some(true));
}

#[test]
fn decodes_upstream_subtitle_ids_when_present() {
    let episodes = decode(
        &build::episodes_list(&episodes(&[], &[10])),
        "episodes_subtitle_ids",
    );
    let episode_ids: Vec<Option<i64>> = episodes[0]
        .subtitles
        .iter()
        .flatten()
        .map(|s| s.id)
        .collect();
    assert_eq!(episode_ids, [Some(42), None, None]);

    let page = decode(
        &build::movies_list(&LibraryQuery::default()),
        "movies_page_subtitle_ids",
    );
    let movie_ids: Vec<Option<i64>> = page.data[0]
        .subtitles
        .iter()
        .flatten()
        .map(|s| s.id)
        .collect();
    assert_eq!(movie_ids, [Some(42), None]);
}

#[test]
fn decodes_movies_page() {
    let page = decode(&build::movies_list(&LibraryQuery::default()), "movies_page");
    assert_eq!(page.total, 1);
    let movie = &page.data[0];
    assert_eq!(movie.radarr_id, MovieId::new(7).unwrap());
    assert_eq!(movie.title.as_deref(), Some("Arrival"));
    assert_eq!(movie.imdb_id.as_deref(), Some("tt2543164"));
    assert_eq!(
        movie.subtitles.as_deref().unwrap()[0].code2.as_deref(),
        Some("en")
    );
}

#[test]
fn decodes_wanted_pages() {
    let episodes = decode(
        &build::episodes_wanted(Paging::default(), &[]),
        "episodes_wanted_page",
    );
    assert_eq!(episodes.total, 12);
    let wanted_episode = &episodes.data[0];
    assert_eq!(
        wanted_episode.sonarr_episode_id,
        EpisodeId::new(10).unwrap()
    );
    assert_eq!(wanted_episode.series_title.as_deref(), Some("Breaking Bad"));
    assert_eq!(wanted_episode.episode_number.as_deref(), Some("1x02"));
    assert_eq!(
        wanted_episode.missing_subtitles.as_deref().unwrap()[0]
            .code2
            .as_deref(),
        Some("fr")
    );

    let movies = decode(
        &build::movies_wanted(Paging::default(), &[]),
        "movies_wanted_page",
    );
    assert_eq!(movies.total, 3);
    let wanted_movie = &movies.data[0];
    assert_eq!(wanted_movie.radarr_id, MovieId::new(7).unwrap());
    assert_eq!(wanted_movie.title.as_deref(), Some("Arrival"));
    assert_eq!(
        wanted_movie.missing_subtitles.as_deref().unwrap()[0]
            .code2
            .as_deref(),
        Some("de")
    );
    assert_eq!(
        wanted_movie.missing_subtitles.as_deref().unwrap()[0].hi,
        Some(true)
    );
}
