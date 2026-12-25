//! The names most programs need, for a glob import:
//! `use bazarr_core::prelude::*;`.

pub use crate::models::{
    EpisodeId, JobId, MediaId, MediaKind, MediaRef, MediaTarget, MovieId, ProfileId, SeriesId,
};
pub use crate::{BazarrClient, Error, Result};
