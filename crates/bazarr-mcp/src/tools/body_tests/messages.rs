//! Core refusal messages that several tool groups assert.

/// Core's refusal of an episode target given without its `series_id`.
pub(super) const EPISODE_NEEDS_SERIES_ID: &str =
    "invalid series_id: an episode needs its series id";

/// Core's refusal of a movie target given a `series_id`.
pub(super) const MOVIE_TAKES_NO_SERIES_ID: &str = "invalid series_id: a movie takes no series id";
