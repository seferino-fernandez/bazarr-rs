//! Server status, scheduled tasks, logs, jobs, backups, announcements,
//! webhooks, the filesystem browser and languages.

use bazarr_core::BazarrClient;
use bazarr_core::models::{
    Announcement, AsSent, Backup, Badges, DirectoryEntry, FileBrowserSource, JobAction, JobId,
    JobQueue, JobStatus, Language, Page, Paging, Ping, SystemHealthIssue, SystemJob,
    SystemLogEntry, SystemRelease, SystemStatus, SystemTask, WebhookTestResult,
};
use serde::Deserialize;

#[cfg(feature = "cli")]
use super::macros::job_control_args;

#[cfg(feature = "cli")]
use crate::cli::{CliArgs, LeafHelp};
use crate::macros::operation;
use crate::{NoArgs, Receipt, ReceiptIds, Result, Run};

operation! {
    GetSystemStatus {
        name: "bazarr_get_system_status",
        title: "Get system status",
        about: "Show server status (versions, OS, paths, timezone)",
        policy: READ,
        queued: false,
        cli: [["system", "status"] => NoArgs],
        shortcut: ("status", "Show server status (shortcut for `system status`)"),
        examples: ["bazarr status", "bazarr -o json status", "bazarr system status --base-url http://localhost:6767", "bazarr -o csv system status"],
        mcp: "Get Bazarr server status (versions, OS, paths, timezone)",
    }
}

impl Run for GetSystemStatus {
    type Params = NoArgs;
    type Output = AsSent<SystemStatus>;

    async fn call(client: &BazarrClient, _: NoArgs) -> Result<AsSent<SystemStatus>> {
        Ok(client.system().status().await?)
    }
}

operation! {
    ListSystemHealthIssues {
        name: "bazarr_list_system_health_issues",
        title: "List system health issues",
        about: "List current server health issues (empty when healthy)",
        policy: READ,
        queued: false,
        cli: [["system", "health"] => NoArgs],
        mcp: "List current Bazarr health issues (empty when healthy)",
    }
}

impl Run for ListSystemHealthIssues {
    type Params = NoArgs;
    type Output = Vec<AsSent<SystemHealthIssue>>;

    async fn call(client: &BazarrClient, _: NoArgs) -> Result<Vec<AsSent<SystemHealthIssue>>> {
        Ok(client.system().health().await?)
    }
}

operation! {
    PingSystem {
        name: "bazarr_get_system_ping",
        title: "Ping system",
        about: "Check that the server is reachable (prints `OK`)",
        policy: READ,
        queued: false,
        cli: [["system", "ping"] => NoArgs],
        mcp: "Check that the Bazarr server is reachable (returns status OK)",
    }
}

impl Run for PingSystem {
    type Params = NoArgs;
    type Output = AsSent<Ping>;

    async fn call(client: &BazarrClient, _: NoArgs) -> Result<AsSent<Ping>> {
        Ok(client.system().ping().await?)
    }
}

operation! {
    ListSystemReleases {
        name: "bazarr_list_system_releases",
        title: "List system releases",
        about: "List recent Bazarr releases (changelog)",
        policy: READ,
        queued: false,
        cli: [["system", "releases"] => NoArgs],
        mcp: "List recent Bazarr releases (name, date, notes, pre-release and current flags)",
    }
}

impl Run for ListSystemReleases {
    type Params = NoArgs;
    type Output = Vec<AsSent<SystemRelease>>;

    async fn call(client: &BazarrClient, _: NoArgs) -> Result<Vec<AsSent<SystemRelease>>> {
        Ok(client.system().releases().await?)
    }
}

operation! {
    GetSystemBadges {
        name: "bazarr_get_system_badges",
        title: "Get badges",
        about: "Show UI badge counts (wanted subtitles, throttled providers, health, announcements)",
        policy: READ,
        queued: false,
        cli: [["system", "badges"] => NoArgs],
        mcp: "Get UI badge counts (missing episode and movie subtitles, throttled providers, health-issue count, announcements, Sonarr/Radarr SignalR state)",
    }
}

impl Run for GetSystemBadges {
    type Params = NoArgs;
    type Output = AsSent<Badges>;

    async fn call(client: &BazarrClient, _: NoArgs) -> Result<AsSent<Badges>> {
        Ok(client.system().badges().await?)
    }
}

operation! {
    ListSystemTasks {
        name: "bazarr_list_system_tasks",
        title: "List system tasks",
        about: "List scheduled tasks",
        policy: READ,
        queued: false,
        cli: [["system", "tasks", "list"] => NoArgs],
        mcp: "List Bazarr's scheduled tasks (each has a job_id, name, interval, and next-run info)",
    }
}

impl Run for ListSystemTasks {
    type Params = NoArgs;
    type Output = Vec<AsSent<SystemTask>>;

    async fn call(client: &BazarrClient, _: NoArgs) -> Result<Vec<AsSent<SystemTask>>> {
        Ok(client.tasks().list().await?)
    }
}

operation! {
    RunSystemTask {
        name: "bazarr_run_system_task",
        title: "Run system task",
        about: "Run a scheduled task now, by its task id (the `Task Id` column)",
        long_about: "Run a scheduled task now, by its task id (the `Task Id` column).\n\nSome tasks change or remove data: `upgrade_subtitles` replaces subtitle files, `check_health` deletes backups older than Bazarr's retention setting, and `update_bazarr` installs the latest release, unless Bazarr already runs it, and restarts Bazarr.\n\nBazarr answers before the task runs. A task that is already running is skipped without an error, and `update_bazarr` never shows in `bazarr system jobs list`. Bazarr answers an unknown task id with HTTP 500.\n\nAsks for confirmation before sending; `--yes` skips it.",
        policy: DESTRUCTIVE_EXTERNAL_ACTION,
        consequence: "Runs the scheduled task now. Some tasks change or remove data: `upgrade_subtitles` replaces subtitle files, `check_health` deletes backups older than Bazarr's retention setting, and `update_bazarr` installs the latest release, unless Bazarr already runs it, and restarts Bazarr.",
        queued: true,
        cli: [["system", "tasks", "run"] => RunTaskArgs],
        mcp: "Run a scheduled task now, by its task id (a task's `job_id` from bazarr_list_system_tasks). Some tasks change or remove data: `upgrade_subtitles` REPLACES subtitle files, `check_health` deletes backups past their retention, and `update_bazarr` installs the latest release and RESTARTS Bazarr. Bazarr answers before the task runs: a task that is already running is skipped without an error, and `update_bazarr` never shows in `bazarr_list_system_jobs`. An unknown task id gets HTTP 500.",
    }
}

/// Parameters for `bazarr_run_system_task`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RunTaskParams {
    /// Task id to run now (a task's `job_id` from `bazarr_list_system_tasks`).
    pub taskid: String,
}

impl Run for RunSystemTask {
    type Params = RunTaskParams;
    type Output = Receipt;

    async fn call(client: &BazarrClient, params: RunTaskParams) -> Result<Receipt> {
        client.tasks().run(&params.taskid).await?;
        Ok(Receipt::new::<Self>(ReceiptIds::Tasks(vec![params.taskid])))
    }
}

/// Arguments of `system tasks run`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct RunTaskArgs {
    /// Task id to run (a task's `job_id`).
    taskid: String,
}

#[cfg(feature = "cli")]
impl CliArgs<RunSystemTask> for RunTaskArgs {
    fn params(self) -> Result<RunTaskParams> {
        Ok(RunTaskParams {
            taskid: self.taskid,
        })
    }
}

operation! {
    ListSystemLogs {
        name: "bazarr_list_system_logs",
        title: "List system logs",
        about: "List recent log entries (newest first)",
        policy: READ,
        queued: false,
        cli: [["system", "logs", "list"] => ListLogsArgs],
        mcp: "List recent Bazarr application log entries, newest first (timestamp, level, message, optional exception trace)",
    }
}

/// Parameters for `bazarr_list_system_logs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListLogsParams {
    /// The entries to return: every entry unless set.
    pub paging: Paging,
}

impl Run for ListSystemLogs {
    type Params = ListLogsParams;
    type Output = Page<AsSent<SystemLogEntry>>;

    async fn call(
        client: &BazarrClient,
        params: ListLogsParams,
    ) -> Result<Page<AsSent<SystemLogEntry>>> {
        // Bazarr has no server-side paging for this endpoint, so the whole log
        // is fetched and only the entries asked for are decoded.
        Ok(client.logs().list_window(params.paging).await?)
    }
}

/// Arguments of `system logs list`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct ListLogsArgs {}

#[cfg(feature = "cli")]
impl CliArgs<ListSystemLogs> for ListLogsArgs {
    fn params(self) -> Result<ListLogsParams> {
        // The CLI prints the whole log.
        Ok(ListLogsParams {
            paging: Paging::default(),
        })
    }
}

operation! {
    ClearSystemLogs {
        name: "bazarr_clear_system_logs",
        title: "Clear system logs",
        about: "Force log rotation (clears the current log file)",
        long_about: "Force log rotation (clears the current log file).\n\nAsks for confirmation before sending; `--yes` skips it.",
        policy: DELETE,
        consequence: "Empties Bazarr's current log, so its entries are no longer listed.",
        queued: false,
        cli: [["system", "logs", "clear"] => NoArgs],
        mcp: "Force Bazarr log rotation, clearing the current log file",
    }
}

impl Run for ClearSystemLogs {
    type Params = NoArgs;
    type Output = Receipt;

    async fn call(client: &BazarrClient, _: NoArgs) -> Result<Receipt> {
        client.logs().clear().await?;
        Ok(Receipt::new::<Self>(ReceiptIds::None))
    }
}

operation! {
    ListSystemJobs {
        name: "bazarr_list_system_jobs",
        title: "List system jobs",
        about: "List background jobs (optionally filter by `--status` / `--id`)",
        policy: READ,
        queued: false,
        cli: [["system", "jobs", "list"] => ListJobsArgs],
        examples: ["bazarr system jobs list", "bazarr system jobs list --status running", "bazarr -o json system jobs list --status failed"],
        mcp: "List Bazarr's background job queue. Optional id and status (pending/running/failed/completed) filters. Each row has progress fields and `is_progress`/`is_signalr` flags.",
    }
}

/// Parameters for `bazarr_list_system_jobs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListJobsParams {
    /// Filter to one job id.
    pub id: Option<JobId>,
    /// Filter by status (`pending`, `running`, `failed`, `completed`).
    pub status: Option<JobStatus>,
}

impl Run for ListSystemJobs {
    type Params = ListJobsParams;
    type Output = Vec<AsSent<SystemJob>>;

    async fn call(client: &BazarrClient, params: ListJobsParams) -> Result<Vec<AsSent<SystemJob>>> {
        Ok(client.jobs().list(params.id, params.status).await?)
    }
}

/// Arguments of `system jobs list`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct ListJobsArgs {
    /// Filter to one job id.
    #[arg(long)]
    id: Option<JobId>,
    /// Filter by status.
    #[arg(long, value_enum)]
    status: Option<JobStatus>,
}

#[cfg(feature = "cli")]
impl CliArgs<ListSystemJobs> for ListJobsArgs {
    fn params(self) -> Result<ListJobsParams> {
        Ok(ListJobsParams {
            id: self.id,
            status: self.status,
        })
    }
}

operation! {
    ControlSystemJob {
        name: "bazarr_control_system_job",
        title: "Control system job",
        about: "Force-starts or reorders a pending job",
        policy: CLOSED_UPDATE,
        queued: false,
        cli: [["system", "jobs", "force-start"] => ForceStartJobArgs, ["system", "jobs", "move-top"] => MoveJobTopArgs, ["system", "jobs", "move-bottom"] => MoveJobBottomArgs],
        mcp: "Control a pending Bazarr job: force_start it now, or move_top / move_bottom in the queue. Bazarr reports success even when the job is not pending, and then changes nothing; check `bazarr_list_system_jobs`.",
    }
}

/// Parameters for `bazarr_control_system_job`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ControlJobParams {
    /// Pending job id to act on.
    pub id: JobId,
    /// Action: force-start the job, or move it to the top/bottom of the queue.
    pub action: JobAction,
}

impl Run for ControlSystemJob {
    type Params = ControlJobParams;
    type Output = Receipt;

    async fn call(client: &BazarrClient, params: ControlJobParams) -> Result<Receipt> {
        client.jobs().control(params.id, params.action).await?;
        Ok(Receipt::new::<Self>(ReceiptIds::Jobs(vec![params.id])))
    }
}

#[cfg(feature = "cli")]
job_control_args!(
    /// Arguments of `system jobs force-start`.
    ForceStartJobArgs,
    ForceStart,
    "Force a pending job to start now"
);
#[cfg(feature = "cli")]
job_control_args!(
    /// Arguments of `system jobs move-top`.
    MoveJobTopArgs,
    MoveTop,
    "Move a pending job to the top of the queue"
);
#[cfg(feature = "cli")]
job_control_args!(
    /// Arguments of `system jobs move-bottom`.
    MoveJobBottomArgs,
    MoveBottom,
    "Move a pending job to the bottom of the queue"
);

operation! {
    EmptySystemJobQueue {
        name: "bazarr_empty_system_job_queue",
        title: "Empty system job queue",
        about: "Empty a job queue (pending, failed, or completed)",
        long_about: "Empty a job queue (pending, failed, or completed).\n\nAsks for confirmation before sending; `--yes` skips it.",
        policy: DELETE,
        consequence: "Removes every job in the queue. A pending job that is removed never runs; a failed or completed one only leaves the list.",
        queued: false,
        cli: [["system", "jobs", "empty"] => EmptyQueueArgs],
        mcp: "Empty a Bazarr job queue (pending, failed, or completed)",
    }
}

/// Parameters for `bazarr_empty_system_job_queue`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct EmptyQueueParams {
    /// Queue to empty (`pending`, `failed`, or `completed`).
    pub queue_name: JobQueue,
}

impl Run for EmptySystemJobQueue {
    type Params = EmptyQueueParams;
    type Output = Receipt;

    async fn call(client: &BazarrClient, params: EmptyQueueParams) -> Result<Receipt> {
        client.jobs().empty(params.queue_name).await?;
        Ok(Receipt::new::<Self>(ReceiptIds::Queues(vec![
            params.queue_name.as_str().to_owned(),
        ])))
    }
}

/// Arguments of `system jobs empty`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct EmptyQueueArgs {
    /// Queue to empty.
    #[arg(value_enum)]
    queue: JobQueue,
}

#[cfg(feature = "cli")]
impl CliArgs<EmptySystemJobQueue> for EmptyQueueArgs {
    fn params(self) -> Result<EmptyQueueParams> {
        Ok(EmptyQueueParams {
            queue_name: self.queue,
        })
    }
}

operation! {
    DeleteSystemJob {
        name: "bazarr_delete_system_job",
        title: "Delete system job",
        about: "Delete a pending job from the queue",
        long_about: "Delete a pending job from the queue.\n\nAsks for confirmation before sending; `--yes` skips it.",
        policy: DELETE,
        consequence: "Removes the pending job from the queue, so it never runs.",
        queued: false,
        cli: [["system", "jobs", "delete"] => DeleteJobArgs],
        mcp: "Delete a pending Bazarr job from the queue by id",
    }
}

/// Parameters for `bazarr_delete_system_job`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DeleteJobParams {
    /// Pending job id to delete from the queue.
    pub id: JobId,
}

impl Run for DeleteSystemJob {
    type Params = DeleteJobParams;
    type Output = Receipt;

    async fn call(client: &BazarrClient, params: DeleteJobParams) -> Result<Receipt> {
        client.jobs().delete(params.id).await?;
        Ok(Receipt::new::<Self>(ReceiptIds::Jobs(vec![params.id])))
    }
}

/// Arguments of `system jobs delete`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct DeleteJobArgs {
    /// Job id.
    id: JobId,
}

#[cfg(feature = "cli")]
impl CliArgs<DeleteSystemJob> for DeleteJobArgs {
    fn params(self) -> Result<DeleteJobParams> {
        Ok(DeleteJobParams { id: self.id })
    }
}

operation! {
    ListSystemBackups {
        name: "bazarr_list_system_backups",
        title: "List system backups",
        about: "List backup archives (newest first)",
        policy: READ,
        queued: false,
        cli: [["system", "backups", "list"] => NoArgs],
        mcp: "List Bazarr's backup archives, newest first (filename, humanized size, date)",
    }
}

impl Run for ListSystemBackups {
    type Params = NoArgs;
    type Output = Vec<AsSent<Backup>>;

    async fn call(client: &BazarrClient, _: NoArgs) -> Result<Vec<AsSent<Backup>>> {
        Ok(client.backups().list().await?)
    }
}

operation! {
    CreateSystemBackup {
        name: "bazarr_create_system_backup",
        title: "Create system backup",
        about: "Queue a backup of the database and configuration file",
        long_about: "Queue a backup of the database and configuration file.\n\nThe backup runs as a background job, so the archive is not ready when this returns.",
        policy: EXTERNAL_ACTION,
        queued: true,
        cli: [["system", "backups", "create"] => NoArgs],
        mcp: "Queue a backup of Bazarr's database and configuration file. It runs as a background job, so the archive is not ready when this returns: follow it with bazarr_list_system_jobs, then find the archive with bazarr_list_system_backups.",
    }
}

impl Run for CreateSystemBackup {
    type Params = NoArgs;
    type Output = Receipt;

    async fn call(client: &BazarrClient, _: NoArgs) -> Result<Receipt> {
        client.backups().create().await?;
        Ok(Receipt::new::<Self>(ReceiptIds::None))
    }
}

operation! {
    DeleteSystemBackup {
        name: "bazarr_delete_system_backup",
        title: "Delete system backup",
        about: "Delete a backup archive by file name",
        long_about: "Delete a backup archive by file name.\n\nAsks for confirmation before sending; `--yes` skips it.",
        policy: DELETE,
        consequence: "Deletes the backup file. This cannot be undone.",
        queued: false,
        cli: [["system", "backups", "delete"] => DeleteBackupArgs],
        mcp: "Delete a Bazarr backup archive by its bare filename (from bazarr_list_system_backups)",
    }
}

/// Parameters for `bazarr_delete_system_backup`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct BackupFilenameParams {
    /// Bare backup file name, as listed by `bazarr_list_system_backups`.
    pub filename: String,
}

impl Run for DeleteSystemBackup {
    type Params = BackupFilenameParams;
    type Output = Receipt;

    async fn call(client: &BazarrClient, params: BackupFilenameParams) -> Result<Receipt> {
        client.backups().delete(&params.filename).await?;
        Ok(Receipt::new::<Self>(ReceiptIds::Backups(vec![
            params.filename,
        ])))
    }
}

/// Arguments of `system backups delete`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct DeleteBackupArgs {
    /// Bare backup file name, as shown by `bazarr system backups list`.
    filename: String,
}

#[cfg(feature = "cli")]
impl CliArgs<DeleteSystemBackup> for DeleteBackupArgs {
    fn params(self) -> Result<BackupFilenameParams> {
        Ok(BackupFilenameParams {
            filename: self.filename,
        })
    }
}

operation! {
    ListSystemAnnouncements {
        name: "bazarr_list_system_announcements",
        title: "List system announcements",
        about: "List the announcements Bazarr currently shows",
        policy: READ,
        queued: false,
        cli: [["system", "announcements", "list"] => NoArgs],
        mcp: "List the announcements Bazarr currently shows (text, link, dismissible, humanized timestamp, hash); disabled and dismissed ones are already left out",
    }
}

impl Run for ListSystemAnnouncements {
    type Params = NoArgs;
    type Output = Vec<AsSent<Announcement>>;

    async fn call(client: &BazarrClient, _: NoArgs) -> Result<Vec<AsSent<Announcement>>> {
        Ok(client.announcements().list().await?)
    }
}

operation! {
    DismissSystemAnnouncement {
        name: "bazarr_dismiss_system_announcement",
        title: "Dismiss system announcement",
        about: "Dismiss an announcement by hash",
        long_about: "Dismiss an announcement by hash.\n\nBazarr accepts an unknown hash too, and keeps showing announcements that are not dismissible.",
        policy: CLOSED_UPDATE,
        queued: false,
        cli: [["system", "announcements", "dismiss"] => DismissAnnouncementArgs],
        mcp: "Dismiss a Bazarr announcement by its hash (from bazarr_list_system_announcements). Bazarr also accepts an unknown hash, and announcements that are not dismissible keep appearing, so the receipt means only that Bazarr accepted the request.",
    }
}

/// Parameters for `bazarr_dismiss_system_announcement`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AnnouncementHashParams {
    /// Announcement `hash`, as listed by `bazarr_list_system_announcements`.
    pub hash: String,
}

impl Run for DismissSystemAnnouncement {
    type Params = AnnouncementHashParams;
    type Output = Receipt;

    async fn call(client: &BazarrClient, params: AnnouncementHashParams) -> Result<Receipt> {
        client.announcements().dismiss(&params.hash).await?;
        Ok(Receipt::new::<Self>(ReceiptIds::Announcements(vec![
            params.hash,
        ])))
    }
}

/// Arguments of `system announcements dismiss`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct DismissAnnouncementArgs {
    /// Announcement hash, as shown by `bazarr system announcements list`.
    hash: String,
}

#[cfg(feature = "cli")]
impl CliArgs<DismissSystemAnnouncement> for DismissAnnouncementArgs {
    fn params(self) -> Result<AnnouncementHashParams> {
        Ok(AnnouncementHashParams { hash: self.hash })
    }
}

operation! {
    TestSystemWebhook {
        name: "bazarr_test_system_webhook",
        title: "Test system webhook",
        about: "Test the external webhook saved in Bazarr's settings (e.g. Autopulse)",
        long_about: "Test the external webhook saved in Bazarr's settings (e.g. Autopulse).\n\nTakes no input: Bazarr always tests the saved webhook URL and credentials. Notification providers are not tested. Exits non-zero when the test fails.",
        policy: EXTERNAL_ACTION,
        queued: false,
        cli: [["system", "webhooks", "test"] => NoArgs],
        mcp: "Test the external webhook saved in Bazarr's settings (e.g. Autopulse). Takes no input and does not test notification providers. success=false with a message is a normal result, not a tool error.",
    }
}

impl Run for TestSystemWebhook {
    type Params = NoArgs;
    type Output = AsSent<WebhookTestResult>;

    async fn call(client: &BazarrClient, _: NoArgs) -> Result<AsSent<WebhookTestResult>> {
        Ok(client.webhooks().test().await?)
    }
}

operation! {
    BrowseSystemFilesystem {
        name: "bazarr_browse_system_filesystem",
        title: "Browse system filesystem",
        about: "List the directories under a path as Bazarr, Sonarr or Radarr sees it",
        long_about: "List the directories under a path as Bazarr, Sonarr or Radarr sees it.\n\nCompare the views for the same path to diagnose a path mapping. Only directories are listed. Bazarr returns an empty list on any error, so an empty result may be an error rather than an empty directory.",
        policy: SEARCH,
        queued: false,
        cli: [["system", "filesystem", "browse"] => BrowseFilesystemArgs],
        mcp: "List the directories under a path as Bazarr, Sonarr or Radarr sees it (name, path, children). Compare the three views of the same path to diagnose path mappings. Only directories are returned, never files; pass an entry's path back to go one level deeper. An empty result may mean an error (path missing or unreadable, Sonarr or Radarr unreachable or misconfigured), not an empty directory: Bazarr returns an empty list on any error.",
    }
}

/// Parameters for `bazarr_browse_system_filesystem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowseFilesystemParams {
    /// Whose view of the filesystem to list (`bazarr`/`sonarr`/`radarr`;
    /// default `bazarr`).
    pub source: FileBrowserSource,
    /// Directory to list, e.g. `/media/tv/`, as that source sees it (omit to
    /// list the root).
    pub path: Option<String>,
}

impl Run for BrowseSystemFilesystem {
    type Params = BrowseFilesystemParams;
    type Output = Vec<AsSent<DirectoryEntry>>;

    async fn call(
        client: &BazarrClient,
        params: BrowseFilesystemParams,
    ) -> Result<Vec<AsSent<DirectoryEntry>>> {
        let entries = client
            .filesystem()
            .browse(params.source, params.path.as_deref())
            .await?;
        Ok(entries)
    }
}

/// Arguments of `system filesystem browse`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct BrowseFilesystemArgs {
    /// Directory to list, e.g. `/media/tv/` (omit to list the root).
    path: Option<String>,
    /// Whose view of the filesystem to list.
    #[arg(long = "as", value_enum, default_value_t)]
    source: FileBrowserSource,
}

#[cfg(feature = "cli")]
impl CliArgs<BrowseSystemFilesystem> for BrowseFilesystemArgs {
    fn params(self) -> Result<BrowseFilesystemParams> {
        Ok(BrowseFilesystemParams {
            source: self.source,
            path: self.path,
        })
    }
}

operation! {
    ListLanguages {
        name: "bazarr_list_languages",
        title: "List languages",
        about: "List Bazarr's configured languages",
        policy: READ,
        queued: false,
        cli: [["languages", "list"] => ListLanguagesArgs],
        mcp: "List Bazarr's configured languages (name, code2, code3, enabled); with history=true, list the languages seen in subtitle history instead (enabled always false). Use it to find valid codes for other tools' `language` parameters.",
    }
}

/// Parameters for `bazarr_list_languages`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ListLanguagesParams {
    /// When true, list the languages seen in subtitle history instead of the
    /// configured table; each has `enabled = false` regardless of settings.
    pub history: bool,
}

impl Run for ListLanguages {
    type Params = ListLanguagesParams;
    type Output = Vec<AsSent<Language>>;

    async fn call(
        client: &BazarrClient,
        params: ListLanguagesParams,
    ) -> Result<Vec<AsSent<Language>>> {
        let languages = if params.history {
            client.languages().in_history().await?
        } else {
            client.languages().list().await?
        };
        Ok(languages)
    }
}

/// Arguments of `languages list`.
#[cfg(feature = "cli")]
#[derive(Debug, clap::Args)]
pub struct ListLanguagesArgs {
    /// List the languages seen in subtitle history instead of the
    /// configured table; `Enabled` is always false in this mode.
    #[arg(long)]
    history: bool,
}

#[cfg(feature = "cli")]
impl CliArgs<ListLanguages> for ListLanguagesArgs {
    fn params(self) -> Result<ListLanguagesParams> {
        Ok(ListLanguagesParams {
            history: self.history,
        })
    }
}

#[cfg(feature = "mcp")]
pub use tool::{
    AnnouncementView, BackupView, BrowseFilesystemToolArgs, JobView, LanguageView,
    ListJobsToolArgs, ListLanguagesToolArgs, LogView, ReleaseView, TaskView,
};

/// The list tools' arguments and the compact views of their records.
#[cfg(feature = "mcp")]
mod tool {
    use bazarr_core::models::{
        Announcement, AsSent, Backup, FileBrowserSource, JobId, JobStatus, Language, Page,
        SystemJob, SystemLogEntry, SystemRelease, SystemTask,
    };
    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};

    use super::{
        BrowseFilesystemParams, BrowseSystemFilesystem, ListJobsParams, ListLanguages,
        ListLanguagesParams, ListLogsParams, ListSystemAnnouncements, ListSystemBackups,
        ListSystemHealthIssues, ListSystemJobs, ListSystemLogs, ListSystemReleases,
        ListSystemTasks,
    };
    use crate::macros::sliced;
    use crate::mcp::{
        Compact, Items, ListArgs, McpOperation, PageNumber, PageSize, Record, Window,
    };
    use crate::{NoArgs, Result};

    sliced!(whole ListSystemHealthIssues, NoArgs {});
    sliced!(compact ListSystemReleases, NoArgs {});
    sliced!(compact ListSystemTasks, NoArgs {});
    sliced!(compact ListSystemBackups, NoArgs {});
    sliced!(compact ListSystemAnnouncements, NoArgs {});

    /// A release without its notes.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
    pub struct ReleaseView {
        /// Release name.
        pub name: Option<String>,
        /// Release date.
        pub date: Option<String>,
        /// Whether it is a pre-release.
        pub prerelease: Option<bool>,
        /// Whether it is the running version.
        pub current: Option<bool>,
    }

    impl Compact for SystemRelease {
        type View = ReleaseView;

        fn compact(self) -> ReleaseView {
            ReleaseView {
                name: self.name,
                date: self.date,
                prerelease: self.prerelease,
                current: self.current,
            }
        }
    }

    /// A scheduled task: what to pass to `bazarr_run_system_task`, and
    /// whether it is running.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
    pub struct TaskView {
        /// Task id.
        pub job_id: String,
        /// Task name.
        pub name: Option<String>,
        /// Whether the task is running now.
        pub job_running: Option<bool>,
        /// When the task next runs, humanized.
        pub next_run_in: Option<String>,
    }

    impl Compact for SystemTask {
        type View = TaskView;

        fn compact(self) -> TaskView {
            TaskView {
                job_id: self.job_id,
                name: self.name,
                job_running: self.job_running,
                next_run_in: self.next_run_in,
            }
        }
    }

    impl McpOperation for ListSystemLogs {
        type Args = ListArgs;
        type Shape = ListArgs;
        type Result = Items<Record<AsSent<SystemLogEntry>>>;

        fn params(args: ListArgs) -> Result<(ListLogsParams, ListArgs)> {
            let params = ListLogsParams {
                paging: args.window().paging(),
            };
            Ok((params, args))
        }

        fn result(page: Page<AsSent<SystemLogEntry>>, args: ListArgs) -> Self::Result {
            args.window().page(page).records(args.verbose)
        }
    }

    /// A log line without its exception trace.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
    pub struct LogView {
        /// When the line was logged.
        pub timestamp: Option<String>,
        /// Log level.
        #[serde(rename = "type")]
        pub kind: Option<String>,
        /// Log message.
        pub message: Option<String>,
    }

    impl Compact for SystemLogEntry {
        type View = LogView;

        fn compact(self) -> LogView {
            LogView {
                timestamp: self.timestamp,
                kind: self.kind,
                message: self.message,
            }
        }
    }

    /// A backup archive: the filename the backup tools take, and its date
    /// and size.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
    pub struct BackupView {
        /// Bare file name.
        pub filename: Option<String>,
        /// Humanized creation date.
        pub date: Option<String>,
        /// Humanized size.
        pub size: Option<String>,
    }

    impl Compact for Backup {
        type View = BackupView;

        fn compact(self) -> BackupView {
            BackupView {
                filename: self.filename,
                date: self.date,
                size: self.size,
            }
        }
    }

    /// An announcement: its text and the hash that dismisses it.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
    pub struct AnnouncementView {
        /// Announcement hash.
        pub hash: Option<String>,
        /// Announcement text.
        pub text: Option<String>,
        /// Whether it can be dismissed.
        pub dismissible: Option<bool>,
        /// Humanized timestamp.
        pub timestamp: Option<String>,
    }

    impl Compact for Announcement {
        type View = AnnouncementView;

        fn compact(self) -> AnnouncementView {
            AnnouncementView {
                hash: self.hash,
                text: self.text,
                dismissible: self.dismissible,
                timestamp: self.timestamp,
            }
        }
    }

    /// Arguments of `bazarr_list_system_jobs`.
    #[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct ListJobsToolArgs {
        /// Filter to one job id.
        #[serde(default)]
        pub id: Option<JobId>,
        /// Filter by status (`pending`, `running`, `failed`, `completed`).
        #[serde(default)]
        pub status: Option<JobStatus>,
        /// One-based page number (default 1).
        #[serde(default)]
        pub page: Option<PageNumber>,
        /// Records per page, 1 to 100 (default 25).
        #[serde(default)]
        pub page_size: Option<PageSize>,
        /// Return full records instead of compact views.
        #[serde(default)]
        pub verbose: bool,
    }

    impl McpOperation for ListSystemJobs {
        type Args = ListJobsToolArgs;
        type Shape = (Window, bool);
        type Result = Items<Record<AsSent<SystemJob>>>;

        fn params(args: ListJobsToolArgs) -> Result<(ListJobsParams, (Window, bool))> {
            let window = Window::new(args.page, args.page_size);
            let params = ListJobsParams {
                id: args.id,
                status: args.status,
            };
            Ok((params, (window, args.verbose)))
        }

        fn result(jobs: Vec<AsSent<SystemJob>>, (window, verbose): (Window, bool)) -> Self::Result {
            window.slice(jobs).records(verbose)
        }
    }

    /// A job's id, name, status and progress.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
    pub struct JobView {
        /// Job id.
        pub job_id: JobId,
        /// Job name.
        pub job_name: Option<String>,
        /// Job status.
        pub status: Option<JobStatus>,
        /// Progress so far.
        pub progress_value: Option<i32>,
        /// Progress at completion.
        pub progress_max: Option<i32>,
    }

    impl Compact for SystemJob {
        type View = JobView;

        fn compact(self) -> JobView {
            JobView {
                job_id: self.job_id,
                job_name: self.job_name,
                status: self.status,
                progress_value: self.progress_value,
                progress_max: self.progress_max,
            }
        }
    }

    /// Arguments of `bazarr_browse_system_filesystem`.
    #[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct BrowseFilesystemToolArgs {
        /// Whose view of the filesystem to list (`bazarr`/`sonarr`/`radarr`;
        /// default `bazarr`).
        #[serde(default)]
        pub source: FileBrowserSource,
        /// Directory to list, e.g. `/media/tv/`, as that source sees it (omit
        /// to list the root).
        #[serde(default)]
        pub path: Option<String>,
        /// One-based page number (default 1).
        #[serde(default)]
        pub page: Option<PageNumber>,
        /// Records per page, 1 to 100 (default 25).
        #[serde(default)]
        pub page_size: Option<PageSize>,
    }

    impl McpOperation for BrowseSystemFilesystem {
        type Args = BrowseFilesystemToolArgs;
        type Shape = Window;
        type Result = Items<AsSent<bazarr_core::models::DirectoryEntry>>;

        fn params(args: BrowseFilesystemToolArgs) -> Result<(BrowseFilesystemParams, Window)> {
            let window = Window::new(args.page, args.page_size);
            let params = BrowseFilesystemParams {
                source: args.source,
                path: args.path,
            };
            Ok((params, window))
        }

        fn result(
            entries: Vec<AsSent<bazarr_core::models::DirectoryEntry>>,
            window: Window,
        ) -> Self::Result {
            window.slice(entries)
        }
    }

    /// Arguments of `bazarr_list_languages`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    pub struct ListLanguagesToolArgs {
        /// When true, list the languages seen in subtitle history instead of
        /// the configured table; each has `enabled = false` regardless of
        /// settings.
        #[serde(default)]
        pub history: bool,
        /// One-based page number (default 1).
        #[serde(default)]
        pub page: Option<PageNumber>,
        /// Records per page, 1 to 100 (default 25).
        #[serde(default)]
        pub page_size: Option<PageSize>,
        /// Return full records instead of compact views.
        #[serde(default)]
        pub verbose: bool,
    }

    impl McpOperation for ListLanguages {
        type Args = ListLanguagesToolArgs;
        type Shape = (Window, bool);
        type Result = Items<Record<AsSent<Language>>>;

        fn params(args: ListLanguagesToolArgs) -> Result<(ListLanguagesParams, (Window, bool))> {
            let window = Window::new(args.page, args.page_size);
            let params = ListLanguagesParams {
                history: args.history,
            };
            Ok((params, (window, args.verbose)))
        }

        fn result(
            languages: Vec<AsSent<Language>>,
            (window, verbose): (Window, bool),
        ) -> Self::Result {
            window.slice(languages).records(verbose)
        }
    }

    /// A language's name, code and whether it is enabled.
    #[serde_with::skip_serializing_none]
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
    pub struct LanguageView {
        /// Language name.
        pub name: Option<String>,
        /// Two-letter code, the one other tools' `language` takes.
        pub code2: Option<String>,
        /// Whether the language is enabled.
        pub enabled: Option<bool>,
    }

    impl Compact for Language {
        type View = LanguageView;

        fn compact(self) -> LanguageView {
            LanguageView {
                name: self.name,
                code2: self.code2,
                enabled: self.enabled,
            }
        }
    }
}
