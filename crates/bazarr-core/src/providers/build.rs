//! Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
//!
//! Every function here is pure: it encodes its arguments into a [`Call`]
//! and performs no I/O, so the endpoint's exact wire shape can be checked
//! without a server.

use crate::call::Call;
use crate::wire::Query;
use crate::{
    models::AsSent, models::MediaRef, models::MediaTarget, models::ProviderGrabOptions,
    models::ProviderSearchResult, models::ProviderStatus, models::ProviderSubtitle,
};
use reqwest::Method;

pub(crate) fn providers_search(media: MediaRef) -> Call<Vec<AsSent<ProviderSearchResult>>> {
    let mut q = Query::new();
    let path = match media {
        MediaRef::Episode(episode_id) => {
            q.int("episodeid", episode_id);
            &["api", "providers", "episodes"]
        }
        MediaRef::Movie(radarr_id) => {
            q.int("radarrid", radarr_id);
            &["api", "providers", "movies"]
        }
    };
    Call::envelope(Method::GET, path).query(q)
}

pub(crate) fn providers_grab(
    target: MediaTarget,
    subtitle: &ProviderSubtitle,
    options: ProviderGrabOptions,
) -> Call<()> {
    let mut q = Query::new();
    target
        .write_ids(&mut q)
        .py_bool("hi", options.flags.hi)
        .py_bool("forced", options.flags.forced)
        .py_bool("original_format", options.original_format)
        .str("provider", &subtitle.provider)
        .str("subtitle", &subtitle.subs_id);
    Call::empty(Method::POST, target.providers_path()).query(q)
}

pub(crate) fn providers_status() -> Call<Vec<AsSent<ProviderStatus>>> {
    Call::envelope(Method::GET, &["api", "providers"])
}

pub(crate) fn providers_in_history() -> Call<Vec<AsSent<ProviderStatus>>> {
    let mut q = Query::new();
    q.lower_bool("history", true);
    Call::envelope(Method::GET, &["api", "providers"]).query(q)
}

pub(crate) fn providers_reset() -> Call<()> {
    let mut q = Query::new();
    q.fixed("action", "reset");
    Call::empty(Method::POST, &["api", "providers"]).query(q)
}
