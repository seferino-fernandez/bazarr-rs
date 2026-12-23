use crate::id::macros::positive_id;

positive_id!(
    /// Identifies a Sonarr series (`sonarrSeriesId`, sent as `seriesid`).
    ///
    /// The field is private, so an id is only built through a check that
    /// rejects `0`:
    ///
    /// ```compile_fail,E0423
    /// let id = bazarr_core::models::SeriesId(std::num::NonZeroU32::MIN);
    /// ```
    SeriesId,
    "series_id",
    "12"
);

positive_id!(
    /// Identifies a Sonarr episode (`sonarrEpisodeId`, sent as `episodeid`).
    EpisodeId,
    "episode_id",
    "345"
);

positive_id!(
    /// Identifies a Radarr movie (`radarrId`, sent as `radarrid`).
    MovieId,
    "movie_id",
    "7"
);

positive_id!(
    /// Identifies a Bazarr language profile (`profileId`, sent as `profileid`).
    ProfileId,
    "profile_id",
    "3"
);

positive_id!(
    /// Identifies a job in Bazarr's background queue (`job_id`, sent as `id`).
    JobId,
    "job_id",
    "5"
);
