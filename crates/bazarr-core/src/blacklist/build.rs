//! Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
//!
//! Every function here is pure: it encodes its arguments into a [`Call`]
//! and performs no I/O, so the endpoint's exact wire shape can be checked
//! without a server.

use crate::call::Call;
use crate::pagination::Paging;
use crate::wire::Query;
use crate::{
    models::AsSent, models::BlacklistAddOptions, models::BlacklistSelector,
    models::EpisodeBlacklistEntry, models::MediaKind, models::MediaTarget,
    models::MovieBlacklistEntry, models::ProviderSubtitle,
};
use reqwest::Method;

pub(crate) fn episodes_blacklist(paging: Paging) -> Call<Vec<AsSent<EpisodeBlacklistEntry>>> {
    let mut q = Query::new();
    paging.write(&mut q);
    Call::envelope(Method::GET, &["api", "episodes", "blacklist"]).query(q)
}

pub(crate) fn movies_blacklist(paging: Paging) -> Call<Vec<AsSent<MovieBlacklistEntry>>> {
    let mut q = Query::new();
    paging.write(&mut q);
    Call::envelope(Method::GET, &["api", "movies", "blacklist"]).query(q)
}

pub(crate) fn blacklist_add(
    target: MediaTarget,
    subtitle: &ProviderSubtitle,
    options: &BlacklistAddOptions,
) -> Call<()> {
    let mut q = Query::new();
    target
        .write_ids(&mut q)
        .str("provider", &subtitle.provider)
        .str("subs_id", &subtitle.subs_id)
        .str("language", &options.language)
        .str("subtitles_path", &options.subtitles_path);
    Call::empty(Method::POST, target.blacklist_path()).query(q)
}

pub(crate) fn blacklist_delete(kind: MediaKind, selector: &BlacklistSelector) -> Call<()> {
    Call::empty(Method::DELETE, kind.blacklist_path()).query(blacklist_delete_query(selector))
}

/// Builds the blacklist-delete query: `all=true` to clear everything (the
/// lowercase literal Bazarr's `== "true"` check requires, not `py_bool`), or
/// `provider` + `subs_id` to delete one entry.
fn blacklist_delete_query(selector: &BlacklistSelector) -> Query {
    let mut q = Query::new();
    match selector {
        BlacklistSelector::All => q.lower_bool("all", true),
        BlacklistSelector::Entry(subtitle) => q
            .str("provider", &subtitle.provider)
            .str("subs_id", &subtitle.subs_id),
    };
    q
}
