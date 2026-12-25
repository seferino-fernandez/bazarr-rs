//! Episode and movie subtitle blacklists.

use bazarr_core::BazarrClient;
use bazarr_core::models::{
    AsSent, BlacklistAddOptions, BlacklistSelector, EpisodeBlacklistEntry, MediaId, MediaKind,
    MediaTarget, MovieBlacklistEntry, Paging, ProviderSubtitle, SeriesId,
};
use serde::{Deserialize, Serialize};
#[cfg(feature = "cli")]
use std::marker::PhantomData;

#[cfg(feature = "cli")]
use crate::cli::{
    CliArgs, EpisodeKind, EpisodeTarget, KindLeaf, LeafHelp, LeafKind, MediaArgs, MovieKind,
    MovieTarget, PagingArgs, rejected,
};
use crate::macros::operation;
use crate::{Receipt, ReceiptIds, Result, Run};

/// Parameters for `bazarr_list_blacklist`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListBlacklistParams {
    /// Which blacklist to list.
    pub media_type: MediaKind,
    /// The rows to return.
    pub paging: Paging,
}

operation! {
    ListBlacklist {
        name: "bazarr_list_blacklist",
        title: "List blacklist",
        about: "List blacklisted episode or movie subtitles",
        policy: READ,
        queued: false,
        cli: [["episodes", "blacklist", "list"] => KindLeaf<EpisodeKind, PagingArgs>, ["movies", "blacklist", "list"] => KindLeaf<MovieKind, PagingArgs>],
        mcp: "List blacklisted episode or movie subtitles",
    }
}

/// Blacklist rows of episodes or movies.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum BlacklistItems {
    /// The episode blacklist.
    Episode(Vec<AsSent<EpisodeBlacklistEntry>>),
    /// The movie blacklist.
    Movie(Vec<AsSent<MovieBlacklistEntry>>),
}

impl Run for ListBlacklist {
    type Params = ListBlacklistParams;
    type Output = BlacklistItems;

    async fn call(client: &BazarrClient, params: ListBlacklistParams) -> Result<BlacklistItems> {
        let blacklist = client.blacklist();
        Ok(match params.media_type {
            MediaKind::Episode => BlacklistItems::Episode(blacklist.episodes(params.paging).await?),
            MediaKind::Movie => BlacklistItems::Movie(blacklist.movies(params.paging).await?),
        })
    }
}

#[cfg(feature = "cli")]
impl<K: LeafKind<MediaKind> + Send + 'static> CliArgs<ListBlacklist> for KindLeaf<K, PagingArgs> {
    fn help() -> Option<LeafHelp> {
        Some(LeafHelp {
            about: format!("List blacklisted {} subtitles", K::NAME),
            long_about: None,
        })
    }

    fn params(self) -> Result<ListBlacklistParams> {
        Ok(ListBlacklistParams {
            media_type: K::KIND,
            paging: self.args.into(),
        })
    }
}

operation! {
    AddBlacklist {
        name: "bazarr_add_blacklist",
        title: "Add blacklist entry",
        about: "Blacklists a subtitle of an episode or movie, deleting its file",
        policy: DESTRUCTIVE_EXTERNAL_ACTION,
        consequence: "Bans the subtitle, deletes its file and queues a search for a replacement. The deleted file cannot be restored.",
        queued: false,
        cli: [["episodes", "blacklist", "add"] => AddBlacklistArgs<EpisodeTarget>, ["movies", "blacklist", "add"] => AddBlacklistArgs<MovieTarget>],
        mcp: "Blacklist an episode or movie subtitle: bans it, DELETES the current subtitle file, and queues a search for a replacement as a job. The provider/subs_id/language/subtitles_path come from a bazarr_list_history row.",
    }
}

/// Parameters for `bazarr_add_blacklist`. The fields come from a history row
/// (`bazarr_list_history`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AddBlacklistParams {
    /// Media type the subtitle belongs to.
    pub media_type: MediaKind,
    /// Sonarr episode id or Radarr movie id.
    pub id: MediaId,
    /// Sonarr series id of the episode. Required when `media_type` is
    /// `episode`; omit it for a movie.
    #[serde(default)]
    pub series_id: Option<SeriesId>,
    /// Provider that served the subtitle.
    pub provider: String,
    /// Provider subtitle id.
    pub subs_id: String,
    /// Subtitle language code (e.g. `en`).
    pub language: String,
    /// Path of the subtitle file to blacklist.
    pub subtitles_path: String,
}

impl AddBlacklistParams {
    /// The episode or movie the parameters address.
    fn target(&self) -> Result<MediaTarget> {
        Ok(MediaTarget::from_parts(
            self.media_type,
            self.id,
            self.series_id,
        )?)
    }
}

impl Run for AddBlacklist {
    type Params = AddBlacklistParams;
    type Output = Receipt;

    fn check(params: &AddBlacklistParams) -> Result<()> {
        params.target().map(drop)
    }

    async fn call(client: &BazarrClient, params: AddBlacklistParams) -> Result<Receipt> {
        let target = params.target()?;
        client
            .blacklist()
            .add(
                target,
                &ProviderSubtitle {
                    provider: params.provider,
                    subs_id: params.subs_id,
                },
                &BlacklistAddOptions {
                    language: params.language,
                    subtitles_path: params.subtitles_path,
                },
            )
            .await?;
        Ok(Receipt::new::<Self>(target.into()))
    }
}

/// Arguments of `episodes blacklist add` and `movies blacklist add`: `T` is
/// the [`EpisodeTarget`] or [`MovieTarget`] the entry is added for.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct AddBlacklistArgs<T: MediaArgs> {
    #[command(flatten)]
    target: T,
    /// Provider that served the subtitle.
    #[arg(long)]
    provider: String,
    /// Provider subtitle id.
    #[arg(long = "subs-id")]
    subs_id: String,
    /// Subtitle language code (e.g. `en`).
    #[arg(long)]
    language: String,
    /// Path of the subtitle file to blacklist.
    #[arg(long)]
    path: String,
}

#[cfg(feature = "cli")]
impl<T: MediaArgs + Send + 'static> CliArgs<AddBlacklist> for AddBlacklistArgs<T> {
    fn help() -> Option<LeafHelp> {
        let about = format!(
            "Blacklist a subtitle: bans it, DELETES the current subtitle file, and queues a \
             search for a replacement. The provider/subs-id/language/path come from {}",
            T::HISTORY_ROW
        );
        Some(LeafHelp {
            long_about: Some(format!(
                "{about}.\n\nAsks for confirmation before sending; `--yes` skips it."
            )),
            about,
        })
    }

    fn params(self) -> Result<AddBlacklistParams> {
        let (id, series_id) = self.target.ids();
        Ok(AddBlacklistParams {
            media_type: T::KIND,
            id,
            series_id,
            provider: self.provider,
            subs_id: self.subs_id,
            language: self.language,
            subtitles_path: self.path,
        })
    }
}

operation! {
    DeleteBlacklist {
        name: "bazarr_delete_blacklist",
        title: "Delete blacklist",
        about: "Deletes episode or movie blacklist entries",
        policy: DELETE,
        consequence: "Removes the entry, or with `all` every entry of this media type, from the blacklist, so Bazarr may download those subtitles again.",
        queued: false,
        cli: [["episodes", "blacklist", "delete"] => DeleteBlacklistArgs<EpisodeTarget>, ["movies", "blacklist", "delete"] => DeleteBlacklistArgs<MovieTarget>],
        mcp: "Delete episode or movie blacklist entries: set only all=true to clear every entry, or pass only provider+subs_id to delete one.",
    }
}

/// Parameters for `bazarr_delete_blacklist`. Set only `all` to clear every
/// entry, or pass only `provider` + `subs_id` to delete one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DeleteBlacklistParams {
    /// Which blacklist to delete from.
    pub media_type: MediaKind,
    /// Clear the entire blacklist.
    #[serde(default)]
    pub all: bool,
    /// Provider of the single entry to delete.
    #[serde(default)]
    pub provider: Option<String>,
    /// Provider subtitle id of the single entry to delete.
    #[serde(default)]
    pub subs_id: Option<String>,
}

impl Run for DeleteBlacklist {
    type Params = DeleteBlacklistParams;
    type Output = Receipt;

    fn check(params: &DeleteBlacklistParams) -> Result<()> {
        let params = params.clone();
        BlacklistSelector::from_parts(params.all, params.provider, params.subs_id)?;
        Ok(())
    }

    async fn call(client: &BazarrClient, params: DeleteBlacklistParams) -> Result<Receipt> {
        let selector = BlacklistSelector::from_parts(params.all, params.provider, params.subs_id)?;
        client
            .blacklist()
            .delete(params.media_type, &selector)
            .await?;
        Ok(Receipt::new::<Self>(ReceiptIds::from(&selector)))
    }
}

/// Arguments of `episodes blacklist delete` and `movies blacklist delete`:
/// `T` is the [`EpisodeTarget`] or [`MovieTarget`] that names the kind.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct DeleteBlacklistArgs<T: MediaArgs> {
    #[arg(
        long,
        conflicts_with_all = ["provider", "subs_id"],
        help = format!("Clear the entire {} blacklist", T::KIND)
    )]
    all: bool,
    /// Provider of the single entry to delete (requires `--subs-id`).
    #[arg(long, requires = "subs_id")]
    provider: Option<String>,
    /// Provider subtitle id of the entry to delete (requires `--provider`).
    #[arg(long = "subs-id", requires = "provider")]
    subs_id: Option<String>,
    #[arg(skip)]
    kind: PhantomData<T>,
}

#[cfg(feature = "cli")]
impl<T: MediaArgs + Send + 'static> CliArgs<DeleteBlacklist> for DeleteBlacklistArgs<T> {
    fn help() -> Option<LeafHelp> {
        let about = "Delete blacklist entries: `--all`, or one entry by `--provider` + `--subs-id`";
        Some(LeafHelp {
            about: about.to_owned(),
            long_about: Some(format!(
                "{about}.\n\nAsks for confirmation before sending; `--yes` skips it."
            )),
        })
    }

    fn params(self) -> Result<DeleteBlacklistParams> {
        // Clap cannot require one of `--all` or the provider pair.
        BlacklistSelector::from_parts(self.all, self.provider.clone(), self.subs_id.clone())
            .map_err(|error| rejected(&error))?;
        Ok(DeleteBlacklistParams {
            media_type: T::KIND,
            all: self.all,
            provider: self.provider,
            subs_id: self.subs_id,
        })
    }
}

#[cfg(feature = "mcp")]
pub use tool::{BlacklistPage, EpisodeBlacklistView, ListBlacklistToolArgs, MovieBlacklistView};

/// The blacklist tool's arguments, result and compact views.
#[cfg(feature = "mcp")]
mod tool {
    use bazarr_core::models::{
        AsSent, EpisodeBlacklistEntry, MediaKind, MovieBlacklistEntry, MovieId, Paging, SeriesId,
        SubtitleLanguage,
    };
    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};

    use super::{BlacklistItems, ListBlacklist, ListBlacklistParams};
    use crate::Result;
    use crate::mcp::{Compact, Items, McpOperation, PageNumber, PageSize, Record, Window};

    /// Arguments of `bazarr_list_blacklist`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct ListBlacklistToolArgs {
        /// Which blacklist to list.
        pub media_type: MediaKind,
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

    /// A page of episode or movie blacklist rows, tagged by `media_type`.
    #[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
    #[serde(tag = "media_type", rename_all = "lowercase")]
    pub enum BlacklistPage {
        /// The episode blacklist.
        Episode {
            /// The page.
            #[serde(flatten)]
            page: Items<Record<AsSent<EpisodeBlacklistEntry>>>,
        },
        /// The movie blacklist.
        Movie {
            /// The page.
            #[serde(flatten)]
            page: Items<Record<AsSent<MovieBlacklistEntry>>>,
        },
    }

    impl McpOperation for ListBlacklist {
        type Args = ListBlacklistToolArgs;
        type Shape = (Window, bool);
        type Result = BlacklistPage;

        fn params(args: ListBlacklistToolArgs) -> Result<(ListBlacklistParams, (Window, bool))> {
            // Bazarr reports no total for the blacklist, so every row is
            // fetched and the page is cut here.
            let params = ListBlacklistParams {
                media_type: args.media_type,
                paging: Paging::default(),
            };
            Ok((
                params,
                (Window::new(args.page, args.page_size), args.verbose),
            ))
        }

        fn result(rows: BlacklistItems, (window, verbose): (Window, bool)) -> BlacklistPage {
            match rows {
                BlacklistItems::Episode(rows) => BlacklistPage::Episode {
                    page: window.slice(rows).records(verbose),
                },
                BlacklistItems::Movie(rows) => BlacklistPage::Movie {
                    page: window.slice(rows).records(verbose),
                },
            }
        }
    }

    /// An episode blacklist row: what identifies the subtitle to remove it.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
    pub struct EpisodeBlacklistView {
        /// Sonarr series id.
        #[serde(rename = "sonarrSeriesId")]
        #[schemars(with = "Option<i64>")]
        pub sonarr_series_id: Option<SeriesId>,
        /// Series title.
        #[serde(rename = "seriesTitle")]
        pub series_title: Option<String>,
        /// Season and episode, e.g. `1x02`.
        pub episode_number: Option<String>,
        /// Provider that served the subtitle.
        pub provider: Option<String>,
        /// Provider subtitle id.
        pub subs_id: Option<String>,
        /// Subtitle language.
        pub language: Option<SubtitleLanguage>,
        /// When it was blacklisted, humanized.
        pub timestamp: Option<String>,
    }

    impl Compact for EpisodeBlacklistEntry {
        type View = EpisodeBlacklistView;

        fn compact(self) -> EpisodeBlacklistView {
            EpisodeBlacklistView {
                sonarr_series_id: self.sonarr_series_id,
                series_title: self.series_title,
                episode_number: self.episode_number,
                provider: self.provider,
                subs_id: self.subs_id,
                language: self.language,
                timestamp: self.timestamp,
            }
        }
    }

    /// A movie blacklist row: what identifies the subtitle to remove it.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
    pub struct MovieBlacklistView {
        /// Radarr movie id.
        #[serde(rename = "radarrId")]
        #[schemars(with = "Option<i64>")]
        pub radarr_id: Option<MovieId>,
        /// Movie title.
        pub title: Option<String>,
        /// Provider that served the subtitle.
        pub provider: Option<String>,
        /// Provider subtitle id.
        pub subs_id: Option<String>,
        /// Subtitle language.
        pub language: Option<SubtitleLanguage>,
        /// When it was blacklisted, humanized.
        pub timestamp: Option<String>,
    }

    impl Compact for MovieBlacklistEntry {
        type View = MovieBlacklistView;

        fn compact(self) -> MovieBlacklistView {
            MovieBlacklistView {
                radarr_id: self.radarr_id,
                title: self.title,
                provider: self.provider,
                subs_id: self.subs_id,
                language: self.language,
                timestamp: self.timestamp,
            }
        }
    }
}
