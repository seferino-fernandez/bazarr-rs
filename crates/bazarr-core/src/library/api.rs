use super::build;
use crate::Result;
use crate::client::{Episodes, Languages, Library, Movies, SeriesHandle, Wanted};
use crate::models::{
    AsSent, Episode, EpisodeSelector, LanguageProfile, LibraryQuery, Movie, MovieSort, Series,
    SeriesSort, Tag, TargetedAction, WantedEpisode, WantedMovie,
};
use crate::models::{EpisodeId, LibraryKind, LibraryRef, MovieId, ProfileId, SeriesId};
use crate::pagination::Page;
use crate::pagination::Paging;

impl SeriesHandle<'_> {
    /// Fetches a page of series from Bazarr's Sonarr library.
    ///
    /// Sends `GET /api/series` with only the [`LibraryQuery`] fields that are
    /// set, so [`LibraryQuery::default`] sends no query parameters. `ids`
    /// repeats `seriesid[]`. On Bazarr 1.6.2 every filter, the id filter
    /// included, ANDs with the others (`tags` matches any listed tag), and
    /// `start` and `length` page the filtered set, whose size is the page's
    /// `total`. Sort columns are a typed [`SeriesSort`], so an unknown column,
    /// which Bazarr would silently replace with `title`, cannot be expressed.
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
    pub async fn list(self, query: &LibraryQuery<SeriesSort>) -> Result<Page<AsSent<Series>>> {
        self.client.send(build::series_list(query)).await
    }
}

impl Library<'_> {
    /// Lists the distinct tags in use on series or on movies.
    ///
    /// Sends `GET /api/series/tags` or `GET /api/movies/tags`, unwraps the
    /// `data` envelope, and returns the tags in the server's sorted order.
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
    pub async fn tags(self, kind: LibraryKind) -> Result<Vec<AsSent<Tag>>> {
        self.client.send(build::library_tags(kind)).await
    }
}

impl Episodes<'_> {
    /// Fetches episodes belonging to selected Sonarr series or episode identifiers.
    ///
    /// Sends `GET /api/episodes`, repeating `seriesid[]` or `episodeid[]`, and
    /// unwraps the `data` envelope. An [`EpisodeSelector`] always holds at
    /// least one identifier, which Bazarr requires.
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
    pub async fn list(self, selector: &EpisodeSelector) -> Result<Vec<AsSent<Episode>>> {
        self.client.send(build::episodes_list(selector)).await
    }
}

impl Movies<'_> {
    /// Fetches a page of movies from Bazarr's Radarr library.
    ///
    /// Sends `GET /api/movies` with only the [`LibraryQuery`] fields that are
    /// set, so [`LibraryQuery::default`] sends no query parameters. `ids`
    /// repeats `radarrid[]`. On Bazarr 1.6.2 every filter, the id filter
    /// included, ANDs with the others (`tags` matches any listed tag), and
    /// `start` and `length` page the filtered set, whose size is the page's
    /// `total`. Sort columns are a typed [`MovieSort`], so an unknown column,
    /// which Bazarr would silently replace with `title`, cannot be expressed.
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
    pub async fn list(self, query: &LibraryQuery<MovieSort>) -> Result<Page<AsSent<Movie>>> {
        self.client.send(build::movies_list(query)).await
    }
}

impl Wanted<'_> {
    /// Fetches a page of episodes that are missing required subtitles.
    ///
    /// Sends `GET /api/episodes/wanted`. `paging` controls paging when set.
    /// `episode_ids` keeps only these Sonarr episodes, sent as repeated
    /// `episodeid[]`; an empty slice sends no filter. Bazarr does not page a
    /// filtered list, so a filtered call fetches every matching row and cuts
    /// the page from them.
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
    pub async fn episodes(
        self,
        paging: Paging,
        episode_ids: &[EpisodeId],
    ) -> Result<Page<AsSent<WantedEpisode>>> {
        self.client
            .send(build::episodes_wanted(paging, episode_ids))
            .await
    }

    /// Fetches a page of movies that are missing required subtitles.
    ///
    /// Sends `GET /api/movies/wanted`. `paging` controls paging when set.
    /// `radarr_ids` keeps only these Radarr movies, sent as repeated
    /// `radarrid[]`; an empty slice sends no filter. Bazarr does not page a
    /// filtered list, so a filtered call fetches every matching row and cuts
    /// the page from them.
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
    pub async fn movies(
        self,
        paging: Paging,
        radarr_ids: &[MovieId],
    ) -> Result<Page<AsSent<WantedMovie>>> {
        self.client
            .send(build::movies_wanted(paging, radarr_ids))
            .await
    }
}

impl Library<'_> {
    /// Applies a subtitle action to one Sonarr series or Radarr movie.
    ///
    /// Sends `PATCH /api/series` (with `seriesid`) or `PATCH /api/movies`
    /// (with `radarrid`) and a scan-disk, search-missing, or sync action. Bazarr
    /// queues a search-missing and answers before the search runs.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have started the action;
    /// check server state before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have started the action.
    pub async fn action(self, target: LibraryRef, action: TargetedAction) -> Result<()> {
        self.client
            .send(build::library_action(target, action))
            .await
    }

    /// Searches for every missing subtitle across the Sonarr or Radarr
    /// library.
    ///
    /// Sends `PATCH /api/series` or `PATCH /api/movies` with
    /// `action=search-wanted`. This operation is library-wide and takes no
    /// series or movie identifier. Bazarr queues the search and answers before
    /// it runs.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have started the search;
    /// check server state before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have started the search.
    pub async fn search_wanted(self, kind: LibraryKind) -> Result<()> {
        self.client.send(build::library_search_wanted(kind)).await
    }
}

impl Languages<'_> {
    /// Fetches Bazarr's configured language profiles.
    ///
    /// `GET /api/system/languages/profiles` returns a bare JSON array without a
    /// `data` envelope.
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
    pub async fn profiles(self) -> Result<Vec<AsSent<LanguageProfile>>> {
        self.client.send(build::language_profiles()).await
    }
}

impl SeriesHandle<'_> {
    /// Assigns or clears the language profile for selected Sonarr series.
    ///
    /// Sends `POST /api/series` with one `profileid` for each `seriesid`.
    /// `None` clears the profile by sending `profileid=null`.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] if Bazarr rejects an identifier or profile or returns another
    /// non-success response. When [`crate::Error::outcome_unknown`] is `true`, Bazarr may already
    /// have updated the profiles; inspect them before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have updated the profiles.
    pub async fn set_profile(
        self,
        series_ids: &[SeriesId],
        profile_id: Option<ProfileId>,
    ) -> Result<()> {
        self.client
            .send(build::series_set_profile(series_ids, profile_id))
            .await
    }
}

impl Movies<'_> {
    /// Assigns or clears the language profile for selected Radarr movies.
    ///
    /// Sends `POST /api/movies` with one `profileid` for each `radarrid`.
    /// `None` clears the profile by sending `profileid=null`.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] if Bazarr rejects an identifier or profile or returns another
    /// non-success response. When [`crate::Error::outcome_unknown`] is `true`, Bazarr may already
    /// have updated the profiles; inspect them before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have updated the profiles.
    pub async fn set_profile(
        self,
        radarr_ids: &[MovieId],
        profile_id: Option<ProfileId>,
    ) -> Result<()> {
        self.client
            .send(build::movies_set_profile(radarr_ids, profile_id))
            .await
    }
}
