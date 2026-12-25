//! Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
//!
//! Every function here is pure: it encodes its arguments into a [`Call`]
//! and performs no I/O, so the endpoint's exact wire shape can be checked
//! without a server.

use crate::call::{Call, Decode};
use crate::window;
use crate::wire::Query;
use crate::{
    models::AsSent, models::GuessitInfo, models::MediaRef, models::MediaTarget,
    models::SubtitleCue, models::SubtitleCueWindow, models::SubtitleDeleteOptions,
    models::SubtitleFlags, models::SubtitleModOptions, models::SubtitleSyncOptions,
    models::SubtitleTracks, models::SubtitleTranslateOptions, models::SubtitleUpload,
    models::SyncRatio, models::TranslateSource,
};
use reqwest::Method;

pub(crate) fn subtitles_download(
    target: MediaTarget,
    language: &str,
    flags: SubtitleFlags,
) -> Call<()> {
    let mut q = Query::new();
    target
        .write_ids(&mut q)
        .str("language", language)
        .py_bool("forced", flags.forced)
        .py_bool("hi", flags.hi);
    Call::empty(Method::PATCH, target.subtitles_path()).query(q)
}

pub(crate) fn subtitles_delete(target: MediaTarget, options: &SubtitleDeleteOptions) -> Call<()> {
    let mut q = Query::new();
    target
        .write_ids(&mut q)
        .str("language", &options.language)
        .py_bool("forced", options.flags.forced)
        .py_bool("hi", options.flags.hi)
        .str("path", &options.path);
    Call::empty(Method::DELETE, target.subtitles_path()).query(q)
}

pub(crate) fn subtitles_upload(
    target: MediaTarget,
    language: &str,
    flags: SubtitleFlags,
    upload: SubtitleUpload,
) -> Call<()> {
    let mut q = Query::new();
    target
        .write_ids(&mut q)
        .str("language", language)
        .lower_bool("forced", flags.forced)
        .lower_bool("hi", flags.hi);
    Call::empty(Method::POST, target.subtitles_path())
        .query(q)
        .multipart("file", upload)
}

pub(crate) fn subtitles_sync(
    target: MediaRef,
    language: &str,
    path: &str,
    options: &SubtitleSyncOptions,
) -> Call<()> {
    let mut q = Query::new();
    q.fixed("action", "sync")
        .str("language", language)
        .str("path", path);
    target
        .write_ids(&mut q)
        .py_bool("forced", options.flags.forced)
        .py_bool("hi", options.flags.hi)
        .opt_str("reference", options.reference.as_deref())
        .opt_int("max_offset_seconds", options.max_offset_seconds)
        .opt_py_bool("no_fix_framerate", options.no_fix_framerate)
        .opt_py_bool("gss", options.gss)
        .opt_float(
            "quality_min_score",
            options.quality_min_score.map(SyncRatio::get),
        )
        .opt_int(
            "quality_max_offset_seconds",
            options.quality_max_offset_seconds,
        )
        .opt_float(
            "quality_max_framerate_deviation",
            options.quality_max_framerate_deviation.map(SyncRatio::get),
        );
    Call::empty(Method::PATCH, &["api", "subtitles"]).query(q)
}

pub(crate) fn subtitles_translate(
    target: MediaRef,
    target_language: &str,
    source: &TranslateSource,
    options: &SubtitleTranslateOptions,
) -> Call<()> {
    let mut q = Query::new();
    q.fixed("action", "translate")
        .str("language", target_language);
    match source {
        TranslateSource::Path(path) => q.str("path", path),
        TranslateSource::Embedded { subtitles_id } => q.int("subtitles_id", *subtitles_id),
    };
    target
        .write_ids(&mut q)
        .py_bool("forced", options.flags.forced)
        .py_bool("hi", options.flags.hi)
        .py_bool("original_format", options.original_format);
    Call::empty(Method::PATCH, &["api", "subtitles"]).query(q)
}

pub(crate) fn subtitles_extract(target: MediaRef, subtitles_id: i64, language: &str) -> Call<()> {
    let mut q = Query::new();
    q.fixed("action", "extract")
        .str("language", language)
        .int("subtitles_id", subtitles_id);
    target.write_ids(&mut q);
    Call::empty(Method::PATCH, &["api", "subtitles"]).query(q)
}

pub(crate) fn subtitles_mod(target: MediaRef, options: &SubtitleModOptions) -> Call<()> {
    let mut q = Query::new();
    q.str("action", options.mod_name.as_str())
        .str("language", &options.language)
        .str("path", &options.path);
    target.write_ids(&mut q);
    Call::empty(Method::PATCH, &["api", "subtitles"]).query(q)
}

pub(crate) fn subtitles_tracks(
    subtitles_path: &str,
    media: Option<MediaRef>,
) -> Call<AsSent<SubtitleTracks>> {
    let mut q = Query::new();
    q.str("subtitlesPath", subtitles_path);
    match media {
        Some(MediaRef::Episode(episode)) => {
            q.int("sonarrEpisodeId", episode);
        }
        Some(MediaRef::Movie(movie)) => {
            q.int("radarrMovieId", movie);
        }
        None => {}
    }
    Call::envelope(Method::GET, &["api", "subtitles"]).query(q)
}

pub(crate) fn subtitles_info(
    filenames: impl IntoIterator<Item: AsRef<str>>,
) -> Call<Vec<AsSent<GuessitInfo>>> {
    let mut q = Query::new();
    q.str_list("filenames[]", filenames);
    Call::envelope(Method::GET, &["api", "subtitles", "info"]).query(q)
}

pub(crate) fn subtitles_contents(subtitle_path: &str) -> Call<Vec<AsSent<SubtitleCue>>> {
    let mut q = Query::new();
    q.str("subtitlePath", subtitle_path);
    Call::envelope(Method::GET, &["api", "subtitles", "contents"]).query(q)
}

pub(crate) fn subtitles_contents_window(
    subtitle_path: &str,
    start: usize,
    length: usize,
) -> Call<SubtitleCueWindow> {
    subtitles_contents(subtitle_path).decode_as(Decode::Window(Box::new(move |body| {
        window::decode(body, start, length).map(|(cues, total)| SubtitleCueWindow { cues, total })
    })))
}
