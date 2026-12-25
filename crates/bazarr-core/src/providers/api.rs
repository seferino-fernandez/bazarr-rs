use super::build;
use crate::Result;
use crate::client::Providers;
use crate::models::{AsSent, MediaRef, MediaTarget};
use crate::models::{ProviderGrabOptions, ProviderSearchResult, ProviderStatus, ProviderSubtitle};

impl Providers<'_> {
    /// Searches subtitle providers for one episode or movie.
    ///
    /// Sends `GET /api/providers/episodes` (with `episodeid`) or
    /// `GET /api/providers/movies` (with `radarrid`) and unwraps the `data`
    /// envelope.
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
    pub async fn search(self, media: MediaRef) -> Result<Vec<AsSent<ProviderSearchResult>>> {
        self.client.send(build::providers_search(media)).await
    }

    /// Downloads a selected provider result for an episode or movie.
    ///
    /// Sends `POST /api/providers/{episodes|movies}`. Build `subtitle` from a
    /// [`Self::search`] result: its `provider` and, as `subs_id`, its
    /// opaque `subtitle` blob, both verbatim. Bazarr queues the download as a
    /// job, so success means it was queued.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have downloaded the
    /// subtitle; inspect server state before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have downloaded and saved the subtitle.
    pub async fn grab(
        self,
        target: MediaTarget,
        subtitle: &ProviderSubtitle,
        options: &ProviderGrabOptions,
    ) -> Result<()> {
        self.client
            .send(build::providers_grab(target, subtitle, *options))
            .await
    }

    /// Fetches the live throttle status of every configured subtitle provider.
    ///
    /// Sends `GET /api/providers` without a `history` parameter and unwraps
    /// the `data` envelope.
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
    pub async fn status(self) -> Result<Vec<AsSent<ProviderStatus>>> {
        self.client.send(build::providers_status()).await
    }

    /// Fetches the providers seen in subtitle history.
    ///
    /// Sends `GET /api/providers` with `history=true` and unwraps the `data`
    /// envelope. Returns distinct providers from episode and movie subtitle
    /// history, excluding `manual`, sorted by name, each with
    /// `status = "History"` and `retry = "-"`.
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
    pub async fn in_history(self) -> Result<Vec<AsSent<ProviderStatus>>> {
        self.client.send(build::providers_in_history()).await
    }

    /// Clears throttling state for every configured subtitle provider.
    ///
    /// Sends `POST /api/providers` with `action=reset`.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have reset throttling;
    /// inspect provider status before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have reset provider throttling.
    pub async fn reset(self) -> Result<()> {
        self.client.send(build::providers_reset()).await
    }
}
