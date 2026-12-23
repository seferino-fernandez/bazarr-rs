//! [`visit`]: the one list of operations.

use crate::ops::{blacklist, history, library, providers, subtitles, system};
use crate::{Run, Visitor};

/// Walks the whole catalogue, calling [`Visitor::operation`] once per
/// operation, then its CLI leaves and MCP face under those features.
///
/// # Examples
///
/// ```
/// use bazarr_catalog::{Operation, Visitor, visit};
///
/// struct Names(Vec<&'static str>);
///
/// impl Visitor for Names {
///     fn operation<O: Operation>(&mut self) {
///         self.0.push(O::SPEC.name);
///     }
/// }
///
/// let mut names = Names(Vec::new());
/// visit(&mut names);
/// assert!(names.0.contains(&"bazarr_list_library"));
/// ```
pub fn visit(visitor: &mut impl Visitor) {
    register::<system::GetSystemStatus>(visitor);
    register::<system::ListSystemHealthIssues>(visitor);
    register::<system::PingSystem>(visitor);
    register::<system::ListSystemReleases>(visitor);
    register::<system::GetSystemBadges>(visitor);
    register::<system::ListSystemTasks>(visitor);
    register::<system::RunSystemTask>(visitor);
    register::<system::ListSystemLogs>(visitor);
    register::<system::ClearSystemLogs>(visitor);
    register::<system::ListSystemJobs>(visitor);
    register::<system::ControlSystemJob>(visitor);
    register::<system::EmptySystemJobQueue>(visitor);
    register::<system::DeleteSystemJob>(visitor);
    register::<system::ListSystemBackups>(visitor);
    register::<system::CreateSystemBackup>(visitor);
    register::<system::DeleteSystemBackup>(visitor);
    register::<system::ListSystemAnnouncements>(visitor);
    register::<system::DismissSystemAnnouncement>(visitor);
    register::<system::TestSystemWebhook>(visitor);
    register::<system::BrowseSystemFilesystem>(visitor);
    register::<library::ScanDisk>(visitor);
    register::<library::SearchMissing>(visitor);
    register::<library::SyncMetadata>(visitor);
    register::<library::SearchWanted>(visitor);
    register::<blacklist::ListBlacklist>(visitor);
    register::<blacklist::AddBlacklist>(visitor);
    register::<blacklist::DeleteBlacklist>(visitor);
    register::<history::ListHistory>(visitor);
    register::<history::GetHistoryStats>(visitor);
    register::<system::ListLanguages>(visitor);
    register::<library::ListLibrary>(visitor);
    register::<library::ListEpisodes>(visitor);
    register::<library::ListTags>(visitor);
    register::<library::SearchLibrary>(visitor);
    register::<library::ListLanguageProfiles>(visitor);
    register::<library::SetProfile>(visitor);
    register::<library::ClearProfile>(visitor);
    register::<providers::SearchSubtitles>(visitor);
    register::<providers::GrabSubtitles>(visitor);
    register::<providers::ListProviders>(visitor);
    register::<providers::ResetProviders>(visitor);
    register::<subtitles::SyncSubtitles>(visitor);
    register::<subtitles::TranslateSubtitles>(visitor);
    register::<subtitles::ExtractSubtitles>(visitor);
    register::<subtitles::ApplySubtitlesMod>(visitor);
    register::<subtitles::ListMediaTracks>(visitor);
    register::<subtitles::GuessSubtitlesInfo>(visitor);
    register::<subtitles::ListSubtitlesCues>(visitor);
    register::<subtitles::DownloadSubtitles>(visitor);
    register::<subtitles::DeleteSubtitles>(visitor);
    register::<subtitles::UploadSubtitles>(visitor);
    register::<library::ListWanted>(visitor);
}

#[cfg(feature = "mcp")]
trait McpEntry: crate::McpOperation {}
#[cfg(feature = "mcp")]
impl<O: crate::McpOperation> McpEntry for O {}
#[cfg(not(feature = "mcp"))]
trait McpEntry {}
#[cfg(not(feature = "mcp"))]
impl<O> McpEntry for O {}

#[cfg(feature = "cli")]
trait CliEntry: crate::cli::CliOperation {}
#[cfg(feature = "cli")]
impl<O: crate::cli::CliOperation> CliEntry for O {}
#[cfg(not(feature = "cli"))]
trait CliEntry {}
#[cfg(not(feature = "cli"))]
impl<O> CliEntry for O {}

/// Hands operation `O` to every visitor method that applies to it.
fn register<O: Run + CliEntry + McpEntry>(visitor: &mut impl Visitor) {
    visitor.operation::<O>();
    #[cfg(feature = "cli")]
    O::leaves(visitor);
    #[cfg(feature = "mcp")]
    visitor.mcp::<O>();
}
