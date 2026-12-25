//! [`AppTools`]: the rmcp tool handler. Owns the API client and routes tool
//! calls through the router built from the operation catalogue.

use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{Arc, Mutex};

use bazarr_core::BazarrClient;
use rmcp::handler::server::tool::ToolRouter;
use rmcp::model::{RequestStateCodec, Tool};

use super::catalogue::{self, Entry};
use super::confirm::{self, ConsumedConfirmations};
use crate::config::ConfirmDestructive;

/// MCP tool handler for the Bazarr API.
///
/// Cheap to clone: every clone shares one [`Inner`].
#[derive(Clone)]
pub(crate) struct AppTools(Arc<Inner>);

/// The state of one handler, built once by [`AppTools::new`].
pub(crate) struct Inner {
    pub(crate) client: BazarrClient,
    /// A route for every catalogue operation the server exposes.
    pub(crate) router: ToolRouter<AppTools>,
    /// How `call_tool` treats each tool, keyed by tool name.
    pub(crate) entries: HashMap<&'static str, Entry>,
    /// Every tool as advertised, sorted by name.
    pub(crate) all_tools: Arc<[Tool]>,
    /// The read-only tools of `all_tools`, served in read-only mode.
    pub(crate) read_only_tools: Arc<[Tool]>,
    pub(crate) settings: Settings,
    /// Seals the state of a pending confirmation.
    pub(crate) codec: RequestStateCodec,
    /// The confirmations already accepted, so none is accepted twice.
    pub(crate) consumed: Mutex<ConsumedConfirmations>,
}

/// The switches that change what the handler serves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Settings {
    /// Whether only read-only tools may be advertised and called.
    pub(crate) read_only: bool,
    /// When destructive tools ask the client for confirmation.
    pub(crate) confirm_destructive: ConfirmDestructive,
    /// Maximum size in bytes of a read-only tool's serialized result before it
    /// is replaced with a `response_too_large` tool error.
    pub(crate) max_response_bytes: usize,
}

impl Deref for AppTools {
    type Target = Inner;

    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl AppTools {
    /// Builds a handler around `client`: its router, entry table and
    /// advertised tool lists, all from the operation catalogue.
    pub(crate) fn new(client: BazarrClient, settings: Settings) -> Self {
        let catalogue::Catalogue {
            router,
            entries,
            tools,
        } = catalogue::build();
        let read_only_tools = tools
            .iter()
            .filter(|tool| {
                entries
                    .get(tool.name.as_ref())
                    .is_some_and(|entry| entry.read_only)
            })
            .cloned()
            .collect();
        Self(Arc::new(Inner {
            client,
            router,
            entries,
            all_tools: tools.into(),
            read_only_tools,
            settings,
            codec: confirm::new_codec(),
            consumed: Mutex::default(),
        }))
    }

    /// The tools this handler advertises in its mode, sorted by name.
    pub(crate) fn advertised(&self) -> &[Tool] {
        if self.settings.read_only {
            &self.read_only_tools
        } else {
            &self.all_tools
        }
    }
}

#[cfg(test)]
mod tests {
    use bazarr_core::testing::InMemory;

    use crate::test_support::{SETTINGS, tools_over, tools_with};
    use crate::tools::Settings;

    #[test]
    fn a_handler_advertises_the_read_only_tools_only_in_read_only_mode() {
        let memory = InMemory::new();
        let full = tools_over(&memory);
        let read_only = tools_with(
            &memory,
            Settings {
                read_only: true,
                ..SETTINGS
            },
        );
        assert_eq!(full.advertised(), &*full.all_tools);
        assert_eq!(read_only.advertised(), &*read_only.read_only_tools);
        assert_eq!(read_only.all_tools, full.all_tools);
    }

    #[test]
    fn router_advertises_expected_tool_names() {
        let tools = tools_over(&InMemory::new());
        // Sorted but not deduplicated, so this pins the exact registered list:
        // any added, dropped, renamed, or duplicated tool fails the comparison.
        let mut names: Vec<String> = tools
            .router
            .list_all()
            .iter()
            .map(|tool| tool.name.to_string())
            .collect();
        names.sort();
        let expected = [
            "bazarr_add_blacklist",
            "bazarr_apply_subtitles_mod",
            "bazarr_browse_system_filesystem",
            "bazarr_clear_profile",
            "bazarr_clear_system_logs",
            "bazarr_control_system_job",
            "bazarr_create_system_backup",
            "bazarr_delete_blacklist",
            "bazarr_delete_subtitles",
            "bazarr_delete_system_backup",
            "bazarr_delete_system_job",
            "bazarr_dismiss_system_announcement",
            "bazarr_download_subtitles",
            "bazarr_empty_system_job_queue",
            "bazarr_extract_subtitles",
            "bazarr_get_history_stats",
            "bazarr_get_system_badges",
            "bazarr_get_system_ping",
            "bazarr_get_system_status",
            "bazarr_grab_subtitles",
            "bazarr_guess_subtitles_info",
            "bazarr_list_blacklist",
            "bazarr_list_episodes",
            "bazarr_list_history",
            "bazarr_list_language_profiles",
            "bazarr_list_languages",
            "bazarr_list_library",
            "bazarr_list_media_tracks",
            "bazarr_list_providers",
            "bazarr_list_subtitles_cues",
            "bazarr_list_system_announcements",
            "bazarr_list_system_backups",
            "bazarr_list_system_health_issues",
            "bazarr_list_system_jobs",
            "bazarr_list_system_logs",
            "bazarr_list_system_releases",
            "bazarr_list_system_tasks",
            "bazarr_list_tags",
            "bazarr_list_wanted",
            "bazarr_reset_providers",
            "bazarr_run_system_task",
            "bazarr_scan_disk",
            "bazarr_search_library",
            "bazarr_search_missing",
            "bazarr_search_subtitles",
            "bazarr_search_wanted",
            "bazarr_set_profile",
            "bazarr_sync_metadata",
            "bazarr_sync_subtitles",
            "bazarr_test_system_webhook",
            "bazarr_translate_subtitles",
            "bazarr_upload_subtitles",
        ];
        assert_eq!(names, expected);
    }
}
