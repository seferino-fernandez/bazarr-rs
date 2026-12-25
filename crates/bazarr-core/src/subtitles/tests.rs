use super::upload::upload_filename;
use super::*;
use crate::Error;
use crate::models::EpisodeId;
use crate::models::MediaRef;
use crate::test_support::*;
use std::assert_matches;
use std::io::Write;
use std::path::Path;
use std::task::Poll;

#[test]
fn sync_ratio_rejects_min_score_above_one() {
    let err = SyncRatio::for_option("quality_min_score", 1.5).unwrap_err();
    assert_matches!(
        err,
        Error::InvalidInput {
            field: "quality_min_score",
            ..
        }
    );
    assert_eq!(
        err.to_string(),
        "invalid quality_min_score: must be between 0.0 and 1.0, got 1.5"
    );
}

#[test]
fn sync_ratio_accepts_both_bounds() {
    for value in [0.0, 1.0] {
        let ratio = SyncRatio::try_from(value).unwrap();
        assert_eq!(ratio.get().to_bits(), value.to_bits(), "{value}");
    }
}

#[test]
fn sync_ratio_rejects_negative_framerate_deviation() {
    let err = SyncRatio::for_option("quality_max_framerate_deviation", -0.1).unwrap_err();
    assert_eq!(
        err.to_string(),
        "invalid quality_max_framerate_deviation: must be between 0.0 and 1.0, got -0.1"
    );
}

#[test]
fn sync_ratio_rejects_nan() {
    SyncRatio::try_from(f64::NAN).unwrap_err();
}

#[test]
fn subtitle_mod_checks_only_the_case_sensitive_name() {
    for accepted in ["remove_HI", "OCR_fixes", "change_FPS(from=23.976,to=25)"] {
        assert_eq!(accepted.parse::<SubtitleMod>().unwrap().as_str(), accepted);
    }
    for refused in ["sync", "remove_hi", "remove_HI ", "(ms=500)", ""] {
        refused.parse::<SubtitleMod>().unwrap_err();
    }
}

#[test]
fn translate_source_maps_a_path() {
    assert_eq!(
        TranslateSource::from_parts(Some("/tv/ep.en.srt".to_string()), None).unwrap(),
        TranslateSource::Path("/tv/ep.en.srt".to_string())
    );
}

#[test]
fn translate_source_maps_a_subtitles_id() {
    assert_eq!(
        TranslateSource::from_parts(None, Some(42)).unwrap(),
        TranslateSource::Embedded { subtitles_id: 42 }
    );
}

#[test]
fn translate_source_rejects_both_and_neither() {
    for (path, subtitles_id) in [(Some("/tv/ep.en.srt".to_string()), Some(42)), (None, None)] {
        let err = TranslateSource::from_parts(path, subtitles_id).unwrap_err();
        assert_matches!(
            err,
            Error::InvalidInput {
                field: "source",
                ..
            },
            "{subtitles_id:?}"
        );
        assert_eq!(
            err.to_string(),
            "invalid source: exactly one of path or subtitles_id is required",
            "{subtitles_id:?}"
        );
    }
}

#[test]
fn upload_filename_extracts_basename() {
    assert_eq!(
        upload_filename(Path::new("/tmp/sub.srt")).unwrap(),
        "sub.srt"
    );
}

#[test]
fn upload_filename_rejects_pathless() {
    let err = upload_filename(Path::new("/")).unwrap_err();
    assert_eq!(
        err.to_string(),
        "invalid path: subtitle path / has no filename"
    );
}

#[test]
fn subtitle_upload_returns_name_size_and_contents() {
    let content = b"1\n00:00:01,000 --> 00:00:02,000\nhi\n";
    let mut file = tempfile::Builder::new().suffix(".srt").tempfile().unwrap();
    file.write_all(content).unwrap();
    let upload = SubtitleUpload::from_path(file.path()).unwrap();
    assert_eq!(
        upload.filename(),
        file.path().file_name().unwrap().to_string_lossy()
    );
    assert_eq!(upload.size(), 35);
    assert_eq!(upload.into_contents().unwrap().1, content);
}

#[test]
fn subtitle_upload_errors_on_missing_file() {
    let err = SubtitleUpload::from_path(Path::new("/no/such/file.srt")).unwrap_err();
    assert_eq!(
        err.to_string(),
        "invalid path: subtitle file /no/such/file.srt could not be read: entity not found"
    );
}

/// Writes `content` to a temp file named with `suffix`.
fn subtitle_file(suffix: &str, content: &[u8]) -> tempfile::NamedTempFile {
    let mut file = tempfile::Builder::new().suffix(suffix).tempfile().unwrap();
    file.write_all(content).unwrap();
    file
}

/// The runtime has one thread for blocking work, and the test keeps it busy,
/// so an open that runs there is still pending after its first poll.
#[test]
fn subtitle_upload_open_leaves_the_async_thread_free() {
    let file = subtitle_file(".srt", b"hi\n");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .max_blocking_threads(1)
        .build()
        .unwrap();
    runtime.block_on(async {
        let (release, held) = std::sync::mpsc::channel();
        let busy = tokio::task::spawn_blocking(move || held.recv());
        let mut open = std::pin::pin!(SubtitleUpload::open(file.path()));
        std::future::poll_fn(|cx| {
            assert!(open.as_mut().poll(cx).is_pending());
            Poll::Ready(())
        })
        .await;
        release.send(()).unwrap();
        busy.await.unwrap().unwrap();
        assert_eq!(open.await.unwrap().size(), 3);
    });
}

#[test]
fn subtitle_upload_accepts_uppercase_extension() {
    let file = subtitle_file(".SRT", b"hi\n");
    let upload = SubtitleUpload::from_path(file.path()).unwrap();
    assert_eq!(
        Path::new(upload.filename()).extension(),
        Some("SRT".as_ref())
    );
    assert_eq!(upload.into_contents().unwrap().1, b"hi\n");
}

#[test]
fn subtitle_upload_accepts_every_bazarr_extension() {
    for ext in [
        ".srt", ".sub", ".smi", ".txt", ".ssa", ".ass", ".mpl", ".vtt",
    ] {
        let file = subtitle_file(ext, b"hi\n");
        SubtitleUpload::from_path(file.path()).unwrap();
    }
}

#[test]
fn subtitle_upload_rejects_unsupported_extension() {
    let file = subtitle_file(".bin", b"hi\n");
    let err = SubtitleUpload::from_path(file.path()).unwrap_err();
    assert!(err.to_string().contains("unsupported extension"), "{err}");
}

#[test]
fn subtitle_upload_rejects_missing_extension() {
    let file = subtitle_file("", b"hi\n");
    let err = SubtitleUpload::from_path(file.path()).unwrap_err();
    assert!(err.to_string().contains("unsupported extension"), "{err}");
}

/// The extension is checked before the filesystem, so a missing file with a
/// bad extension reports the extension rather than an I/O error.
#[test]
fn subtitle_upload_checks_extension_before_filesystem() {
    let err = SubtitleUpload::from_path(Path::new("/no/such/file.bin")).unwrap_err();
    assert!(err.to_string().contains("unsupported extension"), "{err}");
}

#[test]
fn subtitle_upload_rejects_directory() {
    let dir = tempfile::Builder::new().suffix(".srt").tempdir().unwrap();
    let err = SubtitleUpload::from_path(dir.path()).unwrap_err();
    assert!(err.to_string().ends_with("is not a regular file"), "{err}");
}

/// Opening a FIFO for reading blocks until a writer appears, so this test
/// hangs rather than fails if the pre-open type check is removed.
#[cfg(target_os = "linux")]
#[test]
fn subtitle_upload_rejects_fifo() {
    use rustix::fs::{CWD, Mode, mkfifoat};

    let dir = tempfile::tempdir().unwrap();
    let fifo = dir.path().join("pipe.srt");
    mkfifoat(CWD, &fifo, Mode::RUSR | Mode::WUSR).unwrap();
    let err = SubtitleUpload::from_path(&fifo).unwrap_err();
    assert!(err.to_string().ends_with("is not a regular file"), "{err}");
}

/// `/dev/zero` never ends, so it must be refused by type without reading.
/// A symlink gives it an accepted extension.
#[cfg(unix)]
#[test]
fn subtitle_upload_rejects_dev_zero_by_type() {
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("zero.srt");
    std::os::unix::fs::symlink("/dev/zero", &link).unwrap();
    let err = SubtitleUpload::from_path(&link).unwrap_err();
    assert!(err.to_string().ends_with("is not a regular file"), "{err}");
}

#[test]
fn subtitle_upload_accepts_file_at_size_limit() {
    let limit = usize::try_from(MAX_SUBTITLE_UPLOAD_BYTES).unwrap();
    let file = subtitle_file(".srt", &vec![b'a'; limit]);
    let upload = SubtitleUpload::from_path(file.path()).unwrap();
    assert_eq!(upload.size(), MAX_SUBTITLE_UPLOAD_BYTES);
    assert_eq!(upload.into_contents().unwrap().1.len(), limit);
}

#[test]
fn subtitle_upload_rejects_file_over_size_limit() {
    let over = usize::try_from(MAX_SUBTITLE_UPLOAD_BYTES + 1).unwrap();
    let file = subtitle_file(".srt", &vec![b'a'; over]);
    let err = SubtitleUpload::from_path(file.path()).unwrap_err();
    assert!(
        err.to_string().ends_with("exceeds the 2 MiB upload limit"),
        "{err}"
    );
}

#[test]
fn decodes_subtitle_tracks() {
    let tracks = decode(
        &build::subtitles_tracks(
            "/tv/ep.en.srt",
            Some(MediaRef::Episode(EpisodeId::new(10).unwrap())),
        ),
        "subtitles_tracks",
    );
    assert_eq!(
        tracks.audio_tracks.as_deref().unwrap()[0].stream.as_deref(),
        Some("a:0")
    );
    assert_eq!(
        tracks.embedded_subtitles_tracks.as_deref().unwrap()[0].hearing_impaired,
        Some(true)
    );
    assert_eq!(
        tracks.external_subtitles_tracks.as_deref().unwrap()[0]
            .path
            .as_deref(),
        Some("/tv/ep.es.srt")
    );
}

#[test]
fn decodes_subtitle_info() {
    let info = decode(
        &build::subtitles_info(std::iter::empty::<&str>()),
        "subtitles_info",
    );
    assert_eq!(info.len(), 2);
    assert_eq!(info[0].subtitle_language.as_deref(), Some("English"));
    assert_eq!(info[0].season, Some(1));
    assert_eq!(info[0].episode, Some(2));
}

#[test]
fn decodes_subtitle_cues_with_nested_times() {
    let cues = decode(
        &build::subtitles_contents("/tv/ep.en.srt"),
        "subtitles_contents",
    );
    assert_eq!(cues[0].index, Some(1));
    assert_eq!(cues[0].content.as_deref(), Some("Hello"));
    assert_eq!(cues[0].start.as_ref().unwrap().total_seconds, Some(1));
    assert_eq!(cues[0].end.as_ref().unwrap().microseconds, Some(500_000));
}

fn cues_json(cues: &[SubtitleCue]) -> serde_json::Value {
    serde_json::to_value(cues).unwrap()
}

#[test]
fn cue_window_keeps_the_same_cues_as_slicing_the_whole_file() {
    let all = decode(
        &build::subtitles_contents("/tv/ep.en.srt"),
        "subtitles_contents_many",
    );
    assert_eq!(all.len(), 7);
    for (start, length) in [
        (0, 3),
        (2, 3),
        (4, 3),
        (5, 3),
        (6, 1),
        (7, 3),
        (10, 3),
        (0, 100),
    ] {
        let window = decode(
            &build::subtitles_contents_window("/tv/ep.en.srt", start, length),
            "subtitles_contents_many",
        );
        let expected: Vec<SubtitleCue> = all.iter().skip(start).take(length).cloned().collect();
        assert_eq!(window.total, 7, "start {start}, length {length}");
        assert_eq!(
            cues_json(&window.cues),
            cues_json(&expected),
            "start {start}, length {length}"
        );
    }
}

#[test]
fn cue_window_sends_the_same_request_as_the_whole_file() {
    let whole = wire(build::subtitles_contents("/tv/a b.en.srt"));
    let window = wire(build::subtitles_contents_window("/tv/a b.en.srt", 3, 2));
    assert_eq!(
        window,
        Wire {
            decode: crate::call::DecodeKind::Window,
            ..whole
        }
    );
}

#[test]
fn cue_window_skips_cues_outside_the_window_without_decoding_them() {
    // The second element is not a cue, but it lies outside the window.
    let body = br#"{"data": [{"index": 1}, "not a cue", {"index": 3}], "extra": [1]}"#;
    let request = build::subtitles_contents_window("/tv/ep.en.srt", 2, 5);
    let window = request.decode.apply(body).unwrap();
    assert_eq!(window.total, 3);
    assert_eq!(window.cues.len(), 1);
    assert_eq!(window.cues[0].index, Some(3));
}

#[test]
fn cue_window_rejects_what_the_whole_file_decode_rejects() {
    for body in [
        &br#"{"data": [{"index": "one"}]}"#[..],
        br#"{"data": null}"#,
        br#"{"total": 1}"#,
        br#"{"data": [], "data": []}"#,
        br#"{"data": []} trailing"#,
        br"[]",
        br#"[[{"index": 1}], 2]"#,
        br#"{"data": {"index": 1}}"#,
    ] {
        let whole = build::subtitles_contents("/tv/ep.en.srt")
            .decode
            .apply(body);
        let window = build::subtitles_contents_window("/tv/ep.en.srt", 0, 10)
            .decode
            .apply(body);
        assert!(whole.is_err(), "{}", String::from_utf8_lossy(body));
        assert_eq!(
            window.unwrap_err().to_string(),
            whole.unwrap_err().to_string(),
            "{}",
            String::from_utf8_lossy(body)
        );
    }
}
