use crate::Error;
use crate::models::{AsSent, SubtitleFlags};
use serde::Deserialize;
use serde::Serialize;
use std::str::FromStr;

/// Selects the source subtitle for the `translate` action.
///
/// Bazarr translates either an external subtitle file or an embedded track;
/// exactly one of `path` or `subtitles_id` is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslateSource {
    /// Translates the external subtitle file at this path.
    Path(String),
    /// Translates the embedded subtitle whose upstream id is `subtitles_id`.
    ///
    /// The id is [`Subtitle::id`](crate::models::Subtitle::id) on an embedded entry of the item's
    /// `subtitles` list (Bazarr 1.6.2 and later).
    Embedded {
        /// Identifies the embedded subtitle by its upstream id.
        subtitles_id: i64,
    },
}

impl TranslateSource {
    /// Resolves the source from separate path and subtitles-id inputs.
    ///
    /// Bazarr translates either an external file at `path` or an embedded
    /// track identified by `subtitles_id`, so exactly one of them must be given.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::Error;
    /// use bazarr_core::models::TranslateSource;
    ///
    /// assert_eq!(
    ///     TranslateSource::from_parts(Some("/tv/ep.en.srt".to_string()), None)?,
    ///     TranslateSource::Path("/tv/ep.en.srt".to_string()),
    /// );
    /// assert_eq!(
    ///     TranslateSource::from_parts(None, Some(42))?,
    ///     TranslateSource::Embedded { subtitles_id: 42 },
    /// );
    /// assert!(matches!(
    ///     TranslateSource::from_parts(None, None),
    ///     Err(Error::InvalidInput { field: "source", .. }),
    /// ));
    /// # Ok::<(), Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] when both or neither of `path`
    /// and `subtitles_id` are given.
    pub fn from_parts(path: Option<String>, subtitles_id: Option<i64>) -> crate::Result<Self> {
        match (path, subtitles_id) {
            (Some(path), None) => Ok(TranslateSource::Path(path)),
            (None, Some(subtitles_id)) => Ok(TranslateSource::Embedded { subtitles_id }),
            _ => Err(Error::invalid_input(
                "source",
                "exactly one of path or subtitles_id is required",
            )),
        }
    }
}

/// Holds a subtitle sync quality ratio, always within `0.0..=1.0`.
///
/// `quality_min_score` and `quality_max_framerate_deviation` are fractions
/// Bazarr expects between `0.0` and `1.0` inclusive. `NaN` is out of range.
///
/// # Examples
///
/// ```
/// use bazarr_core::Error;
/// use bazarr_core::models::SyncRatio;
///
/// let ratio = SyncRatio::try_from(0.8)?;
/// assert_eq!(ratio.get().to_string(), "0.8");
/// let err = SyncRatio::for_option("quality_min_score", 1.5).unwrap_err();
/// assert_eq!(err.to_string(), "invalid quality_min_score: must be between 0.0 and 1.0, got 1.5");
/// # Ok::<(), Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncRatio(f64);

impl SyncRatio {
    /// Validates `value` as the sync option named `option`, so a rejection
    /// names the option the caller set.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] naming `option` when `value` is
    /// outside `0.0..=1.0` or `NaN`.
    pub fn for_option(option: &'static str, value: f64) -> crate::Result<Self> {
        if (0.0..=1.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(Error::invalid_input(
                option,
                format!("must be between 0.0 and 1.0, got {value}"),
            ))
        }
    }

    /// Returns the ratio.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

impl TryFrom<f64> for SyncRatio {
    type Error = Error;

    /// Validates a ratio not tied to a named option.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] naming `ratio` when `value` is
    /// outside `0.0..=1.0` or `NaN`.
    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Self::for_option("ratio", value)
    }
}

/// Configures optional behavior for the subtitle `sync` action.
///
/// `flags` are always sent. Every [`Option`] field is sent only when set;
/// [`Option::None`] leaves the value to Bazarr's sync settings, except where a
/// field says otherwise. These options apply only to `sync`.
#[derive(Debug, Clone, Default)]
pub struct SubtitleSyncOptions {
    /// Tags the synchronized subtitle as forced and/or hearing-impaired.
    pub flags: SubtitleFlags,
    /// Selects a video track such as `a:0` or a subtitle file as the reference.
    ///
    /// [`Option::None`] makes Bazarr synchronize against the video's default track.
    pub reference: Option<String>,
    /// Limits the allowed synchronization offset in seconds.
    pub max_offset_seconds: Option<u32>,
    /// Skips Bazarr's frame-rate correction step when `true`.
    ///
    /// Bazarr reads [`Option::None`] as `false` and corrects the frame rate,
    /// whatever its own setting says.
    pub no_fix_framerate: Option<bool>,
    /// Enables Golden-Section Search while synchronizing when `true`.
    ///
    /// Bazarr reads [`Option::None`] as `false` and leaves the search off,
    /// whatever its own setting says.
    pub gss: Option<bool>,
    /// Sets the sync quality check's minimum score, from `0.0` to `1.0`.
    pub quality_min_score: Option<SyncRatio>,
    /// Sets the sync quality check's maximum offset in seconds.
    pub quality_max_offset_seconds: Option<u32>,
    /// Sets the sync quality check's maximum frame-rate deviation, from `0.0`
    /// to `1.0`.
    pub quality_max_framerate_deviation: Option<SyncRatio>,
}

/// Configures optional behavior for the subtitle `translate` action.
///
/// Both flags and `original_format` are always sent as capitalized Python
/// booleans; `original_format` is read only by `translate`.
#[derive(Debug, Clone, Default)]
pub struct SubtitleTranslateOptions {
    /// Tags the translated subtitle as forced and/or hearing-impaired.
    pub flags: SubtitleFlags,
    /// Keeps the source subtitle's format for the translated result.
    pub original_format: bool,
}

/// Names the external subtitle a delete removes, as the target's `subtitles`
/// list describes it.
///
/// Every field is always sent; the flags as capitalized Python booleans.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubtitleDeleteOptions {
    /// Gives the subtitle's language code.
    pub language: String,
    /// Tags the subtitle as forced and/or hearing-impaired.
    pub flags: SubtitleFlags,
    /// Locates the subtitle file.
    pub path: String,
}

/// Names a subtitle modification, followed by its parameters when it takes
/// any, as in `remove_HI` or `shift_offset(ms=500)`.
///
/// Bazarr takes modifications in the same request as the `sync`,
/// `translate` and `extract` actions, so any other name would run something
/// else or rewrite the file unmodified. The case-sensitive name is checked;
/// the parameters are sent as given.
///
/// # Examples
///
/// ```
/// use bazarr_core::Error;
/// use bazarr_core::models::SubtitleMod;
///
/// let shift: SubtitleMod = "shift_offset(ms=500)".parse()?;
/// assert_eq!(shift.as_str(), "shift_offset(ms=500)");
/// assert!(matches!(
///     "translate".parse::<SubtitleMod>(),
///     Err(Error::InvalidInput { field: "mod_name", .. }),
/// ));
/// # Ok::<(), Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleMod(String);

impl SubtitleMod {
    /// The modifications Bazarr has.
    const NAMES: [&str; 11] = [
        "remove_HI",
        "OCR_fixes",
        "common",
        "remove_tags",
        "emoji",
        "fix_uppercase",
        "reverse_rtl",
        "shift_offset",
        "change_FPS",
        "two_point_fit",
        "color",
    ];

    /// Returns the modification as Bazarr takes it, parameters included.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for SubtitleMod {
    type Err = Error;

    /// Parses a modification, checking the name before any `(`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] when Bazarr has no modification of
    /// that name.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let name = value.split('(').next().unwrap_or_default();
        if Self::NAMES.contains(&name) {
            Ok(Self(value.to_owned()))
        } else {
            Err(Error::invalid_input(
                "mod_name",
                format!(
                    "unknown mod `{name}` (expected one of: {})",
                    Self::NAMES.join(", ")
                ),
            ))
        }
    }
}

impl<'de> Deserialize<'de> for SubtitleMod {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        value
            .parse()
            .map_err(|_unknown| serde::de::Error::unknown_variant(&value, &Self::NAMES))
    }
}

// Inline, so a tool schema shows the accepted names at the field.
#[cfg(feature = "schema")]
impl schemars::JsonSchema for SubtitleMod {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        std::borrow::Cow::Borrowed("SubtitleMod")
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let pattern = format!(r"^({})(\(|$)", Self::NAMES.join("|"));
        schemars::json_schema!({ "type": "string", "pattern": pattern })
    }
}

/// Configures the subtitle `mod` action: which modification to apply, and to
/// which external subtitle.
///
/// Every field is always sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleModOptions {
    /// Names the modification.
    pub mod_name: SubtitleMod,
    /// Gives the subtitle's language code.
    pub language: String,
    /// Locates the subtitle file.
    pub path: String,
}

// Subtitle read models (`GET /api/subtitles`, `/subtitles/info`,
// `/subtitles/contents`). Every field is snake_case on the wire, so unlike the
// series/movies models these carry no per-field `#[serde(rename)]`.

/// Describes an audio track returned by `GET /api/subtitles`.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct AudioTrack {
    /// Selects the stream, such as `a:0`, for use as a sync `reference`.
    pub stream: Option<String>,
    /// Names the track for display.
    pub name: Option<String>,
    /// Names the track's language for display.
    pub language: Option<String>,
}

/// Describes an embedded subtitle track returned by `GET /api/subtitles`.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct EmbeddedSubtitleTrack {
    /// Selects the stream, such as `s:0`.
    pub stream: Option<String>,
    /// Names the track for display.
    pub name: Option<String>,
    /// Names the track's language for display.
    pub language: Option<String>,
    /// Indicates whether the track is forced.
    pub forced: Option<bool>,
    /// Indicates whether the track is intended for hearing-impaired viewers.
    pub hearing_impaired: Option<bool>,
}

/// Describes an external subtitle file returned by `GET /api/subtitles`.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ExternalSubtitleTrack {
    /// Names the subtitle file.
    pub name: Option<String>,
    /// Locates the subtitle file.
    pub path: Option<String>,
    /// Names the subtitle language for display.
    pub language: Option<String>,
    /// Indicates whether the subtitle is forced.
    pub forced: Option<bool>,
    /// Indicates whether the subtitle is intended for hearing-impaired viewers.
    pub hearing_impaired: Option<bool>,
}

/// Collects a media file's audio and subtitle tracks from `GET /api/subtitles`.
///
/// This payload appears inside a `{"data": ...}` envelope. An [`AudioTrack::stream`] value
/// can be passed as a synchronization `reference`.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SubtitleTracks {
    /// Lists [`AudioTrack`] values in the media file.
    pub audio_tracks: Option<Vec<AudioTrack>>,
    /// Lists [`EmbeddedSubtitleTrack`] values in the media container.
    pub embedded_subtitles_tracks: Option<Vec<EmbeddedSubtitleTrack>>,
    /// Lists [`ExternalSubtitleTrack`] files associated with the media file.
    pub external_subtitles_tracks: Option<Vec<ExternalSubtitleTrack>>,
}

/// Describes guessed metadata for one subtitle filename.
///
/// Bazarr returns this payload from `GET /api/subtitles/info`.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct GuessitInfo {
    /// Identifies the filename that was analyzed.
    pub filename: Option<String>,
    /// Names the guessed subtitle language, or remains absent when undetermined.
    pub subtitle_language: Option<String>,
    /// Reports the guessed season number, using `0` when undetermined.
    pub season: Option<i64>,
    /// Reports the guessed episode number, using `0` when undetermined.
    pub episode: Option<i64>,
}

/// Represents a timestamp within a parsed [`SubtitleCue`].
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SubtitleTime {
    /// Reports the hours component.
    pub hours: Option<i64>,
    /// Reports the minutes component.
    pub minutes: Option<i64>,
    /// Reports the seconds component.
    pub seconds: Option<i64>,
    /// Reports whole seconds from the start of the file.
    pub total_seconds: Option<i64>,
    /// Reports the microseconds component.
    pub microseconds: Option<i64>,
}

/// Represents one parsed subtitle cue from `GET /api/subtitles/contents`.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SubtitleCue {
    /// Identifies the cue by its one-based index within the file.
    pub index: Option<i64>,
    /// Contains cue text that may include markup.
    pub content: Option<String>,
    /// Contains proprietary or format-specific metadata carried with the cue.
    pub proprietary: Option<String>,
    /// Marks the cue's start with a [`SubtitleTime`].
    pub start: Option<SubtitleTime>,
    /// Marks the cue's end with a [`SubtitleTime`].
    pub end: Option<SubtitleTime>,
}

/// Holds one window of a subtitle file's cues and the file's cue count, from
/// [`Subtitles::contents_window`](crate::client::Subtitles::contents_window).
#[derive(Debug, Clone, Default)]
pub struct SubtitleCueWindow {
    /// Contains the cues in the window, in file order.
    pub cues: Vec<AsSent<SubtitleCue>>,
    /// Reports how many cues the whole file holds.
    pub total: usize,
}
