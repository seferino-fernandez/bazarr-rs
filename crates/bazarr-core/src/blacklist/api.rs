use super::build;
use crate::Result;
use crate::client::Blacklist;
use crate::models::{
    AsSent, BlacklistAddOptions, BlacklistSelector, EpisodeBlacklistEntry, MovieBlacklistEntry,
};
use crate::models::{MediaKind, MediaTarget, ProviderSubtitle};
use crate::pagination::Paging;

impl Blacklist<'_> {
    /// Fetches blacklisted episode subtitles.
    ///
    /// Sends `GET /api/episodes/blacklist`; `paging` controls paging.
    /// The `data` envelope has no total, so this method returns a plain vector.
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
    pub async fn episodes(self, paging: Paging) -> Result<Vec<AsSent<EpisodeBlacklistEntry>>> {
        self.client.send(build::episodes_blacklist(paging)).await
    }

    /// Fetches blacklisted movie subtitles.
    ///
    /// Sends `GET /api/movies/blacklist`; `paging` controls paging.
    /// The `data` envelope has no total, so this method returns a plain vector.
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
    pub async fn movies(self, paging: Paging) -> Result<Vec<AsSent<MovieBlacklistEntry>>> {
        self.client.send(build::movies_blacklist(paging)).await
    }

    /// Blacklists an episode or movie subtitle and requests a replacement.
    ///
    /// Sends `POST /api/{episodes|movies}/blacklist`. Bazarr records the entry, deletes
    /// the on-disk subtitle, and then searches for a replacement. Obtain
    /// `subtitle`'s provider and subs id, and `options`' language and subtitles
    /// path, from a history row.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. An error does not guarantee
    /// Bazarr rolled back an entry or file operation; when
    /// [`crate::Error::outcome_unknown`] is `true`, inspect the blacklist and filesystem before
    /// retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have recorded the entry, deleted the subtitle, or started a replacement search.
    pub async fn add(
        self,
        target: MediaTarget,
        subtitle: &ProviderSubtitle,
        options: &BlacklistAddOptions,
    ) -> Result<()> {
        self.client
            .send(build::blacklist_add(target, subtitle, options))
            .await
    }

    /// Deletes one or all entries from the episode or movie subtitle blacklist.
    ///
    /// Sends `DELETE /api/{episodes|movies}/blacklist`. [`BlacklistSelector::All`]
    /// clears every entry; [`BlacklistSelector::Entry`] deletes one.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have modified the
    /// blacklist; inspect it before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have deleted the selected entries.
    pub async fn delete(self, kind: MediaKind, selector: &BlacklistSelector) -> Result<()> {
        self.client
            .send(build::blacklist_delete(kind, selector))
            .await
    }
}
