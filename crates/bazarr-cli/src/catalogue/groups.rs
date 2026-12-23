/// A command group: its path from the root, its help, and its commands
/// (leaves and groups) in display order.
pub(super) struct Group {
    pub(super) path: &'static [&'static str],
    pub(super) about: &'static str,
    pub(super) commands: &'static [&'static str],
}

/// Every command group. The top-level groups follow the shortcuts in this
/// order.
pub(super) const GROUPS: &[Group] = &[
    Group {
        path: &["system"],
        about: "Server status, observability, and operational control (tasks, logs, jobs)",
        commands: &[
            "status",
            "health",
            "ping",
            "releases",
            "badges",
            "tasks",
            "logs",
            "jobs",
            "backups",
            "announcements",
            "webhooks",
            "filesystem",
        ],
    },
    Group {
        path: &["system", "tasks"],
        about: "List and run scheduled tasks",
        commands: &["list", "run"],
    },
    Group {
        path: &["system", "logs"],
        about: "View and rotate the application log",
        commands: &["list", "clear"],
    },
    Group {
        path: &["system", "jobs"],
        about: "Inspect and control the background job queue",
        commands: &[
            "list",
            "force-start",
            "move-top",
            "move-bottom",
            "empty",
            "delete",
        ],
    },
    Group {
        path: &["system", "backups"],
        about: "List, create, and delete backups of the database and configuration",
        commands: &["list", "create", "delete"],
    },
    Group {
        path: &["system", "announcements"],
        about: "List and dismiss Bazarr announcements",
        commands: &["list", "dismiss"],
    },
    Group {
        path: &["system", "webhooks"],
        about: "Test the external webhook saved in Bazarr's settings",
        commands: &["test"],
    },
    Group {
        path: &["system", "filesystem"],
        about: "Browse directories as Bazarr, Sonarr or Radarr sees them (path-mapping diagnosis)",
        commands: &["browse"],
    },
    Group {
        path: &["library"],
        about: "Search the series and movies library by title",
        commands: &["search"],
    },
    Group {
        path: &["series"],
        about: "Browse the series library",
        commands: &[
            "list",
            "scan-disk",
            "search-missing",
            "sync",
            "search-wanted",
            "set-profile",
            "clear-profile",
            "tags",
        ],
    },
    Group {
        path: &["series", "tags"],
        about: "List the tags in use on series",
        commands: &["list"],
    },
    Group {
        path: &["episodes"],
        about: "Browse episodes and their subtitles",
        commands: &["list", "subtitles", "wanted", "blacklist", "history"],
    },
    Group {
        path: &["episodes", "subtitles"],
        about: "Search, download, and manage an episode's subtitles",
        commands: &["search", "grab", "download", "delete", "upload"],
    },
    Group {
        path: &["episodes", "wanted"],
        about: "List episodes missing subtitles",
        commands: &["list"],
    },
    Group {
        path: &["episodes", "blacklist"],
        about: "Manage the subtitle blacklist for episodes",
        commands: &["list", "add", "delete"],
    },
    Group {
        path: &["episodes", "history"],
        about: "Browse subtitle-event history for episodes",
        commands: &["list"],
    },
    Group {
        path: &["movies"],
        about: "Browse the movies library",
        commands: &[
            "list",
            "subtitles",
            "scan-disk",
            "search-missing",
            "sync",
            "search-wanted",
            "set-profile",
            "clear-profile",
            "wanted",
            "blacklist",
            "history",
            "tags",
        ],
    },
    Group {
        path: &["movies", "subtitles"],
        about: "Search, download, and manage a movie's subtitles",
        commands: &["search", "grab", "download", "delete", "upload"],
    },
    Group {
        path: &["movies", "wanted"],
        about: "List movies missing subtitles",
        commands: &["list"],
    },
    Group {
        path: &["movies", "blacklist"],
        about: "Manage the subtitle blacklist for movies",
        commands: &["list", "add", "delete"],
    },
    Group {
        path: &["movies", "history"],
        about: "Browse subtitle-event history for movies",
        commands: &["list"],
    },
    Group {
        path: &["movies", "tags"],
        about: "List the tags in use on movies",
        commands: &["list"],
    },
    Group {
        path: &["history"],
        about: "Show aggregated subtitle-event history stats",
        commands: &["stats"],
    },
    Group {
        path: &["subtitles"],
        about: "Apply tools to and inspect external subtitles",
        commands: &[
            "sync",
            "translate",
            "extract",
            "apply-mod",
            "tracks",
            "guess-info",
            "cues",
        ],
    },
    Group {
        path: &["subtitles", "tracks"],
        about: "List a media file's audio and subtitle tracks",
        commands: &["list"],
    },
    Group {
        path: &["subtitles", "cues"],
        about: "Print the parsed cues of a subtitle file",
        commands: &["list"],
    },
    Group {
        path: &["profiles"],
        about: "Browse configured language profiles",
        commands: &["list"],
    },
    Group {
        path: &["languages"],
        about: "Browse Bazarr's configured languages",
        commands: &["list"],
    },
    Group {
        path: &["providers"],
        about: "Show or reset subtitle-provider throttle status",
        commands: &["list", "reset"],
    },
];
