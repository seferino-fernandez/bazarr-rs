use crate::models::LibraryKind;
use crate::models::{EpisodeId, MovieId, SeriesId};
use crate::wire_enum::wire_enum;
use serde::Deserialize;
use serde::Serialize;
use std::fmt;

/// Deserializes a "bool-ish" field into `Option<bool>`, tolerating the several
/// shapes Bazarr uses across versions: a real boolean, an integer (`0`/`1`), or
/// a Python bool string (`"True"`/`"False"`). A missing field or JSON `null`
/// becomes `None`. Bazarr 1.6.0, for example, sends `originalFormat` as an
/// integer where earlier versions sent a boolean.
pub(crate) fn deserialize_optional_flexible_bool<'de, D>(
    deserializer: D,
) -> Result<Option<bool>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum FlexibleBool {
        Bool(bool),
        Int(i64),
        Str(String),
    }

    Ok(match Option::<FlexibleBool>::deserialize(deserializer)? {
        None => None,
        Some(FlexibleBool::Bool(value)) => Some(value),
        Some(FlexibleBool::Int(value)) => Some(value != 0),
        Some(FlexibleBool::Str(value)) => Some(matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "true" | "1" | "yes"
        )),
    })
}

/// Wraps a successful Bazarr payload from its top-level `data` object.
#[derive(Debug, Clone, Deserialize)]
#[serde(bound = "T: serde::de::DeserializeOwned")]
pub(crate) struct Envelope<T> {
    /// Contains the wrapped payload.
    pub(crate) data: T,
}

/// Describes a wanted subtitle language that is missing from a media item.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SubtitleLanguage {
    /// Names the wanted language for display.
    pub name: Option<String>,
    /// Identifies the wanted language by its ISO 639-1 code.
    pub code2: Option<String>,
    /// Identifies the wanted language by its ISO 639-2 code.
    pub code3: Option<String>,
    /// Indicates whether a forced subtitle is wanted.
    pub forced: Option<bool>,
    /// Indicates whether a hearing-impaired subtitle is wanted.
    pub hi: Option<bool>,
}

/// Identifies one episode or movie for per-item writes.
///
/// Used by subtitle, provider-grab, and blacklist-add writes. Episodes require
/// both their series and episode ids; movies require only their movie id. Use
/// [`MediaRef`] for subtitle actions that send no series id, and [`MediaKind`]
/// for blacklist deletion, which sends no media id.
///
/// # Examples
///
/// ```
/// use bazarr_core::models::{EpisodeId, MediaTarget, MovieId, SeriesId};
///
/// let episode = MediaTarget::Episode {
///     series: SeriesId::try_from(12)?,
///     episode: EpisodeId::try_from(345)?,
/// };
/// let movie = MediaTarget::Movie(MovieId::try_from(7)?);
/// assert_ne!(episode, movie);
/// # Ok::<(), bazarr_core::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum MediaTarget {
    /// Addresses a Sonarr episode within its series.
    Episode {
        /// Identifies the episode's series.
        series: SeriesId,
        /// Identifies the episode.
        episode: EpisodeId,
    },
    /// Addresses a Radarr movie.
    Movie(MovieId),
}

impl MediaTarget {
    /// Builds a target from a flat kind, id, and optional series id, as an
    /// adapter receives them.
    ///
    /// An episode is addressed by its series and episode ids together, so
    /// `id` is the episode id and `series_id` is required. A movie is
    /// addressed by its movie id alone, so `series_id` must be absent.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::Error;
    /// use bazarr_core::models::{EpisodeId, MediaKind, MediaTarget, MovieId, SeriesId};
    ///
    /// assert_eq!(
    ///     MediaTarget::from_parts(MediaKind::Episode, 345, Some(12))?,
    ///     MediaTarget::Episode {
    ///         series: SeriesId::try_from(12)?,
    ///         episode: EpisodeId::try_from(345)?,
    ///     },
    /// );
    /// assert_eq!(
    ///     MediaTarget::from_parts(MediaKind::Movie, 7, None)?,
    ///     MediaTarget::Movie(MovieId::try_from(7)?),
    /// );
    /// assert!(matches!(
    ///     MediaTarget::from_parts(MediaKind::Episode, 345, None),
    ///     Err(Error::InvalidInput { field: "series_id", .. }),
    /// ));
    /// # Ok::<(), Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`](crate::Error::InvalidInput) for an episode without a
    /// series id, a movie with one, or an id that is not positive.
    pub fn from_parts(kind: MediaKind, id: i64, series_id: Option<i64>) -> crate::Result<Self> {
        match (kind, series_id) {
            (MediaKind::Episode, Some(series)) => Ok(Self::Episode {
                series: SeriesId::try_from(series)?,
                episode: EpisodeId::try_from(id)?,
            }),
            (MediaKind::Movie, None) => Ok(Self::Movie(MovieId::try_from(id)?)),
            _ => Err(crate::Error::invalid_input(
                "series_id",
                match kind {
                    MediaKind::Episode => "an episode needs its series id",
                    MediaKind::Movie => "a movie takes no series id",
                },
            )),
        }
    }

    /// Selects the provider-grab path for this target.
    pub(crate) fn providers_path(self) -> &'static [&'static str] {
        match self {
            Self::Episode { .. } => &["api", "providers", "episodes"],
            Self::Movie(_) => &["api", "providers", "movies"],
        }
    }

    /// Selects the per-item subtitle path for this target.
    pub(crate) fn subtitles_path(self) -> &'static [&'static str] {
        match self {
            Self::Episode { .. } => &["api", "episodes", "subtitles"],
            Self::Movie(_) => &["api", "movies", "subtitles"],
        }
    }

    /// Selects the blacklist path for this target.
    pub(crate) fn blacklist_path(self) -> &'static [&'static str] {
        match self {
            Self::Episode { .. } => MediaKind::Episode,
            Self::Movie(_) => MediaKind::Movie,
        }
        .blacklist_path()
    }

    /// Appends the per-kind ids at the endpoint's current query position.
    pub(crate) fn write_ids(self, query: &mut crate::wire::Query) -> &mut crate::wire::Query {
        match self {
            Self::Episode { series, episode } => {
                query.int("seriesid", series).int("episodeid", episode)
            }
            Self::Movie(movie) => query.int("radarrid", movie),
        }
    }
}

/// Identifies one episode or movie by its own id alone.
///
/// Used by Bazarr's subtitle actions (sync, translate, extract, and mod). Use
/// [`MediaTarget`] wherever Bazarr also needs the episode's series id.
///
/// # Examples
///
/// ```
/// use bazarr_core::models::{EpisodeId, MediaKind, MediaRef, MovieId};
///
/// assert_eq!(
///     MediaRef::try_from((MediaKind::Episode, 345))?,
///     MediaRef::Episode(EpisodeId::try_from(345)?),
/// );
/// assert_eq!(
///     MediaRef::try_from((MediaKind::Movie, 7))?,
///     MediaRef::Movie(MovieId::try_from(7)?),
/// );
/// assert!(MediaRef::try_from((MediaKind::Movie, 0)).is_err());
/// # Ok::<(), bazarr_core::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum MediaRef {
    /// Addresses a Sonarr episode without its series id.
    Episode(EpisodeId),
    /// Addresses a Radarr movie.
    Movie(MovieId),
}

impl MediaRef {
    /// Appends subtitle-action addressing at the endpoint's current query position.
    pub(crate) fn write_ids(self, query: &mut crate::wire::Query) -> &mut crate::wire::Query {
        let (kind, id) = match self {
            Self::Episode(episode) => (MediaKind::Episode, episode.get()),
            Self::Movie(movie) => (MediaKind::Movie, movie.get()),
        };
        query.fixed("type", kind.as_str()).int("id", id)
    }
}

/// Identifies one Sonarr series or one Radarr movie for per-item library actions.
///
/// Used by scan disk, search missing, and sync. Use [`LibraryKind`] for
/// library-wide operations that send no id.
///
/// # Examples
///
/// ```
/// use bazarr_core::models::{LibraryKind, LibraryRef, MovieId, SeriesId};
///
/// assert_eq!(LibraryRef::Series(SeriesId::try_from(12)?).kind(), LibraryKind::Series);
/// assert_eq!(LibraryRef::Movie(MovieId::try_from(7)?).kind(), LibraryKind::Movie);
/// # Ok::<(), bazarr_core::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryRef {
    /// Addresses a Sonarr series, sent as `seriesid`.
    Series(SeriesId),
    /// Addresses a Radarr movie, sent as `radarrid`.
    Movie(MovieId),
}

impl LibraryRef {
    /// Returns whether this is a series or a movie.
    #[must_use]
    pub const fn kind(self) -> LibraryKind {
        match self {
            Self::Series(_) => LibraryKind::Series,
            Self::Movie(_) => LibraryKind::Movie,
        }
    }

    /// Appends the per-kind id at the endpoint's current query position.
    pub(crate) fn write_id(self, query: &mut crate::wire::Query) -> &mut crate::wire::Query {
        match self {
            Self::Series(series) => query.int("seriesid", series),
            Self::Movie(movie) => query.int("radarrid", movie),
        }
    }
}

/// Renders the media as `episode <episode id>` or `movie <movie id>`.
///
/// An episode's series id is not part of the formatted output.
///
/// # Examples
///
/// ```
/// use bazarr_core::models::{EpisodeId, MediaTarget, MovieId, SeriesId};
///
/// let episode = MediaTarget::Episode {
///     series: SeriesId::try_from(12)?,
///     episode: EpisodeId::try_from(345)?,
/// };
/// assert_eq!(episode.to_string(), "episode 345");
/// assert_eq!(MediaTarget::Movie(MovieId::try_from(7)?).to_string(), "movie 7");
/// # Ok::<(), bazarr_core::Error>(())
/// ```
impl fmt::Display for MediaTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Episode { episode, .. } => write!(f, "episode {episode}"),
            Self::Movie(movie) => write!(f, "movie {movie}"),
        }
    }
}

/// Renders the media as a short subject, exactly as
/// [`MediaTarget`] does: `episode <episode id>` or `movie <movie id>`.
///
/// # Examples
///
/// ```
/// use bazarr_core::models::{EpisodeId, MediaRef, MovieId};
///
/// assert_eq!(MediaRef::Episode(EpisodeId::try_from(345)?).to_string(), "episode 345");
/// assert_eq!(MediaRef::Movie(MovieId::try_from(7)?).to_string(), "movie 7");
/// # Ok::<(), bazarr_core::Error>(())
/// ```
impl fmt::Display for MediaRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Episode(episode) => write!(f, "episode {episode}"),
            Self::Movie(movie) => write!(f, "movie {movie}"),
        }
    }
}

impl TryFrom<(MediaKind, i64)> for MediaRef {
    type Error = crate::Error;

    /// Addresses the episode or movie `id` names.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`](crate::Error::InvalidInput) when `id`
    /// is not positive.
    fn try_from((kind, id): (MediaKind, i64)) -> crate::Result<Self> {
        Ok(match kind {
            MediaKind::Episode => Self::Episode(EpisodeId::try_from(id)?),
            MediaKind::Movie => Self::Movie(MovieId::try_from(id)?),
        })
    }
}

wire_enum! {
    closed clap
    /// Identifies the kind of media: a Sonarr episode or a Radarr movie.
    ///
    /// Subtitle actions send it as the `type` query parameter of
    /// `PATCH /api/subtitles`, next to the item's own id. Blacklist deletion uses
    /// it alone to select the episode or movie blacklist, since that request sends
    /// no media id.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::MediaKind;
    ///
    /// assert_eq!(MediaKind::Episode.as_str(), "episode");
    /// assert_eq!(MediaKind::Movie.as_str(), "movie");
    /// ```
    pub enum MediaKind {
        /// A Sonarr episode, identified by its `sonarrEpisodeId` in a subtitle action.
        #[cfg_attr(
            feature = "clap",
            value(help = "A Sonarr episode (addressed by its episode id)")
        )]
        Episode = "episode",
        /// A Radarr movie, identified by its `radarrId` in a subtitle action.
        #[cfg_attr(
            feature = "clap",
            value(help = "A Radarr movie (addressed by its movie id)")
        )]
        Movie = "movie",
    }
}

impl MediaKind {
    /// Selects the blacklist path without requiring a media id.
    pub(crate) fn blacklist_path(self) -> &'static [&'static str] {
        match self {
            Self::Episode => &["api", "episodes", "blacklist"],
            Self::Movie => &["api", "movies", "blacklist"],
        }
    }
}

/// Tags a subtitle as forced and/or hearing-impaired.
///
/// Download, delete, upload, grab, sync, and translate requests all carry the
/// pair; grouping it keeps the two flags from being swapped at a call site.
/// Each endpoint keeps its own wire order and boolean spelling.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SubtitleFlags {
    /// Marks the subtitle as forced.
    pub forced: bool,
    /// Marks the subtitle as intended for hearing-impaired viewers.
    pub hi: bool,
}
