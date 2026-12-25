//! Episode and movie subtitle history and its statistics.

use bazarr_core::BazarrClient;
use bazarr_core::models::{
    AsSent, EpisodeHistoryEntry, EpisodeId, HistoryAction, HistoryStats, HistoryStatsOptions,
    HistoryTimeFrame, MediaKind, MovieHistoryEntry, MovieId, Page, Paging,
};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use super::kind;

#[cfg(feature = "cli")]
use crate::cli::{CliArgs, IdFilterPagingArgs, LeafHelp};
use crate::macros::operation;
use crate::{Result, Run};

operation! {
    ListHistory {
        name: "bazarr_list_history",
        title: "List history",
        about: "List episode or movie subtitle-event history (paged with `--page` / `--page-size`)",
        policy: READ,
        queued: false,
        cli: [["episodes", "history", "list"] => EpisodeHistoryArgs, ["movies", "history", "list"] => MovieHistoryArgs],
        mcp: "List episode or movie subtitle-event history, newest first (optional `episode_id` (episodes) or `movie_id` (movies) filter). Each row's `action` is a code: 0 delete, 1 download, 2 manual, 3 upgrade, 4 upload, 5 sync, 6 translated; `timestamp` is relative and `parsed_timestamp` absolute; `score` is a percentage string.",
    }
}

/// Parameters for `bazarr_list_history`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListHistoryParams {
    /// Episode or movie history.
    pub media_type: MediaKind,
    /// The rows to return.
    pub paging: Paging,
    /// Episodes only: filter to one Sonarr episode id.
    pub episode_id: Option<EpisodeId>,
    /// Movies only: filter to one Radarr movie id.
    pub movie_id: Option<MovieId>,
}

/// A page of episode or movie history, tagged by `media_type`.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "media_type", rename_all = "lowercase")]
pub enum HistoryPage {
    /// Episode history.
    Episode {
        /// The page.
        #[serde(flatten)]
        page: Page<AsSent<EpisodeHistoryEntry>>,
    },
    /// Movie history.
    Movie {
        /// The page.
        #[serde(flatten)]
        page: Page<AsSent<MovieHistoryEntry>>,
    },
}

impl Run for ListHistory {
    type Params = ListHistoryParams;
    type Output = HistoryPage;

    fn check(params: &ListHistoryParams) -> Result<()> {
        let media_type = params.media_type;
        match media_type {
            MediaKind::Episode => kind::refuses(media_type, "movie_id", params.movie_id.is_some()),
            MediaKind::Movie => {
                kind::refuses(media_type, "episode_id", params.episode_id.is_some())
            }
        }
    }

    async fn call(client: &BazarrClient, params: ListHistoryParams) -> Result<HistoryPage> {
        Self::check(&params)?;
        let paging = params.paging;
        let history = client.history();
        Ok(match params.media_type {
            MediaKind::Episode => HistoryPage::Episode {
                page: history.episodes(paging, params.episode_id).await?,
            },
            MediaKind::Movie => HistoryPage::Movie {
                page: history.movies(paging, params.movie_id).await?,
            },
        })
    }
}

/// The help of a `history list` leaf, naming its `kind`.
#[cfg(feature = "cli")]
fn list_history_help(kind: &str) -> LeafHelp {
    LeafHelp {
        about: format!("List {kind} subtitle-event history (paged with `--page` / `--page-size`)"),
        long_about: None,
    }
}

/// Arguments of `episodes history list`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct EpisodeHistoryArgs {
    #[command(flatten)]
    paging: IdFilterPagingArgs,
    /// Filter to one Sonarr episode id.
    #[arg(long = "episode-id")]
    episode_id: Option<EpisodeId>,
}

#[cfg(feature = "cli")]
impl CliArgs<ListHistory> for EpisodeHistoryArgs {
    fn help() -> Option<LeafHelp> {
        Some(list_history_help("episode"))
    }

    fn params(self) -> Result<ListHistoryParams> {
        Ok(ListHistoryParams {
            media_type: MediaKind::Episode,
            paging: self.paging.paging(self.episode_id.is_some()),
            episode_id: self.episode_id,
            movie_id: None,
        })
    }
}

/// Arguments of `movies history list`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct MovieHistoryArgs {
    #[command(flatten)]
    paging: IdFilterPagingArgs,
    /// Filter to one Radarr movie id.
    #[arg(long = "movie-id")]
    movie_id: Option<MovieId>,
}

#[cfg(feature = "cli")]
impl CliArgs<ListHistory> for MovieHistoryArgs {
    fn help() -> Option<LeafHelp> {
        Some(list_history_help("movie"))
    }

    fn params(self) -> Result<ListHistoryParams> {
        Ok(ListHistoryParams {
            media_type: MediaKind::Movie,
            paging: self.paging.paging(self.movie_id.is_some()),
            episode_id: None,
            movie_id: self.movie_id,
        })
    }
}

operation! {
    GetHistoryStats {
        name: "bazarr_get_history_stats",
        title: "Get history stats",
        about: "Aggregated day-by-day history counts for series and movies",
        policy: READ,
        queued: false,
        cli: [["history", "stats"] => HistoryStatsArgs],
        examples: ["bazarr history stats", "bazarr history stats --time-frame week --action download", "bazarr -o json history stats --time-frame year --provider opensubtitlescom"],
        mcp: "Aggregated day-by-day subtitle-history counts (series and movies) over a timeframe (Bazarr uses month when time_frame is omitted). Without `action`, only download, manual and upgrade events are counted",
    }
}

/// Parameters for `bazarr_get_history_stats`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct HistoryStatsParams {
    /// Timeframe window (`week`/`month`/`trimester`/`year`). Omit it and
    /// Bazarr uses `month`.
    #[serde(default)]
    pub time_frame: Option<HistoryTimeFrame>,
    /// Filter by action label (delete, download, manual, upgrade, upload, sync,
    /// translated). Omit it and Bazarr counts only download, manual and
    /// upgrade.
    #[serde(default, deserialize_with = "action_label")]
    #[cfg_attr(feature = "mcp", schemars(with = "Option<String>"))]
    pub action: Option<HistoryAction>,
    /// Filter by provider name.
    #[serde(default)]
    pub provider: Option<String>,
    /// Filter by language name.
    #[serde(default)]
    pub language: Option<String>,
}

/// Reads an action by its label, not by the code history rows carry.
fn action_label<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<HistoryAction>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .map(|label| {
            label
                .parse()
                .map_err(|_unknown| D::Error::unknown_variant(&label, &HistoryAction::LABELS))
        })
        .transpose()
}

impl Run for GetHistoryStats {
    type Params = HistoryStatsParams;
    type Output = AsSent<HistoryStats>;

    async fn call(
        client: &BazarrClient,
        params: HistoryStatsParams,
    ) -> Result<AsSent<HistoryStats>> {
        let options = HistoryStatsOptions {
            time_frame: params.time_frame,
            action: params.action,
            provider: params.provider,
            language: params.language,
        };
        Ok(client.history().stats(&options).await?)
    }
}

/// Arguments of `history stats`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct HistoryStatsArgs {
    /// Timeframe window (Bazarr uses `month` when omitted).
    #[arg(long = "time-frame", value_enum)]
    time_frame: Option<HistoryTimeFrame>,
    /// Filter by action label (delete, download, manual, upgrade, upload,
    /// sync, translated). Without it, Bazarr counts only download, manual and
    /// upgrade.
    #[arg(long)]
    action: Option<HistoryAction>,
    /// Filter by provider name.
    #[arg(long)]
    provider: Option<String>,
    /// Filter by language name.
    #[arg(long)]
    language: Option<String>,
}

#[cfg(feature = "cli")]
impl CliArgs<GetHistoryStats> for HistoryStatsArgs {
    fn params(self) -> Result<HistoryStatsParams> {
        Ok(HistoryStatsParams {
            time_frame: self.time_frame,
            action: self.action,
            provider: self.provider,
            language: self.language,
        })
    }
}

#[cfg(feature = "mcp")]
pub use tool::{EpisodeHistoryView, HistoryItems, ListHistoryToolArgs, MovieHistoryView};

/// The history tool's arguments, result and compact views.
#[cfg(feature = "mcp")]
mod tool {
    use bazarr_core::models::{
        AsSent, EpisodeHistoryEntry, EpisodeId, HistoryAction, MediaKind, MovieHistoryEntry,
        MovieId, SeriesId, SubtitleLanguage,
    };
    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};

    use super::{HistoryPage, ListHistory, ListHistoryParams};
    use crate::Result;
    use crate::mcp::{Compact, Items, McpOperation, PageNumber, PageSize, Record, Window};

    /// Arguments of `bazarr_list_history`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct ListHistoryToolArgs {
        /// Episode or movie history.
        pub media_type: MediaKind,
        /// Episodes only: filter to one Sonarr episode id.
        #[serde(default)]
        pub episode_id: Option<EpisodeId>,
        /// Movies only: filter to one Radarr movie id.
        #[serde(default)]
        pub movie_id: Option<MovieId>,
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

    /// A page of episode or movie history, tagged by `media_type`.
    #[derive(Debug, Clone, Serialize, JsonSchema)]
    #[serde(tag = "media_type", rename_all = "lowercase")]
    pub enum HistoryItems {
        /// Episode history.
        Episode {
            /// The page.
            #[serde(flatten)]
            page: Items<Record<AsSent<EpisodeHistoryEntry>>>,
        },
        /// Movie history.
        Movie {
            /// The page.
            #[serde(flatten)]
            page: Items<Record<AsSent<MovieHistoryEntry>>>,
        },
    }

    impl McpOperation for ListHistory {
        type Args = ListHistoryToolArgs;
        type Shape = (Window, bool);
        type Result = HistoryItems;

        fn params(args: ListHistoryToolArgs) -> Result<(ListHistoryParams, (Window, bool))> {
            let window = Window::new(args.page, args.page_size);
            let params = ListHistoryParams {
                media_type: args.media_type,
                paging: window.paging(),
                episode_id: args.episode_id,
                movie_id: args.movie_id,
            };
            Ok((params, (window, args.verbose)))
        }

        fn result(output: HistoryPage, (window, verbose): (Window, bool)) -> HistoryItems {
            match output {
                HistoryPage::Episode { page } => HistoryItems::Episode {
                    page: window.page(page).records(verbose),
                },
                HistoryPage::Movie { page } => HistoryItems::Movie {
                    page: window.page(page).records(verbose),
                },
            }
        }
    }

    /// An episode history row: what happened, to which episode, from which
    /// provider.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
    pub struct EpisodeHistoryView {
        /// What happened.
        pub action: Option<HistoryAction>,
        /// Sonarr series id.
        #[serde(rename = "sonarrSeriesId")]
        #[schemars(with = "Option<i64>")]
        pub sonarr_series_id: Option<SeriesId>,
        /// Sonarr episode id.
        #[serde(rename = "sonarrEpisodeId")]
        #[schemars(with = "Option<i64>")]
        pub sonarr_episode_id: Option<EpisodeId>,
        /// Series title.
        #[serde(rename = "seriesTitle")]
        pub series_title: Option<String>,
        /// Season and episode, e.g. `1x02`.
        pub episode_number: Option<String>,
        /// Subtitle language.
        pub language: Option<SubtitleLanguage>,
        /// Provider that served the subtitle.
        pub provider: Option<String>,
        /// Provider subtitle id.
        pub subs_id: Option<String>,
        /// Path of the subtitle file.
        pub subtitles_path: Option<String>,
        /// Match score, as a percentage string.
        pub score: Option<String>,
        /// When it happened, humanized.
        pub timestamp: Option<String>,
    }

    impl Compact for EpisodeHistoryEntry {
        type View = EpisodeHistoryView;

        fn compact(self) -> EpisodeHistoryView {
            EpisodeHistoryView {
                action: self.action,
                sonarr_series_id: self.sonarr_series_id,
                sonarr_episode_id: self.sonarr_episode_id,
                series_title: self.series_title,
                episode_number: self.episode_number,
                language: self.language,
                provider: self.provider,
                subs_id: self.subs_id,
                subtitles_path: self.subtitles_path,
                score: self.score,
                timestamp: self.timestamp,
            }
        }
    }

    /// A movie history row: what happened, to which movie, from which
    /// provider.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
    pub struct MovieHistoryView {
        /// What happened.
        pub action: Option<HistoryAction>,
        /// Radarr movie id.
        #[serde(rename = "radarrId")]
        #[schemars(with = "Option<i64>")]
        pub radarr_id: Option<MovieId>,
        /// Movie title.
        pub title: Option<String>,
        /// Subtitle language.
        pub language: Option<SubtitleLanguage>,
        /// Provider that served the subtitle.
        pub provider: Option<String>,
        /// Provider subtitle id.
        pub subs_id: Option<String>,
        /// Path of the subtitle file.
        pub subtitles_path: Option<String>,
        /// Match score, as a percentage string.
        pub score: Option<String>,
        /// When it happened, humanized.
        pub timestamp: Option<String>,
    }

    impl Compact for MovieHistoryEntry {
        type View = MovieHistoryView;

        fn compact(self) -> MovieHistoryView {
            MovieHistoryView {
                action: self.action,
                radarr_id: self.radarr_id,
                title: self.title,
                language: self.language,
                provider: self.provider,
                subs_id: self.subs_id,
                subtitles_path: self.subtitles_path,
                score: self.score,
                timestamp: self.timestamp,
            }
        }
    }
}

#[cfg(all(test, feature = "cli", feature = "mcp"))]
mod tests {
    use bazarr_core::models::HistoryAction;
    use clap::Args;

    use super::{HistoryStatsArgs, HistoryStatsParams, ListHistory};
    use crate::Operation;

    /// Joins the lines of a help text.
    fn one_line(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn help_texts_list_every_action() {
        let labels = HistoryAction::LABELS.join(", ");
        let schema = schemars::schema_for!(HistoryStatsParams);
        let tool = schema.pointer("/properties/action/description").unwrap();
        assert!(one_line(tool.as_str().unwrap()).contains(&labels), "{tool}");

        let command = HistoryStatsArgs::augment_args(clap::Command::new("stats"));
        let flag = command
            .get_arguments()
            .find(|argument| argument.get_id() == "action")
            .and_then(|argument| argument.get_long_help().or(argument.get_help()))
            .unwrap()
            .to_string();
        assert!(one_line(&flag).contains(&labels), "{flag}");
    }

    #[test]
    fn the_history_tool_names_every_action_code() {
        let codes: Vec<String> = HistoryAction::LABELS
            .iter()
            .enumerate()
            .map(|(code, label)| format!("{code} {label}"))
            .collect();
        let description = ListHistory::SPEC.mcp.unwrap().description;
        assert!(description.contains(&codes.join(", ")), "{description}");
    }
}
