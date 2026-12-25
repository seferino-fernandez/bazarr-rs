use crate::models::{EpisodeId, MovieId, ProfileId, SeriesId, SubtitleLanguage};
use crate::pagination::Paging;
use crate::shared::deserialize_optional_flexible_bool;
use crate::wire_enum::wire_enum;
use serde::Deserialize;
use serde::Serialize;
use std::fmt;
use std::str::FromStr;

/// Describes one tag in use on series or on movies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Tag {
    /// Names the tag.
    pub tag: String,
}

// Shared nested models. Bazarr marshals mixed field casing within one object
// (`sonarrSeriesId` next to `missing_subtitles`), so there is no container
// `rename_all`; only camelCase fields carry a per-field `#[serde(rename)]`.
// flask-restx marshals a declared-but-unpopulated field as `null` and newer
// Bazarr adds fields additively, so every field but a record's own id is
// optional.

/// Describes an audio language present in a media item's `audio_language` list.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct AudioLanguage {
    /// Names the language for display, such as `English`.
    pub name: Option<String>,
    /// Identifies the language by its ISO 639-1 code, such as `en`.
    pub code2: Option<String>,
    /// Identifies the language by its ISO 639-2 code, such as `eng`.
    pub code3: Option<String>,
}

/// Describes a subtitle track attached to a media item.
///
/// A `null` `path` marks a subtitle embedded in the media container rather than
/// an external file on disk.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Subtitle {
    /// Identifies the subtitle upstream; a subtitle extract and an embedded
    /// translate source take this value as `subtitles_id`.
    ///
    /// Bazarr 1.6.2 and later send it; older servers leave it [`Option::None`].
    pub id: Option<i64>,
    /// Names the subtitle language for display.
    pub name: Option<String>,
    /// Identifies the subtitle language by its ISO 639-1 code.
    pub code2: Option<String>,
    /// Identifies the subtitle language by its ISO 639-2 code.
    pub code3: Option<String>,
    /// Locates an external subtitle file, or marks an embedded track with [`Option::None`].
    pub path: Option<String>,
    /// Indicates whether the subtitle is forced.
    pub forced: Option<bool>,
    /// Indicates whether the subtitle is intended for hearing-impaired viewers.
    pub hi: Option<bool>,
    /// Reports the external subtitle file size in bytes.
    pub file_size: Option<i64>,
    /// Identifies the container track when the subtitle is embedded.
    pub embedded_track_id: Option<i64>,
}

/// Describes a series returned by `GET /api/series`.
// No `Default`: a series always has its id, and an id is never zero.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Series {
    /// Lists alternate titles for the series.
    #[serde(rename = "alternativeTitles")]
    pub alternative_titles: Option<Vec<String>>,
    /// Lists [`AudioLanguage`] values present across the series' episodes.
    pub audio_language: Option<Vec<AudioLanguage>>,
    /// Records when Bazarr added the series, in its server's local time, such as
    /// `2026-01-02 03:04:05.678901`.
    pub created_at_timestamp: Option<String>,
    /// Indicates whether the series has ended.
    pub ended: Option<bool>,
    /// Counts episode files on disk.
    #[serde(rename = "episodeFileCount")]
    pub episode_file_count: Option<u32>,
    /// Counts episodes that are still missing subtitles.
    #[serde(rename = "episodeMissingCount")]
    pub episode_missing_count: Option<u32>,
    /// Locates the series fanart image.
    pub fanart: Option<String>,
    /// Locates the series poster image.
    pub poster: Option<String>,
    /// Summarizes the series.
    pub overview: Option<String>,
    /// Locates the series directory.
    pub path: Option<String>,
    /// Identifies the series in the Internet Movie Database, such as `tt1234567`.
    #[serde(rename = "imdbId")]
    pub imdb_id: Option<String>,
    /// Records the date when the most recent episode aired.
    #[serde(rename = "lastAired")]
    pub last_aired: Option<String>,
    /// Indicates whether Bazarr monitors the series for subtitles.
    pub monitored: Option<bool>,
    /// Identifies the [`LanguageProfile`] assigned to the series.
    #[serde(rename = "profileId", default, with = "crate::id::zero_as_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<i64>"))]
    pub profile_id: Option<ProfileId>,
    /// Classifies the series as `standard`, `anime`, or `daily`.
    #[serde(rename = "seriesType")]
    pub series_type: Option<String>,
    /// Identifies the corresponding Sonarr series.
    #[serde(rename = "sonarrSeriesId")]
    pub sonarr_series_id: SeriesId,
    /// Lists tags applied to the series.
    pub tags: Option<Vec<String>>,
    /// Names the series.
    pub title: Option<String>,
    /// Identifies the series in the TV Database.
    #[serde(rename = "tvdbId")]
    pub tvdb_id: Option<i64>,
    /// Records the release year in Bazarr's string representation.
    pub year: Option<String>,
}

/// Describes an episode returned by `GET /api/episodes`.
// No `Default`: an episode always has its id, and an id is never zero.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Episode {
    /// Lists [`AudioLanguage`] values present in the episode file.
    pub audio_language: Option<Vec<AudioLanguage>>,
    /// Identifies the episode within its season.
    pub episode: Option<i32>,
    /// Lists [`SubtitleLanguage`] values still missing from the episode.
    pub missing_subtitles: Option<Vec<SubtitleLanguage>>,
    /// Indicates whether Bazarr monitors the episode for subtitles.
    pub monitored: Option<bool>,
    /// Locates the episode file.
    pub path: Option<String>,
    /// Names the episode's scene release.
    #[serde(rename = "sceneName")]
    pub scene_name: Option<String>,
    /// Identifies the episode's season.
    pub season: Option<i32>,
    /// Identifies the corresponding Sonarr episode.
    #[serde(rename = "sonarrEpisodeId")]
    pub sonarr_episode_id: EpisodeId,
    /// Identifies the corresponding Sonarr series.
    #[serde(rename = "sonarrSeriesId", default, with = "crate::id::zero_as_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<i64>"))]
    pub sonarr_series_id: Option<SeriesId>,
    /// Lists [`Subtitle`] tracks already present for the episode.
    pub subtitles: Option<Vec<Subtitle>>,
    /// Names the episode.
    pub title: Option<String>,
}

/// Describes a movie returned by `GET /api/movies`.
// No `Default`: a movie always has its id, and an id is never zero.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Movie {
    /// Lists alternate titles for the movie.
    #[serde(rename = "alternativeTitles")]
    pub alternative_titles: Option<Vec<String>>,
    /// Lists [`AudioLanguage`] values present in the movie file.
    pub audio_language: Option<Vec<AudioLanguage>>,
    /// Records when Bazarr added the movie, in its server's local time, such as
    /// `2026-01-02 03:04:05.678901`.
    pub created_at_timestamp: Option<String>,
    /// Locates the movie fanart image.
    pub fanart: Option<String>,
    /// Locates the movie poster image.
    pub poster: Option<String>,
    /// Summarizes the movie.
    pub overview: Option<String>,
    /// Locates the movie file.
    pub path: Option<String>,
    /// Records the release year in Bazarr's string representation.
    pub year: Option<String>,
    /// Identifies the movie in the Internet Movie Database, such as `tt1234567`.
    #[serde(rename = "imdbId")]
    pub imdb_id: Option<String>,
    /// Lists [`SubtitleLanguage`] values still missing from the movie.
    pub missing_subtitles: Option<Vec<SubtitleLanguage>>,
    /// Indicates whether Bazarr monitors the movie for subtitles.
    pub monitored: Option<bool>,
    /// Identifies the [`LanguageProfile`] assigned to the movie.
    #[serde(rename = "profileId", default, with = "crate::id::zero_as_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<i64>"))]
    pub profile_id: Option<ProfileId>,
    /// Identifies the corresponding Radarr movie.
    #[serde(rename = "radarrId")]
    pub radarr_id: MovieId,
    /// Names the movie's scene release.
    #[serde(rename = "sceneName")]
    pub scene_name: Option<String>,
    /// Lists [`Subtitle`] tracks already present for the movie.
    pub subtitles: Option<Vec<Subtitle>>,
    /// Lists tags applied to the movie.
    pub tags: Option<Vec<String>>,
    /// Names the movie.
    pub title: Option<String>,
}

wire_enum! {
    request clap
    /// Selects a `sort_by` column for `GET /api/series`.
    ///
    /// Bazarr silently sorts an unknown column by `title`, so the columns are
    /// typed per resource. The snake-case aliases are also accepted.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::SeriesSort;
    ///
    /// assert_eq!(SeriesSort::Title.as_str(), "title");
    /// assert_eq!(SeriesSort::Year.as_str(), "year");
    /// assert_eq!(SeriesSort::EpisodeFileCount.as_str(), "episodeFileCount");
    /// assert_eq!(SeriesSort::EpisodeMissingCount.as_str(), "episodeMissingCount");
    /// assert_eq!(SeriesSort::ProfileId.as_str(), "profileId");
    /// assert_eq!(SeriesSort::CreatedAt.as_str(), "createdAtTimestamp");
    /// assert_eq!("created_at".parse::<SeriesSort>()?, SeriesSort::CreatedAt);
    /// # Ok::<(), bazarr_core::Error>(())
    /// ```
    pub enum SeriesSort {
        /// Sorts by series title.
        #[cfg_attr(feature = "clap", value(help = "Sort by title"))]
        Title = "title",
        /// Sorts by release year.
        #[cfg_attr(feature = "clap", value(help = "Sort by year"))]
        Year = "year",
        /// Sorts by the number of episode files.
        #[cfg_attr(feature = "clap", value(help = "Sort by episode file count"))]
        EpisodeFileCount = "episodeFileCount" | "episode_file_count",
        /// Sorts by the number of episodes missing subtitles.
        #[cfg_attr(
            feature = "clap",
            value(help = "Sort by episode missing-subtitle count")
        )]
        EpisodeMissingCount = "episodeMissingCount" | "episode_missing_count",
        /// Sorts by assigned language profile.
        #[cfg_attr(feature = "clap", value(help = "Sort by language-profile id"))]
        ProfileId = "profileId" | "profile_id",
        /// Sorts by when the series was added to Bazarr.
        #[cfg_attr(feature = "clap", value(help = "Sort by when the series was added"))]
        CreatedAt = "createdAtTimestamp" | "created_at",
    }
}

wire_enum! {
    request clap
    /// Selects a `sort_by` column for `GET /api/movies`.
    ///
    /// Bazarr silently sorts an unknown column by `title`, so the columns are
    /// typed per resource. The snake-case aliases are also accepted.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::MovieSort;
    ///
    /// assert_eq!(MovieSort::Title.as_str(), "title");
    /// assert_eq!(MovieSort::Year.as_str(), "year");
    /// assert_eq!(MovieSort::ProfileId.as_str(), "profileId");
    /// assert_eq!(MovieSort::AudioLanguage.as_str(), "audio_language");
    /// assert_eq!(MovieSort::CreatedAt.as_str(), "createdAtTimestamp");
    /// ```
    pub enum MovieSort {
        /// Sorts by movie title.
        #[cfg_attr(feature = "clap", value(help = "Sort by title"))]
        Title = "title",
        /// Sorts by release year.
        #[cfg_attr(feature = "clap", value(help = "Sort by year"))]
        Year = "year",
        /// Sorts by assigned language profile.
        #[cfg_attr(feature = "clap", value(help = "Sort by language-profile id"))]
        ProfileId = "profileId" | "profile_id",
        /// Sorts by audio language.
        #[cfg_attr(feature = "clap", value(help = "Sort by audio language"))]
        AudioLanguage = "audio_language",
        /// Sorts by when the movie was added to Bazarr.
        #[cfg_attr(feature = "clap", value(help = "Sort by when the movie was added"))]
        CreatedAt = "createdAtTimestamp" | "created_at",
    }
}

/// Ties a library list's sort column to the id type its `ids` filter takes.
///
/// [`LibraryQuery<SeriesSort>`] filters by [`SeriesId`] and
/// [`LibraryQuery<MovieSort>`] by [`MovieId`], so a movie id cannot filter a
/// series list.
pub trait LibrarySort: Copy {
    /// Names the id type of the list's `ids` filter.
    type Id: Copy + fmt::Debug + Into<i64>;
}

impl LibrarySort for SeriesSort {
    type Id = SeriesId;
}

impl LibrarySort for MovieSort {
    type Id = MovieId;
}

wire_enum! {
    request
    /// Selects the `sort_order` of a series or movies list.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::SortOrder;
    ///
    /// assert_eq!(SortOrder::Asc.as_str(), "asc");
    /// assert_eq!(SortOrder::Desc.as_str(), "desc");
    /// ```
    pub enum SortOrder {
        /// Sorts ascending.
        Asc = "asc",
        /// Sorts descending.
        Desc = "desc",
    }
}

/// Selects a `profileid` filter for a series or movies list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileFilter {
    /// Selects items assigned this language profile, sent as `profileid=<n>`.
    Id(ProfileId),
    /// Selects items with no language profile, sent as `profileid=none`.
    NoProfile,
}

impl ProfileFilter {
    /// Resolves the filter from separate profile-id and no-profile inputs.
    ///
    /// A profile id selects items with that profile and `no_profile` selects
    /// items without one; Bazarr's `profileid` takes only one of them. Callers
    /// that accept a single combined `<id|none>` value can parse through
    /// [`FromStr`].
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::Error;
    /// use bazarr_core::models::{ProfileFilter, ProfileId};
    ///
    /// let profile = ProfileId::try_from(3)?;
    /// assert_eq!(
    ///     ProfileFilter::from_parts(Some(profile), false)?,
    ///     Some(ProfileFilter::Id(profile)),
    /// );
    /// assert_eq!(ProfileFilter::from_parts(None, true)?, Some(ProfileFilter::NoProfile));
    /// assert_eq!(ProfileFilter::from_parts(None, false)?, None);
    /// assert!(matches!(
    ///     ProfileFilter::from_parts(Some(profile), true),
    ///     Err(Error::InvalidInput { field: "profile", .. }),
    /// ));
    /// # Ok::<(), Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`](crate::Error::InvalidInput) when both
    /// `profile_id` and `no_profile` are set.
    pub fn from_parts(
        profile_id: Option<ProfileId>,
        no_profile: bool,
    ) -> crate::Result<Option<Self>> {
        match (profile_id, no_profile) {
            (Some(_), true) => Err(crate::Error::invalid_input(
                "profile",
                "set either profile_id or no_profile, not both",
            )),
            (Some(id), false) => Ok(Some(ProfileFilter::Id(id))),
            (None, true) => Ok(Some(ProfileFilter::NoProfile)),
            (None, false) => Ok(None),
        }
    }
}

impl FromStr for ProfileFilter {
    type Err = crate::Error;

    /// Parses a decimal profile id or the exact literal `none`.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::{ProfileFilter, ProfileId};
    ///
    /// assert_eq!(
    ///     "3".parse::<ProfileFilter>()?,
    ///     ProfileFilter::Id(ProfileId::try_from(3)?),
    /// );
    /// assert_eq!("none".parse::<ProfileFilter>()?, ProfileFilter::NoProfile);
    /// assert!("abc".parse::<ProfileFilter>().is_err());
    /// # Ok::<(), bazarr_core::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`](crate::Error::InvalidInput) for any other input.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s == "none" {
            return Ok(ProfileFilter::NoProfile);
        }
        match s.parse::<ProfileId>() {
            Ok(id) => Ok(ProfileFilter::Id(id)),
            Err(_) => Err(crate::Error::invalid_input(
                "profile",
                format!("`{s}` is not a numeric profile id or `none`"),
            )),
        }
    }
}

/// Filters, sorts, and pages a `GET /api/series` or `GET /api/movies` list.
///
/// `S` is the resource's sort column, [`SeriesSort`] or [`MovieSort`], which
/// also fixes the id type of `ids` through [`LibrarySort`]. Every
/// field is optional and [`Default`] sends no query parameters at all. Set
/// filters AND together, except `tags`, which matches items carrying any of
/// the listed tags. The response's `total` counts the filtered set. On Bazarr
/// 1.6.2 the id filter is one more AND clause and does not bypass paging:
/// `paging` still applies.
///
/// # Examples
///
/// ```
/// use bazarr_core::models::{LibraryQuery, SeriesSort, SortOrder};
///
/// let query = LibraryQuery::<SeriesSort> {
///     sort_by: Some(SeriesSort::Title),
///     sort_order: Some(SortOrder::Asc),
///     monitored: Some(true),
///     ..LibraryQuery::default()
/// };
/// assert_eq!(query.sort_by, Some(SeriesSort::Title));
/// assert_eq!(query.monitored, Some(true));
/// ```
#[derive(Debug, Clone)]
pub struct LibraryQuery<S: LibrarySort> {
    /// Pages the filtered, sorted set.
    pub paging: Paging,
    /// Keeps only these Sonarr series ids (`seriesid[]`) or Radarr movie ids
    /// (`radarrid[]`).
    pub ids: Vec<S::Id>,
    /// Sorts by this column; Bazarr sorts by title when unset.
    pub sort_by: Option<S>,
    /// Sorts in this direction; Bazarr sorts ascending when unset.
    pub sort_order: Option<SortOrder>,
    /// Keeps only monitored (`true`) or unmonitored (`false`) items.
    pub monitored: Option<bool>,
    /// Keeps only items with this language profile, or with none.
    pub profile: Option<ProfileFilter>,
    /// Keeps only items missing subtitles (`true`) or not (`false`).
    pub missing: Option<bool>,
    /// Keeps only items with this audio language, given by name such as
    /// `English`.
    pub audio_language: Option<String>,
    /// Keeps only items carrying any of these tags.
    pub tags: Vec<String>,
}

impl<S: LibrarySort> Default for LibraryQuery<S> {
    fn default() -> Self {
        Self {
            paging: Paging::default(),
            ids: Vec::new(),
            sort_by: None,
            sort_order: None,
            monitored: None,
            profile: None,
            missing: None,
            audio_language: None,
            tags: Vec::new(),
        }
    }
}

/// Selects the episodes `GET /api/episodes` lists: those of the given series,
/// or the given episodes.
///
/// It never holds both, since Bazarr then ignores the series ids. It holds at
/// least one id, since Bazarr answers an unfiltered episode query with a 404
/// that reads like a bad id.
///
/// # Examples
///
/// ```
/// use bazarr_core::Error;
/// use bazarr_core::models::{EpisodeId, EpisodeSelector, SeriesId};
///
/// let by_series = EpisodeSelector::series(vec![SeriesId::try_from(1)?])?;
/// let by_episode = EpisodeSelector::episodes(vec![EpisodeId::try_from(10)?])?;
/// assert_ne!(by_series, by_episode);
/// assert!(matches!(
///     EpisodeSelector::series(Vec::new()),
///     Err(Error::InvalidInput { field: "selector", .. }),
/// ));
/// # Ok::<(), Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpisodeSelector(SelectedIds);

/// Holds the ids of an [`EpisodeSelector`], never an empty list.
#[derive(Debug, Clone, PartialEq, Eq)]
enum SelectedIds {
    Series(Vec<SeriesId>),
    Episodes(Vec<EpisodeId>),
}

impl EpisodeSelector {
    /// Selects every episode of the series `ids`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`](crate::Error::InvalidInput) when `ids` is empty.
    pub fn series(ids: Vec<SeriesId>) -> crate::Result<Self> {
        Self::from_parts(ids, Vec::new())
    }

    /// Selects the episodes `ids`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`](crate::Error::InvalidInput) when `ids` is empty.
    pub fn episodes(ids: Vec<EpisodeId>) -> crate::Result<Self> {
        Self::from_parts(Vec::new(), ids)
    }

    /// Selects by whichever of the two lists holds ids.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`](crate::Error::InvalidInput) when both
    /// lists are empty or both hold ids.
    pub fn from_parts(
        series_ids: Vec<SeriesId>,
        episode_ids: Vec<EpisodeId>,
    ) -> crate::Result<Self> {
        match (series_ids.is_empty(), episode_ids.is_empty()) {
            (false, true) => Ok(Self(SelectedIds::Series(series_ids))),
            (true, false) => Ok(Self(SelectedIds::Episodes(episode_ids))),
            (true, true) => Err(crate::Error::invalid_input(
                "selector",
                "specify at least one series id or episode id",
            )),
            (false, false) => Err(crate::Error::invalid_input(
                "selector",
                "specify series ids or episode ids, not both",
            )),
        }
    }

    /// Returns the selected series ids, sent as `seriesid[]`, or none when
    /// episodes are selected.
    #[must_use]
    pub fn series_ids(&self) -> &[SeriesId] {
        match &self.0 {
            SelectedIds::Series(ids) => ids,
            SelectedIds::Episodes(_) => &[],
        }
    }

    /// Returns the selected episode ids, sent as `episodeid[]`, or none when
    /// series are selected.
    #[must_use]
    pub fn episode_ids(&self) -> &[EpisodeId] {
        match &self.0 {
            SelectedIds::Series(_) => &[],
            SelectedIds::Episodes(ids) => ids,
        }
    }
}

/// Describes an episode missing subtitles from `GET /api/episodes/wanted`.
// No `Default`: a wanted episode always has its id, and an id is never zero.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WantedEpisode {
    /// Identifies the season and episode with Bazarr's label, such as `1x02`.
    pub episode_number: Option<String>,
    /// Names the episode.
    #[serde(rename = "episodeTitle")]
    pub episode_title: Option<String>,
    /// Lists [`SubtitleLanguage`] values still missing from the episode.
    pub missing_subtitles: Option<Vec<SubtitleLanguage>>,
    /// Names the episode's scene release.
    #[serde(rename = "sceneName")]
    pub scene_name: Option<String>,
    /// Names the parent series.
    #[serde(rename = "seriesTitle")]
    pub series_title: Option<String>,
    /// Classifies the series as `standard`, `anime`, or `daily`.
    #[serde(rename = "seriesType")]
    pub series_type: Option<String>,
    /// Identifies the corresponding Sonarr episode.
    #[serde(rename = "sonarrEpisodeId")]
    pub sonarr_episode_id: EpisodeId,
    /// Identifies the corresponding Sonarr series.
    #[serde(rename = "sonarrSeriesId", default, with = "crate::id::zero_as_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<i64>"))]
    pub sonarr_series_id: Option<SeriesId>,
    /// Lists tags applied to the parent series.
    pub tags: Option<Vec<String>>,
}

/// Describes a movie missing subtitles from `GET /api/movies/wanted`.
// No `Default`: a wanted movie always has its id, and an id is never zero.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WantedMovie {
    /// Lists [`SubtitleLanguage`] values still missing from the movie.
    pub missing_subtitles: Option<Vec<SubtitleLanguage>>,
    /// Identifies the corresponding Radarr movie.
    #[serde(rename = "radarrId")]
    pub radarr_id: MovieId,
    /// Names the movie's scene release.
    #[serde(rename = "sceneName")]
    pub scene_name: Option<String>,
    /// Lists tags applied to the movie.
    pub tags: Option<Vec<String>>,
    /// Names the movie.
    pub title: Option<String>,
}

wire_enum! {
    request
    /// Identifies a per-item subtitle action for a series or movie, sent as
    /// `action`.
    ///
    /// These three actions each target one series/movie by id. Bazarr's fourth
    /// action, `search-wanted`, is library-wide and ignores the id, so it is not
    /// modeled here -- see [`Library::search_wanted`].
    ///
    /// [`Library::search_wanted`]: crate::client::Library::search_wanted
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::TargetedAction;
    ///
    /// assert_eq!(TargetedAction::ScanDisk.as_str(), "scan-disk");
    /// assert_eq!(TargetedAction::SearchMissing.as_str(), "search-missing");
    /// assert_eq!(TargetedAction::Sync.as_str(), "sync");
    /// ```
    pub enum TargetedAction {
        /// Scans the item's directory for subtitle files already on disk.
        ScanDisk = "scan-disk",
        /// Searches providers for missing subtitles and downloads the best match.
        SearchMissing = "search-missing",
        /// Resynchronizes metadata from Sonarr or Radarr, not subtitle timing.
        Sync = "sync",
    }
}

/// Describes one language entry within a [`LanguageProfile`].
///
/// Boolean-like fields use Python boolean strings (`"True"` or `"False"`) on
/// the wire and therefore remain strings after deserialization.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ProfileItem {
    /// Identifies the item within its profile.
    pub id: Option<i32>,
    /// Identifies the language by code or name, such as `en`.
    pub language: Option<String>,
    /// Indicates audio-language exclusion as `"True"` or `"False"`.
    pub audio_exclude: Option<String>,
    /// Indicates as `"True"` or `"False"` whether subtitles are wanted only when
    /// the audio is in this language.
    pub audio_only_include: Option<String>,
    /// Indicates a hearing-impaired subtitle preference as `"True"` or `"False"`.
    pub hi: Option<String>,
    /// Indicates a forced-subtitle preference as `"True"` or `"False"`.
    pub forced: Option<String>,
}

/// Describes a Bazarr language profile.
///
/// This endpoint returns a bare JSON array (no `data` envelope). `profileId` is
/// the id assigned to series/movies via `POST /api/series` / `POST /api/movies`.
// No `Default`: a profile always has its id, and an id is never zero.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LanguageProfile {
    /// Identifies the profile assigned to a series or movie.
    #[serde(rename = "profileId")]
    pub profile_id: ProfileId,
    /// Names the profile for display.
    pub name: Option<String>,
    /// Identifies the upgrade cutoff item, or uses [`Option::None`] for any item.
    pub cutoff: Option<i32>,
    /// Lists the [`ProfileItem`] values wanted by the profile.
    pub items: Option<Vec<ProfileItem>>,
    /// Lists release tokens that a subtitle must contain.
    #[serde(rename = "mustContain")]
    pub must_contain: Option<Vec<String>>,
    /// Lists release tokens that a subtitle must not contain.
    #[serde(rename = "mustNotContain")]
    pub must_not_contain: Option<Vec<String>>,
    /// Indicates whether to preserve the provider's original subtitle format.
    ///
    /// Bazarr sends this as a boolean or, since 1.6.0, an integer (`0`/`1`);
    /// both shapes (and `null`) are accepted.
    #[serde(
        rename = "originalFormat",
        default,
        deserialize_with = "deserialize_optional_flexible_bool"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "serde_json::Value"))]
    pub original_format: Option<bool>,
    /// Restricts the profile to series or movies with a matching tag.
    pub tag: Option<String>,
}
