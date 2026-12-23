//! Models Bazarr API payloads, query values, and input types.
//!
//! Response structs preserve Bazarr's wire field names through Serde attributes,
//! while query enums expose their accepted values through methods such as
//! [`MediaKind::as_str`]. Most response structs
//! use Serde defaults so clients can tolerate fields that are absent from
//! responses produced by different Bazarr versions.
//!
//! Input types such as [`BlacklistSelector`](crate::models::BlacklistSelector),
//! [`EpisodeSelector`](crate::models::EpisodeSelector),
//! [`SyncRatio`](crate::models::SyncRatio), and
//! [`SubtitleUpload`](crate::models::SubtitleUpload) carry the rules Bazarr
//! does not enforce itself: each rule lives in the type's constructor, which
//! returns [`Error::InvalidInput`](crate::Error::InvalidInput) for a value
//! Bazarr would mishandle.

mod types;

#[cfg(test)]
mod tests;

pub(crate) use types::{Envelope, deserialize_optional_flexible_bool};
pub use types::{LibraryRef, MediaKind, MediaRef, MediaTarget, SubtitleFlags, SubtitleLanguage};
