use crate::Result;
use crate::client::System;
use crate::models::{AsSent, MovieId, SeriesId};
use crate::wire_enum::wire_enum;
use serde::Deserialize;
use serde::Serialize;

wire_enum! {
    request
    /// Identifies whether a [`LibrarySearchResult`] is a series or a movie.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::LibraryKind;
    ///
    /// assert_eq!(LibraryKind::Series.as_str(), "series");
    /// assert_eq!(LibraryKind::Movie.as_str(), "movie");
    /// ```
    pub enum LibraryKind {
        /// A Sonarr series, identified by its `sonarrSeriesId`.
        Series = "series",
        /// A Radarr movie, identified by its `radarrId`.
        Movie = "movie",
    }
}

/// Describes one title match returned by `GET /api/system/searches`.
///
/// The endpoint returns a bare array without a `{"data": ...}` envelope, best match
/// first. Each result carries exactly one of `sonarr_series_id` (a series) or
/// `radarr_id` (a movie); [`kind`](Self::kind) and [`id`](Self::id) read them.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LibrarySearchResult {
    /// Names the series or movie.
    pub title: Option<String>,
    /// Records the release year in Bazarr's string representation.
    pub year: Option<String>,
    /// Identifies the Sonarr series when the result is a series.
    #[serde(rename = "sonarrSeriesId", default, with = "crate::id::zero_as_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<i64>"))]
    pub sonarr_series_id: Option<SeriesId>,
    /// Identifies the Radarr movie when the result is a movie.
    #[serde(rename = "radarrId", default, with = "crate::id::zero_as_none")]
    #[cfg_attr(feature = "schema", schemars(with = "Option<i64>"))]
    pub radarr_id: Option<MovieId>,
    /// Locates the poster image as a Bazarr-relative URL.
    pub poster: Option<String>,
}

impl LibrarySearchResult {
    /// Returns whether the result is a series or a movie, or
    /// [`Option::None`] when it carries neither id.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::{LibraryKind, LibrarySearchResult, SeriesId};
    ///
    /// let result = LibrarySearchResult {
    ///     title: Some("Breaking Bad".to_string()),
    ///     sonarr_series_id: Some(SeriesId::try_from(12)?),
    ///     ..LibrarySearchResult::default()
    /// };
    /// assert_eq!(result.kind(), Some(LibraryKind::Series));
    /// # Ok::<(), bazarr_core::Error>(())
    /// ```
    pub fn kind(&self) -> Option<LibraryKind> {
        self.kind_and_id().map(|(kind, _)| kind)
    }

    /// Returns the series or movie id, or [`Option::None`] when neither is set.
    ///
    /// Returns the Sonarr series id for a series or the Radarr movie id for a
    /// movie.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::{LibrarySearchResult, MovieId};
    ///
    /// let result = LibrarySearchResult {
    ///     title: Some("El Camino: A Breaking Bad Movie".to_string()),
    ///     radarr_id: Some(MovieId::try_from(7)?),
    ///     ..LibrarySearchResult::default()
    /// };
    /// assert_eq!(result.id(), Some(7));
    /// # Ok::<(), bazarr_core::Error>(())
    /// ```
    pub fn id(&self) -> Option<u32> {
        self.kind_and_id().map(|(_, id)| id)
    }

    fn kind_and_id(&self) -> Option<(LibraryKind, u32)> {
        match (self.sonarr_series_id, self.radarr_id) {
            (Some(id), _) => Some((LibraryKind::Series, id.get())),
            (None, Some(id)) => Some((LibraryKind::Movie, id.get())),
            (None, None) => None,
        }
    }
}

impl System<'_> {
    /// Searches the series and movies library by title.
    ///
    /// Sends `GET /api/system/searches` with `query`, which returns a bare
    /// array without a `data` envelope. Results come best match first, and
    /// that order is kept.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// [`crate::Error::Api`] for any other non-success response, and
    /// [`crate::Error::Deserialization`] if the success body does not decode.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping the future aborts the in-flight HTTP request with no
    /// server-side effect.
    pub async fn search(self, query: &str) -> Result<Vec<AsSent<LibrarySearchResult>>> {
        self.client.send(build::system_search(query)).await
    }
}

/// Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
///
/// Every function here is pure: it encodes its arguments into a [`Call`](crate::call::Call)
/// and performs no I/O, so the endpoint's exact wire shape can be checked
/// without a server.
pub(crate) mod build {
    use crate::call::Call;
    use crate::models::{AsSent, LibrarySearchResult};
    use crate::wire::Query;
    use reqwest::Method;

    pub(crate) fn system_search(query: &str) -> Call<Vec<AsSent<LibrarySearchResult>>> {
        let mut q = Query::new();
        q.str("query", query);
        Call::bare(Method::GET, &["api", "system", "searches"]).query(q)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;

    #[test]
    fn library_kind_display_matches_every_wire_value() {
        use super::LibraryKind;

        for value in [LibraryKind::Series, LibraryKind::Movie] {
            assert_eq!(value.to_string(), value.as_str());
        }
    }

    #[test]
    fn decodes_system_search_in_server_order() {
        let results = decode(&build::system_search("breaking"), "system_search");
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].title.as_deref(), Some("Breaking Bad"));
        assert_eq!(results[0].year.as_deref(), Some("2008"));
        assert_eq!(results[0].kind(), Some(LibraryKind::Series));
        assert_eq!(results[0].id(), Some(12));
        assert_eq!(
            results[0].poster.as_deref(),
            Some("/images/series/MediaCover/12/poster-250.jpg")
        );
        assert_eq!(
            results[1].title.as_deref(),
            Some("El Camino: A Breaking Bad Movie")
        );
        assert_eq!(results[1].kind(), Some(LibraryKind::Movie));
        assert_eq!(results[1].id(), Some(7));
    }

    #[test]
    fn decodes_system_search_with_null_poster_and_year() {
        let results = decode(&build::system_search("the"), "system_search_null_fields");
        assert_eq!(results.len(), 2);
        assert!(
            results
                .iter()
                .all(|r| r.year.is_none() && r.poster.is_none())
        );
        assert_eq!(results[0].id(), Some(3));
        assert_eq!(results[1].kind(), Some(LibraryKind::Movie));
        assert_eq!(results[1].id(), Some(9));
    }
}
