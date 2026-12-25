//! Every model and input type: the response records Bazarr returns and the
//! values its endpoint methods take.
//!
//! Reads return records as [`AsSent`], which keeps the JSON Bazarr sent.
//! Response structs keep Bazarr's wire field names through Serde attributes,
//! and tolerate fields that are absent in some Bazarr versions. Input types
//! such as [`BlacklistSelector`], [`EpisodeSelector`], [`SyncRatio`] and
//! [`SubtitleUpload`] check what Bazarr does not check itself: each rule lives
//! in the type's constructor, which returns
//! [`Error::InvalidInput`](crate::Error::InvalidInput) for a value Bazarr
//! would mishandle.

pub use crate::as_sent::AsSent;
pub use crate::blacklist::{
    BlacklistAddOptions, BlacklistSelector, EpisodeBlacklistEntry, MovieBlacklistEntry,
};
pub use crate::history::{
    EpisodeHistoryEntry, HistoryAction, HistoryStatPoint, HistoryStats, HistoryStatsOptions,
    HistoryTimeFrame, MovieHistoryEntry,
};
pub use crate::id::{EpisodeId, JobId, MediaId, MovieId, ProfileId, SeriesId};
pub use crate::library::{
    AudioLanguage, Episode, EpisodeSelector, LanguageProfile, LibraryQuery, LibrarySort, Movie,
    MovieSort, ProfileFilter, ProfileItem, Series, SeriesSort, SortOrder, Subtitle, Tag,
    TargetedAction, WantedEpisode, WantedMovie,
};
pub use crate::pagination::{Page, Paging};
pub use crate::providers::{
    ProviderGrabOptions, ProviderSearchResult, ProviderStatus, ProviderSubtitle,
};
pub use crate::shared::{
    LibraryRef, MediaKind, MediaRef, MediaTarget, SubtitleFlags, SubtitleLanguage,
};
pub use crate::subtitles::{
    AudioTrack, EmbeddedSubtitleTrack, ExternalSubtitleTrack, GuessitInfo,
    MAX_SUBTITLE_UPLOAD_BYTES, SUBTITLE_EXTENSIONS, SubtitleCue, SubtitleCueWindow,
    SubtitleDeleteOptions, SubtitleMod, SubtitleModOptions, SubtitleSyncOptions, SubtitleTime,
    SubtitleTracks, SubtitleTranslateOptions, SubtitleUpload, SyncRatio, TranslateSource,
};
pub use crate::system::{
    Announcement, Backup, Badges, DirectoryEntry, FileBrowserSource, JobAction, JobQueue,
    JobStatus, Language, LibraryKind, LibrarySearchResult, Ping, SystemHealthIssue, SystemJob,
    SystemLogEntry, SystemRelease, SystemStatus, SystemTask, WebhookTestResult,
};
