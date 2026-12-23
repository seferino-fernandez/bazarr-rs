//! The Bazarr client, its builder, resource handles and raw requests.
//!
//! Endpoint methods on the resource handles describe each call as a value
//! with no I/O. The transport performs the round trip, then the client maps
//! statuses and decodes each output.
//!
//! All client futures are `Send` and execute on a Tokio runtime. Dropping a
//! request future aborts the in-flight HTTP request: read calls are cancel safe,
//! while write calls are not because Bazarr may already have applied or queued
//! the change. Check [`Error::outcome_unknown`](crate::Error::outcome_unknown)
//! and read server state back before retrying a failed or canceled write.

mod bazarr;
mod builder;
mod handles;
mod macros;
mod raw;

#[cfg(test)]
mod tests;

pub use bazarr::BazarrClient;
use bazarr::Expected;
pub use builder::BazarrClientBuilder;
pub use handles::{
    Announcements, Backups, Blacklist, Episodes, Filesystem, History, Jobs, Languages, Library,
    Logs, Movies, Providers, SeriesHandle, Subtitles, System, Tasks, Wanted, Webhooks,
};
pub use raw::Request;
