//! Subtitle providers: manual search, grabs and throttling.

use bazarr_core::BazarrClient;
use bazarr_core::models::{
    AsSent, MediaId, MediaKind, MediaRef, MediaTarget, ProviderGrabOptions, ProviderSearchResult,
    ProviderStatus, ProviderSubtitle, SeriesId, SubtitleFlags,
};
use serde::Deserialize;

#[cfg(feature = "cli")]
use crate::cli::{
    CliArgs, EpisodeRef, EpisodeTarget, GrabWording, LeafHelp, MediaArgs, MovieTarget,
    SubtitleFlagArgs,
};
use crate::macros::operation;
use crate::{NoArgs, Receipt, ReceiptIds, Result, Run};

operation! {
    SearchSubtitles {
        name: "bazarr_search_subtitles",
        title: "Search subtitles",
        about: "Searches providers for an episode or movie's subtitles",
        policy: SEARCH,
        queued: false,
        cli: [["episodes", "subtitles", "search"] => EpisodeRef, ["movies", "subtitles", "search"] => MovieTarget],
        examples: ["bazarr episodes subtitles search 345", "bazarr -o json episodes subtitles search 345", "bazarr movies subtitles search 7", "bazarr -o json movies subtitles search 7"],
        mcp: "Manually search subtitle providers for an episode or movie. Each result carries a `provider` name and an opaque `subtitle` id; pass both verbatim to bazarr_grab_subtitles to download one.",
    }
}

/// Parameters for `bazarr_search_subtitles`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchSubtitleParams {
    /// Media type to search providers for.
    pub media_type: MediaKind,
    /// Sonarr episode id or Radarr movie id.
    pub id: MediaId,
}

impl Run for SearchSubtitles {
    type Params = SearchSubtitleParams;
    type Output = Vec<AsSent<ProviderSearchResult>>;

    async fn call(
        client: &BazarrClient,
        params: SearchSubtitleParams,
    ) -> Result<Vec<AsSent<ProviderSearchResult>>> {
        let media = MediaRef::from((params.media_type, params.id));
        Ok(client.providers().search(media).await?)
    }
}

/// The help of the `subtitles search` leaf of `group`, which names `one`
/// item.
#[cfg(feature = "cli")]
fn search_help(one: &str, group: &str) -> LeafHelp {
    let about = format!("Manually search providers for subtitles for {one}");
    LeafHelp {
        long_about: Some(format!(
            "{about}.\n\nUse `--output json` to copy the `provider` and opaque `subtitle` id to \
             pass to `{group} subtitles grab`."
        )),
        about,
    }
}

#[cfg(feature = "cli")]
impl CliArgs<SearchSubtitles> for EpisodeRef {
    fn help() -> Option<LeafHelp> {
        Some(search_help(EpisodeTarget::ONE, EpisodeTarget::GROUP))
    }

    fn params(self) -> Result<SearchSubtitleParams> {
        Ok(SearchSubtitleParams {
            media_type: MediaKind::Episode,
            id: self.episode_id.into(),
        })
    }
}

#[cfg(feature = "cli")]
impl CliArgs<SearchSubtitles> for MovieTarget {
    fn help() -> Option<LeafHelp> {
        Some(search_help(MovieTarget::ONE, MovieTarget::GROUP))
    }

    fn params(self) -> Result<SearchSubtitleParams> {
        Ok(SearchSubtitleParams {
            media_type: MediaKind::Movie,
            id: self.movie_id.into(),
        })
    }
}

operation! {
    GrabSubtitles {
        name: "bazarr_grab_subtitles",
        title: "Grab subtitles",
        about: "Downloads a chosen provider subtitle for an episode or movie",
        policy: EXTERNAL_ACTION,
        queued: true,
        cli: [["episodes", "subtitles", "grab"] => GrabArgs<EpisodeTarget>, ["movies", "subtitles", "grab"] => GrabArgs<MovieTarget>],
        mcp: "Grab a provider subtitle for an episode or movie. Pass `provider` and the opaque `subtitle` id verbatim from bazarr_search_subtitles. An existing subtitle file for the same language can be replaced, and Bazarr keeps no backup. Bazarr queues the download as a job; success means it was queued, so check `bazarr_list_system_jobs` for the result.",
    }
}

/// Parameters for `bazarr_grab_subtitles`. `provider` and `subtitle` come
/// verbatim from the search tool's result.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct GrabSubtitleParams {
    /// Media type the subtitle belongs to.
    pub media_type: MediaKind,
    /// Sonarr episode id or Radarr movie id.
    pub id: MediaId,
    /// Sonarr series id of the episode. Required when `media_type` is
    /// `episode`; omit it for a movie.
    #[serde(default)]
    pub series_id: Option<SeriesId>,
    /// Provider name from the search result.
    pub provider: String,
    /// Opaque subtitle id blob from the search result (pass verbatim).
    pub subtitle: String,
    /// Grab a hearing-impaired subtitle.
    #[serde(default)]
    pub hi: bool,
    /// Grab a forced subtitle.
    #[serde(default)]
    pub forced: bool,
    /// Keep the provider's original subtitle format.
    #[serde(default)]
    pub original_format: bool,
}

impl GrabSubtitleParams {
    /// The episode or movie the parameters address.
    fn target(&self) -> Result<MediaTarget> {
        Ok(MediaTarget::from_parts(
            self.media_type,
            self.id,
            self.series_id,
        )?)
    }
}

impl Run for GrabSubtitles {
    type Params = GrabSubtitleParams;
    type Output = Receipt;

    fn check(params: &GrabSubtitleParams) -> Result<()> {
        params.target().map(drop)
    }

    async fn call(client: &BazarrClient, params: GrabSubtitleParams) -> Result<Receipt> {
        let target = params.target()?;
        client
            .providers()
            .grab(
                target,
                &ProviderSubtitle {
                    provider: params.provider,
                    subs_id: params.subtitle,
                },
                &ProviderGrabOptions {
                    flags: SubtitleFlags {
                        forced: params.forced,
                        hi: params.hi,
                    },
                    original_format: params.original_format,
                },
            )
            .await?;
        Ok(Receipt::new::<Self>(target.into()))
    }
}

/// Arguments of `episodes subtitles grab` and `movies subtitles grab`: `T`
/// is the [`EpisodeTarget`] or [`MovieTarget`] to grab for.
#[cfg(feature = "cli")]
#[derive(clap::Args)]
pub struct GrabArgs<T: MediaArgs> {
    #[command(flatten)]
    target: T,
    /// Provider name from the search result.
    #[arg(long)]
    provider: String,
    /// Opaque subtitle id blob from the search result.
    #[arg(long)]
    subtitle: String,
    #[command(flatten)]
    flags: SubtitleFlagArgs<GrabWording>,
    /// Keep the provider's original subtitle format.
    #[arg(long = "original-format")]
    original_format: bool,
}

#[cfg(feature = "cli")]
impl<T: MediaArgs + Send + 'static> CliArgs<GrabSubtitles> for GrabArgs<T> {
    fn help() -> Option<LeafHelp> {
        let about = format!("Grab a provider subtitle for {}", T::ONE);
        Some(LeafHelp {
            long_about: Some(format!(
                "{about}.\n\nPass `--provider` and `--subtitle` verbatim from `{} \
                 subtitles search --output json`. An existing subtitle file for the same \
                 language can be replaced, and Bazarr keeps no backup. Bazarr queues the download \
                 as a job; check `bazarr system jobs list` for the result.",
                T::GROUP
            )),
            about,
        })
    }

    fn params(self) -> Result<GrabSubtitleParams> {
        let (id, series_id) = self.target.ids();
        let flags = SubtitleFlags::from(self.flags);
        Ok(GrabSubtitleParams {
            media_type: T::KIND,
            id,
            series_id,
            provider: self.provider,
            subtitle: self.subtitle,
            hi: flags.hi,
            forced: flags.forced,
            original_format: self.original_format,
        })
    }
}

operation! {
    ListProviders {
        name: "bazarr_list_providers",
        title: "List providers",
        about: "Show subtitle-provider throttle status",
        policy: READ,
        queued: false,
        cli: [["providers", "list"] => ListProvidersArgs],
        mcp: "List subtitle-provider throttle status (name, status, retry); with history=true, list the providers seen in subtitle history instead (status History, retry -)",
    }
}

/// Parameters for `bazarr_list_providers`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ListProvidersParams {
    /// When true, list the providers seen in subtitle history (excluding
    /// `manual`), each with status `History` and retry `-`, instead of live
    /// throttle status.
    pub history: bool,
}

impl Run for ListProviders {
    type Params = ListProvidersParams;
    type Output = Vec<AsSent<ProviderStatus>>;

    async fn call(
        client: &BazarrClient,
        params: ListProvidersParams,
    ) -> Result<Vec<AsSent<ProviderStatus>>> {
        let providers = if params.history {
            client.providers().in_history().await?
        } else {
            client.providers().status().await?
        };
        Ok(providers)
    }
}

/// Arguments of `providers list`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct ListProvidersArgs {
    /// List the providers seen in subtitle history instead of live
    /// throttle status: each shows status `History` and retry `-`, and
    /// `manual` is excluded.
    #[arg(long)]
    history: bool,
}

#[cfg(feature = "cli")]
impl CliArgs<ListProviders> for ListProvidersArgs {
    fn params(self) -> Result<ListProvidersParams> {
        Ok(ListProvidersParams {
            history: self.history,
        })
    }
}

operation! {
    ResetProviders {
        name: "bazarr_reset_providers",
        title: "Reset providers",
        about: "Reset throttling on all providers",
        policy: CLOSED_UPDATE,
        queued: false,
        cli: [["providers", "reset"] => NoArgs],
        mcp: "Reset throttling on all subtitle providers",
    }
}

impl Run for ResetProviders {
    type Params = NoArgs;
    type Output = Receipt;

    async fn call(client: &BazarrClient, _: NoArgs) -> Result<Receipt> {
        client.providers().reset().await?;
        Ok(Receipt::new::<Self>(ReceiptIds::None))
    }
}

#[cfg(feature = "mcp")]
pub use tool::{ListProvidersToolArgs, ProviderResultView, SearchSubtitlesToolArgs};

/// The provider list tools' arguments and the compact view of a search
/// result.
#[cfg(feature = "mcp")]
mod tool {
    use bazarr_core::models::{AsSent, MediaId, MediaKind, ProviderSearchResult, ProviderStatus};
    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};

    use super::{ListProviders, ListProvidersParams, SearchSubtitleParams, SearchSubtitles};
    use crate::Result;
    use crate::mcp::{Compact, Items, McpOperation, PageNumber, PageSize, Record, Window};

    /// Arguments of `bazarr_search_subtitles`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct SearchSubtitlesToolArgs {
        /// Media type to search providers for.
        pub media_type: MediaKind,
        /// Sonarr episode id or Radarr movie id.
        pub id: MediaId,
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

    impl McpOperation for SearchSubtitles {
        type Args = SearchSubtitlesToolArgs;
        type Shape = (Window, bool);
        type Result = Items<Record<AsSent<ProviderSearchResult>>>;

        fn params(args: SearchSubtitlesToolArgs) -> Result<(SearchSubtitleParams, (Window, bool))> {
            let window = Window::new(args.page, args.page_size);
            let params = SearchSubtitleParams {
                media_type: args.media_type,
                id: args.id,
            };
            Ok((params, (window, args.verbose)))
        }

        fn result(
            results: Vec<AsSent<ProviderSearchResult>>,
            (window, verbose): (Window, bool),
        ) -> Self::Result {
            window.slice(results).records(verbose)
        }
    }

    /// A provider search result: what `bazarr_grab_subtitles` takes, and
    /// how well it matches.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
    pub struct ProviderResultView {
        /// Provider name.
        pub provider: Option<String>,
        /// Opaque subtitle id.
        pub subtitle: Option<String>,
        /// Subtitle language.
        pub language: Option<String>,
        /// Whether the subtitle is forced.
        pub forced: Option<String>,
        /// Whether the subtitle is for the hearing impaired.
        pub hearing_impaired: Option<String>,
        /// Original format flag.
        pub original_format: Option<String>,
        /// Match score.
        pub score: Option<i64>,
        /// Release names the subtitle was made for.
        pub release_info: Option<Vec<String>>,
    }

    impl Compact for ProviderSearchResult {
        type View = ProviderResultView;

        fn compact(self) -> ProviderResultView {
            ProviderResultView {
                provider: self.provider,
                subtitle: self.subtitle,
                language: self.language,
                forced: self.forced,
                hearing_impaired: self.hearing_impaired,
                original_format: self.original_format,
                score: self.score,
                release_info: self.release_info,
            }
        }
    }

    /// Arguments of `bazarr_list_providers`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct ListProvidersToolArgs {
        /// When true, list the providers seen in subtitle history (excluding
        /// `manual`), each with status `History` and retry `-`, instead of
        /// live throttle status.
        #[serde(default)]
        pub history: bool,
        /// One-based page number (default 1).
        #[serde(default)]
        pub page: Option<PageNumber>,
        /// Records per page, 1 to 100 (default 25).
        #[serde(default)]
        pub page_size: Option<PageSize>,
    }

    impl McpOperation for ListProviders {
        type Args = ListProvidersToolArgs;
        type Shape = Window;
        type Result = Items<AsSent<ProviderStatus>>;

        fn params(args: ListProvidersToolArgs) -> Result<(ListProvidersParams, Window)> {
            let params = ListProvidersParams {
                history: args.history,
            };
            Ok((params, Window::new(args.page, args.page_size)))
        }

        fn result(
            providers: Vec<AsSent<ProviderStatus>>,
            window: Window,
        ) -> Items<AsSent<ProviderStatus>> {
            window.slice(providers)
        }
    }
}
