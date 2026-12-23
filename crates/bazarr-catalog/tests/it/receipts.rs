//! Pins the receipt JSON of sample calls of every write operation: one per
//! media kind for an operation that serves both.

use std::collections::BTreeSet;

use bazarr_catalog::ops::{blacklist, library, providers, subtitles, system};
use bazarr_catalog::{Operation, Receipt, ReceiptIds};
use bazarr_core::models::{EpisodeId, JobId, LibraryRef, MediaRef, MediaTarget, MovieId, SeriesId};
use serde_json::{Value, json};

use crate::common::specs;

const SERIES: SeriesId = SeriesId::new(1).unwrap();
const EPISODE: EpisodeId = EpisodeId::new(10).unwrap();
const SERIES_2: SeriesId = SeriesId::new(2).unwrap();
const MOVIE: MovieId = MovieId::new(3).unwrap();
const MOVIE_4: MovieId = MovieId::new(4).unwrap();
const JOB: JobId = JobId::new(7).unwrap();
const EPISODE_TARGET: MediaTarget = MediaTarget::Episode {
    series: SERIES,
    episode: EPISODE,
};

/// One write's receipt and the exact JSON it must serialise to.
fn sample<O: Operation>(ids: ReceiptIds, expected: Value) -> (&'static str, Receipt, Value) {
    (O::SPEC.name, Receipt::new::<O>(ids), expected)
}

/// One sample per write operation. The webhook test returns Bazarr's own
/// result instead of a receipt.
#[expect(
    clippy::too_many_lines,
    reason = "one flat row per write operation reads better than splitting it"
)]
fn receipt_table() -> Vec<(&'static str, Receipt, Value)> {
    vec![
        sample::<system::RunSystemTask>(
            ReceiptIds::Tasks(vec!["update_series".to_owned()]),
            json!({"operation": "run_system_task", "taskIds": ["update_series"], "count": 1, "queued": false}),
        ),
        sample::<system::ClearSystemLogs>(
            ReceiptIds::None,
            json!({"operation": "clear_system_logs", "count": 0, "queued": false}),
        ),
        sample::<system::ControlSystemJob>(
            ReceiptIds::Jobs(vec![JOB]),
            json!({"operation": "control_system_job", "jobIds": [7], "count": 1, "queued": false}),
        ),
        sample::<system::EmptySystemJobQueue>(
            ReceiptIds::Queues(vec!["failed".to_owned()]),
            json!({"operation": "empty_system_job_queue", "queueNames": ["failed"], "count": 1, "queued": false}),
        ),
        sample::<system::DeleteSystemJob>(
            ReceiptIds::Jobs(vec![JOB]),
            json!({"operation": "delete_system_job", "jobIds": [7], "count": 1, "queued": false}),
        ),
        sample::<system::CreateSystemBackup>(
            ReceiptIds::None,
            json!({"operation": "create_system_backup", "count": 0, "queued": true}),
        ),
        sample::<system::DeleteSystemBackup>(
            ReceiptIds::Backups(vec!["bazarr_backup.zip".to_owned()]),
            json!({"operation": "delete_system_backup", "backupNames": ["bazarr_backup.zip"], "count": 1, "queued": false}),
        ),
        sample::<system::DismissSystemAnnouncement>(
            ReceiptIds::Announcements(vec!["abc123".to_owned()]),
            json!({"operation": "dismiss_system_announcement", "announcementHashes": ["abc123"], "count": 1, "queued": false}),
        ),
        sample::<library::ScanDisk>(
            LibraryRef::Series(SERIES).into(),
            json!({"operation": "scan_disk", "seriesIds": [1], "count": 1, "queued": false}),
        ),
        sample::<library::SearchMissing>(
            LibraryRef::Series(SERIES).into(),
            json!({"operation": "search_missing", "seriesIds": [1], "count": 1, "queued": false}),
        ),
        sample::<library::SyncMetadata>(
            LibraryRef::Series(SERIES).into(),
            json!({"operation": "sync_metadata", "seriesIds": [1], "count": 1, "queued": false}),
        ),
        sample::<library::SearchWanted>(
            ReceiptIds::None,
            json!({"operation": "search_wanted", "count": 0, "queued": false}),
        ),
        sample::<library::ScanDisk>(
            LibraryRef::Movie(MOVIE).into(),
            json!({"operation": "scan_disk", "movieIds": [3], "count": 1, "queued": false}),
        ),
        sample::<library::SearchMissing>(
            LibraryRef::Movie(MOVIE).into(),
            json!({"operation": "search_missing", "movieIds": [3], "count": 1, "queued": false}),
        ),
        sample::<library::SyncMetadata>(
            LibraryRef::Movie(MOVIE).into(),
            json!({"operation": "sync_metadata", "movieIds": [3], "count": 1, "queued": false}),
        ),
        sample::<blacklist::AddBlacklist>(
            EPISODE_TARGET.into(),
            json!({"operation": "add_blacklist", "episodeIds": [10], "count": 1, "queued": false}),
        ),
        sample::<blacklist::DeleteBlacklist>(
            ReceiptIds::Subtitles(vec!["abc".to_owned()]),
            json!({"operation": "delete_blacklist", "subtitleIds": ["abc"], "count": 1, "queued": false}),
        ),
        sample::<library::SetProfile>(
            ReceiptIds::Series(vec![SERIES, SERIES_2]),
            json!({"operation": "set_profile", "seriesIds": [1, 2], "count": 2, "queued": false}),
        ),
        sample::<library::SetProfile>(
            ReceiptIds::Movies(vec![MOVIE]),
            json!({"operation": "set_profile", "movieIds": [3], "count": 1, "queued": false}),
        ),
        sample::<library::ClearProfile>(
            ReceiptIds::Series(vec![SERIES]),
            json!({"operation": "clear_profile", "seriesIds": [1], "count": 1, "queued": false}),
        ),
        sample::<library::ClearProfile>(
            ReceiptIds::Movies(vec![MOVIE, MOVIE_4]),
            json!({"operation": "clear_profile", "movieIds": [3, 4], "count": 2, "queued": false}),
        ),
        sample::<providers::GrabSubtitles>(
            MediaTarget::Movie(MOVIE).into(),
            json!({"operation": "grab_subtitles", "movieIds": [3], "count": 1, "queued": false}),
        ),
        sample::<providers::ResetProviders>(
            ReceiptIds::None,
            json!({"operation": "reset_providers", "count": 0, "queued": false}),
        ),
        sample::<subtitles::SyncSubtitles>(
            MediaRef::Episode(EPISODE).into(),
            json!({"operation": "sync_subtitles", "episodeIds": [10], "count": 1, "queued": true}),
        ),
        sample::<subtitles::TranslateSubtitles>(
            MediaRef::Movie(MOVIE).into(),
            json!({"operation": "translate_subtitles", "movieIds": [3], "count": 1, "queued": true}),
        ),
        sample::<subtitles::ExtractSubtitles>(
            MediaRef::Episode(EPISODE).into(),
            json!({"operation": "extract_subtitles", "episodeIds": [10], "count": 1, "queued": true}),
        ),
        sample::<subtitles::ApplySubtitlesMod>(
            MediaRef::Movie(MOVIE).into(),
            json!({"operation": "apply_subtitles_mod", "movieIds": [3], "count": 1, "queued": false}),
        ),
        sample::<subtitles::DownloadSubtitles>(
            EPISODE_TARGET.into(),
            json!({"operation": "download_subtitles", "episodeIds": [10], "count": 1, "queued": false}),
        ),
        sample::<subtitles::DeleteSubtitles>(
            MediaTarget::Movie(MOVIE).into(),
            json!({"operation": "delete_subtitles", "movieIds": [3], "count": 1, "queued": false}),
        ),
        sample::<subtitles::UploadSubtitles>(
            EPISODE_TARGET.into(),
            json!({"operation": "upload_subtitles", "episodeIds": [10], "count": 1, "queued": false}),
        ),
    ]
}

#[test]
fn every_write_receipt_serialises_to_its_exact_json() {
    for (name, receipt, expected) in receipt_table() {
        assert_eq!(serde_json::to_value(&receipt).unwrap(), expected, "{name}");
    }
}

#[test]
fn every_write_operation_has_a_receipt_row() {
    let writes: BTreeSet<&str> = specs()
        .into_iter()
        .filter(|spec| !spec.policy.read_only && spec.name != system::TestSystemWebhook::SPEC.name)
        .map(|spec| spec.name)
        .collect();
    let rows: BTreeSet<&str> = receipt_table().iter().map(|(name, ..)| *name).collect();
    assert_eq!(rows, writes);
}

#[test]
fn a_receipt_counts_its_ids_and_takes_queued_from_the_spec() {
    let receipt = Receipt::new::<subtitles::SyncSubtitles>(ReceiptIds::Episodes(vec![EPISODE]));
    assert_eq!(receipt.operation(), "sync_subtitles");
    assert_eq!(receipt.count(), 1);
    assert!(receipt.queued());
    assert_eq!(receipt.ids().key(), Some("episodeIds"));
    assert_eq!(receipt.ids().values(), vec!["10".to_owned()]);
}
