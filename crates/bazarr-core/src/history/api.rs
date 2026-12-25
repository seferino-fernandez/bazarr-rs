use super::build;
use crate::Result;
use crate::client::History;
use crate::models::{
    AsSent, EpisodeHistoryEntry, HistoryStats, HistoryStatsOptions, MovieHistoryEntry,
};
use crate::models::{EpisodeId, MovieId};
use crate::pagination::Page;
use crate::pagination::Paging;

impl History<'_> {
    /// Fetches a page of episode subtitle-history events.
    ///
    /// Sends `GET /api/episodes/history`. `paging` controls paging;
    /// `episode_id` restricts the result to one Sonarr episode when set.
    /// Bazarr's own total ignores that filter, so a filtered call fetches the
    /// episode's whole history and cuts the page and its `total` from it.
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
        episode_id: Option<EpisodeId>,
    ) -> Result<Page<AsSent<EpisodeHistoryEntry>>> {
        self.client
            .send(build::episodes_history(paging, episode_id))
            .await
    }

    /// Fetches a page of movie subtitle-history events.
    ///
    /// Sends `GET /api/movies/history`. `paging` controls paging;
    /// `radarr_id` restricts the result to one Radarr movie when set.
    /// Bazarr's own total ignores that filter, so a filtered call fetches the
    /// movie's whole history and cuts the page and its `total` from it.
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
        radarr_id: Option<MovieId>,
    ) -> Result<Page<AsSent<MovieHistoryEntry>>> {
        self.client
            .send(build::movies_history(paging, radarr_id))
            .await
    }

    /// Fetches day-by-day subtitle-history counts for a time window.
    ///
    /// Sends `GET /api/history/stats`. `options.time_frame` sends `timeFrame`
    /// when set; `None` omits it and Bazarr uses `month`. `options.action` is
    /// sent as its code; `options.provider` and `options.language` narrow the
    /// counts when set. Omitted filters default to all values upstream. The
    /// endpoint returns a bare object.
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
    pub async fn stats(self, options: &HistoryStatsOptions) -> Result<AsSent<HistoryStats>> {
        self.client.send(build::history_stats(options)).await
    }
}
