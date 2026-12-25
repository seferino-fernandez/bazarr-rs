//! Argument types more than one leaf shares.
//!
//! The kind-specific wording of a shared type comes from [`MediaArgs`],
//! [`FlagWording`] or [`LibraryListKind`].

use std::marker::PhantomData;
use std::str::FromStr;

use bazarr_core::models::{
    EpisodeId, LibraryKind, LibraryQuery, LibrarySort, MediaKind, MediaTarget, MovieId, MovieSort,
    Paging, ProfileFilter, SeriesId, SeriesSort, SortOrder, SubtitleFlags,
};
use clap::{Arg, ArgAction, ArgMatches, Args, Command, FromArgMatches};

use crate::ops::library::LibrarySortColumn;
use crate::{Failure, Result};

/// Addresses one Sonarr series by its id.
#[derive(Debug, Clone, Copy, Args)]
pub struct SeriesTarget {
    /// Sonarr series id.
    #[arg(value_name = "SERIES_ID")]
    pub series_id: SeriesId,
}

/// Names one Sonarr episode by its episode id alone.
#[derive(Debug, Clone, Copy, Args)]
pub struct EpisodeRef {
    /// Sonarr episode id.
    #[arg(value_name = "EPISODE_ID")]
    pub episode_id: EpisodeId,
}

/// Addresses one Sonarr episode by its episode id and its series id.
#[derive(Debug, Clone, Copy, Args)]
pub struct EpisodeTarget {
    /// Sonarr episode id.
    #[arg(value_name = "EPISODE_ID")]
    pub episode_id: EpisodeId,
    /// Sonarr series id of the episode.
    #[arg(long = "series-id")]
    pub series_id: SeriesId,
}

impl From<EpisodeTarget> for MediaTarget {
    fn from(target: EpisodeTarget) -> Self {
        Self::Episode {
            series: target.series_id,
            episode: target.episode_id,
        }
    }
}

/// Addresses one Radarr movie by its movie id.
#[derive(Debug, Clone, Copy, Args)]
pub struct MovieTarget {
    /// Radarr movie id.
    #[arg(value_name = "MOVIE_ID")]
    pub movie_id: MovieId,
}

impl From<MovieTarget> for MediaTarget {
    fn from(target: MovieTarget) -> Self {
        Self::Movie(target.movie_id)
    }
}

/// The words a shared episode or movie command uses for its kind, and the
/// ids it addresses.
pub trait MediaArgs: Args + Into<MediaTarget> {
    /// Names the kind, as in "episode blacklist".
    const KIND: MediaKind;
    /// Names one item with its article, as in "for an episode".
    const ONE: &'static str;
    /// Names the CLI command group, as in "`episodes subtitles search`".
    const GROUP: &'static str;
    /// Names the history row a blacklist entry comes from, with its article.
    const HISTORY_ROW: &'static str;

    /// Returns the episode or movie id, and the episode's series id.
    fn ids(&self) -> (u32, Option<u32>);

    /// Returns [`MediaArgs::ids`] as the parameters' wire integers.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Input`] for an id past `i32::MAX`.
    fn wire_ids(&self) -> Result<(i32, Option<i32>)> {
        let (id, series_id) = self.ids();
        Ok((wire_id(id)?, series_id.map(wire_id).transpose()?))
    }
}

/// Converts a validated id into the parameters' wire integer.
///
/// # Errors
///
/// Returns [`Failure::Input`] for an id past `i32::MAX`.
pub(crate) fn wire_id(id: u32) -> Result<i32> {
    i32::try_from(id).map_err(|_overflow| Failure::input(format!("id {id} is out of range")))
}

impl MediaArgs for EpisodeTarget {
    const KIND: MediaKind = MediaKind::Episode;
    const ONE: &'static str = "an episode";
    const GROUP: &'static str = "episodes";
    const HISTORY_ROW: &'static str = "an `episodes history list` row";

    fn ids(&self) -> (u32, Option<u32>) {
        (self.episode_id.get(), Some(self.series_id.get()))
    }
}

impl MediaArgs for MovieTarget {
    const KIND: MediaKind = MediaKind::Movie;
    const ONE: &'static str = "a movie";
    const GROUP: &'static str = "movies";
    const HISTORY_ROW: &'static str = "a `movies history list` row";

    fn ids(&self) -> (u32, Option<u32>) {
        (self.movie_id.get(), None)
    }
}

/// Wraps arguments `A` for one kind-specific leaf command.
///
/// Used when both leaves of a per-kind operation take the same arguments; the
/// leaf's kind `K` sets the operation's `media_type`.
#[derive(Debug, Args)]
pub struct KindLeaf<K: Send + 'static, A: Args + FromArgMatches> {
    /// The leaf's own arguments.
    #[command(flatten)]
    pub args: A,
    #[arg(skip)]
    kind: PhantomData<K>,
}

/// The kind of item a [`KindLeaf`] addresses, as `media_type` value `T`.
pub trait LeafKind<T> {
    /// The leaf's `media_type`.
    const KIND: T;
    /// Names the kind in help, as in "series tag".
    const NAME: &'static str;
}

/// Marks the series leaf of an operation.
#[derive(Debug)]
pub enum SeriesKind {}

/// Marks the episode leaf of an operation.
#[derive(Debug)]
pub enum EpisodeKind {}

/// Marks the movie leaf of an operation.
#[derive(Debug)]
pub enum MovieKind {}

impl LeafKind<LibraryKind> for SeriesKind {
    const KIND: LibraryKind = LibraryKind::Series;
    const NAME: &'static str = "series";
}

impl LeafKind<LibraryKind> for MovieKind {
    const KIND: LibraryKind = LibraryKind::Movie;
    const NAME: &'static str = "movie";
}

impl LeafKind<MediaKind> for EpisodeKind {
    const KIND: MediaKind = MediaKind::Episode;
    const NAME: &'static str = "episode";
}

impl LeafKind<MediaKind> for MovieKind {
    const KIND: MediaKind = MediaKind::Movie;
    const NAME: &'static str = "movie";
}

/// Pages a list with `--page` and `--page-size`.
#[derive(Debug, Clone, Copy, Args)]
pub struct PagingArgs {
    /// 1-based page number to return.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    pub page: u32,
    /// Number of rows per page, from 1 to 1000.
    #[arg(
        long = "page-size",
        default_value_t = DEFAULT_PAGE_SIZE,
        value_parser = clap::value_parser!(u32).range(1..=i64::from(MAX_PAGE_SIZE))
    )]
    pub page_size: u32,
}

/// Rows per page when `--page-size` is not given.
const DEFAULT_PAGE_SIZE: u32 = 50;

/// The largest `--page-size`.
const MAX_PAGE_SIZE: u32 = 1000;

/// Converts one-based `--page` and `--page-size` flags into Bazarr's offset
/// [`Paging`].
///
/// # Examples
///
/// ```
/// use bazarr_catalog::cli::PagingArgs;
/// use bazarr_core::models::Paging;
///
/// let paging = Paging::from(PagingArgs { page: 3, page_size: 25 });
/// assert_eq!(paging, Paging { start: Some(50), length: Some(25) });
/// ```
impl From<PagingArgs> for Paging {
    fn from(args: PagingArgs) -> Self {
        Self {
            start: Some(args.page.saturating_sub(1).saturating_mul(args.page_size)),
            length: Some(args.page_size),
        }
    }
}

/// Pages a list that an id filter can narrow, with `--page` and `--page-size`.
#[derive(Debug, Clone, Copy, Args)]
pub struct IdFilterPagingArgs {
    /// 1-based page number to return, 1 when omitted. A list filtered by id is
    /// paged only when `--page` or `--page-size` is given.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    page: Option<u32>,
    /// Number of rows per page, from 1 to 1000, 50 when omitted.
    #[arg(
        long = "page-size",
        value_parser = clap::value_parser!(u32).range(1..=i64::from(MAX_PAGE_SIZE))
    )]
    page_size: Option<u32>,
}

impl IdFilterPagingArgs {
    /// Returns the page asked for: with neither flag, every match when the list
    /// is `filtered` by id, or else the first page.
    pub(crate) fn paging(self, filtered: bool) -> Paging {
        if filtered && self.page.is_none() && self.page_size.is_none() {
            return Paging::default();
        }
        PagingArgs {
            page: self.page.unwrap_or(1),
            page_size: self.page_size.unwrap_or(DEFAULT_PAGE_SIZE),
        }
        .into()
    }
}

/// How one command words its `--forced` and `--hi` flags, and which comes
/// first.
pub trait FlagWording {
    /// Help for `--forced`.
    const FORCED: &'static str;
    /// Help for `--hi`.
    const HI: &'static str;
    /// Lists `--hi` before `--forced`.
    const HI_FIRST: bool = false;
}

/// Words the flags of a provider grab.
pub(crate) struct GrabWording;

impl FlagWording for GrabWording {
    const FORCED: &'static str = "Grab a forced subtitle";
    const HI: &'static str = "Grab a hearing-impaired subtitle";
    const HI_FIRST: bool = true;
}

/// Words the flags of an auto-download.
pub(crate) struct DownloadWording;

impl FlagWording for DownloadWording {
    const FORCED: &'static str = "Download a forced subtitle";
    const HI: &'static str = "Download a hearing-impaired subtitle";
}

/// Words the flags that describe an existing subtitle (delete and sync).
pub(crate) struct ExistingWording;

impl FlagWording for ExistingWording {
    const FORCED: &'static str = "The subtitle is forced";
    const HI: &'static str = "The subtitle is hearing-impaired";
}

/// Words the flags of an upload.
pub(crate) struct UploadWording;

impl FlagWording for UploadWording {
    const FORCED: &'static str = "Tag the uploaded subtitle as forced";
    const HI: &'static str = "Tag the uploaded subtitle as hearing-impaired";
}

/// Words the flags of a translation's result.
pub(crate) struct TranslateWording;

impl FlagWording for TranslateWording {
    const FORCED: &'static str = "Tag the result as forced";
    const HI: &'static str = "Tag the result as hearing-impaired";
}

/// The `--forced` and `--hi` flags, worded by `W`, and the one place the CLI
/// builds a [`SubtitleFlags`].
///
/// [`Args`] is implemented by hand because the derive cannot vary the order of
/// two fields per use, and a grab lists `--hi` first.
pub struct SubtitleFlagArgs<W> {
    forced: bool,
    hi: bool,
    wording: PhantomData<W>,
}

impl<W> From<SubtitleFlagArgs<W>> for SubtitleFlags {
    fn from(args: SubtitleFlagArgs<W>) -> Self {
        Self {
            forced: args.forced,
            hi: args.hi,
        }
    }
}

impl<W: FlagWording> FromArgMatches for SubtitleFlagArgs<W> {
    fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
        Ok(Self {
            forced: matches.get_flag("forced"),
            hi: matches.get_flag("hi"),
            wording: PhantomData,
        })
    }

    fn update_from_arg_matches(&mut self, matches: &ArgMatches) -> Result<(), clap::Error> {
        *self = Self::from_arg_matches(matches)?;
        Ok(())
    }
}

impl<W: FlagWording> Args for SubtitleFlagArgs<W> {
    fn augment_args(cmd: Command) -> Command {
        let forced = flag("forced", "FORCED", W::FORCED);
        let hi = flag("hi", "HI", W::HI);
        if W::HI_FIRST {
            cmd.arg(hi).arg(forced)
        } else {
            cmd.arg(forced).arg(hi)
        }
    }

    fn augment_args_for_update(cmd: Command) -> Command {
        Self::augment_args(cmd)
    }
}

/// Builds the `--name` boolean flag exactly as `#[arg(long)] name: bool`
/// derives it.
fn flag(name: &'static str, value_name: &'static str, help: &'static str) -> Arg {
    Arg::new(name)
        .long(name)
        .value_name(value_name)
        .action(ArgAction::SetTrue)
        .help(help)
}

/// The words `series list` and `movies list` use for their kind.
pub trait LibraryListKind:
    LibrarySort<Id: FromStr<Err: std::error::Error + Send + Sync + 'static> + Send + Sync + 'static>
    + clap::ValueEnum
    + Send
    + Sync
    + 'static
{
    /// Names the items, as in "Only series missing subtitles".
    const ITEMS: &'static str;
    /// Long name of the id filter flag.
    const IDS_FLAG: &'static str;
    /// Value name of the id filter flag.
    const IDS_VALUE: &'static str;
    /// Help for the id filter flag.
    const IDS_HELP: &'static str;
    /// The list's `media_type`.
    const KIND: LibraryKind;

    /// Places the id filter in the list parameters' series or movie ids.
    fn split_ids(ids: Option<Vec<Self::Id>>) -> (Option<Vec<SeriesId>>, Option<Vec<MovieId>>);

    /// Converts the sort column into a [`LibrarySortColumn`].
    fn column(self) -> LibrarySortColumn;
}

impl LibraryListKind for SeriesSort {
    const ITEMS: &'static str = "series";
    const IDS_FLAG: &'static str = "series-id";
    const IDS_VALUE: &'static str = "SERIES_ID";
    const IDS_HELP: &'static str = "Filter to specific Sonarr series ids (repeatable)";
    const KIND: LibraryKind = LibraryKind::Series;

    fn split_ids(ids: Option<Vec<SeriesId>>) -> (Option<Vec<SeriesId>>, Option<Vec<MovieId>>) {
        (ids, None)
    }

    fn column(self) -> LibrarySortColumn {
        LibrarySortColumn::Series(self)
    }
}

impl LibraryListKind for MovieSort {
    const ITEMS: &'static str = "movies";
    const IDS_FLAG: &'static str = "movie-id";
    const IDS_VALUE: &'static str = "MOVIE_ID";
    const IDS_HELP: &'static str = "Filter to specific Radarr movie ids (repeatable)";
    const KIND: LibraryKind = LibraryKind::Movie;

    fn split_ids(ids: Option<Vec<MovieId>>) -> (Option<Vec<SeriesId>>, Option<Vec<MovieId>>) {
        (None, ids)
    }

    fn column(self) -> LibrarySortColumn {
        LibrarySortColumn::Movie(self)
    }
}

/// The paging, filters and sort of `series list` and `movies list`, read as
/// a [`LibraryQuery`].
#[derive(Args)]
pub struct LibraryListArgs<S: LibraryListKind> {
    #[command(flatten)]
    paging: PagingArgs,
    #[arg(long = S::IDS_FLAG, value_name = S::IDS_VALUE, help = S::IDS_HELP)]
    ids: Vec<S::Id>,
    /// Sort by this column (Bazarr sorts by title when unset).
    #[arg(long, value_enum)]
    sort: Option<S>,
    /// Sort in descending order (ascending when unset).
    #[arg(long)]
    desc: bool,
    #[command(flatten)]
    monitored: MonitoredFilter,
    #[arg(long, help = format!("Only {} missing subtitles", S::ITEMS))]
    missing: bool,
    #[arg(
        long,
        value_name = "ID|none",
        value_parser = ProfileFilter::from_str,
        help = format!(
            "Only {items} with this language-profile id, or `none` for {items} without a profile",
            items = S::ITEMS
        )
    )]
    profile: Option<ProfileFilter>,
    #[arg(
        long = "audio-language",
        value_name = "NAME",
        help = format!(
            "Only {} with this audio language, given by language NAME (e.g. `English`), not code",
            S::ITEMS
        )
    )]
    audio_language: Option<String>,
    #[arg(
        long = "tag",
        value_name = "TAG",
        help = format!("Only {} carrying this tag (repeatable; tags match any)", S::ITEMS)
    )]
    tag: Vec<String>,
}

impl<S: LibraryListKind> From<LibraryListArgs<S>> for LibraryQuery<S> {
    fn from(args: LibraryListArgs<S>) -> Self {
        Self {
            paging: args.paging.into(),
            ids: args.ids,
            sort_by: args.sort,
            sort_order: args.desc.then_some(SortOrder::Desc),
            monitored: args.monitored.filter(),
            profile: args.profile,
            missing: args.missing.then_some(true),
            audio_language: args.audio_language,
            tags: args.tag,
        }
    }
}

/// Shared monitored/unmonitored filter for library lists.
#[derive(Debug, clap::Args)]
pub(crate) struct MonitoredFilter {
    /// Only monitored items.
    #[arg(long, conflicts_with = "unmonitored")]
    monitored: bool,
    /// Only unmonitored items.
    #[arg(long)]
    unmonitored: bool,
}

impl MonitoredFilter {
    /// Returns the selected monitored state, or no filter when neither flag is set.
    pub(crate) fn filter(&self) -> Option<bool> {
        tri_state(self.monitored, self.unmonitored)
    }
}

/// Folds an enable flag and its explicit-disable counterpart into a
/// tri-state: `Some(true)`, `Some(false)`, or unset. Clap makes the two flags
/// mutually exclusive.
pub(crate) fn tri_state(enable: bool, disable: bool) -> Option<bool> {
    if enable {
        Some(true)
    } else if disable {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::MonitoredFilter;

    #[test]
    fn monitored_filter_has_three_states() {
        for (monitored, unmonitored, expected) in [
            (true, false, Some(true)),
            (false, true, Some(false)),
            (false, false, None),
        ] {
            assert_eq!(
                MonitoredFilter {
                    monitored,
                    unmonitored,
                }
                .filter(),
                expected
            );
        }
    }
}
