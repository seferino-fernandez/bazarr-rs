//! Refusals that several tool groups assert.

/// The refusal of an episode target given without its `series_id`.
pub(super) const EPISODE_NEEDS_SERIES_ID: &str =
    "invalid_arguments: invalid series_id: an episode needs its series id";

/// The refusal of a movie target given a `series_id`.
pub(super) const MOVIE_TAKES_NO_SERIES_ID: &str =
    "invalid_arguments: invalid series_id: a movie takes no series id";
