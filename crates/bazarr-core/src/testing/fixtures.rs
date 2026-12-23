//! Response bodies recorded from Bazarr v1.6.2, one constant per fixture.
//!
//! Adapter tests answer the in-memory transport with these instead of
//! copying a body, so every crate decodes the same recorded shapes.
//!
//! # Examples
//!
//! ```
//! use bazarr_core::Method;
//! use bazarr_core::testing::{Canned, InMemory, fixtures};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
//! let upstream = InMemory::new();
//! upstream.respond(Method::GET, "/api/system/ping", Canned::ok(fixtures::SYSTEM_PING));
//! assert_eq!(upstream.client().system().ping().await?.status.as_deref(), Some("OK"));
//! # Ok::<(), bazarr_core::Error>(())
//! # })?;
//! # Ok(())
//! # }
//! ```

use super::macros::fixtures;
use reqwest::Method;

/// Describes one recorded response body and the routes that answer with it.
#[derive(Debug)]
pub struct Fixture {
    /// Names the fixture file, without its `.json` extension.
    pub name: &'static str,
    /// Contains the HTTP method of the request it answers.
    pub method: Method,
    /// Lists every route template whose response has this shape, such as
    /// `/api/series/tags` and `/api/movies/tags`.
    pub routes: &'static [&'static str],
    /// Contains the recorded body.
    pub body: &'static str,
}

fixtures! {
    BADGES = "badges", GET "/api/badges";
    DIRECTORY_ENTRIES = "directory_entries", GET "/api/files" | "/api/files/sonarr" | "/api/files/radarr";
    EMPTY_ENVELOPE = "empty_envelope", GET "/api/system/announcements";
    EPISODES = "episodes", GET "/api/episodes";
    EPISODES_BLACKLIST = "episodes_blacklist", GET "/api/episodes/blacklist";
    EPISODES_HISTORY_NULL_ACTION = "episodes_history_null_action", GET "/api/episodes/history";
    EPISODES_HISTORY_PAGE = "episodes_history_page", GET "/api/episodes/history";
    EPISODES_HISTORY_UNKNOWN_ACTION = "episodes_history_unknown_action", GET "/api/episodes/history";
    EPISODES_SUBTITLE_IDS = "episodes_subtitle_ids", GET "/api/episodes";
    EPISODES_WANTED_PAGE = "episodes_wanted_page", GET "/api/episodes/wanted";
    HISTORY_STATS = "history_stats", GET "/api/history/stats";
    LANGUAGE_PROFILES = "language_profiles", GET "/api/system/languages/profiles";
    LANGUAGE_PROFILES_ORIGINAL_FORMAT_BOOL = "language_profiles_original_format_bool", GET "/api/system/languages/profiles";
    LANGUAGE_PROFILES_ORIGINAL_FORMAT_INT = "language_profiles_original_format_int", GET "/api/system/languages/profiles";
    LANGUAGE_PROFILES_ORIGINAL_FORMAT_STRING = "language_profiles_original_format_string", GET "/api/system/languages/profiles";
    MOVIES_BLACKLIST = "movies_blacklist", GET "/api/movies/blacklist";
    MOVIES_HISTORY_PAGE = "movies_history_page", GET "/api/movies/history";
    MOVIES_PAGE = "movies_page", GET "/api/movies";
    MOVIES_PAGE_SUBTITLE_IDS = "movies_page_subtitle_ids", GET "/api/movies";
    MOVIES_WANTED_PAGE = "movies_wanted_page", GET "/api/movies/wanted";
    PROVIDERS_SEARCH_EPISODE = "providers_search_episode", GET "/api/providers/episodes";
    PROVIDERS_SEARCH_MOVIE = "providers_search_movie", GET "/api/providers/movies";
    PROVIDERS_STATUS = "providers_status", GET "/api/providers";
    PROVIDERS_STATUS_HISTORY = "providers_status_history", GET "/api/providers";
    SERIES_PAGE = "series_page", GET "/api/series";
    SERIES_PAGE_FILTERED = "series_page_filtered", GET "/api/series";
    SUBTITLES_CONTENTS = "subtitles_contents", GET "/api/subtitles/contents";
    SUBTITLES_CONTENTS_MANY = "subtitles_contents_many", GET "/api/subtitles/contents";
    SUBTITLES_INFO = "subtitles_info", GET "/api/subtitles/info";
    SUBTITLES_TRACKS = "subtitles_tracks", GET "/api/subtitles";
    SYSTEM_ANNOUNCEMENTS = "system_announcements", GET "/api/system/announcements";
    SYSTEM_BACKUPS = "system_backups", GET "/api/system/backups";
    SYSTEM_HEALTH = "system_health", GET "/api/system/health";
    SYSTEM_JOBS = "system_jobs", GET "/api/system/jobs";
    SYSTEM_JOBS_CANCELED = "system_jobs_canceled", GET "/api/system/jobs";
    SYSTEM_JOBS_NULL_PROGRESS = "system_jobs_null_progress", GET "/api/system/jobs";
    SYSTEM_LANGUAGES = "system_languages", GET "/api/system/languages";
    SYSTEM_LANGUAGES_HISTORY = "system_languages_history", GET "/api/system/languages";
    SYSTEM_LOGS = "system_logs", GET "/api/system/logs";
    SYSTEM_PING = "system_ping", GET "/api/system/ping";
    SYSTEM_RELEASES = "system_releases", GET "/api/system/releases";
    SYSTEM_SEARCH = "system_search", GET "/api/system/searches";
    SYSTEM_SEARCH_NULL_FIELDS = "system_search_null_fields", GET "/api/system/searches";
    SYSTEM_STATUS = "system_status", GET "/api/system/status";
    SYSTEM_TASKS = "system_tasks", GET "/api/system/tasks";
    TAGS = "tags", GET "/api/series/tags" | "/api/movies/tags";
    WEBHOOK_TEST_FAILED = "webhook_test_failed", POST "/api/system/webhooks/test";
    WEBHOOK_TEST_RAISED = "webhook_test_raised", POST "/api/system/webhooks/test";
    WEBHOOK_TEST_SUCCESS = "webhook_test_success", POST "/api/system/webhooks/test";
}
