use crate::models::{MovieId, ProviderSubtitle, SeriesId, SubtitleLanguage};
use serde::Deserialize;
use serde::Serialize;

/// Selects the blacklist entries a delete removes: every entry, or one entry
/// by its provider and subtitle id.
///
/// A partial selector, such as a provider without a subtitle id, matches no
/// upstream row while still producing a successful response, so it cannot be
/// built.
///
/// # Examples
///
/// ```
/// use bazarr_core::Error;
/// use bazarr_core::models::{BlacklistSelector, ProviderSubtitle};
///
/// assert_eq!(BlacklistSelector::from_parts(true, None, None)?, BlacklistSelector::All);
/// assert_eq!(
///     BlacklistSelector::from_parts(false, Some("opensubtitles".into()), Some("42".into()))?,
///     BlacklistSelector::Entry(ProviderSubtitle {
///         provider: "opensubtitles".into(),
///         subs_id: "42".into(),
///     }),
/// );
/// assert!(matches!(
///     BlacklistSelector::from_parts(false, Some("opensubtitles".into()), None),
///     Err(Error::InvalidInput { field: "selector", .. }),
/// ));
/// # Ok::<(), Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlacklistSelector {
    /// Clears the entire blacklist, sent as `all=true`.
    All,
    /// Deletes the one entry with this provider and subtitle id.
    Entry(ProviderSubtitle),
}

impl BlacklistSelector {
    /// Resolves the selector from separate `all`, `provider`, and `subs_id`
    /// inputs.
    ///
    /// `all` alone selects every entry, and `provider` with `subs_id` selects
    /// one. Together they are refused, so that a caller who names one entry
    /// never clears the whole blacklist.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`](crate::Error::InvalidInput) for any other
    /// combination.
    pub fn from_parts(
        all: bool,
        provider: Option<String>,
        subs_id: Option<String>,
    ) -> crate::Result<Self> {
        match (all, provider, subs_id) {
            (true, None, None) => Ok(Self::All),
            (false, Some(provider), Some(subs_id)) => {
                Ok(Self::Entry(ProviderSubtitle { provider, subs_id }))
            }
            _ => Err(crate::Error::invalid_input(
                "selector",
                "specify either all, or both a provider and a subtitle id",
            )),
        }
    }
}

/// Describes the on-disk subtitle a blacklist add deletes: its language and
/// path, both copied from the history row that names it.
///
/// Both fields are always sent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlacklistAddOptions {
    /// Gives the subtitle's language code, sent as `language`.
    pub language: String,
    /// Locates the subtitle file, sent as `subtitles_path`.
    pub subtitles_path: String,
}

/// Describes one blacklisted subtitle returned by `GET /api/episodes/blacklist`.
///
/// The `GET` row carries neither the episode id nor the subtitle path; those come
/// from a history row when blacklisting. `timestamp` is relative
/// (e.g. `"2 days ago"`), `parsed_timestamp` absolute (e.g. `"07/09/26
/// 14:32:01"`); neither uses ISO 8601 or Unix epoch notation.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct EpisodeBlacklistEntry {
    /// Names the parent series.
    #[serde(rename = "seriesTitle")]
    pub series_title: Option<String>,
    /// Identifies the season and episode with Bazarr's label, such as `1x02`.
    pub episode_number: Option<String>,
    /// Names the episode.
    #[serde(rename = "episodeTitle")]
    pub episode_title: Option<String>,
    /// Identifies the corresponding Sonarr series.
    #[serde(rename = "sonarrSeriesId", default, with = "crate::id::zero_as_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<SeriesId>"))]
    pub sonarr_series_id: Option<SeriesId>,
    /// Names the provider that served the subtitle.
    pub provider: Option<String>,
    /// Identifies the subtitle within its provider.
    pub subs_id: Option<String>,
    /// Describes the subtitle language with a [`SubtitleLanguage`].
    pub language: Option<SubtitleLanguage>,
    /// Reports the event time relatively, such as `"2 days ago"`.
    pub timestamp: Option<String>,
    /// Reports the event time absolutely, such as `"07/09/26 14:32:01"`.
    pub parsed_timestamp: Option<String>,
}

/// Describes one blacklisted subtitle returned by `GET /api/movies/blacklist`. See
/// [`EpisodeBlacklistEntry`] for the timestamp conventions.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct MovieBlacklistEntry {
    /// Names the movie.
    pub title: Option<String>,
    /// Identifies the corresponding Radarr movie.
    #[serde(rename = "radarrId", default, with = "crate::id::zero_as_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<MovieId>"))]
    pub radarr_id: Option<MovieId>,
    /// Names the provider that served the subtitle.
    pub provider: Option<String>,
    /// Identifies the subtitle within its provider.
    pub subs_id: Option<String>,
    /// Describes the subtitle language with a [`SubtitleLanguage`].
    pub language: Option<SubtitleLanguage>,
    /// Reports the event time relatively, such as `"2 days ago"`.
    pub timestamp: Option<String>,
    /// Reports the event time absolutely, such as `"07/09/26 14:32:01"`.
    pub parsed_timestamp: Option<String>,
}
