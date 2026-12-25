use crate::Result;
use crate::client::Filesystem;
use crate::models::AsSent;
use crate::wire_enum::wire_enum;
use serde::Deserialize;
use serde::Serialize;

wire_enum! {
    request clap
    /// Selects whose view of the filesystem `GET /api/files*` lists.
    ///
    /// Comparing the views for the same path is the quickest way to diagnose a
    /// path mapping between Bazarr and Sonarr or Radarr.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::FileBrowserSource;
    ///
    /// assert_eq!(FileBrowserSource::default().as_str(), "bazarr");
    /// assert_eq!(FileBrowserSource::Sonarr.as_str(), "sonarr");
    /// assert_eq!(FileBrowserSource::Radarr.as_str(), "radarr");
    /// ```
    #[derive(Default)]
    pub enum FileBrowserSource {
        /// Lists the filesystem as the Bazarr process sees it (`/api/files`).
        #[default]
        #[cfg_attr(
            feature = "clap",
            value(help = "The filesystem as the Bazarr process sees it")
        )]
        Bazarr = "bazarr",
        /// Lists the filesystem as Sonarr sees it, through Bazarr's Sonarr
        /// connection (`/api/files/sonarr`).
        #[cfg_attr(feature = "clap", value(help = "The filesystem as Sonarr sees it"))]
        Sonarr = "sonarr",
        /// Lists the filesystem as Radarr sees it, through Bazarr's Radarr
        /// connection (`/api/files/radarr`).
        #[cfg_attr(feature = "clap", value(help = "The filesystem as Radarr sees it"))]
        Radarr = "radarr",
    }
}

/// Describes one directory returned by `GET /api/files*`.
///
/// The endpoints return a bare array without a `{"data": ...}` envelope. Entries are
/// directories only; files are never listed.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DirectoryEntry {
    /// Names the directory.
    pub name: Option<String>,
    /// Locates the directory as the chosen source sees it, ending with a path
    /// separator, ready to pass back as the next path to browse.
    pub path: Option<String>,
    /// Reports whether the directory may have children; Bazarr always sends
    /// `true`, and the field is kept for fidelity.
    pub children: Option<bool>,
}

impl Filesystem<'_> {
    /// Lists the directories under `path` as Bazarr, Sonarr or Radarr sees
    /// them, to diagnose path mappings.
    ///
    /// Sends `GET /api/files`, `/api/files/sonarr` or `/api/files/radarr`,
    /// depending on `source`, with `path` only when it is set; Bazarr lists
    /// the root when it is omitted. The body is a bare array without a `data`
    /// envelope, and its order is kept.
    ///
    /// An empty `Vec` does NOT mean success. Bazarr returns `[]` on any error
    /// (missing path, permission denied, Sonarr or Radarr unreachable or
    /// misconfigured), so an empty directory and a failure look the same.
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
    pub async fn browse(
        self,
        source: FileBrowserSource,
        path: Option<&str>,
    ) -> Result<Vec<AsSent<DirectoryEntry>>> {
        self.client
            .send(build::browse_filesystem(source, path))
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
    use crate::models::{AsSent, DirectoryEntry, FileBrowserSource};
    use crate::wire::Query;
    use reqwest::Method;

    pub(crate) fn browse_filesystem(
        source: FileBrowserSource,
        path: Option<&str>,
    ) -> Call<Vec<AsSent<DirectoryEntry>>> {
        let endpoint: &'static [&'static str] = match source {
            FileBrowserSource::Bazarr => &["api", "files"],
            FileBrowserSource::Sonarr => &["api", "files", "sonarr"],
            FileBrowserSource::Radarr => &["api", "files", "radarr"],
        };
        let mut q = Query::new();
        q.opt_str("path", path);
        Call::bare(Method::GET, endpoint).query(q)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;

    #[test]
    fn file_browser_source_display_matches_every_wire_value() {
        use super::FileBrowserSource;

        for value in [
            FileBrowserSource::Bazarr,
            FileBrowserSource::Sonarr,
            FileBrowserSource::Radarr,
        ] {
            assert_eq!(value.to_string(), value.as_str());
        }
    }

    #[test]
    fn decodes_directory_entries_as_a_bare_array() {
        for source in [
            FileBrowserSource::Bazarr,
            FileBrowserSource::Sonarr,
            FileBrowserSource::Radarr,
        ] {
            let entries = decode(&build::browse_filesystem(source, None), "directory_entries");
            assert_eq!(entries.len(), 2, "{source:?}");
        }
    }

    #[test]
    fn browse_filesystem_rejects_a_data_envelope() {
        let request = build::browse_filesystem(FileBrowserSource::Bazarr, None);
        let enveloped = format!(
            r#"{{"data": {}}}"#,
            String::from_utf8(fixture("directory_entries")).unwrap()
        );
        let err = request.decode.apply(enveloped.as_bytes()).unwrap_err();
        assert!(err.is_data(), "{err}");
    }
}
