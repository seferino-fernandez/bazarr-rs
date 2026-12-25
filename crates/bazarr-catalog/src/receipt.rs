//! [`Receipt`]: what both adapters return for a write.

use bazarr_core::models::{
    BlacklistSelector, EpisodeId, JobId, LibraryRef, MediaRef, MediaTarget, MovieId, SeriesId,
};
use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

use crate::Operation;

/// Summarizes a completed or queued write operation and its target ids.
///
/// Serializes as `{"operation": "set_profile", "seriesIds": [1, 2],
/// "count": 2, "queued": false}`. `operation` is the tool name without its
/// `bazarr_` prefix; a receipt that names no ids has no ids key.
///
/// # Examples
///
/// ```
/// use bazarr_catalog::ops::library::SetProfile;
/// use bazarr_catalog::{Receipt, ReceiptIds};
/// use bazarr_core::models::SeriesId;
///
/// let ids = [SeriesId::try_from(1)?, SeriesId::try_from(2)?].to_vec();
/// let receipt = Receipt::new::<SetProfile>(ReceiptIds::Series(ids));
/// assert_eq!(
///     serde_json::to_value(&receipt)?,
///     serde_json::json!({
///         "operation": "set_profile",
///         "seriesIds": [1, 2],
///         "count": 2,
///         "queued": false,
///     })
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    operation: &'static str,
    #[serde(flatten)]
    ids: ReceiptIds,
    count: usize,
    queued: bool,
}

impl Receipt {
    /// Builds the receipt of operation `O` over `ids`.
    ///
    /// Sets `count` to the number of ids and `queued` to `O`'s
    /// [`Spec::queued`](crate::Spec::queued).
    pub fn new<O: Operation>(ids: ReceiptIds) -> Self {
        let name = O::SPEC.name;
        Self {
            operation: name.strip_prefix("bazarr_").unwrap_or(name),
            count: ids.len(),
            ids,
            queued: O::SPEC.queued,
        }
    }

    /// Names the operation that ran.
    pub fn operation(&self) -> &'static str {
        self.operation
    }

    /// Returns the ids the operation targeted.
    pub fn ids(&self) -> &ReceiptIds {
        &self.ids
    }

    /// Returns the number of ids the receipt names.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Returns whether what was asked for has not happened yet: Bazarr
    /// accepted it and does it later.
    pub fn queued(&self) -> bool {
        self.queued
    }
}

/// The ids a [`Receipt`] names, serialized as one `<noun>Ids` (or
/// `<noun>Names`, `<noun>Hashes`) key holding them.
///
/// # Examples
///
/// ```
/// use bazarr_catalog::ReceiptIds;
/// use bazarr_core::models::SeriesId;
///
/// let ids = ReceiptIds::Series(vec![SeriesId::try_from(4)?, SeriesId::try_from(9)?]);
/// assert_eq!(ids.key(), Some("seriesIds"));
/// assert_eq!(ids.values(), vec!["4", "9"]);
/// assert_eq!(ids.len(), 2);
/// assert!(!ids.is_empty());
/// assert!(ReceiptIds::None.is_empty());
/// # Ok::<(), bazarr_core::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReceiptIds {
    /// Names no ids, for an operation that targets none, such as a
    /// library-wide search or a provider reset.
    None,
    /// Sonarr series, as `seriesIds`.
    Series(Vec<SeriesId>),
    /// Radarr movies, as `movieIds`.
    Movies(Vec<MovieId>),
    /// Sonarr episodes, as `episodeIds`.
    Episodes(Vec<EpisodeId>),
    /// Background jobs, as `jobIds`.
    Jobs(Vec<JobId>),
    /// Scheduled tasks, as `taskIds`.
    Tasks(Vec<String>),
    /// Job queues, as `queueNames`.
    Queues(Vec<String>),
    /// Backup archives, as `backupNames`.
    Backups(Vec<String>),
    /// Announcements, as `announcementHashes`.
    Announcements(Vec<String>),
    /// Provider subtitles, as `subtitleIds`.
    Subtitles(Vec<String>),
}

impl ReceiptIds {
    /// Returns the JSON key the ids are serialised under, or `None` when
    /// there are none.
    pub fn key(&self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Series(_) => Some("seriesIds"),
            Self::Movies(_) => Some("movieIds"),
            Self::Episodes(_) => Some("episodeIds"),
            Self::Jobs(_) => Some("jobIds"),
            Self::Tasks(_) => Some("taskIds"),
            Self::Queues(_) => Some("queueNames"),
            Self::Backups(_) => Some("backupNames"),
            Self::Announcements(_) => Some("announcementHashes"),
            Self::Subtitles(_) => Some("subtitleIds"),
        }
    }

    /// Returns each id as display text, in order.
    pub fn values(&self) -> Vec<String> {
        fn text<T: ToString>(ids: &[T]) -> Vec<String> {
            ids.iter().map(ToString::to_string).collect()
        }
        match self {
            Self::None => Vec::new(),
            Self::Series(ids) => text(ids),
            Self::Movies(ids) => text(ids),
            Self::Episodes(ids) => text(ids),
            Self::Jobs(ids) => text(ids),
            Self::Tasks(ids)
            | Self::Queues(ids)
            | Self::Backups(ids)
            | Self::Announcements(ids)
            | Self::Subtitles(ids) => ids.clone(),
        }
    }

    /// Returns the number of ids.
    pub fn len(&self) -> usize {
        match self {
            Self::None => 0,
            Self::Series(ids) => ids.len(),
            Self::Movies(ids) => ids.len(),
            Self::Episodes(ids) => ids.len(),
            Self::Jobs(ids) => ids.len(),
            Self::Tasks(ids)
            | Self::Queues(ids)
            | Self::Backups(ids)
            | Self::Announcements(ids)
            | Self::Subtitles(ids) => ids.len(),
        }
    }

    /// Returns whether there are no ids.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Names the episode or movie a per-media write addressed.
impl From<MediaTarget> for ReceiptIds {
    fn from(target: MediaTarget) -> Self {
        match target {
            MediaTarget::Episode { episode, .. } => Self::Episodes(vec![episode]),
            MediaTarget::Movie(movie) => Self::Movies(vec![movie]),
        }
    }
}

/// Names the episode or movie a subtitle action addressed.
impl From<MediaRef> for ReceiptIds {
    fn from(target: MediaRef) -> Self {
        match target {
            MediaRef::Episode(episode) => Self::Episodes(vec![episode]),
            MediaRef::Movie(movie) => Self::Movies(vec![movie]),
        }
    }
}

/// Names the series or movie a library action addressed.
impl From<LibraryRef> for ReceiptIds {
    fn from(target: LibraryRef) -> Self {
        match target {
            LibraryRef::Series(series) => Self::Series(vec![series]),
            LibraryRef::Movie(movie) => Self::Movies(vec![movie]),
        }
    }
}

/// Names the one provider subtitle a blacklist delete removed, or none when
/// it cleared the whole blacklist.
impl From<&BlacklistSelector> for ReceiptIds {
    fn from(selector: &BlacklistSelector) -> Self {
        match selector {
            BlacklistSelector::All => Self::None,
            BlacklistSelector::Entry(subtitle) => Self::Subtitles(vec![subtitle.subs_id.clone()]),
        }
    }
}

/// Serialises as a map of zero or one entry, so a flattened [`Receipt`]
/// gains exactly its one ids key.
impl Serialize for ReceiptIds {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        fn entry<M: SerializeMap, T: Serialize>(
            map: &mut M,
            key: Option<&'static str>,
            ids: &[T],
        ) -> Result<(), M::Error> {
            match key {
                Some(key) => map.serialize_entry(key, ids),
                None => Ok(()),
            }
        }
        let key = self.key();
        let mut map = serializer.serialize_map(Some(usize::from(key.is_some())))?;
        match self {
            Self::None => {}
            Self::Series(ids) => entry(&mut map, key, ids)?,
            Self::Movies(ids) => entry(&mut map, key, ids)?,
            Self::Episodes(ids) => entry(&mut map, key, ids)?,
            Self::Jobs(ids) => entry(&mut map, key, ids)?,
            Self::Tasks(ids)
            | Self::Queues(ids)
            | Self::Backups(ids)
            | Self::Announcements(ids)
            | Self::Subtitles(ids) => entry(&mut map, key, ids)?,
        }
        map.end()
    }
}

/// Describes the serialised receipt: the fixed keys are required, and
/// each ids key is optional because a receipt carries at most one.
#[cfg(feature = "mcp")]
impl schemars::JsonSchema for Receipt {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Receipt".into()
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let integers = schemars::json_schema!({
            "type": "array",
            "items": { "type": "integer", "minimum": 1 }
        });
        let strings = schemars::json_schema!({
            "type": "array",
            "items": { "type": "string" }
        });
        schemars::json_schema!({
            "type": "object",
            "description": "The write that ran, the ids it targeted, how many, and in `queued` whether Bazarr has yet to do it.",
            "properties": {
                "operation": { "type": "string" },
                "count": { "type": "integer", "minimum": 0 },
                "queued": { "type": "boolean" },
                "seriesIds": integers,
                "movieIds": integers,
                "episodeIds": integers,
                "jobIds": integers,
                "taskIds": strings,
                "queueNames": strings,
                "backupNames": strings,
                "announcementHashes": strings,
                "subtitleIds": strings
            },
            "required": ["operation", "count", "queued"]
        })
    }
}
