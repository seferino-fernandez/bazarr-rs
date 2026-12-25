use crate::Result;
use crate::client::Languages;
use crate::models::AsSent;
use serde::Deserialize;
use serde::Serialize;

/// Describes one configured language from `GET /api/system/languages`.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Language {
    /// Names the language for display, such as `English`.
    pub name: Option<String>,
    /// Identifies the language by its ISO 639-1 code, such as `en`.
    pub code2: Option<String>,
    /// Identifies the language by its ISO 639-2 code, such as `eng`.
    pub code3: Option<String>,
    /// Indicates whether the language is enabled in Bazarr's settings.
    pub enabled: Option<bool>,
}

impl Languages<'_> {
    /// Fetches Bazarr's configured languages with their real `enabled` flags.
    ///
    /// Sends `GET /api/system/languages` without a `history` parameter and
    /// returns a bare JSON array without a `data` envelope.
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
    pub async fn list(self) -> Result<Vec<AsSent<Language>>> {
        self.client.send(build::system_languages()).await
    }

    /// Fetches the languages seen in subtitle history.
    ///
    /// Sends `GET /api/system/languages` with `history=true` and returns a
    /// bare JSON array. Returns distinct languages from episode and movie
    /// subtitle history, sorted by name, each with `enabled = false`
    /// regardless of settings.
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
    pub async fn in_history(self) -> Result<Vec<AsSent<Language>>> {
        self.client.send(build::system_languages_in_history()).await
    }
}

/// Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
///
/// Every function here is pure: it encodes its arguments into a [`Call`](crate::call::Call)
/// and performs no I/O, so the endpoint's exact wire shape can be checked
/// without a server.
pub(crate) mod build {
    use crate::call::Call;
    use crate::models::{AsSent, Language};
    use crate::wire::Query;
    use reqwest::Method;

    pub(crate) fn system_languages() -> Call<Vec<AsSent<Language>>> {
        Call::bare(Method::GET, &["api", "system", "languages"])
    }

    pub(crate) fn system_languages_in_history() -> Call<Vec<AsSent<Language>>> {
        let mut q = Query::new();
        q.lower_bool("history", true);
        Call::bare(Method::GET, &["api", "system", "languages"]).query(q)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;

    #[test]
    fn decodes_system_languages() {
        let languages = decode(&build::system_languages(), "system_languages");
        assert_eq!(languages.len(), 2);
        assert_eq!(languages[0].code2.as_deref(), Some("en"));
        assert_eq!(languages[0].enabled, Some(true));
        assert_eq!(languages[1].enabled, Some(false));

        let history = decode(
            &build::system_languages_in_history(),
            "system_languages_history",
        );
        assert_eq!(history.len(), 2);
        assert_eq!(history[1].code3.as_deref(), Some("fra"));
        assert!(
            history
                .iter()
                .all(|language| language.enabled == Some(false))
        );
    }
}
