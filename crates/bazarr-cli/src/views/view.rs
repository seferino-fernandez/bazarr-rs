//! [`View`]: how the CLI gates, runs and renders each operation, and the
//! invocation a parsed leaf becomes.

use std::any::{Any, TypeId};
use std::future::Future;
use std::pin::Pin;

use bazarr_catalog::cli::CliOperation;

use super::macros::views;
use crate::ctx::Ctx;
use crate::error::CliError;
use crate::output::Outcome;

/// The CLI's side of one operation: what its confirmation names, and how
/// its output and failures are shown.
pub(crate) trait View: CliOperation<Params: Clone> {
    /// Names the operation for the confirmation gate, which asks only before
    /// a destructive one.
    fn describe(_params: &Self::Params) -> String {
        Self::SPEC.about.to_owned()
    }

    /// Builds the outcome the emitter renders.
    fn outcome(output: Self::Output, params: &Self::Params) -> Outcome;
}

/// A parsed leaf command, ready to run once configuration has loaded.
pub(crate) trait Invocation {
    /// Confirms the operation when its policy is destructive, runs it, and
    /// builds its outcome.
    fn run<'a>(
        self: Box<Self>,
        ctx: &'a mut Ctx<'_>,
    ) -> Pin<Box<dyn Future<Output = Result<Outcome, CliError>> + 'a>>;
}

struct Ready<O: View>(O::Params);

impl<O: View> Invocation for Ready<O> {
    fn run<'a>(
        self: Box<Self>,
        ctx: &'a mut Ctx<'_>,
    ) -> Pin<Box<dyn Future<Output = Result<Outcome, CliError>> + 'a>> {
        Box::pin(async move {
            let params = self.0;
            if O::SPEC.policy.is_destructive() {
                ctx.confirm::<O>(&O::describe(&params))?;
            }
            match O::call(&ctx.client, params.clone()).await {
                Ok(output) => Ok(O::outcome(output, &params)),
                Err(failure) => Err(failure.into()),
            }
        })
    }
}

/// Wraps `params`, already known to be `O`'s, as the invocation of `O`.
fn ready<O: View>(params: Box<dyn Any>) -> Option<Box<dyn Invocation>> {
    let params = params.downcast::<O::Params>().ok()?;
    Some(Box::new(Ready::<O>(*params)))
}

/// Turns an operation's boxed parameters into its invocation.
pub(crate) type Wrap = fn(Box<dyn Any>) -> Option<Box<dyn Invocation>>;

use bazarr_catalog::ops::{blacklist, history, library, providers, subtitles, system};

views!(
    system::GetSystemStatus,
    system::ListSystemHealthIssues,
    system::PingSystem,
    system::ListSystemReleases,
    system::GetSystemBadges,
    system::ListSystemTasks,
    system::RunSystemTask,
    system::ListSystemLogs,
    system::ClearSystemLogs,
    system::ListSystemJobs,
    system::ControlSystemJob,
    system::EmptySystemJobQueue,
    system::DeleteSystemJob,
    system::ListSystemBackups,
    system::CreateSystemBackup,
    system::DeleteSystemBackup,
    system::ListSystemAnnouncements,
    system::DismissSystemAnnouncement,
    system::TestSystemWebhook,
    system::BrowseSystemFilesystem,
    system::ListLanguages,
    library::ScanDisk,
    library::SearchMissing,
    library::SyncMetadata,
    library::SearchWanted,
    library::ListLibrary,
    library::ListEpisodes,
    library::ListTags,
    library::SearchLibrary,
    library::ListLanguageProfiles,
    library::SetProfile,
    library::ClearProfile,
    library::ListWanted,
    blacklist::ListBlacklist,
    blacklist::AddBlacklist,
    blacklist::DeleteBlacklist,
    history::ListHistory,
    history::GetHistoryStats,
    providers::SearchSubtitles,
    providers::GrabSubtitles,
    providers::ListProviders,
    providers::ResetProviders,
    subtitles::SyncSubtitles,
    subtitles::TranslateSubtitles,
    subtitles::ExtractSubtitles,
    subtitles::ApplySubtitlesMod,
    subtitles::ListMediaTracks,
    subtitles::GuessSubtitlesInfo,
    subtitles::ListSubtitlesCues,
    subtitles::DownloadSubtitles,
    subtitles::DeleteSubtitles,
    subtitles::UploadSubtitles,
);

/// Returns the invocation that runs `O` with `params`, or `None` when `O`
/// has no [`View`].
pub(crate) fn invocation<O: CliOperation>(params: O::Params) -> Option<Box<dyn Invocation>> {
    wrap_for(TypeId::of::<O>())?(Box::new(params))
}
