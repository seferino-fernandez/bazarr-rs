use crate::Result;
use crate::client::Backups;
use crate::models::AsSent;
use serde::Deserialize;
use serde::Serialize;

/// Describes one backup archive returned by `GET /api/system/backups`.
///
/// This payload appears inside a `{"data": ...}` envelope. Entries are newest first.
/// Bazarr humanizes `size` and `date` for display, so both are kept verbatim
/// as text.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Backup {
    /// Reports the entry kind, which Bazarr always sets to `backup`.
    ///
    /// Bazarr names this field `type` on the wire.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// Names the backup archive, such as `bazarr_backup_v1.6.2.2026.10.20.zip`.
    pub filename: Option<String>,
    /// Reports the archive size humanized with decimal units, such as `12.3 MB`.
    pub size: Option<String>,
    /// Reports the archive date formatted as `%b %d %Y`, such as `Oct 18 2026`.
    pub date: Option<String>,
}

impl Backups<'_> {
    /// Fetches Bazarr's backup archives in newest-first order.
    ///
    /// Sends `GET /api/system/backups` and unwraps the `data` envelope.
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
    pub async fn list(self) -> Result<Vec<AsSent<Backup>>> {
        self.client.send(build::system_backups()).await
    }

    /// Queues a backup of Bazarr's database and configuration file.
    ///
    /// Sends `POST /api/system/backups` without parameters. The `204` means
    /// the backup is queued, not done: Bazarr runs it as the background job
    /// "Backing up Database and Configuration File", and the zip appears in
    /// [`list`](Self::list) only after that job finishes.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have queued the backup
    /// job; check the jobs list before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have queued the backup job.
    pub async fn create(self) -> Result<()> {
        self.client.send(build::system_backup_create()).await
    }

    /// Deletes one backup archive by file name.
    ///
    /// Sends `DELETE /api/system/backups` with `filename`. Upstream returns
    /// HTTP 400 both for a missing filename and for any failed delete: an
    /// invalid name, a path, or a file that does not exist. The 400 body
    /// (`Filename not provided`) is misleading in the latter cases, so that
    /// status becomes [`crate::Error::BackupNotDeleted`].
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// [`crate::Error::BackupNotDeleted`] if Bazarr answers HTTP 400 because it could not delete
    /// `filename`, and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have deleted the archive;
    /// inspect backups before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have deleted the backup archive.
    pub async fn delete(self, filename: &str) -> Result<()> {
        self.client
            .send(build::system_backup_delete(filename))
            .await
    }
}

/// Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
///
/// Every function here is pure: it encodes its arguments into a [`Call`](crate::call::Call)
/// and performs no I/O, so the endpoint's exact wire shape can be checked
/// without a server.
pub(crate) mod build {
    use crate::call::{Call, StatusError};
    use crate::models::{AsSent, Backup};
    use crate::wire::Query;
    use reqwest::{Method, StatusCode};

    pub(crate) fn system_backups() -> Call<Vec<AsSent<Backup>>> {
        Call::envelope(Method::GET, &["api", "system", "backups"])
    }

    pub(crate) fn system_backup_create() -> Call<()> {
        Call::empty(Method::POST, &["api", "system", "backups"])
    }

    pub(crate) fn system_backup_delete(filename: &str) -> Call<()> {
        let mut q = Query::new();
        q.str("filename", filename);
        Call::empty(Method::DELETE, &["api", "system", "backups"])
            .query(q)
            .status_error(
                StatusCode::BAD_REQUEST,
                StatusError::BackupNotDeleted {
                    filename: filename.to_owned(),
                },
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;

    #[test]
    fn decodes_system_backups_in_order_and_verbatim() {
        let backups = decode(&build::system_backups(), "system_backups");
        assert_eq!(backups.len(), 2);
        assert_eq!(backups[0].kind.as_deref(), Some("backup"));
        assert_eq!(
            backups[0].filename.as_deref(),
            Some("bazarr_backup_v1.6.2.2026.10.20.zip")
        );
        assert_eq!(backups[0].size.as_deref(), Some("12.3 MB"));
        assert_eq!(backups[0].date.as_deref(), Some("Oct 20 2026"));
        assert_eq!(
            backups[1].filename.as_deref(),
            Some("bazarr_backup_v1.6.2.2026.10.18.zip")
        );
        assert_eq!(backups[1].size.as_deref(), Some("980.1 kB"));
        assert_eq!(backups[1].date.as_deref(), Some("Oct 18 2026"));
    }

    #[test]
    fn empty_writes_ignore_the_body() {
        // A 204 has no body; any 2xx write body is ignored rather than decoded.
        let request = build::system_backup_create();
        request.decode.apply(b"").unwrap();
        request.decode.apply(b"not json").unwrap();
    }
}
