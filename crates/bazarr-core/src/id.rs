//! Validated positive ids for Bazarr's Sonarr, Radarr, profile and job
//! records.
//!
//! Every id is a non-zero integer: it rejects `0` and negatives when parsed,
//! converted or deserialized. Bazarr marks an unset reference with `0`, so an
//! optional id field reads `0` through [`zero_as_none`].

#[cfg(test)]
mod contract;
mod macros;
mod types;
pub(crate) mod zero_as_none;

#[cfg(test)]
mod tests;

pub use types::{EpisodeId, JobId, MediaId, MovieId, ProfileId, SeriesId};
