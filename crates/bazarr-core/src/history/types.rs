use crate::models::{EpisodeId, MovieId, SeriesId, SubtitleLanguage};
use crate::wire_enum::wire_enum;
use serde::Deserialize;
use serde::Serialize;
use std::str::FromStr;

/// Names a Bazarr subtitle-history action.
///
/// Bazarr sends the action as a bare integer code. It serializes as
/// `{ "code": N, "label": "Download" }`, so every serialized output carries
/// both the code and its label, and it deserializes from either form, so a
/// serialized history row decodes back to the same value.
/// Labels follow Bazarr's frontend; an unrecognized code becomes
/// [`HistoryAction::Other`], which keeps the code and labels as `Unknown`. The
/// stats filter sends [`HistoryAction::code`].
///
/// [`FromStr`] parses a label case-insensitively, as the stats filter takes it.
///
/// # Examples
///
/// ```
/// use bazarr_core::models::HistoryAction;
///
/// assert_eq!("download".parse::<HistoryAction>()?, HistoryAction::Download);
/// assert_eq!("Download".parse::<HistoryAction>()?, HistoryAction::Download);
/// assert_eq!(HistoryAction::Download.code(), 1);
/// assert_eq!(HistoryAction::from_code(42), HistoryAction::Other(42));
/// assert_eq!(
///     serde_json::to_value(HistoryAction::from_code(42))?,
///     serde_json::json!({ "code": 42, "label": "Unknown" }),
/// );
/// assert_eq!(
///     serde_json::from_value::<HistoryAction>(serde_json::json!({ "code": 1, "label": "Download" }))?,
///     HistoryAction::Download,
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HistoryAction {
    /// Records a deleted subtitle (code `0`).
    Delete,
    /// Records an automatically downloaded subtitle (code `1`).
    Download,
    /// Records a manually downloaded subtitle (code `2`).
    Manual,
    /// Records an upgraded subtitle (code `3`).
    Upgrade,
    /// Records an uploaded subtitle (code `4`).
    Upload,
    /// Records a synchronized subtitle (code `5`).
    Sync,
    /// Records a translated subtitle (code `6`).
    Translated,
    /// Keeps a code Bazarr's frontend does not name.
    Other(i32),
}

impl HistoryAction {
    /// Maps a raw Bazarr action code to its action.
    ///
    /// Unrecognized codes are preserved in [`HistoryAction::Other`].
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::HistoryAction;
    ///
    /// assert_eq!(HistoryAction::from_code(1), HistoryAction::Download);
    /// assert_eq!(HistoryAction::from_code(42).code(), 42);
    /// assert_eq!(HistoryAction::from_code(42).label(), "Unknown");
    /// ```
    #[must_use]
    pub const fn from_code(code: i32) -> Self {
        match code {
            0 => Self::Delete,
            1 => Self::Download,
            2 => Self::Manual,
            3 => Self::Upgrade,
            4 => Self::Upload,
            5 => Self::Sync,
            6 => Self::Translated,
            other => Self::Other(other),
        }
    }

    /// Returns the raw Bazarr action code, which the stats filter sends.
    #[must_use]
    pub const fn code(self) -> i32 {
        match self {
            Self::Delete => 0,
            Self::Download => 1,
            Self::Manual => 2,
            Self::Upgrade => 3,
            Self::Upload => 4,
            Self::Sync => 5,
            Self::Translated => 6,
            Self::Other(code) => code,
        }
    }

    /// Returns the display label, such as `Download`, or `Unknown`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Delete => "Delete",
            Self::Download => "Download",
            Self::Manual => "Manual",
            Self::Upgrade => "Upgrade",
            Self::Upload => "Upload",
            Self::Sync => "Sync",
            Self::Translated => "Translated",
            Self::Other(_) => "Unknown",
        }
    }

    /// Lists the labels [`FromStr`] parses, in lower case and in code order.
    pub const LABELS: [&'static str; 7] = [
        "delete",
        "download",
        "manual",
        "upgrade",
        "upload",
        "sync",
        "translated",
    ];
}

impl FromStr for HistoryAction {
    type Err = crate::Error;

    /// Parses a known action label case-insensitively.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`](crate::Error::InvalidInput) when `s` is none of
    /// [`HistoryAction::LABELS`].
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match (0..)
            .zip(Self::LABELS)
            .find(|(_, label)| label.eq_ignore_ascii_case(s))
        {
            Some((code, _)) => Ok(Self::from_code(code)),
            None => Err(crate::Error::invalid_input(
                "action",
                format!(
                    "unknown action label '{s}' (expected one of: {})",
                    Self::LABELS.join(", ")
                ),
            )),
        }
    }
}

// Its doc comment is the `HistoryAction` description in JSON schemas.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(rename = "HistoryAction"))]
/// Pairs a Bazarr subtitle-history action code with its label, such as
/// `{ "code": 1, "label": "Download" }`. An unrecognized code gets the label
/// `Unknown`.
struct HistoryActionObject {
    /// Preserves the raw Bazarr action code.
    code: i32,
    /// Names the action, using `Unknown` for an unrecognized [`Self::code`].
    label: &'static str,
}

impl Serialize for HistoryAction {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        HistoryActionObject {
            code: self.code(),
            label: self.label(),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for HistoryAction {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        // Bazarr sends the bare code; the object form is this type's own
        // serialized output.
        #[derive(Deserialize)]
        #[serde(
            untagged,
            expecting = "an integer action code or a { code, label } object"
        )]
        enum Wire {
            Code(i32),
            Object { code: i32 },
        }
        Wire::deserialize(deserializer).map(|wire| match wire {
            Wire::Code(code) | Wire::Object { code } => Self::from_code(code),
        })
    }
}

#[cfg(feature = "schema")]
impl schemars::JsonSchema for HistoryAction {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        HistoryActionObject::schema_name()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        HistoryActionObject::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        HistoryActionObject::json_schema(generator)
    }
}

/// Describes one episode event returned by `GET /api/episodes/history`.
///
/// `timestamp` is a relative human string (e.g. `"2 days ago"`);
/// `parsed_timestamp` an absolute one (e.g. `"07/09/26 14:32:01"`); `score` a
/// percentage string (e.g. `"85.5%"`). None of these are ISO/epoch.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct EpisodeHistoryEntry {
    /// Describes the event with a [`HistoryAction`].
    pub action: Option<HistoryAction>,
    /// Names the parent series.
    #[serde(rename = "seriesTitle")]
    pub series_title: Option<String>,
    /// Names the episode.
    #[serde(rename = "episodeTitle")]
    pub episode_title: Option<String>,
    /// Identifies the season and episode with Bazarr's label, such as `1x02`.
    pub episode_number: Option<String>,
    /// Identifies the corresponding Sonarr series.
    #[serde(rename = "sonarrSeriesId", default, with = "crate::id::zero_as_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<SeriesId>"))]
    pub sonarr_series_id: Option<SeriesId>,
    /// Identifies the corresponding Sonarr episode.
    #[serde(rename = "sonarrEpisodeId", default, with = "crate::id::zero_as_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<EpisodeId>"))]
    pub sonarr_episode_id: Option<EpisodeId>,
    /// Indicates whether Bazarr monitors the episode.
    pub monitored: Option<bool>,
    /// Describes the event's subtitle language with a [`SubtitleLanguage`].
    pub language: Option<SubtitleLanguage>,
    /// Names the provider that served the subtitle.
    pub provider: Option<String>,
    /// Reports the match score as a percentage string, such as `"85.5%"`.
    pub score: Option<String>,
    /// Identifies the subtitle within its provider.
    pub subs_id: Option<String>,
    /// Locates the subtitle file.
    pub subtitles_path: Option<String>,
    /// Describes the event for display.
    pub description: Option<String>,
    /// Reports the event time relatively, such as `"2 days ago"`.
    pub timestamp: Option<String>,
    /// Reports the event time absolutely, such as `"07/09/26 14:32:01"`.
    pub parsed_timestamp: Option<String>,
    /// Indicates whether the subtitle is blacklisted.
    pub blacklisted: Option<bool>,
    /// Indicates whether a better subtitle is available.
    pub upgradable: Option<bool>,
    /// Lists tags on the parent series.
    pub tags: Option<Vec<String>>,
    /// Lists release attributes that matched.
    pub matches: Option<Vec<String>>,
    /// Lists release attributes that did not match.
    pub dont_matches: Option<Vec<String>>,
}

/// Describes one movie event returned by `GET /api/movies/history`. See
/// [`EpisodeHistoryEntry`] for the timestamp/score string conventions.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct MovieHistoryEntry {
    /// Describes the event with a [`HistoryAction`].
    pub action: Option<HistoryAction>,
    /// Names the movie.
    pub title: Option<String>,
    /// Identifies the corresponding Radarr movie.
    #[serde(rename = "radarrId", default, with = "crate::id::zero_as_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<MovieId>"))]
    pub radarr_id: Option<MovieId>,
    /// Indicates whether Bazarr monitors the movie.
    pub monitored: Option<bool>,
    /// Describes the event's subtitle language with a [`SubtitleLanguage`].
    pub language: Option<SubtitleLanguage>,
    /// Names the provider that served the subtitle.
    pub provider: Option<String>,
    /// Reports the match score as a percentage string, such as `"85.5%"`.
    pub score: Option<String>,
    /// Identifies the subtitle within its provider.
    pub subs_id: Option<String>,
    /// Locates the subtitle file.
    pub subtitles_path: Option<String>,
    /// Describes the event for display.
    pub description: Option<String>,
    /// Reports the event time relatively, such as `"2 days ago"`.
    pub timestamp: Option<String>,
    /// Reports the event time absolutely, such as `"07/09/26 14:32:01"`.
    pub parsed_timestamp: Option<String>,
    /// Indicates whether the subtitle is blacklisted.
    pub blacklisted: Option<bool>,
    /// Indicates whether a better subtitle is available.
    pub upgradable: Option<bool>,
    /// Lists tags on the movie.
    pub tags: Option<Vec<String>>,
    /// Lists release attributes that matched.
    pub matches: Option<Vec<String>>,
    /// Lists release attributes that did not match.
    pub dont_matches: Option<Vec<String>>,
}

/// Counts one day's history events returned by `GET /api/history/stats`.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct HistoryStatPoint {
    /// Identifies the day with the server's formatted date string.
    pub date: Option<String>,
    /// Counts history events on the day.
    pub count: Option<i64>,
}

/// Collects subtitle-history statistics from `GET /api/history/stats`.
///
/// A bare object (no `data` envelope). Each list has one point per day across
/// the requested timeframe, with missing days zero-filled, sorted ascending.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct HistoryStats {
    /// Lists per-day series counts as [`HistoryStatPoint`] values.
    pub series: Option<Vec<HistoryStatPoint>>,
    /// Lists per-day movie counts as [`HistoryStatPoint`] values.
    pub movies: Option<Vec<HistoryStatPoint>>,
}

wire_enum! {
    request clap
    /// Selects the timeframe window for `GET /api/history/stats`, sent as
    /// `timeFrame`.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::HistoryTimeFrame;
    ///
    /// assert_eq!(HistoryTimeFrame::Week.as_str(), "week");
    /// assert_eq!(HistoryTimeFrame::default().as_str(), "month");
    /// assert_eq!(HistoryTimeFrame::Trimester.as_str(), "trimester");
    /// assert_eq!(HistoryTimeFrame::Year.as_str(), "year");
    /// ```
    #[derive(Default)]
    pub enum HistoryTimeFrame {
        /// Selects the last week.
        #[cfg_attr(feature = "clap", value(help = None))]
        Week = "week",
        /// Selects the last month, which is Bazarr's default.
        #[default]
        #[cfg_attr(feature = "clap", value(help = None))]
        Month = "month",
        /// Selects the last three months.
        #[cfg_attr(feature = "clap", value(help = None))]
        Trimester = "trimester",
        /// Selects the last year.
        #[cfg_attr(feature = "clap", value(help = None))]
        Year = "year",
    }
}

/// Narrows the counts `GET /api/history/stats` returns.
///
/// Each field is sent only when set; [`Default`] sends no filter, so Bazarr
/// counts every provider and language over its default `month` window.
///
/// Without an `action`, Bazarr counts only [`HistoryAction::Download`],
/// [`HistoryAction::Manual`], and [`HistoryAction::Upgrade`] events.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryStatsOptions {
    /// Selects the window, sent as `timeFrame`.
    pub time_frame: Option<HistoryTimeFrame>,
    /// Keeps only events of this action, sent as its code.
    pub action: Option<HistoryAction>,
    /// Keeps only events from this provider.
    pub provider: Option<String>,
    /// Keeps only events in this language.
    pub language: Option<String>,
}
