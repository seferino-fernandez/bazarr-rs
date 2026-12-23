//! Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
//!
//! Every function here is pure: it encodes its arguments into a [`Call`]
//! and performs no I/O, so the endpoint's exact wire shape can be checked
//! without a server.

use crate::call::Call;
use crate::call::Decode;
use crate::call::decode_envelope;
use crate::pagination::Page;
use crate::pagination::Paging;
use crate::wire::Query;
use crate::{
    models::Episode, models::EpisodeId, models::EpisodeSelector, models::LanguageProfile,
    models::LibraryKind, models::LibraryQuery, models::LibraryRef, models::LibrarySort,
    models::Movie, models::MovieId, models::MovieSort, models::ProfileFilter, models::ProfileId,
    models::Series, models::SeriesId, models::SeriesSort, models::SortOrder,
    models::TargetedAction, models::WantedEpisode, models::WantedMovie,
};
use reqwest::Method;

use super::Tag;

pub(crate) fn series_list(query: &LibraryQuery<SeriesSort>) -> Call<Page<Series>> {
    Call::page(&["api", "series"]).query(library_query(query, "seriesid[]", SeriesSort::as_str))
}

pub(crate) fn library_tags(kind: LibraryKind) -> Call<Vec<String>> {
    let path: &'static [&'static str] = match kind {
        LibraryKind::Series => &["api", "series", "tags"],
        LibraryKind::Movie => &["api", "movies", "tags"],
    };
    Call::new(Method::GET, path, Decode::Envelope(decode_tag_names))
}

pub(crate) fn episodes_list(selector: &EpisodeSelector) -> Call<Vec<Episode>> {
    let mut q = Query::new();
    q.id_list("seriesid[]", selector.series_ids())
        .id_list("episodeid[]", selector.episode_ids());
    Call::envelope(Method::GET, &["api", "episodes"]).query(q)
}

pub(crate) fn movies_list(query: &LibraryQuery<MovieSort>) -> Call<Page<Movie>> {
    Call::page(&["api", "movies"]).query(library_query(query, "radarrid[]", MovieSort::as_str))
}

pub(crate) fn episodes_wanted(
    paging: Paging,
    episode_ids: &[EpisodeId],
) -> Call<Page<WantedEpisode>> {
    let mut q = Query::new();
    paging.write(&mut q).id_list("episodeid[]", episode_ids);
    Call::page(&["api", "episodes", "wanted"])
        .query(q)
        .id_filtered(!episode_ids.is_empty())
}

pub(crate) fn movies_wanted(paging: Paging, radarr_ids: &[MovieId]) -> Call<Page<WantedMovie>> {
    let mut q = Query::new();
    paging.write(&mut q).id_list("radarrid[]", radarr_ids);
    Call::page(&["api", "movies", "wanted"])
        .query(q)
        .id_filtered(!radarr_ids.is_empty())
}

pub(crate) fn library_action(target: LibraryRef, action: TargetedAction) -> Call<()> {
    let mut q = Query::new();
    target.write_id(&mut q).fixed("action", action.as_str());
    Call::empty(Method::PATCH, library_path(target.kind())).query(q)
}

pub(crate) fn library_search_wanted(kind: LibraryKind) -> Call<()> {
    let mut q = Query::new();
    q.fixed("action", "search-wanted");
    Call::empty(Method::PATCH, library_path(kind)).query(q)
}

/// Selects the library resource a series or movie write is sent to.
fn library_path(kind: LibraryKind) -> &'static [&'static str] {
    match kind {
        LibraryKind::Series => &["api", "series"],
        LibraryKind::Movie => &["api", "movies"],
    }
}

pub(crate) fn language_profiles() -> Call<Vec<LanguageProfile>> {
    Call::bare(Method::GET, &["api", "system", "languages", "profiles"])
}

pub(crate) fn series_set_profile(
    series_ids: &[SeriesId],
    profile_id: Option<ProfileId>,
) -> Call<()> {
    Call::empty(Method::POST, &["api", "series"])
        .query(set_profile_query("seriesid", series_ids, profile_id))
}

pub(crate) fn movies_set_profile(
    radarr_ids: &[MovieId],
    profile_id: Option<ProfileId>,
) -> Call<()> {
    Call::empty(Method::POST, &["api", "movies"])
        .query(set_profile_query("radarrid", radarr_ids, profile_id))
}

/// Decodes a tags envelope, `{"data": [{"tag": "..."}]}`, into tag names
/// in server order.
fn decode_tag_names(body: &[u8]) -> serde_json::Result<Vec<String>> {
    let tags: Vec<Tag> = decode_envelope(body)?;
    Ok(tags.into_iter().map(|t| t.tag).collect())
}

/// Pairs one `profileid` with each id under `id_key`, interleaved, and
/// sends `profileid=null` to clear the profile when `profile_id` is `None`.
fn set_profile_query<I: Copy + Into<i64>>(
    id_key: &'static str,
    ids: &[I],
    profile_id: Option<ProfileId>,
) -> Query {
    let profile = profile_id.map_or_else(|| "null".to_string(), |id| id.to_string());
    let mut q = Query::new();
    for id in ids {
        q.int(id_key, *id).str("profileid", &profile);
    }
    q
}

/// Encodes a series or movies [`LibraryQuery`] in Bazarr's parameter order,
/// omitting every unset field.
///
/// `id_key` is the bracketed id filter (`seriesid[]` or `radarrid[]`) and
/// `sort` maps the resource's sort column to its `sort_by` wire value.
fn library_query<S: LibrarySort>(
    query: &LibraryQuery<S>,
    id_key: &'static str,
    sort: fn(S) -> &'static str,
) -> Query {
    let mut q = Query::new();
    query
        .paging
        .write(&mut q)
        .id_list(id_key, &query.ids)
        .opt_fixed("sort_by", query.sort_by.map(sort))
        .opt_fixed("sort_order", query.sort_order.map(SortOrder::as_str));
    if let Some(monitored) = query.monitored {
        q.lower_bool("monitored", monitored);
    }
    match query.profile {
        Some(ProfileFilter::Id(id)) => {
            q.int("profileid", id);
        }
        Some(ProfileFilter::NoProfile) => {
            q.fixed("profileid", "none");
        }
        None => {}
    }
    if let Some(missing) = query.missing {
        q.lower_bool("missing", missing);
    }
    q.opt_str("audio_language", query.audio_language.as_deref())
        .str_list("tags[]", &query.tags);
    q
}
