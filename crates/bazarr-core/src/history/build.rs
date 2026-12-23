//! Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
//!
//! Every function here is pure: it encodes its arguments into a [`Call`]
//! and performs no I/O, so the endpoint's exact wire shape can be checked
//! without a server.

use crate::call::Call;
use crate::pagination::Page;
use crate::pagination::Paging;
use crate::wire::Query;
use crate::{
    models::EpisodeHistoryEntry, models::EpisodeId, models::HistoryAction, models::HistoryStats,
    models::HistoryStatsOptions, models::HistoryTimeFrame, models::MovieHistoryEntry,
    models::MovieId,
};
use reqwest::Method;

pub(crate) fn episodes_history(
    paging: Paging,
    episode_id: Option<EpisodeId>,
) -> Call<Page<EpisodeHistoryEntry>> {
    let mut q = Query::new();
    paging.write(&mut q).opt_int("episodeid", episode_id);
    Call::page(&["api", "episodes", "history"])
        .query(q)
        .id_filtered(episode_id.is_some())
}

pub(crate) fn movies_history(
    paging: Paging,
    radarr_id: Option<MovieId>,
) -> Call<Page<MovieHistoryEntry>> {
    let mut q = Query::new();
    paging.write(&mut q).opt_int("radarrid", radarr_id);
    Call::page(&["api", "movies", "history"])
        .query(q)
        .id_filtered(radarr_id.is_some())
}

pub(crate) fn history_stats(options: &HistoryStatsOptions) -> Call<HistoryStats> {
    let mut q = Query::new();
    q.opt_fixed(
        "timeFrame",
        options.time_frame.map(HistoryTimeFrame::as_str),
    )
    .opt_int("action", options.action.map(HistoryAction::code))
    .opt_str("provider", options.provider.as_deref())
    .opt_str("language", options.language.as_deref());
    Call::bare(Method::GET, &["api", "history", "stats"]).query(q)
}
