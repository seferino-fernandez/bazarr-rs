//! Subtitle files: download, upload, delete, sync, translate, extract, mods
//! and inspection.

use std::path::Path;

use bazarr_core::BazarrClient;
use bazarr_core::models::{
    AsSent, EpisodeId, GuessitInfo, MediaId, MediaKind, MediaRef, MediaTarget, MovieId, SeriesId,
    SubtitleDeleteOptions, SubtitleFlags, SubtitleMod, SubtitleModOptions, SubtitleSyncOptions,
    SubtitleTracks, SubtitleTranslateOptions, SubtitleUpload, SyncRatio, TranslateSource,
};
use serde::Deserialize;

#[cfg(feature = "cli")]
use crate::cli::{
    CliArgs, DownloadWording, EpisodeTarget, ExistingWording, LeafHelp, MediaArgs, MovieTarget,
    SubtitleFlagArgs, TranslateWording, UploadWording, rejected, tri_state,
};
use crate::macros::operation;
use crate::{Failure, Receipt, Result, Run, SubtitleCuesPage};

operation! {
    SyncSubtitles {
        name: "bazarr_sync_subtitles",
        title: "Sync subtitles",
        about: "Sync an external subtitle to the media's audio (ffsubsync)",
        long_about: "Sync an external subtitle to the media's audio (ffsubsync).\n\nBazarr queues the sync as a job; check `bazarr system jobs list` for the result. `--reference` is a video track like `a:0` or a subtitle file path (list tracks with `subtitles tracks list`). `--gss` and `--no-fix-framerate` are off unless given, whatever Bazarr's settings say; other unset options fall back to Bazarr's sync settings.\n\nAsks for confirmation before sending; `--yes` skips it.",
        policy: DESTRUCTIVE_EXTERNAL_ACTION,
        consequence: "Rewrites the subtitle file in place with new timings. Bazarr keeps no copy of the original, so this cannot be undone.",
        queued: true,
        cli: [["subtitles", "sync"] => SyncArgs],
        examples: ["bazarr subtitles sync --type episode --id 345 --language en --path /tv/Show/S01E01.en.srt", "bazarr subtitles sync --type movie --id 7 --language fr --path /movies/Film/Film.fr.srt --reference a:0", "bazarr -y subtitles sync --type episode --id 345 --language en --path /tv/Show/S01E01.en.srt --max-offset-seconds 120"],
        mcp: "Sync an external subtitle to the media's audio (ffsubsync). Bazarr queues the sync as a job; success means it was queued, so check `bazarr_list_system_jobs` for the result. This REWRITES the subtitle file in place and cannot be undone. `path` comes from the item's `subtitles` list; `reference` is a video track like `a:0` or a subtitle path. Omitting `gss` or `no_fix_framerate` turns it off, whatever Bazarr's settings say; other omitted options fall back to Bazarr's sync settings.",
    }
}

/// Parameters for `bazarr_sync_subtitles`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SyncSubtitleParams {
    /// Media type the subtitle belongs to.
    pub media_type: MediaKind,
    /// Sonarr episode id or Radarr movie id.
    pub id: MediaId,
    /// ISO 639-1 language code of the subtitle (e.g. `en`).
    pub language: String,
    /// Path of the external subtitle file to sync.
    pub path: String,
    /// The subtitle is forced.
    #[serde(default)]
    pub forced: bool,
    /// The subtitle is hearing-impaired.
    #[serde(default)]
    pub hi: bool,
    /// Sync reference: a video track (`a:0`) or a subtitle file path.
    #[serde(default)]
    pub reference: Option<String>,
    /// Maximum offset in seconds to allow while syncing.
    #[serde(default)]
    pub max_offset_seconds: Option<u32>,
    /// Golden-Section Search: `true` enables it; `false` or omitted leaves it
    /// off, whatever Bazarr's sync setting says.
    #[serde(default)]
    pub gss: Option<bool>,
    /// Framerate-fix step: `true` skips it; `false` or omitted runs it,
    /// whatever Bazarr's sync setting says.
    #[serde(default)]
    pub no_fix_framerate: Option<bool>,
    /// Minimum sync quality score to accept, from 0.0 to 1.0. Omitted uses
    /// Bazarr's setting; values outside the range are rejected before any
    /// request.
    #[serde(default)]
    #[cfg_attr(feature = "mcp", schemars(range(min = 0.0, max = 1.0)))]
    pub quality_min_score: Option<f64>,
    /// Maximum offset in seconds the sync quality check allows. Omitted uses
    /// Bazarr's setting.
    #[serde(default)]
    pub quality_max_offset_seconds: Option<u32>,
    /// Maximum framerate deviation the sync quality check allows, from 0.0 to
    /// 1.0. Omitted uses Bazarr's setting; values outside the range are
    /// rejected before any request.
    #[serde(default)]
    #[cfg_attr(feature = "mcp", schemars(range(min = 0.0, max = 1.0)))]
    pub quality_max_framerate_deviation: Option<f64>,
}

/// The ratio given for `option`, checked here rather than while deserializing
/// so a refusal names the option.
///
/// The refusal leaves out the value, which core's own quotes, because the MCP
/// server's argument checks repeat only words the schema lists.
fn sync_ratio(option: &'static str, value: Option<f64>) -> Result<Option<SyncRatio>> {
    value
        .map(|value| SyncRatio::for_option(option, value))
        .transpose()
        .map_err(|_out_of_range| {
            Failure::input(format!("invalid {option}: must be between 0.0 and 1.0"))
        })
}

impl SyncSubtitleParams {
    /// The minimum score and the maximum framerate deviation of the sync
    /// quality check.
    fn quality_ratios(&self) -> Result<(Option<SyncRatio>, Option<SyncRatio>)> {
        Ok((
            sync_ratio("quality_min_score", self.quality_min_score)?,
            sync_ratio(
                "quality_max_framerate_deviation",
                self.quality_max_framerate_deviation,
            )?,
        ))
    }
}

impl Run for SyncSubtitles {
    type Params = SyncSubtitleParams;
    type Output = Receipt;

    fn check(params: &SyncSubtitleParams) -> Result<()> {
        params.quality_ratios().map(drop)
    }

    async fn call(client: &BazarrClient, params: SyncSubtitleParams) -> Result<Receipt> {
        let (quality_min_score, quality_max_framerate_deviation) = params.quality_ratios()?;
        let options = SubtitleSyncOptions {
            flags: SubtitleFlags {
                forced: params.forced,
                hi: params.hi,
            },
            reference: params.reference,
            max_offset_seconds: params.max_offset_seconds,
            no_fix_framerate: params.no_fix_framerate,
            gss: params.gss,
            quality_min_score,
            quality_max_offset_seconds: params.quality_max_offset_seconds,
            quality_max_framerate_deviation,
        };
        let target = MediaRef::from((params.media_type, params.id));
        client
            .subtitles()
            .sync(target, &params.language, &params.path, &options)
            .await?;
        Ok(Receipt::new::<Self>(target.into()))
    }
}

/// Arguments of `subtitles sync`.
#[cfg(feature = "cli")]
#[derive(clap::Args)]
pub struct SyncArgs {
    /// Media type the subtitle belongs to.
    #[arg(long = "type", value_enum)]
    media_type: MediaKind,
    /// Sonarr episode id or Radarr movie id.
    #[arg(long)]
    id: MediaId,
    /// ISO 639-1 language code of the subtitle (e.g. `en`).
    #[arg(long)]
    language: String,
    /// Path of the external subtitle file to sync.
    #[arg(long)]
    path: String,
    #[command(flatten)]
    flags: SubtitleFlagArgs<ExistingWording>,
    /// Sync reference: a video track (`a:0`) or a subtitle file path.
    #[arg(long)]
    reference: Option<String>,
    /// Maximum offset in seconds to allow while syncing.
    #[arg(long = "max-offset-seconds")]
    max_offset_seconds: Option<u32>,
    #[command(flatten)]
    gss: GssArgs,
    #[command(flatten)]
    framerate: FramerateArgs,
    /// Minimum sync quality score to accept, from 0.0 to 1.0.
    #[arg(long = "quality-min-score", allow_negative_numbers = true)]
    quality_min_score: Option<f64>,
    /// Maximum offset in seconds the sync quality check allows.
    #[arg(long = "quality-max-offset-seconds")]
    quality_max_offset_seconds: Option<u32>,
    /// Maximum framerate deviation the sync quality check allows, from 0.0
    /// to 1.0.
    #[arg(
        long = "quality-max-framerate-deviation",
        allow_negative_numbers = true
    )]
    quality_max_framerate_deviation: Option<f64>,
}

/// The `--gss` / `--no-gss` pair of `subtitles sync`.
#[cfg(feature = "cli")]
#[derive(clap::Args)]
struct GssArgs {
    /// Use Golden-Section Search while syncing (off unless given).
    #[arg(long, conflicts_with = "no_gss")]
    gss: bool,
    /// Do not use Golden-Section Search while syncing (sends `gss=False`).
    #[arg(long = "no-gss")]
    no_gss: bool,
}

/// The `--no-fix-framerate` / `--fix-framerate` pair of `subtitles sync`.
#[cfg(feature = "cli")]
#[derive(clap::Args)]
struct FramerateArgs {
    /// Skip Bazarr's framerate-fix step (it runs unless this is given).
    #[arg(long = "no-fix-framerate", conflicts_with = "fix_framerate")]
    no_fix_framerate: bool,
    /// Run Bazarr's framerate-fix step (sends `no_fix_framerate=False`).
    #[arg(long = "fix-framerate")]
    fix_framerate: bool,
}

#[cfg(feature = "cli")]
impl CliArgs<SyncSubtitles> for SyncArgs {
    fn params(self) -> Result<SyncSubtitleParams> {
        // Rejected here so a bad ratio is a usage error, before any prompt.
        for (option, value) in [
            ("quality_min_score", self.quality_min_score),
            (
                "quality_max_framerate_deviation",
                self.quality_max_framerate_deviation,
            ),
        ] {
            if let Some(value) = value {
                SyncRatio::for_option(option, value).map_err(|error| rejected(&error))?;
            }
        }
        let flags = SubtitleFlags::from(self.flags);
        Ok(SyncSubtitleParams {
            media_type: self.media_type,
            id: self.id,
            language: self.language,
            path: self.path,
            forced: flags.forced,
            hi: flags.hi,
            reference: self.reference,
            max_offset_seconds: self.max_offset_seconds,
            gss: tri_state(self.gss.gss, self.gss.no_gss),
            no_fix_framerate: tri_state(
                self.framerate.no_fix_framerate,
                self.framerate.fix_framerate,
            ),
            quality_min_score: self.quality_min_score,
            quality_max_offset_seconds: self.quality_max_offset_seconds,
            quality_max_framerate_deviation: self.quality_max_framerate_deviation,
        })
    }
}

operation! {
    TranslateSubtitles {
        name: "bazarr_translate_subtitles",
        title: "Translate subtitles",
        about: "Translate a subtitle into another language (online service)",
        long_about: "Translate a subtitle into another language (online service).\n\n`--language` is the TARGET language; the source language is auto-detected. The source is either an external file (`--path`) or an embedded track (`--subtitles-id`, the item's `subtitles[].id`). Bazarr queues the translation as a job; check `bazarr system jobs list` for the result.",
        policy: EXTERNAL_ACTION,
        queued: true,
        cli: [["subtitles", "translate"] => TranslateArgs],
        mcp: "Translate a subtitle into `target_language` using an online translation service (the source language is auto-detected). The source is either an external file (`path`) or an EMBEDDED subtitle (`subtitles_id`, the `id` of an entry with `embedded_track_id` set in the item's `subtitles` list); give exactly one. Bazarr queues the translation as a job; success means it was queued, so check `bazarr_list_system_jobs` for the result.",
    }
}

/// Parameters for `bazarr_translate_subtitles`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TranslateSubtitleParams {
    /// Media type the subtitle belongs to.
    pub media_type: MediaKind,
    /// Sonarr episode id or Radarr movie id.
    pub id: MediaId,
    /// Target ISO 639-1 language code to translate into (e.g. `es`). The source
    /// language is auto-detected from the source subtitle.
    pub target_language: String,
    /// Path of the source external subtitle file, from the item's `subtitles`
    /// list. Give exactly one of `path` or `subtitles_id`.
    #[serde(default)]
    pub path: Option<String>,
    /// `id` of the source EMBEDDED subtitle (an entry with `embedded_track_id`
    /// set) in the item's `subtitles` list. Give exactly one of `path` or
    /// `subtitles_id`.
    #[serde(default)]
    pub subtitles_id: Option<i64>,
    /// Tag the result as forced.
    #[serde(default)]
    pub forced: bool,
    /// Tag the result as hearing-impaired.
    #[serde(default)]
    pub hi: bool,
    /// Keep the source subtitle's format for the result.
    #[serde(default)]
    pub original_format: bool,
}

impl Run for TranslateSubtitles {
    type Params = TranslateSubtitleParams;
    type Output = Receipt;

    fn check(params: &TranslateSubtitleParams) -> Result<()> {
        TranslateSource::from_parts(params.path.clone(), params.subtitles_id)?;
        Ok(())
    }

    async fn call(client: &BazarrClient, params: TranslateSubtitleParams) -> Result<Receipt> {
        let source = TranslateSource::from_parts(params.path, params.subtitles_id)?;
        let options = SubtitleTranslateOptions {
            flags: SubtitleFlags {
                forced: params.forced,
                hi: params.hi,
            },
            original_format: params.original_format,
        };
        let target = MediaRef::from((params.media_type, params.id));
        client
            .subtitles()
            .translate(target, &params.target_language, &source, &options)
            .await?;
        Ok(Receipt::new::<Self>(target.into()))
    }
}

/// Arguments of `subtitles translate`.
#[cfg(feature = "cli")]
#[derive(clap::Args)]
#[command(group(
    clap::ArgGroup::new("source")
        .required(true)
        .args(["path", "subtitles_id"])
))]
pub struct TranslateArgs {
    /// Media type the subtitle belongs to.
    #[arg(long = "type", value_enum)]
    media_type: MediaKind,
    /// Sonarr episode id or Radarr movie id.
    #[arg(long)]
    id: MediaId,
    /// Target ISO 639-1 language code to translate into (e.g. `es`).
    #[arg(long)]
    language: String,
    /// Path of the source external subtitle file.
    #[arg(long)]
    path: Option<String>,
    /// Upstream id of the source embedded subtitle (the item's
    /// `subtitles[].id`, e.g. from `bazarr episodes list ... --output json`).
    #[arg(long = "subtitles-id")]
    subtitles_id: Option<i64>,
    #[command(flatten)]
    flags: SubtitleFlagArgs<TranslateWording>,
    /// Keep the source subtitle's format for the result.
    #[arg(long = "original-format")]
    original_format: bool,
}

#[cfg(feature = "cli")]
impl CliArgs<TranslateSubtitles> for TranslateArgs {
    fn params(self) -> Result<TranslateSubtitleParams> {
        let flags = SubtitleFlags::from(self.flags);
        Ok(TranslateSubtitleParams {
            media_type: self.media_type,
            id: self.id,
            target_language: self.language,
            path: self.path,
            subtitles_id: self.subtitles_id,
            forced: flags.forced,
            hi: flags.hi,
            original_format: self.original_format,
        })
    }
}

operation! {
    ExtractSubtitles {
        name: "bazarr_extract_subtitles",
        title: "Extract embedded subtitles",
        about: "Extract an embedded subtitle track to an external subtitle file",
        long_about: "Extract an embedded subtitle track to an external subtitle file.\n\n`--subtitles-id` is the `id` of an embedded entry in the item's `subtitles[]` list (e.g. `bazarr episodes list ... --output json` or `bazarr movies list ... --output json`). Bazarr queues the extraction as a job; image-based tracks and extraction failures are reported only in that job, so check `bazarr system jobs list` for the result.",
        policy: EXTERNAL_ACTION,
        queued: true,
        cli: [["subtitles", "extract"] => ExtractArgs],
        mcp: "Extract an EMBEDDED subtitle track to an external subtitle file. `subtitles_id` is the `id` of an EMBEDDED entry (one with `embedded_track_id` set) in the item's `subtitles` list from `bazarr_list_episodes` / `bazarr_list_library`. Bazarr queues the extraction as a job: success means it was queued, not finished. Image-based tracks and extraction failures are reported only in that job, so check `bazarr_list_system_jobs` for the result.",
    }
}

/// Parameters for `bazarr_extract_subtitles`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ExtractSubtitleParams {
    /// Media type the subtitle belongs to.
    pub media_type: MediaKind,
    /// Sonarr episode id or Radarr movie id.
    pub id: MediaId,
    /// `id` of the EMBEDDED subtitle to extract: an entry with
    /// `embedded_track_id` set in the item's `subtitles` list.
    pub subtitles_id: i64,
    /// ISO 639-1 language code of the embedded subtitle (e.g. `en`).
    pub language: String,
}

impl Run for ExtractSubtitles {
    type Params = ExtractSubtitleParams;
    type Output = Receipt;

    async fn call(client: &BazarrClient, params: ExtractSubtitleParams) -> Result<Receipt> {
        let target = MediaRef::from((params.media_type, params.id));
        client
            .subtitles()
            .extract(target, params.subtitles_id, &params.language)
            .await?;
        Ok(Receipt::new::<Self>(target.into()))
    }
}

/// Arguments of `subtitles extract`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct ExtractArgs {
    /// Media type the subtitle belongs to.
    #[arg(long = "type", value_enum)]
    media_type: MediaKind,
    /// Sonarr episode id or Radarr movie id.
    #[arg(long)]
    id: MediaId,
    /// Upstream id of the embedded subtitle (the item's `subtitles[].id`).
    #[arg(long = "subtitles-id")]
    subtitles_id: i64,
    /// ISO 639-1 language code of the embedded subtitle (e.g. `en`).
    #[arg(long)]
    language: String,
}

#[cfg(feature = "cli")]
impl CliArgs<ExtractSubtitles> for ExtractArgs {
    fn params(self) -> Result<ExtractSubtitleParams> {
        Ok(ExtractSubtitleParams {
            media_type: self.media_type,
            id: self.id,
            subtitles_id: self.subtitles_id,
            language: self.language,
        })
    }
}

operation! {
    ApplySubtitlesMod {
        name: "bazarr_apply_subtitles_mod",
        title: "Apply mod to subtitles",
        about: "Apply a subtitle mod to an external subtitle",
        long_about: "Apply a subtitle mod to an external subtitle.\n\nMods: `remove_HI`, `OCR_fixes`, `common`, `remove_tags`, `emoji`, `fix_uppercase`, `reverse_rtl`, `shift_offset`, `change_FPS`, `two_point_fit`, `color`.\n\nThis rewrites the subtitle file. `remove_HI` instead deletes it and saves the result as the normal subtitle for that language, replacing that file if it exists. Bazarr keeps no copy, so this cannot be undone.\n\nAsks for confirmation before sending; `--yes` skips it.",
        policy: DESTRUCTIVE_EDIT,
        consequence: "Rewrites the subtitle file. `remove_HI` instead deletes it and saves the result as the normal subtitle for that language, replacing that file if it exists. Bazarr keeps no copy, so this cannot be undone.",
        queued: false,
        cli: [["subtitles", "apply-mod"] => ApplyModArgs],
        mcp: "Apply a subtitle mod (e.g. `remove_HI`, `OCR_fixes`, `common`) to an external subtitle. This REWRITES the subtitle file and cannot be undone. `remove_HI` instead DELETES it and saves the result as the normal subtitle for that language, replacing that file if it exists. `path` comes from the item's `subtitles` list.",
    }
}

/// Parameters for `bazarr_apply_subtitles_mod`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ApplyModParams {
    /// Media type the subtitle belongs to.
    pub media_type: MediaKind,
    /// Sonarr episode id or Radarr movie id.
    pub id: MediaId,
    /// Mod to apply. A mod's parameters go in parentheses, such as
    /// `shift_offset(ms=500)`.
    pub mod_name: SubtitleMod,
    /// ISO 639-1 language code of the subtitle (e.g. `en`).
    pub language: String,
    /// Path of the external subtitle file to modify.
    pub path: String,
}

impl Run for ApplySubtitlesMod {
    type Params = ApplyModParams;
    type Output = Receipt;

    async fn call(client: &BazarrClient, params: ApplyModParams) -> Result<Receipt> {
        let target = MediaRef::from((params.media_type, params.id));
        let options = SubtitleModOptions {
            mod_name: params.mod_name,
            language: params.language,
            path: params.path,
        };
        client.subtitles().apply_mod(target, &options).await?;
        Ok(Receipt::new::<Self>(target.into()))
    }
}

/// Arguments of `subtitles apply-mod`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct ApplyModArgs {
    /// Mod to apply. A mod's parameters go in parentheses, such as
    /// `shift_offset(ms=500)`.
    mod_name: SubtitleMod,
    /// Media type the subtitle belongs to.
    #[arg(long = "type", value_enum)]
    media_type: MediaKind,
    /// Sonarr episode id or Radarr movie id.
    #[arg(long)]
    id: MediaId,
    /// ISO 639-1 language code of the subtitle (e.g. `en`).
    #[arg(long)]
    language: String,
    /// Path of the external subtitle file to modify.
    #[arg(long)]
    path: String,
}

#[cfg(feature = "cli")]
impl CliArgs<ApplySubtitlesMod> for ApplyModArgs {
    fn params(self) -> Result<ApplyModParams> {
        Ok(ApplyModParams {
            media_type: self.media_type,
            id: self.id,
            mod_name: self.mod_name,
            language: self.language,
            path: self.path,
        })
    }
}

operation! {
    ListMediaTracks {
        name: "bazarr_list_media_tracks",
        title: "List media tracks",
        about: "List a media file's audio and subtitle tracks",
        long_about: "List a media file's audio and subtitle tracks.\n\nUse an audio track's stream (e.g. `a:0`) as a sync `--reference`.",
        policy: READ,
        queued: false,
        cli: [["subtitles", "tracks", "list"] => TracksArgs],
        mcp: "List a media file's audio, embedded-subtitle, and external-subtitle tracks. An audio track's `stream` (e.g. `a:0`) can be used as a sync reference.",
    }
}

/// Parameters for `bazarr_list_media_tracks`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TracksParams {
    /// Path of the external subtitle being worked on.
    pub subtitles_path: String,
    /// Owning Sonarr episode id (for an episode's media file).
    #[serde(default)]
    pub sonarr_episode_id: Option<EpisodeId>,
    /// Owning Radarr movie id (for a movie's media file).
    #[serde(default)]
    pub radarr_movie_id: Option<MovieId>,
}

impl TracksParams {
    /// The episode or movie that owns the media file, if one is named.
    fn media(&self) -> Result<Option<MediaRef>> {
        match (self.sonarr_episode_id, self.radarr_movie_id) {
            (Some(_), Some(_)) => Err(Failure::input(
                "give at most one of sonarr_episode_id and radarr_movie_id",
            )),
            (Some(episode), None) => Ok(Some(MediaRef::Episode(episode))),
            (None, Some(movie)) => Ok(Some(MediaRef::Movie(movie))),
            (None, None) => Ok(None),
        }
    }
}

impl Run for ListMediaTracks {
    type Params = TracksParams;
    type Output = AsSent<SubtitleTracks>;

    fn check(params: &TracksParams) -> Result<()> {
        params.media().map(drop)
    }

    async fn call(client: &BazarrClient, params: TracksParams) -> Result<AsSent<SubtitleTracks>> {
        let media = params.media()?;
        Ok(client
            .subtitles()
            .tracks(&params.subtitles_path, media)
            .await?)
    }
}

/// Arguments of `subtitles tracks list`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct TracksArgs {
    /// Path of the external subtitle being worked on.
    #[arg(long = "subtitles-path")]
    subtitles_path: String,
    /// Owning Sonarr episode id (for an episode's media file).
    #[arg(long = "episode-id")]
    episode_id: Option<EpisodeId>,
    /// Owning Radarr movie id (for a movie's media file).
    #[arg(long = "movie-id")]
    movie_id: Option<MovieId>,
}

#[cfg(feature = "cli")]
impl CliArgs<ListMediaTracks> for TracksArgs {
    fn params(self) -> Result<TracksParams> {
        if self.episode_id.is_some() && self.movie_id.is_some() {
            return Err(Failure::input(
                "give at most one of --episode-id and --movie-id",
            ));
        }
        Ok(TracksParams {
            subtitles_path: self.subtitles_path,
            sonarr_episode_id: self.episode_id,
            radarr_movie_id: self.movie_id,
        })
    }
}

operation! {
    GuessSubtitlesInfo {
        name: "bazarr_guess_subtitles_info",
        title: "Guess info from subtitle filenames",
        about: "Guess season/episode/language from subtitle filenames",
        policy: READ,
        queued: false,
        cli: [["subtitles", "guess-info"] => GuessInfoArgs],
        mcp: "Guess season, episode, and language from one or more subtitle filenames (guessit).",
    }
}

/// Parameters for `bazarr_guess_subtitles_info`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuessitParams {
    /// Subtitle filenames to analyze.
    pub filenames: Vec<String>,
}

impl Run for GuessSubtitlesInfo {
    type Params = GuessitParams;
    type Output = Vec<AsSent<GuessitInfo>>;

    async fn call(
        client: &BazarrClient,
        params: GuessitParams,
    ) -> Result<Vec<AsSent<GuessitInfo>>> {
        Ok(client.subtitles().info(&params.filenames).await?)
    }
}

/// Arguments of `subtitles guess-info`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct GuessInfoArgs {
    /// Subtitle filename to analyze (repeatable).
    #[arg(long = "filename", required = true)]
    filename: Vec<String>,
}

#[cfg(feature = "cli")]
impl CliArgs<GuessSubtitlesInfo> for GuessInfoArgs {
    fn params(self) -> Result<GuessitParams> {
        Ok(GuessitParams {
            filenames: self.filename,
        })
    }
}

operation! {
    ListSubtitlesCues {
        name: "bazarr_list_subtitles_cues",
        title: "List subtitle cues",
        about: "Print the parsed cues of a subtitle file",
        policy: READ,
        queued: false,
        cli: [["subtitles", "cues", "list"] => ListCuesArgs],
        mcp: "Read an external subtitle file's cues in windows of `length` cues (default 100, max 1000) starting at `start` (default 0). Pass `next_start` as the next `start` until it is `null`. If a window hits the `response_too_large` error, retry with a smaller `length`.",
    }
}

/// Parameters for `bazarr_list_subtitles_cues`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SubtitleCuesParams {
    /// Path of the external subtitle file to read (an item's `subtitles[].path`).
    pub subtitle_path: String,
    /// 0-based offset of the first cue to return (default 0).
    #[serde(default)]
    pub start: Option<u32>,
    /// Maximum number of cues to return (default 100, max 1000).
    #[serde(default)]
    pub length: Option<u32>,
    /// Reads every cue, ignoring `start` and `length`. Only the CLI sets it,
    /// as it prints the whole file; an MCP result must fit its budget.
    #[serde(skip)]
    pub(crate) whole_file: bool,
}

/// Default number of cues per `bazarr_list_subtitles_cues` window, small
/// enough that an ordinary file's window fits the MCP server's default
/// response budget.
const DEFAULT_CUE_WINDOW: u32 = 100;

/// Largest number of cues one `bazarr_list_subtitles_cues` window may hold.
const MAX_CUE_WINDOW: u32 = 1000;

/// Resolves the requested window length, rejecting values outside 1-1000
/// before any request is sent.
fn cue_window_length(length: Option<u32>) -> Result<usize> {
    let length = length.unwrap_or(DEFAULT_CUE_WINDOW);
    if (1..=MAX_CUE_WINDOW).contains(&length) {
        Ok(length as usize)
    } else {
        Err(Failure::input(format!(
            "length must be between 1 and {MAX_CUE_WINDOW}"
        )))
    }
}

impl SubtitleCuesParams {
    /// The first cue to return, and how many.
    fn window(&self) -> Result<(usize, usize)> {
        if self.whole_file {
            return Ok((0, usize::MAX));
        }
        let start = self.start.map_or(0, |start| start as usize);
        Ok((start, cue_window_length(self.length)?))
    }
}

impl Run for ListSubtitlesCues {
    type Params = SubtitleCuesParams;
    type Output = SubtitleCuesPage;

    fn check(params: &SubtitleCuesParams) -> Result<()> {
        params.window().map(drop)
    }

    async fn call(client: &BazarrClient, params: SubtitleCuesParams) -> Result<SubtitleCuesPage> {
        let (start, length) = params.window()?;
        // Bazarr has no server-side paging for this endpoint, so the whole file
        // is fetched and windowed here to stay under the response budget. Only
        // the window's cues are decoded.
        let window = client
            .subtitles()
            .contents_window(&params.subtitle_path, start, length)
            .await?;
        Ok(SubtitleCuesPage::new(window, start))
    }
}

/// Arguments of `subtitles cues list`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct ListCuesArgs {
    /// Path of the subtitle file to read.
    #[arg(long)]
    path: String,
}

#[cfg(feature = "cli")]
impl CliArgs<ListSubtitlesCues> for ListCuesArgs {
    fn params(self) -> Result<SubtitleCuesParams> {
        Ok(SubtitleCuesParams {
            subtitle_path: self.path,
            start: None,
            length: None,
            whole_file: true,
        })
    }
}

operation! {
    DownloadSubtitles {
        name: "bazarr_download_subtitles",
        title: "Download subtitle",
        about: "Downloads the best provider subtitle for an episode or movie",
        policy: EXTERNAL_ACTION,
        queued: true,
        cli: [["episodes", "subtitles", "download"] => DownloadArgs<EpisodeTarget>, ["movies", "subtitles", "download"] => DownloadArgs<MovieTarget>],
        examples: ["bazarr episodes subtitles download 345 --series-id 12 --language en", "bazarr episodes subtitles download 345 --series-id 12 --language en --hi", "bazarr movies subtitles download 7 --language fr --forced", "bazarr movies subtitles download 7 --language en --hi"],
        mcp: "Auto-download the best provider subtitle for an episode or movie. An existing subtitle file for the same language can be replaced, and Bazarr keeps no backup. Bazarr queues the search as a job; success means it was queued, so check `bazarr_list_system_jobs` for the result.",
    }
}

/// Parameters for `bazarr_download_subtitles`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DownloadSubtitleParams {
    /// Media type the subtitle belongs to.
    pub media_type: MediaKind,
    /// Sonarr episode id or Radarr movie id.
    pub id: MediaId,
    /// Sonarr series id of the episode. Required when `media_type` is
    /// `episode`; omit it for a movie.
    #[serde(default)]
    pub series_id: Option<SeriesId>,
    /// ISO 639-1 language code (e.g. `en`).
    pub language: String,
    /// Download a forced subtitle.
    #[serde(default)]
    pub forced: bool,
    /// Download a hearing-impaired subtitle.
    #[serde(default)]
    pub hi: bool,
}

impl DownloadSubtitleParams {
    /// The episode or movie the parameters address.
    fn target(&self) -> Result<MediaTarget> {
        Ok(MediaTarget::from_parts(
            self.media_type,
            self.id,
            self.series_id,
        )?)
    }
}

impl Run for DownloadSubtitles {
    type Params = DownloadSubtitleParams;
    type Output = Receipt;

    fn check(params: &DownloadSubtitleParams) -> Result<()> {
        params.target().map(drop)
    }

    async fn call(client: &BazarrClient, params: DownloadSubtitleParams) -> Result<Receipt> {
        let target = params.target()?;
        let flags = SubtitleFlags {
            forced: params.forced,
            hi: params.hi,
        };
        client
            .subtitles()
            .download(target, &params.language, flags)
            .await?;
        Ok(Receipt::new::<Self>(target.into()))
    }
}

/// Arguments of `episodes subtitles download` and `movies subtitles
/// download`: `T` is the [`EpisodeTarget`] or [`MovieTarget`] to
/// download for.
#[cfg(feature = "cli")]
#[derive(clap::Args)]
pub struct DownloadArgs<T: MediaArgs> {
    #[command(flatten)]
    target: T,
    /// ISO 639-1 language code (e.g. `en`).
    #[arg(long)]
    language: String,
    #[command(flatten)]
    flags: SubtitleFlagArgs<DownloadWording>,
}

#[cfg(feature = "cli")]
impl<T: MediaArgs + Send + 'static> CliArgs<DownloadSubtitles> for DownloadArgs<T> {
    fn help() -> Option<LeafHelp> {
        let about = format!("Auto-download a subtitle for {}", T::ONE);
        Some(LeafHelp {
            long_about: Some(format!(
                "{about}.\n\nAn existing subtitle file for the same language can be replaced, and \
                 Bazarr keeps no backup. Bazarr queues the search as a job; check `bazarr system \
                 jobs list` for the result."
            )),
            about,
        })
    }

    fn params(self) -> Result<DownloadSubtitleParams> {
        let (id, series_id) = self.target.ids();
        let flags = SubtitleFlags::from(self.flags);
        Ok(DownloadSubtitleParams {
            media_type: T::KIND,
            id,
            series_id,
            language: self.language,
            forced: flags.forced,
            hi: flags.hi,
        })
    }
}

operation! {
    DeleteSubtitles {
        name: "bazarr_delete_subtitles",
        title: "Delete subtitle",
        about: "Deletes a subtitle file from an episode or movie",
        policy: DELETE,
        consequence: "Deletes the subtitle file from disk. This cannot be undone.",
        queued: false,
        cli: [["episodes", "subtitles", "delete"] => DeleteSubtitlesArgs<EpisodeTarget>, ["movies", "subtitles", "delete"] => DeleteSubtitlesArgs<MovieTarget>],
        mcp: "Delete a subtitle from an episode or movie. `path` comes from the item's `subtitles` list.",
    }
}

/// Parameters for `bazarr_delete_subtitles`. `path` comes from the item's
/// `subtitles` list.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DeleteSubtitleParams {
    /// Media type the subtitle belongs to.
    pub media_type: MediaKind,
    /// Sonarr episode id or Radarr movie id.
    pub id: MediaId,
    /// Sonarr series id of the episode. Required when `media_type` is
    /// `episode`; omit it for a movie.
    #[serde(default)]
    pub series_id: Option<SeriesId>,
    /// ISO 639-1 language code (e.g. `en`).
    pub language: String,
    /// Path of the subtitle file to delete (from the item's `subtitles`).
    pub path: String,
    /// The subtitle is forced.
    #[serde(default)]
    pub forced: bool,
    /// The subtitle is hearing-impaired.
    #[serde(default)]
    pub hi: bool,
}

impl DeleteSubtitleParams {
    /// The episode or movie the parameters address.
    fn target(&self) -> Result<MediaTarget> {
        Ok(MediaTarget::from_parts(
            self.media_type,
            self.id,
            self.series_id,
        )?)
    }
}

impl Run for DeleteSubtitles {
    type Params = DeleteSubtitleParams;
    type Output = Receipt;

    fn check(params: &DeleteSubtitleParams) -> Result<()> {
        params.target().map(drop)
    }

    async fn call(client: &BazarrClient, params: DeleteSubtitleParams) -> Result<Receipt> {
        let target = params.target()?;
        let options = SubtitleDeleteOptions {
            language: params.language,
            flags: SubtitleFlags {
                forced: params.forced,
                hi: params.hi,
            },
            path: params.path,
        };
        client.subtitles().delete(target, &options).await?;
        Ok(Receipt::new::<Self>(target.into()))
    }
}

/// Arguments of `episodes subtitles delete` and `movies subtitles delete`:
/// `T` is the [`EpisodeTarget`] or [`MovieTarget`] to delete from.
#[cfg(feature = "cli")]
#[derive(clap::Args)]
pub struct DeleteSubtitlesArgs<T: MediaArgs> {
    #[command(flatten)]
    target: T,
    /// ISO 639-1 language code (e.g. `en`).
    #[arg(long)]
    language: String,
    #[arg(
        long,
        help = format!("Path of the subtitle file (from the {}'s `subtitles` list)", T::KIND)
    )]
    path: String,
    #[command(flatten)]
    flags: SubtitleFlagArgs<ExistingWording>,
}

#[cfg(feature = "cli")]
impl<T: MediaArgs + Send + 'static> CliArgs<DeleteSubtitles> for DeleteSubtitlesArgs<T> {
    fn help() -> Option<LeafHelp> {
        let about = format!("Delete a subtitle from {}", T::ONE);
        Some(LeafHelp {
            long_about: Some(format!(
                "{about}.\n\nAsks for confirmation before sending; `--yes` skips it."
            )),
            about,
        })
    }

    fn params(self) -> Result<DeleteSubtitleParams> {
        let (id, series_id) = self.target.ids();
        let flags = SubtitleFlags::from(self.flags);
        Ok(DeleteSubtitleParams {
            media_type: T::KIND,
            id,
            series_id,
            language: self.language,
            path: self.path,
            forced: flags.forced,
            hi: flags.hi,
        })
    }
}

operation! {
    UploadSubtitles {
        name: "bazarr_upload_subtitles",
        title: "Upload subtitle",
        about: "Uploads a subtitle file for an episode or movie",
        policy: EXTERNAL_ACTION,
        queued: true,
        cli: [["episodes", "subtitles", "upload"] => UploadArgs<EpisodeTarget>, ["movies", "subtitles", "upload"] => UploadArgs<MovieTarget>],
        mcp: "Upload a local subtitle file for an episode or movie. `file_path` is read on the host running this server and must keep a valid subtitle extension (.srt, .ass, ...). An existing subtitle file for the same language can be replaced, and Bazarr keeps no backup. Bazarr saves the upload in a queued job; success means the file was received, so check `bazarr_list_system_jobs` for the result.",
    }
}

/// Parameters for `bazarr_upload_subtitles`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UploadSubtitleParams {
    /// Media type the subtitle belongs to.
    pub media_type: MediaKind,
    /// Sonarr episode id or Radarr movie id.
    pub id: MediaId,
    /// Sonarr series id of the episode. Required when `media_type` is
    /// `episode`; omit it for a movie.
    #[serde(default)]
    pub series_id: Option<SeriesId>,
    /// ISO 639-1 language code (e.g. `en`).
    pub language: String,
    /// Path to the subtitle file on the server host running this MCP process.
    /// Must keep a valid subtitle extension (`.srt`, `.ass`, ...).
    pub file_path: String,
    /// Tag the uploaded subtitle as forced.
    #[serde(default)]
    pub forced: bool,
    /// Tag the uploaded subtitle as hearing-impaired.
    #[serde(default)]
    pub hi: bool,
}

impl UploadSubtitleParams {
    /// The episode or movie the parameters address.
    fn target(&self) -> Result<MediaTarget> {
        Ok(MediaTarget::from_parts(
            self.media_type,
            self.id,
            self.series_id,
        )?)
    }
}

impl Run for UploadSubtitles {
    type Params = UploadSubtitleParams;
    type Output = Receipt;

    fn check(params: &UploadSubtitleParams) -> Result<()> {
        params.target().map(drop)
    }

    async fn call(client: &BazarrClient, params: UploadSubtitleParams) -> Result<Receipt> {
        let target = params.target()?;
        let upload = SubtitleUpload::open(Path::new(&params.file_path)).await?;
        let flags = SubtitleFlags {
            forced: params.forced,
            hi: params.hi,
        };
        client
            .subtitles()
            .upload(target, &params.language, flags, upload)
            .await?;
        Ok(Receipt::new::<Self>(target.into()))
    }
}

/// Arguments of `episodes subtitles upload` and `movies subtitles upload`:
/// `T` is the [`EpisodeTarget`] or [`MovieTarget`] to upload for.
#[cfg(feature = "cli")]
#[derive(clap::Args)]
pub struct UploadArgs<T: MediaArgs> {
    #[command(flatten)]
    target: T,
    /// ISO 639-1 language code (e.g. `en`).
    #[arg(long)]
    language: String,
    /// Path to the local subtitle file to upload.
    #[arg(long)]
    file: std::path::PathBuf,
    #[command(flatten)]
    flags: SubtitleFlagArgs<UploadWording>,
}

#[cfg(feature = "cli")]
impl<T: MediaArgs + Send + 'static> CliArgs<UploadSubtitles> for UploadArgs<T> {
    fn help() -> Option<LeafHelp> {
        let about = format!("Upload a local subtitle file for {}", T::ONE);
        Some(LeafHelp {
            long_about: Some(format!(
                "{about}.\n\nThe file must keep a valid subtitle extension (`.srt`, `.ass`, \
                 ...); Bazarr validates the format from the filename. An existing subtitle file \
                 for the same language can be replaced, and Bazarr keeps no backup. Bazarr saves \
                 the upload in a queued job; check `bazarr system jobs list` for the result."
            )),
            about,
        })
    }

    fn params(self) -> Result<UploadSubtitleParams> {
        let (id, series_id) = self.target.ids();
        let flags = SubtitleFlags::from(self.flags);
        let file_path = self.file.into_os_string().into_string().map_err(|file| {
            Failure::input(format!(
                "--file {} is not valid UTF-8",
                Path::new(&file).display()
            ))
        })?;
        Ok(UploadSubtitleParams {
            media_type: T::KIND,
            id,
            series_id,
            language: self.language,
            file_path,
            forced: flags.forced,
            hi: flags.hi,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::cue_window_length;

    #[test]
    fn window_length_defaults_to_100_and_accepts_the_bounds() {
        assert_eq!(cue_window_length(None).ok(), Some(100));
        assert_eq!(cue_window_length(Some(1)).ok(), Some(1));
        assert_eq!(cue_window_length(Some(1000)).ok(), Some(1000));
    }

    #[test]
    fn window_length_outside_the_range_is_rejected() {
        for length in [0, 1001] {
            let error = cue_window_length(Some(length)).unwrap_err().to_string();
            assert!(
                error.contains("between 1 and 1000"),
                "length {length} must be rejected naming the range: {error}"
            );
        }
    }
}

#[cfg(feature = "mcp")]
pub use tool::GuessInfoToolArgs;

/// The guess tool's arguments.
#[cfg(feature = "mcp")]
mod tool {
    use bazarr_core::models::{AsSent, GuessitInfo};
    use schemars::JsonSchema;
    use serde::Deserialize;

    use super::{GuessSubtitlesInfo, GuessitParams};
    use crate::Result;
    use crate::mcp::{Items, McpOperation, PageNumber, PageSize, Window};

    /// Arguments of `bazarr_guess_subtitles_info`.
    #[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct GuessInfoToolArgs {
        /// Subtitle filenames to analyze.
        pub filenames: Vec<String>,
        /// One-based page number (default 1).
        #[serde(default)]
        pub page: Option<PageNumber>,
        /// Records per page, 1 to 100 (default 25).
        #[serde(default)]
        pub page_size: Option<PageSize>,
    }

    impl McpOperation for GuessSubtitlesInfo {
        type Args = GuessInfoToolArgs;
        type Shape = Window;
        type Result = Items<AsSent<GuessitInfo>>;

        fn params(args: GuessInfoToolArgs) -> Result<(GuessitParams, Window)> {
            let params = GuessitParams {
                filenames: args.filenames,
            };
            Ok((params, Window::new(args.page, args.page_size)))
        }

        fn result(guesses: Vec<AsSent<GuessitInfo>>, window: Window) -> Items<AsSent<GuessitInfo>> {
            window.slice(guesses)
        }
    }
}
