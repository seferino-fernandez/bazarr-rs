//! Pins every operation's policy preset and queued flag.

use std::collections::BTreeSet;

use bazarr_catalog::ops::{blacklist, history, library, providers, subtitles, system};
use bazarr_catalog::{Operation, Policy};

use bazarr_catalog::Spec;

use crate::common::names;

/// One row: the operation's name, its expected preset and queued flag, and
/// its spec.
type Row = (&'static str, (Policy, bool), Spec);

fn row<O: Operation>(policy: Policy, queued: bool) -> Row {
    (O::SPEC.name, (policy, queued), O::SPEC)
}

/// Every operation's expected preset and queued flag, by type, so an
/// operation declared with the wrong preset fails here.
fn policy_table() -> Vec<Row> {
    vec![
        row::<system::GetSystemStatus>(Policy::READ, false),
        row::<system::ListSystemHealthIssues>(Policy::READ, false),
        row::<system::PingSystem>(Policy::READ, false),
        row::<system::ListSystemReleases>(Policy::READ, false),
        row::<system::GetSystemBadges>(Policy::READ, false),
        row::<system::ListSystemTasks>(Policy::READ, false),
        row::<system::RunSystemTask>(Policy::CLOSED_UPDATE, true),
        row::<system::ListSystemLogs>(Policy::READ, false),
        row::<system::ClearSystemLogs>(Policy::DELETE, false),
        row::<system::ListSystemJobs>(Policy::READ, false),
        row::<system::ControlSystemJob>(Policy::CLOSED_UPDATE, false),
        row::<system::EmptySystemJobQueue>(Policy::DELETE, false),
        row::<system::DeleteSystemJob>(Policy::DELETE, false),
        row::<system::ListSystemBackups>(Policy::READ, false),
        row::<system::CreateSystemBackup>(Policy::EXTERNAL_ACTION, true),
        row::<system::DeleteSystemBackup>(Policy::DELETE, false),
        row::<system::ListSystemAnnouncements>(Policy::READ, false),
        row::<system::DismissSystemAnnouncement>(Policy::CLOSED_UPDATE, false),
        row::<system::TestSystemWebhook>(Policy::EXTERNAL_ACTION, false),
        row::<system::BrowseSystemFilesystem>(Policy::READ, false),
        row::<library::ScanDisk>(Policy::CLOSED_UPDATE, false),
        row::<library::SearchMissing>(Policy::EXTERNAL_ACTION, true),
        row::<library::SyncMetadata>(Policy::CLOSED_UPDATE, false),
        row::<library::SearchWanted>(Policy::EXTERNAL_ACTION, true),
        row::<blacklist::ListBlacklist>(Policy::READ, false),
        row::<blacklist::AddBlacklist>(Policy::DELETE, false),
        row::<blacklist::DeleteBlacklist>(Policy::DELETE, false),
        row::<history::ListHistory>(Policy::READ, false),
        row::<history::GetHistoryStats>(Policy::READ, false),
        row::<system::ListLanguages>(Policy::READ, false),
        row::<library::ListLibrary>(Policy::READ, false),
        row::<library::ListEpisodes>(Policy::READ, false),
        row::<library::ListTags>(Policy::READ, false),
        row::<library::SearchLibrary>(Policy::READ, false),
        row::<library::ListLanguageProfiles>(Policy::READ, false),
        row::<library::SetProfile>(Policy::CLOSED_UPDATE, false),
        row::<library::ClearProfile>(Policy::DESTRUCTIVE_UPDATE, false),
        row::<providers::SearchSubtitles>(Policy::SEARCH, false),
        row::<providers::GrabSubtitles>(Policy::EXTERNAL_ACTION, true),
        row::<providers::ListProviders>(Policy::READ, false),
        row::<providers::ResetProviders>(Policy::CLOSED_UPDATE, false),
        row::<subtitles::SyncSubtitles>(Policy::DESTRUCTIVE_EXTERNAL_ACTION, true),
        row::<subtitles::TranslateSubtitles>(Policy::EXTERNAL_ACTION, true),
        row::<subtitles::ExtractSubtitles>(Policy::EXTERNAL_ACTION, true),
        row::<subtitles::ApplySubtitlesMod>(Policy::DESTRUCTIVE_UPDATE, false),
        row::<subtitles::ListMediaTracks>(Policy::READ, false),
        row::<subtitles::GuessSubtitlesInfo>(Policy::READ, false),
        row::<subtitles::ListSubtitlesCues>(Policy::READ, false),
        row::<subtitles::DownloadSubtitles>(Policy::EXTERNAL_ACTION, true),
        row::<subtitles::DeleteSubtitles>(Policy::DELETE, false),
        row::<subtitles::UploadSubtitles>(Policy::CLOSED_UPDATE, true),
        row::<library::ListWanted>(Policy::READ, false),
    ]
}

#[test]
fn every_operation_has_its_preset_and_queued_flag() {
    for (name, (policy, queued), spec) in policy_table() {
        assert_eq!(spec.policy, policy, "{name} policy");
        assert_eq!(spec.queued, queued, "{name} queued");
    }
}

#[test]
fn the_policy_table_covers_every_operation() {
    let rows: BTreeSet<&str> = policy_table().iter().map(|(name, ..)| *name).collect();
    assert_eq!(
        rows.len(),
        policy_table().len(),
        "an operation has two rows"
    );
    assert_eq!(rows, names());
}

#[test]
fn the_destructive_operations_are_the_ten_that_remove_or_rewrite_data() {
    let destructive: BTreeSet<&str> = policy_table()
        .into_iter()
        .filter(|(_, _, spec)| spec.policy.destructive == Some(true))
        .map(|(name, ..)| name)
        .collect();
    let expected = BTreeSet::from([
        system::ClearSystemLogs::SPEC.name,
        system::EmptySystemJobQueue::SPEC.name,
        system::DeleteSystemJob::SPEC.name,
        system::DeleteSystemBackup::SPEC.name,
        blacklist::AddBlacklist::SPEC.name,
        blacklist::DeleteBlacklist::SPEC.name,
        library::ClearProfile::SPEC.name,
        subtitles::SyncSubtitles::SPEC.name,
        subtitles::ApplySubtitlesMod::SPEC.name,
        subtitles::DeleteSubtitles::SPEC.name,
    ]);
    assert_eq!(expected.len(), 10);
    assert_eq!(destructive, expected);
}

#[test]
fn the_queued_operations_are_the_ones_bazarr_answers_before_doing() {
    let queued: BTreeSet<&str> = policy_table()
        .into_iter()
        .filter(|(_, _, spec)| spec.queued)
        .map(|(name, ..)| name)
        .collect();
    assert_eq!(
        queued,
        BTreeSet::from([
            library::SearchMissing::SPEC.name,
            library::SearchWanted::SPEC.name,
            providers::GrabSubtitles::SPEC.name,
            subtitles::DownloadSubtitles::SPEC.name,
            subtitles::UploadSubtitles::SPEC.name,
            subtitles::SyncSubtitles::SPEC.name,
            subtitles::TranslateSubtitles::SPEC.name,
            subtitles::ExtractSubtitles::SPEC.name,
            system::CreateSystemBackup::SPEC.name,
            system::RunSystemTask::SPEC.name,
        ])
    );
}

/// The fixed meanings of the presets, so a preset cannot drift while every
/// row still names it.
#[test]
fn each_preset_sets_its_four_hints() {
    let hints = |policy: Policy| {
        (
            policy.read_only,
            policy.destructive,
            policy.idempotent,
            policy.open_world,
        )
    };
    assert_eq!(hints(Policy::READ), (true, None, true, false));
    assert_eq!(hints(Policy::SEARCH), (true, None, true, true));
    assert_eq!(
        hints(Policy::CLOSED_UPDATE),
        (false, Some(false), true, false)
    );
    assert_eq!(
        hints(Policy::EXTERNAL_ACTION),
        (false, Some(false), false, true)
    );
    assert_eq!(
        hints(Policy::DESTRUCTIVE_UPDATE),
        (false, Some(true), true, false)
    );
    assert_eq!(
        hints(Policy::DESTRUCTIVE_EXTERNAL_ACTION),
        (false, Some(true), false, true)
    );
    assert_eq!(hints(Policy::DELETE), (false, Some(true), true, false));
}

/// Each operation that serves both media kinds, paired with the per-kind
/// policy presets that must match. Operations share one entry only where their
/// safety policy is identical across kinds.
const MERGED_TWINS: [(&str, [(&str, Policy); 2]); 11] = [
    (
        "bazarr_scan_disk",
        [
            ("bazarr_scan_series_disk", Policy::CLOSED_UPDATE),
            ("bazarr_scan_movie_disk", Policy::CLOSED_UPDATE),
        ],
    ),
    (
        "bazarr_search_missing",
        [
            ("bazarr_search_series_missing", Policy::EXTERNAL_ACTION),
            ("bazarr_search_movie_missing", Policy::EXTERNAL_ACTION),
        ],
    ),
    (
        "bazarr_sync_metadata",
        [
            ("bazarr_sync_series", Policy::CLOSED_UPDATE),
            ("bazarr_sync_movie", Policy::CLOSED_UPDATE),
        ],
    ),
    (
        "bazarr_search_wanted",
        [
            ("bazarr_search_series_wanted", Policy::EXTERNAL_ACTION),
            ("bazarr_search_movies_wanted", Policy::EXTERNAL_ACTION),
        ],
    ),
    (
        "bazarr_set_profile",
        [
            ("bazarr_set_series_profile", Policy::CLOSED_UPDATE),
            ("bazarr_set_movie_profile", Policy::CLOSED_UPDATE),
        ],
    ),
    (
        "bazarr_clear_profile",
        [
            ("bazarr_clear_series_profile", Policy::DESTRUCTIVE_UPDATE),
            ("bazarr_clear_movie_profile", Policy::DESTRUCTIVE_UPDATE),
        ],
    ),
    (
        "bazarr_list_tags",
        [
            ("bazarr_list_series_tags", Policy::READ),
            ("bazarr_list_movie_tags", Policy::READ),
        ],
    ),
    (
        "bazarr_list_library",
        [
            ("bazarr_list_series", Policy::READ),
            ("bazarr_list_movies", Policy::READ),
        ],
    ),
    (
        "bazarr_list_blacklist",
        [
            ("bazarr_list_episode_blacklist", Policy::READ),
            ("bazarr_list_movie_blacklist", Policy::READ),
        ],
    ),
    (
        "bazarr_list_history",
        [
            ("bazarr_list_episode_history", Policy::READ),
            ("bazarr_list_movie_history", Policy::READ),
        ],
    ),
    (
        "bazarr_list_wanted",
        [
            ("bazarr_list_episodes_wanted", Policy::READ),
            ("bazarr_list_movies_wanted", Policy::READ),
        ],
    ),
];

#[test]
fn each_merged_operation_has_the_preset_both_of_its_twins_had() {
    let table = policy_table();
    for (merged, twins) in MERGED_TWINS {
        let (_, _, spec) = table
            .iter()
            .find(|(name, ..)| *name == merged)
            .unwrap_or_else(|| panic!("{merged} is in the catalogue"));
        for (twin, preset) in twins {
            assert_eq!(preset, spec.policy, "{twin} merged into {merged}");
            assert!(
                !names().contains(twin),
                "{twin} is still an operation besides {merged}"
            );
        }
    }
}
