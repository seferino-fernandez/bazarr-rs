#[test]
fn media_kind_display_matches_every_wire_value() {
    use super::MediaKind;

    for value in [MediaKind::Episode, MediaKind::Movie] {
        assert_eq!(value.to_string(), value.as_str());
    }
}

mod from_parts_tests {
    use crate::models::{EpisodeId, MediaId, MediaKind, MediaTarget, MovieId, SeriesId};
    use std::assert_matches;

    #[test]
    fn episode_with_series_id_is_a_target() {
        assert_eq!(
            MediaTarget::from_parts(
                MediaKind::Episode,
                MediaId::new(345).unwrap(),
                SeriesId::new(12)
            )
            .unwrap(),
            MediaTarget::Episode {
                series: SeriesId::new(12).unwrap(),
                episode: EpisodeId::new(345).unwrap(),
            }
        );
    }

    #[test]
    fn episode_without_series_id_is_rejected() {
        let err = MediaTarget::from_parts(MediaKind::Episode, MediaId::new(345).unwrap(), None)
            .unwrap_err();
        assert_matches!(
            err,
            crate::Error::InvalidInput {
                field: "series_id",
                ..
            }
        );
        assert_eq!(
            err.to_string(),
            "invalid series_id: an episode needs its series id"
        );
    }

    #[test]
    fn movie_without_series_id_is_a_target() {
        assert_eq!(
            MediaTarget::from_parts(MediaKind::Movie, MediaId::new(7).unwrap(), None).unwrap(),
            MediaTarget::Movie(MovieId::new(7).unwrap())
        );
    }

    #[test]
    fn movie_with_series_id_is_rejected() {
        let err = MediaTarget::from_parts(
            MediaKind::Movie,
            MediaId::new(7).unwrap(),
            SeriesId::new(12),
        )
        .unwrap_err();
        assert_matches!(
            err,
            crate::Error::InvalidInput {
                field: "series_id",
                ..
            }
        );
        assert_eq!(
            err.to_string(),
            "invalid series_id: a movie takes no series id"
        );
    }
}

mod wire_enum_tests {
    use crate::models::{
        FileBrowserSource, HistoryTimeFrame, JobAction, JobQueue, JobStatus, LibraryKind,
        MediaKind, MovieSort, SeriesSort, SortOrder, TargetedAction,
    };
    use serde_json::{Value, json};

    fn wire<T: serde::Serialize>(value: T) -> Value {
        serde_json::to_value(value).unwrap()
    }

    #[test]
    fn request_enums_serialize_to_their_query_values() {
        let cases = [
            (wire(JobAction::ForceStart), "force_start"),
            (wire(JobAction::MoveTop), "move_top"),
            (wire(JobAction::MoveBottom), "move_bottom"),
            (wire(JobQueue::Pending), "pending"),
            (wire(JobQueue::Failed), "failed"),
            (wire(JobQueue::Completed), "completed"),
            (wire(SortOrder::Asc), "asc"),
            (wire(SortOrder::Desc), "desc"),
            (wire(SeriesSort::Title), "title"),
            (wire(SeriesSort::Year), "year"),
            (wire(SeriesSort::EpisodeFileCount), "episodeFileCount"),
            (wire(SeriesSort::EpisodeMissingCount), "episodeMissingCount"),
            (wire(SeriesSort::ProfileId), "profileId"),
            (wire(SeriesSort::CreatedAt), "createdAtTimestamp"),
            (wire(MovieSort::Title), "title"),
            (wire(MovieSort::Year), "year"),
            (wire(MovieSort::ProfileId), "profileId"),
            (wire(MovieSort::AudioLanguage), "audio_language"),
            (wire(MovieSort::CreatedAt), "createdAtTimestamp"),
            (wire(FileBrowserSource::Bazarr), "bazarr"),
            (wire(FileBrowserSource::Sonarr), "sonarr"),
            (wire(FileBrowserSource::Radarr), "radarr"),
            (wire(LibraryKind::Series), "series"),
            (wire(LibraryKind::Movie), "movie"),
            (wire(TargetedAction::ScanDisk), "scan-disk"),
            (wire(TargetedAction::SearchMissing), "search-missing"),
            (wire(TargetedAction::Sync), "sync"),
            (wire(HistoryTimeFrame::Week), "week"),
            (wire(HistoryTimeFrame::Month), "month"),
            (wire(HistoryTimeFrame::Trimester), "trimester"),
            (wire(HistoryTimeFrame::Year), "year"),
        ];
        for (index, (actual, expected)) in cases.into_iter().enumerate() {
            assert_eq!(actual, json!(expected), "case {index}");
        }
    }

    #[test]
    fn aliases_decode_and_parse_to_the_canonical_variant() {
        let sort: SeriesSort = serde_json::from_value(json!("episode_file_count")).unwrap();
        assert_eq!(sort, SeriesSort::EpisodeFileCount);
        assert_eq!(wire(sort), json!("episodeFileCount"));
        assert_eq!(
            "created_at".parse::<MovieSort>().unwrap(),
            MovieSort::CreatedAt
        );
    }

    #[test]
    fn closed_and_request_forms_reject_an_unknown_value() {
        serde_json::from_value::<MediaKind>(json!("show")).unwrap_err();
        serde_json::from_value::<SortOrder>(json!("sideways")).unwrap_err();
        let err = "show".parse::<MediaKind>().unwrap_err();
        assert!(
            err.to_string().contains("expected one of: episode, movie"),
            "{err}"
        );
    }

    #[test]
    fn open_form_keeps_an_unknown_value_verbatim() {
        let status: JobStatus = "paused".parse().unwrap();
        assert_eq!(status, JobStatus::Other("paused".to_owned()));
        assert_eq!(status.to_string(), "paused");
        assert_eq!("running".parse::<JobStatus>().unwrap(), JobStatus::Running);
    }

    #[cfg(feature = "clap")]
    #[test]
    fn open_form_never_offers_other_as_a_cli_value() {
        use clap::ValueEnum;

        let names: Vec<_> = JobStatus::value_variants()
            .iter()
            .filter_map(ValueEnum::to_possible_value)
            .map(|value| value.get_name().to_owned())
            .collect();
        assert_eq!(names, ["pending", "running", "failed", "completed"]);
    }

    #[cfg(feature = "schema")]
    #[test]
    fn schemas_list_known_values_and_open_accepts_any_string() {
        let closed = schemars::SchemaGenerator::default().into_root_schema_for::<MediaKind>();
        let closed = serde_json::to_value(&closed).unwrap();
        assert_eq!(closed["type"], json!("string"));
        assert_eq!(closed["enum"], json!(["episode", "movie"]));

        let open = schemars::SchemaGenerator::default().into_root_schema_for::<JobStatus>();
        let open = serde_json::to_value(&open).unwrap();
        assert!(
            open["anyOf"]
                .as_array()
                .unwrap()
                .iter()
                .any(|branch| branch == &json!({ "type": "string" })),
            "{open}"
        );
    }
}
