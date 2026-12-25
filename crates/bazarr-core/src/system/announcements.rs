use crate::Result;
use crate::client::Announcements;
use crate::models::AsSent;
use serde::Deserialize;
use serde::Serialize;

/// Describes one announcement returned by `GET /api/system/announcements`.
///
/// This payload appears inside a `{"data": ...}` envelope. Bazarr leaves out disabled
/// announcements and dismissible ones that were dismissed. Extra keys from
/// Bazarr's online feed are ignored.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Announcement {
    /// Holds the announcement text.
    pub text: Option<String>,
    /// Links to more detail, or is absent when the announcement has no link.
    pub link: Option<String>,
    /// Reports whether dismissing the announcement hides it.
    pub dismissible: Option<bool>,
    /// Reports whether the announcement is enabled.
    pub enabled: Option<bool>,
    /// Reports when the announcement was published as humanized text, such as
    /// `2 days ago`, kept verbatim and not parsed.
    pub timestamp: Option<String>,
    /// Identifies the announcement as the SHA-256 hex digest of `text`; this
    /// is the value that dismissing takes.
    pub hash: Option<String>,
}

impl Announcements<'_> {
    /// Fetches the announcements Bazarr currently shows.
    ///
    /// Sends `GET /api/system/announcements` and unwraps the `data` envelope.
    /// Bazarr already leaves out disabled announcements and dismissible ones
    /// that were dismissed.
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
    pub async fn list(self) -> Result<Vec<AsSent<Announcement>>> {
        self.client.send(build::system_announcements()).await
    }

    /// Dismisses one announcement by its hash.
    ///
    /// Sends `POST /api/system/announcements` with `hash`. Bazarr answers an
    /// unknown hash with `204` as well, and records a dismissal of a
    /// non-dismissible announcement but keeps showing it, so an `Ok` means
    /// only that Bazarr accepted the request.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have dismissed the
    /// announcement; inspect announcements before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have dismissed the announcement.
    pub async fn dismiss(self, hash: &str) -> Result<()> {
        self.client
            .send(build::system_announcement_dismiss(hash))
            .await
    }
}

/// Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
///
/// Every function here is pure: it encodes its arguments into a [`Call`](crate::call::Call)
/// and performs no I/O, so the endpoint's exact wire shape can be checked
/// without a server.
pub(crate) mod build {
    use crate::call::Call;
    use crate::models::{Announcement, AsSent};
    use crate::wire::Query;
    use reqwest::Method;

    pub(crate) fn system_announcements() -> Call<Vec<AsSent<Announcement>>> {
        Call::envelope(Method::GET, &["api", "system", "announcements"])
    }

    pub(crate) fn system_announcement_dismiss(hash: &str) -> Call<()> {
        let mut q = Query::new();
        q.str("hash", hash);
        Call::empty(Method::POST, &["api", "system", "announcements"]).query(q)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;

    #[test]
    fn decodes_system_announcements_and_a_missing_link() {
        let announcements = decode(&build::system_announcements(), "system_announcements");
        assert_eq!(announcements.len(), 2);
        assert_eq!(
            announcements[0].text.as_deref(),
            Some("Bazarr v1.6.2 is out.")
        );
        assert_eq!(
            announcements[0].link.as_deref(),
            Some("https://www.bazarr.media/")
        );
        assert_eq!(announcements[0].dismissible, Some(true));
        assert_eq!(announcements[0].enabled, Some(true));
        assert_eq!(announcements[0].timestamp.as_deref(), Some("2 days ago"));
        assert_eq!(
            announcements[1].text.as_deref(),
            Some("Python 3.8 support ends soon.")
        );
        assert_eq!(announcements[1].link, None);
        assert_eq!(announcements[1].dismissible, Some(false));
        assert_eq!(announcements[1].timestamp.as_deref(), Some("a month ago"));

        assert_eq!(
            decode(&build::system_announcements(), "empty_envelope").len(),
            0
        );
    }
}
