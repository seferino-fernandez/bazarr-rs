//! Series, episodes and movies: lists, tags, library search, language
//! profiles, wanted lists and library actions.
//!
//! An operation that serves both kinds takes a `media_type` and flat,
//! optional per-kind parameters; one given for the other kind is refused
//! before any request.

use bazarr_core::BazarrClient;
use bazarr_core::models::{
    AsSent, Episode, EpisodeId, EpisodeSelector, LanguageProfile, LibraryKind, LibraryQuery,
    LibraryRef, LibrarySearchResult, LibrarySort, MediaKind, Movie, MovieId, MovieSort, Page,
    Paging, ProfileFilter, ProfileId, Series, SeriesId, SeriesSort, SortOrder, Tag, TargetedAction,
    WantedEpisode, WantedMovie,
};
use serde::{Deserialize, Serialize};

use super::kind;
#[cfg(feature = "cli")]
use super::macros::action_args;
#[cfg(feature = "cli")]
use crate::cli::{
    CliArgs, IdFilterPagingArgs, KindLeaf, LeafHelp, LeafKind, LibraryListArgs, LibraryListKind,
    MovieKind, MovieTarget, SeriesKind, SeriesTarget, rejected,
};
use crate::macros::operation;
use crate::{Failure, NoArgs, Receipt, ReceiptIds, Result, Run};

/// Parameters for the per-item library actions: scan disk, search missing
/// and sync metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LibraryActionParams {
    /// Whether the action targets a series or a movie.
    pub media_type: LibraryKind,
    /// Sonarr series id; required when `media_type` is `series`.
    #[serde(default)]
    pub series_id: Option<SeriesId>,
    /// Radarr movie id; required when `media_type` is `movie`.
    #[serde(default)]
    pub movie_id: Option<MovieId>,
}

impl LibraryActionParams {
    /// Parameters of `media_type` that name no item yet.
    #[cfg(feature = "cli")]
    const fn none(media_type: LibraryKind) -> Self {
        Self {
            media_type,
            series_id: None,
            movie_id: None,
        }
    }

    /// The series or movie these parameters address.
    fn target(self) -> Result<LibraryRef> {
        let media_type = self.media_type;
        match media_type {
            LibraryKind::Series => {
                kind::refuses(media_type, "movie_id", self.movie_id.is_some())?;
                kind::needs(media_type, "series_id", self.series_id).map(LibraryRef::Series)
            }
            LibraryKind::Movie => {
                kind::refuses(media_type, "series_id", self.series_id.is_some())?;
                kind::needs(media_type, "movie_id", self.movie_id).map(LibraryRef::Movie)
            }
        }
    }
}

/// Runs `action` on the item `params` address and returns the receipt of
/// operation `O`.
async fn library_action<O: Run>(
    client: &BazarrClient,
    params: LibraryActionParams,
    action: TargetedAction,
) -> Result<Receipt> {
    let target = params.target()?;
    client.library().action(target, action).await?;
    Ok(Receipt::new::<O>(target.into()))
}

/// Parameters of an operation that takes only the media type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LibraryKindParams {
    /// Series or movies.
    pub media_type: LibraryKind,
}

/// Rejects an empty id list before any request is sent; the schema declares
/// `minItems: 1`, but not every client validates against it.
fn require_ids<I>(field: &str, ids: &[I]) -> Result<()> {
    if ids.is_empty() {
        Err(Failure::input(format!(
            "{field} must contain at least one id"
        )))
    } else {
        Ok(())
    }
}

operation! {
    ScanDisk {
        name: "bazarr_scan_disk",
        title: "Scan disk",
        about: "Scan a series or movie directory for subtitle files already on disk",
        policy: CLOSED_UPDATE,
        queued: false,
        cli: [["series", "scan-disk"] => SeriesTarget, ["movies", "scan-disk"] => MovieTarget],
        mcp: "Scan a series' or movie's directory for subtitle files already on disk (Bazarr scan-disk). Targets one Sonarr series (`series_id`) or Radarr movie (`movie_id`).",
    }
}

impl Run for ScanDisk {
    type Params = LibraryActionParams;
    type Output = Receipt;

    fn check(params: &LibraryActionParams) -> Result<()> {
        params.target().map(drop)
    }

    async fn call(client: &BazarrClient, params: LibraryActionParams) -> Result<Receipt> {
        library_action::<Self>(client, params, TargetedAction::ScanDisk).await
    }
}

operation! {
    SearchMissing {
        name: "bazarr_search_missing",
        title: "Search missing subtitles",
        about: "Search providers for a series' or movie's missing subtitles",
        policy: EXTERNAL_ACTION,
        queued: true,
        cli: [["series", "search-missing"] => SeriesTarget, ["movies", "search-missing"] => MovieTarget],
        mcp: "Search providers for a series' or movie's missing subtitles and download the best (Bazarr search-missing). Targets one Sonarr series (`series_id`) or Radarr movie (`movie_id`). Bazarr queues the search as a job; success means it was queued, so check `bazarr_list_system_jobs` for the result.",
    }
}

impl Run for SearchMissing {
    type Params = LibraryActionParams;
    type Output = Receipt;

    fn check(params: &LibraryActionParams) -> Result<()> {
        params.target().map(drop)
    }

    async fn call(client: &BazarrClient, params: LibraryActionParams) -> Result<Receipt> {
        library_action::<Self>(client, params, TargetedAction::SearchMissing).await
    }
}

operation! {
    SyncMetadata {
        name: "bazarr_sync_metadata",
        title: "Sync metadata",
        about: "Re-sync a series' or movie's metadata from Sonarr or Radarr (not subtitle sync)",
        policy: EXTERNAL_ACTION,
        queued: false,
        cli: [["series", "sync"] => SeriesTarget, ["movies", "sync"] => MovieTarget],
        mcp: "Re-sync a series' metadata from Sonarr or a movie's from Radarr (Bazarr sync). This refreshes the library record; it is NOT subtitle sync (see bazarr_sync_subtitles). Targets one Sonarr series (`series_id`) or Radarr movie (`movie_id`).",
    }
}

impl Run for SyncMetadata {
    type Params = LibraryActionParams;
    type Output = Receipt;

    fn check(params: &LibraryActionParams) -> Result<()> {
        params.target().map(drop)
    }

    async fn call(client: &BazarrClient, params: LibraryActionParams) -> Result<Receipt> {
        library_action::<Self>(client, params, TargetedAction::Sync).await
    }
}

#[cfg(feature = "cli")]
action_args!(SeriesTarget, Series, series_id = series_id:
    ScanDisk => "Scan the series directory for subtitle files already on disk",
    SearchMissing => "Search providers for this series' missing subtitles"
        + "Bazarr queues the search as a job; check `bazarr system jobs list` for the result.",
    SyncMetadata => "Re-sync this series' metadata from Sonarr (not subtitle sync)",
);
#[cfg(feature = "cli")]
action_args!(MovieTarget, Movie, movie_id = movie_id:
    ScanDisk => "Scan the movie directory for subtitle files already on disk",
    SearchMissing => "Search providers for this movie's missing subtitles"
        + "Bazarr queues the search as a job; check `bazarr system jobs list` for the result.",
    SyncMetadata => "Re-sync this movie's metadata from Radarr (not subtitle sync)",
);

operation! {
    SearchWanted {
        name: "bazarr_search_wanted",
        title: "Search all wanted subtitles",
        about: "Search providers for every wanted subtitle across the whole library",
        long_about: "Search providers for every wanted subtitle across the whole library.

Library-wide: takes no id. Bazarr queues the search as a job; check `bazarr system jobs list` for the result.",
        policy: EXTERNAL_ACTION,
        queued: true,
        cli: [["series", "search-wanted"] => KindLeaf<SeriesKind, NoArgs>, ["movies", "search-wanted"] => KindLeaf<MovieKind, NoArgs>],
        mcp: "Search providers for EVERY episode (`media_type` series) or movie (`media_type` movie) missing subtitles across the whole library (Bazarr search-wanted). Library-wide; takes no id. Bazarr queues the search as a job; success means it was queued, so check `bazarr_list_system_jobs` for the result.",
    }
}

impl Run for SearchWanted {
    type Params = LibraryKindParams;
    type Output = Receipt;

    async fn call(client: &BazarrClient, params: LibraryKindParams) -> Result<Receipt> {
        client.library().search_wanted(params.media_type).await?;
        Ok(Receipt::new::<Self>(ReceiptIds::None))
    }
}

#[cfg(feature = "cli")]
impl<K: LeafKind<LibraryKind> + Send + 'static> CliArgs<SearchWanted> for KindLeaf<K, NoArgs> {
    fn params(self) -> Result<LibraryKindParams> {
        Ok(LibraryKindParams {
            media_type: K::KIND,
        })
    }
}

/// The ids a list is filtered to, none without a filter. An empty filter is
/// refused, because it would count as no filter at all.
fn id_filter<I>(field: &str, ids: Option<Vec<I>>) -> Result<Vec<I>> {
    let Some(ids) = ids else {
        return Ok(Vec::new());
    };
    require_ids(field, &ids)?;
    Ok(ids)
}

operation! {
    ListLibrary {
        name: "bazarr_list_library",
        title: "List library",
        about: "List series or movies in the library",
        policy: READ,
        queued: false,
        cli: [["series", "list"] => LibraryListArgs<SeriesSort>, ["movies", "list"] => LibraryListArgs<MovieSort>],
        examples: ["bazarr series list --missing --page-size 20", "bazarr series list --sort created-at --desc", "bazarr -o json movies list --monitored --page 2", "bazarr movies list --sort title"],
        mcp: "List series or movies in the library. Filters AND together, and `total_records` counts the filtered set: `series_ids` (series) or `movie_ids` (movies), `monitored`, `profile_id` or `no_profile` (not both), `missing`, `audio_language` (a language name such as `English`), and `tags` (matches any listed tag). Sort with `sort_by` and `sort_order` (`asc`/`desc`): series sort by title, year, episodeFileCount, episodeMissingCount, profileId or createdAtTimestamp; movies by title, year, profileId, audio_language or createdAtTimestamp.",
    }
}

/// A library sort column. Columns of both kinds are accepted here and
/// checked against the `media_type` before the list runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(
    untagged,
    expecting = "expected a series column (title, year, episodeFileCount, episodeMissingCount, \
                 profileId, createdAtTimestamp) or a movie column (title, year, profileId, \
                 audio_language, createdAtTimestamp)"
)]
pub enum LibrarySortColumn {
    /// A series column.
    Series(SeriesSort),
    /// A movie column.
    Movie(MovieSort),
}

impl LibrarySortColumn {
    /// The wire spelling of the column.
    const fn as_str(self) -> &'static str {
        match self {
            Self::Series(column) => column.as_str(),
            Self::Movie(column) => column.as_str(),
        }
    }

    /// The column as the sort of `media_type`, whose type is `S`.
    fn to_sort<S: std::str::FromStr>(self, media_type: LibraryKind) -> Result<S> {
        self.as_str().parse().map_err(|_other_kind| {
            Failure::input(format!(
                "invalid sort_by: media_type {media_type} cannot sort by {}",
                self.as_str()
            ))
        })
    }
}

/// Parameters for `bazarr_list_library`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListLibraryParams {
    /// Series or movies.
    pub media_type: LibraryKind,
    /// The rows to return.
    pub paging: Paging,
    /// Series only: filter to these Sonarr series ids; combines with the
    /// other filters and with paging, and `total` counts the filtered set.
    pub series_ids: Option<Vec<SeriesId>>,
    /// Movies only: filter to these Radarr movie ids; combines with the
    /// other filters and with paging, and `total` counts the filtered set.
    pub movie_ids: Option<Vec<MovieId>>,
    /// Sort by this column (Bazarr sorts by title when omitted). The
    /// episode-count columns are series only; `audio_language` is movies only.
    pub sort_by: Option<LibrarySortColumn>,
    /// Sort direction (ascending when omitted).
    pub sort_order: Option<SortOrder>,
    /// Only monitored (`true`) or unmonitored (`false`) items.
    pub monitored: Option<bool>,
    /// Only items with this language-profile id. Cannot be combined with
    /// `no_profile`.
    pub profile_id: Option<ProfileId>,
    /// When true, only items with no language profile. Cannot be combined
    /// with `profile_id`.
    pub no_profile: bool,
    /// Only items missing subtitles (`true`) or not missing any (`false`).
    pub missing: Option<bool>,
    /// Only items with this audio language, given by language name (e.g.
    /// `English`), not code.
    pub audio_language: Option<String>,
    /// Only items carrying any of these tags (see the tags tool for the tags
    /// in use).
    pub tags: Vec<String>,
}

/// The library query of one media type.
enum KindQuery {
    Series(LibraryQuery<SeriesSort>),
    Movies(LibraryQuery<MovieSort>),
}

impl ListLibraryParams {
    /// The query of `media_type`, refusing the other kind's ids and sort
    /// columns, an empty id list and two profile filters.
    fn into_query(mut self) -> Result<KindQuery> {
        let media_type = self.media_type;
        let sort_by = self.sort_by.take();
        match media_type {
            LibraryKind::Series => {
                kind::refuses(media_type, "movie_ids", self.movie_ids.is_some())?;
                let sort_by = sort_by
                    .map(|column| column.to_sort(media_type))
                    .transpose()?;
                let ids = id_filter("series_ids", self.series_ids.take())?;
                self.query(ids, sort_by).map(KindQuery::Series)
            }
            LibraryKind::Movie => {
                kind::refuses(media_type, "series_ids", self.series_ids.is_some())?;
                let sort_by = sort_by
                    .map(|column| column.to_sort(media_type))
                    .transpose()?;
                let ids = id_filter("movie_ids", self.movie_ids.take())?;
                self.query(ids, sort_by).map(KindQuery::Movies)
            }
        }
    }

    /// The query of sort type `S`, given the ids and sort already checked
    /// against the media type.
    fn query<S: LibrarySort>(self, ids: Vec<S::Id>, sort_by: Option<S>) -> Result<LibraryQuery<S>> {
        Ok(LibraryQuery {
            paging: self.paging,
            ids,
            sort_by,
            sort_order: self.sort_order,
            monitored: self.monitored,
            profile: ProfileFilter::from_parts(self.profile_id, self.no_profile)?,
            missing: self.missing,
            audio_language: self.audio_language,
            tags: self.tags,
        })
    }
}

/// A page of series or movies, tagged by `media_type`.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "media_type", rename_all = "lowercase")]
pub enum LibraryPage {
    /// A page of series.
    Series {
        /// The page.
        #[serde(flatten)]
        page: Page<AsSent<Series>>,
    },
    /// A page of movies.
    Movie {
        /// The page.
        #[serde(flatten)]
        page: Page<AsSent<Movie>>,
    },
}

impl Run for ListLibrary {
    type Params = ListLibraryParams;
    type Output = LibraryPage;

    fn check(params: &ListLibraryParams) -> Result<()> {
        params.clone().into_query().map(drop)
    }

    async fn call(client: &BazarrClient, params: ListLibraryParams) -> Result<LibraryPage> {
        Ok(match params.into_query()? {
            KindQuery::Series(query) => LibraryPage::Series {
                page: client.series().list(&query).await?,
            },
            KindQuery::Movies(query) => LibraryPage::Movie {
                page: client.movies().list(&query).await?,
            },
        })
    }
}

#[cfg(feature = "cli")]
impl<S: LibraryListKind> CliArgs<ListLibrary> for LibraryListArgs<S>
where
    LibraryListArgs<S>: Send,
{
    fn help() -> Option<LeafHelp> {
        let about = format!("List {} in the library", S::ITEMS);
        Some(LeafHelp {
            long_about: Some(format!(
                "{about}.\n\nPaged with `--page` / `--page-size`. Every filter, `--{}` included, \
                 combines with the others and with paging, and the paging footer's total counts \
                 the filtered rows.",
                S::IDS_FLAG
            )),
            about,
        })
    }

    fn params(self) -> Result<ListLibraryParams> {
        let query = LibraryQuery::from(self);
        let (profile_id, no_profile) = profile_parts(query.profile);
        let ids = (!query.ids.is_empty()).then_some(query.ids);
        let (series_ids, movie_ids) = S::split_ids(ids);
        Ok(ListLibraryParams {
            media_type: S::KIND,
            paging: query.paging,
            series_ids,
            movie_ids,
            sort_by: query.sort_by.map(S::column),
            sort_order: query.sort_order,
            monitored: query.monitored,
            profile_id,
            no_profile,
            missing: query.missing,
            audio_language: query.audio_language,
            tags: query.tags,
        })
    }
}

/// The parts of a profile filter, as the list parameters spell it.
#[cfg(feature = "cli")]
fn profile_parts(profile: Option<ProfileFilter>) -> (Option<ProfileId>, bool) {
    match profile {
        Some(ProfileFilter::Id(id)) => (Some(id), false),
        Some(ProfileFilter::NoProfile) => (None, true),
        None => (None, false),
    }
}

operation! {
    ListEpisodes {
        name: "bazarr_list_episodes",
        title: "List episodes",
        about: "List the episodes of one or more series, or specific episodes",
        long_about: "List the episodes of one or more series, or specific episodes.\n\nPass either `--series-id` or `--episode-id`, not both; each can be repeated.",
        policy: READ,
        queued: false,
        cli: [["episodes", "list"] => ListEpisodesArgs],
        examples: ["bazarr episodes list --series-id 12", "bazarr episodes list --series-id 12 --series-id 13", "bazarr -o csv episodes list --episode-id 345"],
        mcp: "List the episodes of the given Sonarr series, or the given episodes. Pass either `series_ids` or `episode_ids`, not both.",
    }
}

/// Parameters for `bazarr_list_episodes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListEpisodesParams {
    /// The series or episodes to list.
    pub selector: EpisodeSelector,
}

impl Run for ListEpisodes {
    type Params = ListEpisodesParams;
    type Output = Vec<AsSent<Episode>>;

    async fn call(
        client: &BazarrClient,
        params: ListEpisodesParams,
    ) -> Result<Vec<AsSent<Episode>>> {
        Ok(client.episodes().list(&params.selector).await?)
    }
}

/// Arguments of `episodes list`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
#[command(group(
    clap::ArgGroup::new("episode_filter")
        .required(true)
        .args(["series_id", "episode_id"])
))]
pub struct ListEpisodesArgs {
    /// Sonarr series ids to list episodes for (repeatable).
    #[arg(long = "series-id")]
    series_id: Vec<SeriesId>,
    /// Specific Sonarr episode ids (repeatable).
    #[arg(long = "episode-id")]
    episode_id: Vec<EpisodeId>,
}

#[cfg(feature = "cli")]
impl CliArgs<ListEpisodes> for ListEpisodesArgs {
    fn params(self) -> Result<ListEpisodesParams> {
        let selector = EpisodeSelector::from_parts(self.series_id, self.episode_id)
            .map_err(|error| rejected(&error))?;
        Ok(ListEpisodesParams { selector })
    }
}

operation! {
    ListTags {
        name: "bazarr_list_tags",
        title: "List tags",
        about: "List every distinct series or movie tag, sorted",
        policy: READ,
        queued: false,
        cli: [["series", "tags", "list"] => KindLeaf<SeriesKind, NoArgs>, ["movies", "tags", "list"] => KindLeaf<MovieKind, NoArgs>],
        mcp: "List the distinct tags in use on series or movies, sorted (values for the bazarr_list_library `tags` filter)",
    }
}

impl Run for ListTags {
    type Params = LibraryKindParams;
    type Output = Vec<AsSent<Tag>>;

    async fn call(client: &BazarrClient, params: LibraryKindParams) -> Result<Vec<AsSent<Tag>>> {
        Ok(client.library().tags(params.media_type).await?)
    }
}

#[cfg(feature = "cli")]
impl<K: LeafKind<LibraryKind> + Send + 'static> CliArgs<ListTags> for KindLeaf<K, NoArgs> {
    fn help() -> Option<LeafHelp> {
        Some(LeafHelp {
            about: format!("List every distinct {} tag, sorted", K::NAME),
            long_about: None,
        })
    }

    fn params(self) -> Result<LibraryKindParams> {
        Ok(LibraryKindParams {
            media_type: K::KIND,
        })
    }
}

operation! {
    SearchLibrary {
        name: "bazarr_search_library",
        title: "Search the library",
        about: "Search series and movies by title (case- and accent-insensitive substring match, best matches first)",
        policy: READ,
        queued: false,
        cli: [["library", "search"] => SearchLibraryArgs],
        shortcut: ("search", "Search the library by title (shortcut for `library search`)"),
        mcp: "Search series and movies by title (case- and accent-insensitive substring match, best matches first). Series results carry sonarrSeriesId and movie results carry radarrId; pass those ids to the tools that take `series_id` or `movie_id`.",
    }
}

/// Parameters for `bazarr_search_library`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchLibraryParams {
    /// Text to look for in series and movie titles (case- and
    /// accent-insensitive substring match).
    pub query: String,
}

impl Run for SearchLibrary {
    type Params = SearchLibraryParams;
    type Output = Vec<AsSent<LibrarySearchResult>>;

    async fn call(
        client: &BazarrClient,
        params: SearchLibraryParams,
    ) -> Result<Vec<AsSent<LibrarySearchResult>>> {
        Ok(client.system().search(&params.query).await?)
    }
}

/// Arguments of `library search` and its `search` shortcut.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct SearchLibraryArgs {
    /// Text to look for in series and movie titles.
    #[arg(value_name = "QUERY")]
    query: String,
}

#[cfg(feature = "cli")]
impl CliArgs<SearchLibrary> for SearchLibraryArgs {
    fn params(self) -> Result<SearchLibraryParams> {
        Ok(SearchLibraryParams { query: self.query })
    }
}

operation! {
    ListLanguageProfiles {
        name: "bazarr_list_language_profiles",
        title: "List language profiles",
        about: "List configured language profiles",
        policy: READ,
        queued: false,
        cli: [["profiles", "list"] => NoArgs],
        mcp: "List the configured Bazarr language profiles. Each profile carries a `profileId`, `name`, `cutoff` and the wanted-language `items`. Assign one with bazarr_set_profile; bazarr_clear_profile removes it.",
    }
}

impl Run for ListLanguageProfiles {
    type Params = NoArgs;
    type Output = Vec<AsSent<LanguageProfile>>;

    async fn call(client: &BazarrClient, _: NoArgs) -> Result<Vec<AsSent<LanguageProfile>>> {
        Ok(client.languages().profiles().await?)
    }
}

/// The series or movies a profile change applies to.
enum ProfileTargets {
    Series(Vec<SeriesId>),
    Movies(Vec<MovieId>),
}

impl ProfileTargets {
    /// Picks the ids of `media_type`, refusing the other kind's ids and an
    /// empty list.
    fn select(
        media_type: LibraryKind,
        series_ids: Option<Vec<SeriesId>>,
        movie_ids: Option<Vec<MovieId>>,
    ) -> Result<Self> {
        match media_type {
            LibraryKind::Series => {
                kind::refuses(media_type, "movie_ids", movie_ids.is_some())?;
                let ids = series_ids.unwrap_or_default();
                require_ids("series_ids", &ids)?;
                Ok(Self::Series(ids))
            }
            LibraryKind::Movie => {
                kind::refuses(media_type, "series_ids", series_ids.is_some())?;
                let ids = movie_ids.unwrap_or_default();
                require_ids("movie_ids", &ids)?;
                Ok(Self::Movies(ids))
            }
        }
    }

    /// Sets the targets' language profile to `profile`, or clears it, and
    /// returns the ids for the receipt.
    async fn set_profile(
        self,
        client: &BazarrClient,
        profile: Option<ProfileId>,
    ) -> Result<ReceiptIds> {
        match self {
            Self::Series(ids) => {
                client.series().set_profile(&ids, profile).await?;
                Ok(ReceiptIds::Series(ids))
            }
            Self::Movies(ids) => {
                client.movies().set_profile(&ids, profile).await?;
                Ok(ReceiptIds::Movies(ids))
            }
        }
    }
}

operation! {
    SetProfile {
        name: "bazarr_set_profile",
        title: "Set language profile",
        about: "Assign a language profile to one or more series or movies",
        policy: CLOSED_UPDATE,
        queued: false,
        cli: [["series", "set-profile"] => SetSeriesProfileArgs, ["movies", "set-profile"] => SetMovieProfileArgs],
        mcp: "Assign a language profile to one or more series (`series_ids`) or movies (`movie_ids`). `profile_id` comes from bazarr_list_language_profiles. To remove a profile use bazarr_clear_profile.",
    }
}

/// Parameters for `bazarr_set_profile`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SetProfileParams {
    /// Series or movies.
    pub media_type: LibraryKind,
    /// Sonarr series ids to assign the profile to (at least one); required
    /// when `media_type` is `series`.
    #[serde(default)]
    #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
    pub series_ids: Option<Vec<SeriesId>>,
    /// Radarr movie ids to assign the profile to (at least one); required
    /// when `media_type` is `movie`.
    #[serde(default)]
    #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
    pub movie_ids: Option<Vec<MovieId>>,
    /// Language-profile id (from `bazarr_list_language_profiles`). To clear a
    /// profile use `bazarr_clear_profile` instead.
    pub profile_id: ProfileId,
}

impl Run for SetProfile {
    type Params = SetProfileParams;
    type Output = Receipt;

    fn check(params: &SetProfileParams) -> Result<()> {
        let params = params.clone();
        ProfileTargets::select(params.media_type, params.series_ids, params.movie_ids).map(drop)
    }

    async fn call(client: &BazarrClient, params: SetProfileParams) -> Result<Receipt> {
        let targets =
            ProfileTargets::select(params.media_type, params.series_ids, params.movie_ids)?;
        let ids = targets.set_profile(client, Some(params.profile_id)).await?;
        Ok(Receipt::new::<Self>(ids))
    }
}

/// Arguments of `series set-profile`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct SetSeriesProfileArgs {
    /// Sonarr series ids (at least one).
    #[arg(value_name = "SERIES_ID", required = true)]
    series_id: Vec<SeriesId>,
    /// Languages-profile id to assign (see `bazarr profiles list`).
    #[arg(long = "profile-id")]
    profile_id: ProfileId,
}

#[cfg(feature = "cli")]
impl CliArgs<SetProfile> for SetSeriesProfileArgs {
    fn help() -> Option<LeafHelp> {
        Some(LeafHelp {
            about: "Assign a language profile to one or more series".to_owned(),
            long_about: None,
        })
    }

    fn params(self) -> Result<SetProfileParams> {
        Ok(SetProfileParams {
            media_type: LibraryKind::Series,
            series_ids: Some(self.series_id),
            movie_ids: None,
            profile_id: self.profile_id,
        })
    }
}

/// Arguments of `movies set-profile`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct SetMovieProfileArgs {
    /// Radarr movie ids (at least one).
    #[arg(value_name = "MOVIE_ID", required = true)]
    movie_id: Vec<MovieId>,
    /// Languages-profile id to assign (see `bazarr profiles list`).
    #[arg(long = "profile-id")]
    profile_id: ProfileId,
}

#[cfg(feature = "cli")]
impl CliArgs<SetProfile> for SetMovieProfileArgs {
    fn help() -> Option<LeafHelp> {
        Some(LeafHelp {
            about: "Assign a language profile to one or more movies".to_owned(),
            long_about: None,
        })
    }

    fn params(self) -> Result<SetProfileParams> {
        Ok(SetProfileParams {
            media_type: LibraryKind::Movie,
            series_ids: None,
            movie_ids: Some(self.movie_id),
            profile_id: self.profile_id,
        })
    }
}

operation! {
    ClearProfile {
        name: "bazarr_clear_profile",
        title: "Clear language profile",
        about: "Clear the language profile on one or more series or movies",
        policy: DESTRUCTIVE_UPDATE,
        consequence: "Removes the language profile of these items, so Bazarr stops looking for their subtitles until a profile is assigned again.",
        queued: false,
        cli: [["series", "clear-profile"] => ClearSeriesProfileArgs, ["movies", "clear-profile"] => ClearMovieProfileArgs],
        mcp: "Clear the language profile from one or more series (`series_ids`) or movies (`movie_ids`). This REMOVES their profile, so Bazarr stops wanting subtitles for them until a profile is assigned again.",
    }
}

/// Parameters for `bazarr_clear_profile`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ClearProfileParams {
    /// Series or movies.
    pub media_type: LibraryKind,
    /// Sonarr series ids whose language profile is cleared (at least one);
    /// required when `media_type` is `series`.
    #[serde(default)]
    #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
    pub series_ids: Option<Vec<SeriesId>>,
    /// Radarr movie ids whose language profile is cleared (at least one);
    /// required when `media_type` is `movie`.
    #[serde(default)]
    #[cfg_attr(feature = "mcp", schemars(length(min = 1)))]
    pub movie_ids: Option<Vec<MovieId>>,
}

impl Run for ClearProfile {
    type Params = ClearProfileParams;
    type Output = Receipt;

    fn check(params: &ClearProfileParams) -> Result<()> {
        let params = params.clone();
        ProfileTargets::select(params.media_type, params.series_ids, params.movie_ids).map(drop)
    }

    async fn call(client: &BazarrClient, params: ClearProfileParams) -> Result<Receipt> {
        let targets =
            ProfileTargets::select(params.media_type, params.series_ids, params.movie_ids)?;
        let ids = targets.set_profile(client, None).await?;
        Ok(Receipt::new::<Self>(ids))
    }
}

/// The help of a `clear-profile` leaf, naming its `items`.
#[cfg(feature = "cli")]
fn clear_profile_help(items: &str) -> LeafHelp {
    let about = format!("Clear the language profile on one or more {items}");
    LeafHelp {
        long_about: Some(format!(
            "{about}.\n\nAsks for confirmation before sending; `--yes` skips it."
        )),
        about,
    }
}

/// Arguments of `series clear-profile`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct ClearSeriesProfileArgs {
    /// Sonarr series ids (at least one).
    #[arg(value_name = "SERIES_ID", required = true)]
    series_id: Vec<SeriesId>,
}

#[cfg(feature = "cli")]
impl CliArgs<ClearProfile> for ClearSeriesProfileArgs {
    fn help() -> Option<LeafHelp> {
        Some(clear_profile_help("series"))
    }

    fn params(self) -> Result<ClearProfileParams> {
        Ok(ClearProfileParams {
            media_type: LibraryKind::Series,
            series_ids: Some(self.series_id),
            movie_ids: None,
        })
    }
}

/// Arguments of `movies clear-profile`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct ClearMovieProfileArgs {
    /// Radarr movie ids (at least one).
    #[arg(value_name = "MOVIE_ID", required = true)]
    movie_id: Vec<MovieId>,
}

#[cfg(feature = "cli")]
impl CliArgs<ClearProfile> for ClearMovieProfileArgs {
    fn help() -> Option<LeafHelp> {
        Some(clear_profile_help("movies"))
    }

    fn params(self) -> Result<ClearProfileParams> {
        Ok(ClearProfileParams {
            media_type: LibraryKind::Movie,
            series_ids: None,
            movie_ids: Some(self.movie_id),
        })
    }
}

operation! {
    ListWanted {
        name: "bazarr_list_wanted",
        title: "List wanted",
        about: "List episodes or movies missing subtitles (paged with `--page` / `--page-size`)",
        policy: READ,
        queued: false,
        cli: [["episodes", "wanted", "list"] => EpisodesWantedArgs, ["movies", "wanted", "list"] => MoviesWantedArgs],
        mcp: "List episodes or movies missing subtitles (`episode_ids` (episodes) or `movie_ids` (movies) filters to those items)",
    }
}

/// Parameters for `bazarr_list_wanted`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListWantedParams {
    /// Episodes or movies.
    pub media_type: MediaKind,
    /// The rows to return.
    pub paging: Paging,
    /// Episodes only: filter to these Sonarr episode ids.
    pub episode_ids: Option<Vec<EpisodeId>>,
    /// Movies only: filter to these Radarr movie ids.
    pub movie_ids: Option<Vec<MovieId>>,
}

/// A page of wanted episodes or movies, tagged by `media_type`.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "media_type", rename_all = "lowercase")]
pub enum WantedPage {
    /// Wanted episodes.
    Episode {
        /// The page.
        #[serde(flatten)]
        page: Page<AsSent<WantedEpisode>>,
    },
    /// Wanted movies.
    Movie {
        /// The page.
        #[serde(flatten)]
        page: Page<AsSent<WantedMovie>>,
    },
}

impl Run for ListWanted {
    type Params = ListWantedParams;
    type Output = WantedPage;

    fn check(params: &ListWantedParams) -> Result<()> {
        let media_type = params.media_type;
        match media_type {
            MediaKind::Episode => {
                kind::refuses(media_type, "movie_ids", params.movie_ids.is_some())?;
                id_filter("episode_ids", params.episode_ids.clone()).map(drop)
            }
            MediaKind::Movie => {
                kind::refuses(media_type, "episode_ids", params.episode_ids.is_some())?;
                id_filter("movie_ids", params.movie_ids.clone()).map(drop)
            }
        }
    }

    async fn call(client: &BazarrClient, params: ListWantedParams) -> Result<WantedPage> {
        Self::check(&params)?;
        let paging = params.paging;
        Ok(match params.media_type {
            MediaKind::Episode => WantedPage::Episode {
                page: client
                    .wanted()
                    .episodes(paging, &params.episode_ids.unwrap_or_default())
                    .await?,
            },
            MediaKind::Movie => WantedPage::Movie {
                page: client
                    .wanted()
                    .movies(paging, &params.movie_ids.unwrap_or_default())
                    .await?,
            },
        })
    }
}

/// The help of a `wanted list` leaf, naming its `items`.
#[cfg(feature = "cli")]
fn list_wanted_help(items: &str) -> LeafHelp {
    LeafHelp {
        about: format!("List {items} missing subtitles (paged with `--page` / `--page-size`)"),
        long_about: None,
    }
}

/// Arguments of `episodes wanted list`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct EpisodesWantedArgs {
    #[command(flatten)]
    paging: IdFilterPagingArgs,
    /// Filter to specific Sonarr episode ids (repeatable).
    #[arg(long = "episode-id")]
    episode_id: Option<Vec<EpisodeId>>,
}

#[cfg(feature = "cli")]
impl CliArgs<ListWanted> for EpisodesWantedArgs {
    fn help() -> Option<LeafHelp> {
        Some(list_wanted_help("episodes"))
    }

    fn params(self) -> Result<ListWantedParams> {
        Ok(ListWantedParams {
            media_type: MediaKind::Episode,
            paging: self.paging.paging(self.episode_id.is_some()),
            episode_ids: self.episode_id,
            movie_ids: None,
        })
    }
}

/// Arguments of `movies wanted list`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct MoviesWantedArgs {
    #[command(flatten)]
    paging: IdFilterPagingArgs,
    /// Filter to specific Radarr movie ids (repeatable).
    #[arg(long = "movie-id")]
    movie_id: Option<Vec<MovieId>>,
}

#[cfg(feature = "cli")]
impl CliArgs<ListWanted> for MoviesWantedArgs {
    fn help() -> Option<LeafHelp> {
        Some(list_wanted_help("movies"))
    }

    fn params(self) -> Result<ListWantedParams> {
        Ok(ListWantedParams {
            media_type: MediaKind::Movie,
            paging: self.paging.paging(self.movie_id.is_some()),
            episode_ids: None,
            movie_ids: self.movie_id,
        })
    }
}

#[cfg(feature = "mcp")]
pub use tool::{
    EpisodeView, LibraryItems, ListEpisodesToolArgs, ListLibraryToolArgs, ListTagsToolArgs,
    ListWantedToolArgs, MovieView, ProfileView, SearchLibraryToolArgs, SearchResultView,
    SeriesView, WantedEpisodeView, WantedItems, WantedMovieView,
};

/// The list tools' arguments, results and compact views.
#[cfg(feature = "mcp")]
mod tool {
    use bazarr_core::models::{
        AsSent, Episode, EpisodeId, EpisodeSelector, LanguageProfile, LibraryKind,
        LibrarySearchResult, MediaKind, Movie, MovieId, ProfileId, Series, SeriesId, SortOrder,
        SubtitleLanguage, Tag, WantedEpisode, WantedMovie,
    };
    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};

    use super::{
        LibraryKindParams, LibraryPage, LibrarySortColumn, ListEpisodes, ListEpisodesParams,
        ListLanguageProfiles, ListLibrary, ListLibraryParams, ListTags, ListWanted,
        ListWantedParams, SearchLibrary, SearchLibraryParams, WantedPage, id_filter,
    };
    use crate::macros::sliced;
    use crate::mcp::{Compact, Items, McpOperation, PageNumber, PageSize, Record, Window};
    use crate::{NoArgs, Result};

    /// Arguments of `bazarr_list_library`.
    #[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct ListLibraryToolArgs {
        /// Series or movies.
        pub media_type: LibraryKind,
        /// Series only: filter to these Sonarr series ids.
        #[serde(default)]
        #[schemars(length(min = 1))]
        pub series_ids: Option<Vec<SeriesId>>,
        /// Movies only: filter to these Radarr movie ids.
        #[serde(default)]
        #[schemars(length(min = 1))]
        pub movie_ids: Option<Vec<MovieId>>,
        /// Sort by this column (Bazarr sorts by title when omitted). The
        /// episode-count columns are series only; `audio_language` is movies
        /// only.
        #[serde(default)]
        pub sort_by: Option<LibrarySortColumn>,
        /// Sort direction (ascending when omitted).
        #[serde(default)]
        pub sort_order: Option<SortOrder>,
        /// Only monitored (`true`) or unmonitored (`false`) items.
        #[serde(default)]
        pub monitored: Option<bool>,
        /// Only items with this language-profile id. Cannot be combined with
        /// `no_profile`.
        #[serde(default)]
        pub profile_id: Option<ProfileId>,
        /// When true, only items with no language profile. Cannot be
        /// combined with `profile_id`.
        #[serde(default)]
        pub no_profile: bool,
        /// Only items missing subtitles (`true`) or not missing any (`false`).
        #[serde(default)]
        pub missing: Option<bool>,
        /// Only items with this audio language, given by language name (e.g.
        /// `English`), not code.
        #[serde(default)]
        pub audio_language: Option<String>,
        /// Only items carrying any of these tags (see the tags tool for the
        /// tags in use).
        #[serde(default)]
        pub tags: Vec<String>,
        /// One-based page number (default 1).
        #[serde(default)]
        pub page: Option<PageNumber>,
        /// Records per page, 1 to 100 (default 25).
        #[serde(default)]
        pub page_size: Option<PageSize>,
        /// Return full records instead of compact views.
        #[serde(default)]
        pub verbose: bool,
    }

    /// A page of series or movies, tagged by `media_type`.
    #[derive(Debug, Clone, Serialize, JsonSchema)]
    #[serde(tag = "media_type", rename_all = "lowercase")]
    pub enum LibraryItems {
        /// A page of series.
        Series {
            /// The page.
            #[serde(flatten)]
            page: Items<Record<AsSent<Series>>>,
        },
        /// A page of movies.
        Movie {
            /// The page.
            #[serde(flatten)]
            page: Items<Record<AsSent<Movie>>>,
        },
    }

    impl McpOperation for ListLibrary {
        type Args = ListLibraryToolArgs;
        type Shape = (Window, bool);
        type Result = LibraryItems;

        fn params(args: ListLibraryToolArgs) -> Result<(ListLibraryParams, (Window, bool))> {
            let window = Window::new(args.page, args.page_size);
            let params = ListLibraryParams {
                media_type: args.media_type,
                paging: window.paging(),
                series_ids: args.series_ids,
                movie_ids: args.movie_ids,
                sort_by: args.sort_by,
                sort_order: args.sort_order,
                monitored: args.monitored,
                profile_id: args.profile_id,
                no_profile: args.no_profile,
                missing: args.missing,
                audio_language: args.audio_language,
                tags: args.tags,
            };
            Ok((params, (window, args.verbose)))
        }

        fn result(output: LibraryPage, (window, verbose): (Window, bool)) -> LibraryItems {
            match output {
                LibraryPage::Series { page } => LibraryItems::Series {
                    page: window.page(page).records(verbose),
                },
                LibraryPage::Movie { page } => LibraryItems::Movie {
                    page: window.page(page).records(verbose),
                },
            }
        }
    }

    /// A series: its id, title, profile and how many episodes miss
    /// subtitles.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
    pub struct SeriesView {
        /// Sonarr series id.
        #[serde(rename = "sonarrSeriesId")]
        pub sonarr_series_id: SeriesId,
        /// Series title.
        pub title: Option<String>,
        /// Premiere year.
        pub year: Option<String>,
        /// Whether Sonarr monitors the series.
        pub monitored: Option<bool>,
        /// Language profile id.
        #[serde(rename = "profileId")]
        #[schemars(with = "Option<i64>")]
        pub profile_id: Option<ProfileId>,
        /// Episodes missing subtitles.
        #[serde(rename = "episodeMissingCount")]
        pub episode_missing_count: Option<u32>,
    }

    impl Compact for Series {
        type View = SeriesView;

        fn compact(self) -> SeriesView {
            SeriesView {
                sonarr_series_id: self.sonarr_series_id,
                title: self.title,
                year: self.year,
                monitored: self.monitored,
                profile_id: self.profile_id,
                episode_missing_count: self.episode_missing_count,
            }
        }
    }

    /// A movie: its id, title, profile and the subtitles it misses.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
    pub struct MovieView {
        /// Radarr movie id.
        #[serde(rename = "radarrId")]
        pub radarr_id: MovieId,
        /// Movie title.
        pub title: Option<String>,
        /// Release year.
        pub year: Option<String>,
        /// Whether Radarr monitors the movie.
        pub monitored: Option<bool>,
        /// Language profile id.
        #[serde(rename = "profileId")]
        #[schemars(with = "Option<i64>")]
        pub profile_id: Option<ProfileId>,
        /// Subtitle languages the movie misses.
        pub missing_subtitles: Option<Vec<SubtitleLanguage>>,
    }

    impl Compact for Movie {
        type View = MovieView;

        fn compact(self) -> MovieView {
            MovieView {
                radarr_id: self.radarr_id,
                title: self.title,
                year: self.year,
                monitored: self.monitored,
                profile_id: self.profile_id,
                missing_subtitles: self.missing_subtitles,
            }
        }
    }

    /// Arguments of `bazarr_list_episodes`.
    #[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct ListEpisodesToolArgs {
        /// Sonarr series ids to list episodes for.
        #[serde(default)]
        #[schemars(length(min = 1))]
        pub series_ids: Option<Vec<SeriesId>>,
        /// Specific Sonarr episode ids.
        #[serde(default)]
        #[schemars(length(min = 1))]
        pub episode_ids: Option<Vec<EpisodeId>>,
        /// One-based page number (default 1).
        #[serde(default)]
        pub page: Option<PageNumber>,
        /// Records per page, 1 to 100 (default 25).
        #[serde(default)]
        pub page_size: Option<PageSize>,
        /// Return full records instead of compact views.
        #[serde(default)]
        pub verbose: bool,
    }

    impl McpOperation for ListEpisodes {
        type Args = ListEpisodesToolArgs;
        type Shape = (Window, bool);
        type Result = Items<Record<AsSent<Episode>>>;

        fn params(args: ListEpisodesToolArgs) -> Result<(ListEpisodesParams, (Window, bool))> {
            let window = Window::new(args.page, args.page_size);
            let selector = EpisodeSelector::from_parts(
                id_filter("series_ids", args.series_ids)?,
                id_filter("episode_ids", args.episode_ids)?,
            )?;
            Ok((ListEpisodesParams { selector }, (window, args.verbose)))
        }

        fn result(
            episodes: Vec<AsSent<Episode>>,
            (window, verbose): (Window, bool),
        ) -> Self::Result {
            window.slice(episodes).records(verbose)
        }
    }

    /// An episode: its ids, number, title and the subtitles it misses.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
    pub struct EpisodeView {
        /// Sonarr episode id.
        #[serde(rename = "sonarrEpisodeId")]
        pub sonarr_episode_id: EpisodeId,
        /// Sonarr series id.
        #[serde(rename = "sonarrSeriesId")]
        #[schemars(with = "Option<i64>")]
        pub sonarr_series_id: Option<SeriesId>,
        /// Season number.
        pub season: Option<i32>,
        /// Episode number.
        pub episode: Option<i32>,
        /// Episode title.
        pub title: Option<String>,
        /// Whether Sonarr monitors the episode.
        pub monitored: Option<bool>,
        /// Subtitle languages the episode misses.
        pub missing_subtitles: Option<Vec<SubtitleLanguage>>,
    }

    impl Compact for Episode {
        type View = EpisodeView;

        fn compact(self) -> EpisodeView {
            EpisodeView {
                sonarr_episode_id: self.sonarr_episode_id,
                sonarr_series_id: self.sonarr_series_id,
                season: self.season,
                episode: self.episode,
                title: self.title,
                monitored: self.monitored,
                missing_subtitles: self.missing_subtitles,
            }
        }
    }

    /// Arguments of `bazarr_list_tags`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct ListTagsToolArgs {
        /// Series or movies.
        pub media_type: LibraryKind,
        /// One-based page number (default 1).
        #[serde(default)]
        pub page: Option<PageNumber>,
        /// Records per page, 1 to 100 (default 25).
        #[serde(default)]
        pub page_size: Option<PageSize>,
    }

    impl McpOperation for ListTags {
        type Args = ListTagsToolArgs;
        type Shape = Window;
        type Result = Items<AsSent<Tag>>;

        fn params(args: ListTagsToolArgs) -> Result<(LibraryKindParams, Window)> {
            let params = LibraryKindParams {
                media_type: args.media_type,
            };
            Ok((params, Window::new(args.page, args.page_size)))
        }

        fn result(tags: Vec<AsSent<Tag>>, window: Window) -> Items<AsSent<Tag>> {
            window.slice(tags)
        }
    }

    /// Arguments of `bazarr_search_library`.
    #[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct SearchLibraryToolArgs {
        /// Text to look for in series and movie titles (case- and
        /// accent-insensitive substring match).
        pub query: String,
        /// One-based page number (default 1).
        #[serde(default)]
        pub page: Option<PageNumber>,
        /// Records per page, 1 to 100 (default 25).
        #[serde(default)]
        pub page_size: Option<PageSize>,
        /// Return full records instead of compact views.
        #[serde(default)]
        pub verbose: bool,
    }

    impl McpOperation for SearchLibrary {
        type Args = SearchLibraryToolArgs;
        type Shape = (Window, bool);
        type Result = Items<Record<AsSent<LibrarySearchResult>>>;

        fn params(args: SearchLibraryToolArgs) -> Result<(SearchLibraryParams, (Window, bool))> {
            let window = Window::new(args.page, args.page_size);
            let params = SearchLibraryParams { query: args.query };
            Ok((params, (window, args.verbose)))
        }

        fn result(
            results: Vec<AsSent<LibrarySearchResult>>,
            (window, verbose): (Window, bool),
        ) -> Self::Result {
            window.slice(results).records(verbose)
        }
    }

    /// A search hit without its poster.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
    pub struct SearchResultView {
        /// Title.
        pub title: Option<String>,
        /// Year.
        pub year: Option<String>,
        /// Sonarr series id, for a series.
        #[serde(rename = "sonarrSeriesId")]
        #[schemars(with = "Option<i64>")]
        pub sonarr_series_id: Option<SeriesId>,
        /// Radarr movie id, for a movie.
        #[serde(rename = "radarrId")]
        #[schemars(with = "Option<i64>")]
        pub radarr_id: Option<MovieId>,
    }

    impl Compact for LibrarySearchResult {
        type View = SearchResultView;

        fn compact(self) -> SearchResultView {
            SearchResultView {
                title: self.title,
                year: self.year,
                sonarr_series_id: self.sonarr_series_id,
                radarr_id: self.radarr_id,
            }
        }
    }

    sliced!(compact ListLanguageProfiles, NoArgs {});

    /// A language profile's id and name.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
    pub struct ProfileView {
        /// Language profile id.
        #[serde(rename = "profileId")]
        pub profile_id: ProfileId,
        /// Profile name.
        pub name: Option<String>,
    }

    impl Compact for LanguageProfile {
        type View = ProfileView;

        fn compact(self) -> ProfileView {
            ProfileView {
                profile_id: self.profile_id,
                name: self.name,
            }
        }
    }

    /// Arguments of `bazarr_list_wanted`.
    #[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct ListWantedToolArgs {
        /// Episodes or movies.
        pub media_type: MediaKind,
        /// Episodes only: filter to these Sonarr episode ids.
        #[serde(default)]
        #[schemars(length(min = 1))]
        pub episode_ids: Option<Vec<EpisodeId>>,
        /// Movies only: filter to these Radarr movie ids.
        #[serde(default)]
        #[schemars(length(min = 1))]
        pub movie_ids: Option<Vec<MovieId>>,
        /// One-based page number (default 1).
        #[serde(default)]
        pub page: Option<PageNumber>,
        /// Records per page, 1 to 100 (default 25).
        #[serde(default)]
        pub page_size: Option<PageSize>,
        /// Return full records instead of compact views.
        #[serde(default)]
        pub verbose: bool,
    }

    /// A page of wanted episodes or movies, tagged by `media_type`.
    #[derive(Debug, Clone, Serialize, JsonSchema)]
    #[serde(tag = "media_type", rename_all = "lowercase")]
    pub enum WantedItems {
        /// Wanted episodes.
        Episode {
            /// The page.
            #[serde(flatten)]
            page: Items<Record<AsSent<WantedEpisode>>>,
        },
        /// Wanted movies.
        Movie {
            /// The page.
            #[serde(flatten)]
            page: Items<Record<AsSent<WantedMovie>>>,
        },
    }

    impl McpOperation for ListWanted {
        type Args = ListWantedToolArgs;
        type Shape = (Window, bool);
        type Result = WantedItems;

        fn params(args: ListWantedToolArgs) -> Result<(ListWantedParams, (Window, bool))> {
            let window = Window::new(args.page, args.page_size);
            let params = ListWantedParams {
                media_type: args.media_type,
                paging: window.paging(),
                episode_ids: args.episode_ids,
                movie_ids: args.movie_ids,
            };
            Ok((params, (window, args.verbose)))
        }

        fn result(output: WantedPage, (window, verbose): (Window, bool)) -> WantedItems {
            match output {
                WantedPage::Episode { page } => WantedItems::Episode {
                    page: window.page(page).records(verbose),
                },
                WantedPage::Movie { page } => WantedItems::Movie {
                    page: window.page(page).records(verbose),
                },
            }
        }
    }

    /// A wanted episode: its ids, number and the subtitles it misses.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
    pub struct WantedEpisodeView {
        /// Sonarr episode id.
        #[serde(rename = "sonarrEpisodeId")]
        pub sonarr_episode_id: EpisodeId,
        /// Sonarr series id.
        #[serde(rename = "sonarrSeriesId")]
        #[schemars(with = "Option<i64>")]
        pub sonarr_series_id: Option<SeriesId>,
        /// Series title.
        #[serde(rename = "seriesTitle")]
        pub series_title: Option<String>,
        /// Season and episode, e.g. `1x02`.
        pub episode_number: Option<String>,
        /// Subtitle languages the episode misses.
        pub missing_subtitles: Option<Vec<SubtitleLanguage>>,
    }

    impl Compact for WantedEpisode {
        type View = WantedEpisodeView;

        fn compact(self) -> WantedEpisodeView {
            WantedEpisodeView {
                sonarr_episode_id: self.sonarr_episode_id,
                sonarr_series_id: self.sonarr_series_id,
                series_title: self.series_title,
                episode_number: self.episode_number,
                missing_subtitles: self.missing_subtitles,
            }
        }
    }

    /// A wanted movie: its id, title and the subtitles it misses.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
    pub struct WantedMovieView {
        /// Radarr movie id.
        #[serde(rename = "radarrId")]
        pub radarr_id: MovieId,
        /// Movie title.
        pub title: Option<String>,
        /// Subtitle languages the movie misses.
        pub missing_subtitles: Option<Vec<SubtitleLanguage>>,
    }

    impl Compact for WantedMovie {
        type View = WantedMovieView;

        fn compact(self) -> WantedMovieView {
            WantedMovieView {
                radarr_id: self.radarr_id,
                title: self.title,
                missing_subtitles: self.missing_subtitles,
            }
        }
    }
}

#[cfg(all(test, feature = "cli"))]
mod tests {
    use clap::ValueEnum;

    use super::*;

    #[test]
    fn a_refused_sort_column_lists_the_columns_of_both_kinds() {
        let series: Vec<_> = SeriesSort::value_variants()
            .iter()
            .map(|column| column.as_str())
            .collect();
        let movie: Vec<_> = MovieSort::value_variants()
            .iter()
            .map(|column| column.as_str())
            .collect();
        let refused = serde_json::from_value::<LibrarySortColumn>("size".into()).unwrap_err();
        assert_eq!(
            refused.to_string(),
            format!(
                "expected a series column ({}) or a movie column ({})",
                series.join(", "),
                movie.join(", ")
            )
        );
    }
}
