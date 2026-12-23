//! Borrowed resource handles that group the endpoint methods.
//!
//! Each handle borrows a [`BazarrClient`] and is free to create; its endpoint
//! methods live next to their models.

use super::BazarrClient;
use super::macros::handles;

handles! {
    /// Reaches system status, health, ping, releases, badges and library search.
    system => System;
    /// Reaches the scheduled tasks.
    tasks => Tasks;
    /// Reaches the system log.
    logs => Logs;
    /// Reaches the background job queues.
    jobs => Jobs;
    /// Reaches the backups.
    backups => Backups;
    /// Reaches the announcements.
    announcements => Announcements;
    /// Reaches the webhook test.
    webhooks => Webhooks;
    /// Reaches the server's file browser.
    filesystem => Filesystem;
    /// Reaches the subtitle languages and language profiles.
    languages => Languages;
    /// Reaches the Sonarr series.
    series => SeriesHandle;
    /// Reaches the Radarr movies.
    movies => Movies;
    /// Reaches the Sonarr episodes.
    episodes => Episodes;
    /// Reaches the library actions and tags shared by series and movies.
    library => Library;
    /// Reaches the episodes and movies missing subtitles.
    wanted => Wanted;
    /// Reaches the subtitle history and its statistics.
    history => History;
    /// Reaches the subtitle blacklist.
    blacklist => Blacklist;
    /// Reaches the subtitle providers and manual search.
    providers => Providers;
    /// Reaches the subtitle files: download, upload, edit and inspect.
    subtitles => Subtitles;
}
