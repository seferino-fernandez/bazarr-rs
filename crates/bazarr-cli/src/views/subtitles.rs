//! The views of the subtitle operations: the `subtitles` commands and the
//! subtitle writes of `episodes` and `movies`.

use bazarr_catalog::SubtitleCuesPage;
use bazarr_catalog::ops::subtitles::{
    self, ApplyModParams, DeleteSubtitleParams, GuessitParams, SubtitleCuesParams,
    SyncSubtitleParams, TracksParams,
};
use bazarr_core::models::{
    AsSent, GuessitInfo, MediaId, MediaKind, MediaTarget, SeriesId, SubtitleCue, SubtitleTime,
    SubtitleTracks,
};

use super::{View, receipt_views};
use crate::output::Outcome;
use crate::output::{self, ListView};

receipt_views!(
    subtitles::SyncSubtitles => |params: &SyncSubtitleParams| {
        format!("sync subtitles {} in place", params.path)
    },
    subtitles::TranslateSubtitles,
    subtitles::ExtractSubtitles,
    subtitles::ApplySubtitlesMod => |params: &ApplyModParams| {
        format!(
            "apply mod {} to subtitles {}",
            params.mod_name.as_str(), params.path
        )
    },
    subtitles::DownloadSubtitles,
    subtitles::DeleteSubtitles => |params: &DeleteSubtitleParams| {
        format!(
            "delete subtitles {} of {}",
            params.path,
            target_label(params.media_type, params.id, params.series_id)
        )
    },
    subtitles::UploadSubtitles,
);

/// Names the episode or movie the parameters address, as the confirmation
/// gate words it.
pub(super) fn target_label(kind: MediaKind, id: MediaId, series_id: Option<SeriesId>) -> String {
    MediaTarget::from_parts(kind, id, series_id).map_or_else(
        |_invalid| format!("{kind} {id}"),
        |target| target.to_string(),
    )
}

impl View for subtitles::ListMediaTracks {
    fn outcome(output: AsSent<SubtitleTracks>, _params: &TracksParams) -> Outcome {
        render_tracks(output)
    }
}

impl View for subtitles::GuessSubtitlesInfo {
    fn outcome(output: Vec<AsSent<GuessitInfo>>, _params: &GuessitParams) -> Outcome {
        render_info(output)
    }
}

impl View for subtitles::ListSubtitlesCues {
    fn outcome(output: SubtitleCuesPage, _params: &SubtitleCuesParams) -> Outcome {
        render_contents(output.cues)
    }
}

/// Columns for the unified `subtitles tracks list` view.
const TRACK_HEADERS: [&str; 7] = ["Type", "Stream", "Name", "Language", "Forced", "HI", "Path"];

const TRACK_VIEW: ListView<SubtitleTracks, 7> = ListView {
    headers: TRACK_HEADERS,
    rows: track_rows,
    empty: "No tracks found.",
};

fn render_tracks(tracks: AsSent<SubtitleTracks>) -> Outcome {
    Outcome::list(&TRACK_VIEW, tracks, |items| items)
}

fn track_rows(tracks: &SubtitleTracks) -> Vec<[String; 7]> {
    let mut rows = Vec::new();
    for track in tracks.audio_tracks.iter().flatten() {
        rows.push([
            "Audio".to_string(),
            output::cell(track.stream.as_ref()),
            output::cell(track.name.as_ref()),
            output::cell(track.language.as_ref()),
            String::new(),
            String::new(),
            String::new(),
        ]);
    }
    for track in tracks.embedded_subtitles_tracks.iter().flatten() {
        rows.push([
            "Embedded".to_string(),
            output::cell(track.stream.as_ref()),
            output::cell(track.name.as_ref()),
            output::cell(track.language.as_ref()),
            output::bool_label(track.forced).to_string(),
            output::bool_label(track.hearing_impaired).to_string(),
            String::new(),
        ]);
    }
    for track in tracks.external_subtitles_tracks.iter().flatten() {
        rows.push([
            "External".to_string(),
            String::new(),
            output::cell(track.name.as_ref()),
            output::cell(track.language.as_ref()),
            output::bool_label(track.forced).to_string(),
            output::bool_label(track.hearing_impaired).to_string(),
            output::cell(track.path.as_ref()),
        ]);
    }
    rows
}

/// Columns for the guessit `guess-info` view.
const INFO_HEADERS: [&str; 4] = ["Filename", "Language", "Season", "Episode"];

const INFO_VIEW: ListView<[AsSent<GuessitInfo>], 4> = ListView {
    headers: INFO_HEADERS,
    rows: info_rows,
    empty: "No results.",
};

fn render_info(info: Vec<AsSent<GuessitInfo>>) -> Outcome {
    Outcome::list(&INFO_VIEW, info, |items| items)
}

fn info_rows(info: &[AsSent<GuessitInfo>]) -> Vec<[String; 4]> {
    info.iter()
        .map(|guess| {
            [
                output::cell(guess.filename.as_ref()),
                output::cell(guess.subtitle_language.as_ref()),
                output::cell(guess.season.as_ref()),
                output::cell(guess.episode.as_ref()),
            ]
        })
        .collect()
}

/// Columns for the `subtitles cues list` cue view.
const CUE_HEADERS: [&str; 4] = ["#", "Start", "End", "Text"];

const CUE_VIEW: ListView<[AsSent<SubtitleCue>], 4> = ListView {
    headers: CUE_HEADERS,
    rows: cue_rows,
    empty: "No cues.",
};

fn render_contents(cues: Vec<AsSent<SubtitleCue>>) -> Outcome {
    Outcome::list(&CUE_VIEW, cues, |items| items)
}

fn cue_rows(cues: &[AsSent<SubtitleCue>]) -> Vec<[String; 4]> {
    cues.iter()
        .map(|cue| {
            [
                output::cell(cue.index.as_ref()),
                fmt_time(cue.start.as_ref()),
                fmt_time(cue.end.as_ref()),
                output::cell(cue.content.as_ref()),
            ]
        })
        .collect()
}

/// Formats a cue timestamp as `HH:MM:SS.mmm` from its component fields; empty
/// unless the first three are known.
fn fmt_time(time: Option<&SubtitleTime>) -> String {
    let Some(&SubtitleTime {
        hours: Some(hours),
        minutes: Some(minutes),
        seconds: Some(seconds),
        microseconds,
        ..
    }) = time
    else {
        return String::new();
    };
    // Subtitle files time their cues to the millisecond at most.
    let millis = microseconds.map_or_default(|micros| format!(".{:03}", micros / 1000));
    format!("{hours:02}:{minutes:02}:{seconds:02}{millis}")
}

#[cfg(test)]
pub(crate) mod tests {
    use bazarr_core::models::{AudioTrack, EmbeddedSubtitleTrack, ExternalSubtitleTrack};

    use super::*;
    use crate::test_support::sent;

    fn tracks() -> SubtitleTracks {
        SubtitleTracks {
            audio_tracks: Some(vec![
                AudioTrack {
                    stream: Some("a:0".to_string()),
                    name: Some("Main".to_string()),
                    language: Some("en".to_string()),
                },
                AudioTrack::default(),
            ]),
            embedded_subtitles_tracks: Some(vec![EmbeddedSubtitleTrack {
                stream: Some("s:0".to_string()),
                name: None,
                language: Some("en".to_string()),
                forced: Some(true),
                hearing_impaired: Some(false),
            }]),
            external_subtitles_tracks: Some(vec![ExternalSubtitleTrack {
                name: Some("Show.en.srt".to_string()),
                path: Some("/tv/Show.en.srt".to_string()),
                language: None,
                forced: Some(false),
                hearing_impaired: Some(true),
            }]),
        }
    }

    fn info() -> Vec<AsSent<GuessitInfo>> {
        sent(&[
            GuessitInfo {
                filename: Some("Show.S01E02.mkv".to_string()),
                subtitle_language: Some("en".to_string()),
                season: Some(1),
                episode: Some(2),
            },
            GuessitInfo::default(),
        ])
    }

    fn time(hours: i64, minutes: i64, seconds: i64) -> SubtitleTime {
        SubtitleTime {
            hours: Some(hours),
            minutes: Some(minutes),
            seconds: Some(seconds),
            ..SubtitleTime::default()
        }
    }

    fn cues() -> Vec<AsSent<SubtitleCue>> {
        sent(&[
            SubtitleCue {
                index: Some(1),
                content: Some("Hello".to_string()),
                start: Some(time(0, 1, 2)),
                end: Some(SubtitleTime {
                    microseconds: Some(48_000),
                    ..time(1, 1, 5)
                }),
                ..SubtitleCue::default()
            },
            SubtitleCue::default(),
        ])
    }

    #[test]
    fn track_rows_list_audio_then_embedded_then_external() {
        assert_eq!(
            track_rows(&tracks()),
            vec![
                ["Audio", "a:0", "Main", "en", "", "", ""],
                ["Audio", "", "", "", "", "", ""],
                ["Embedded", "s:0", "", "en", "Yes", "No", ""],
                [
                    "External",
                    "",
                    "Show.en.srt",
                    "",
                    "No",
                    "Yes",
                    "/tv/Show.en.srt",
                ],
            ]
        );
    }

    #[test]
    fn track_rows_are_empty_without_tracks() {
        assert_eq!(
            track_rows(&SubtitleTracks::default()),
            [] as [[String; 7]; 0]
        );
    }

    #[test]
    fn info_rows_leave_absent_fields_empty() {
        assert_eq!(
            info_rows(&info()),
            vec![["Show.S01E02.mkv", "en", "1", "2"], ["", "", "", ""],]
        );
    }

    #[test]
    fn cue_rows_format_times_and_leave_absent_text_empty() {
        assert_eq!(
            cue_rows(&cues()),
            vec![["1", "00:01:02", "01:01:05.048", "Hello"], ["", "", "", ""],]
        );
    }
}
