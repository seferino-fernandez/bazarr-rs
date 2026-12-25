//! Body tests for the system tools: status, health, ping, releases, badges,
//! tasks, logs, the job queue, backups, announcements, the webhook test and
//! the filesystem browsers.

use bazarr_core::testing::{Canned, fixtures};
use serde_json::json;

use bazarr_core::testing::request_of;
use bazarr_core::{
    Method, models::FileBrowserSource, models::JobAction, models::JobId, models::JobQueue,
    models::JobStatus,
};

use super::Coverage;
use crate::test_support::{ToolHarness, fixture_json};

pub(super) const COVERAGE: Coverage = &[
    (
        "bazarr_get_system_status",
        get_system_status_unwraps_the_envelope,
    ),
    (
        "bazarr_list_system_health_issues",
        list_system_health_issues_wraps_the_issues,
    ),
    (
        "bazarr_get_system_ping",
        get_system_ping_relays_the_bare_status,
    ),
    (
        "bazarr_list_system_releases",
        list_system_releases_wraps_the_releases,
    ),
    (
        "bazarr_get_system_badges",
        get_system_badges_relays_the_counts,
    ),
    (
        "bazarr_list_system_tasks",
        list_system_tasks_wraps_the_tasks,
    ),
    ("bazarr_run_system_task", run_system_task_passes_the_taskid),
    (
        "bazarr_list_system_logs",
        list_system_logs_wraps_the_entries,
    ),
    (
        "bazarr_list_system_logs",
        list_system_logs_pages_the_lines_in_the_adapter,
    ),
    (
        "bazarr_list_system_logs",
        list_system_logs_decodes_only_the_page_asked_for,
    ),
    (
        "bazarr_list_system_logs",
        list_system_logs_caps_an_oversized_upstream_error,
    ),
    (
        "bazarr_clear_system_logs",
        clear_system_logs_calls_the_core_clear,
    ),
    ("bazarr_list_system_jobs", list_system_jobs_without_filters),
    ("bazarr_list_system_jobs", list_system_jobs_with_filters),
    ("bazarr_control_system_job", control_system_job_force_start),
    ("bazarr_control_system_job", control_system_job_move_top),
    ("bazarr_control_system_job", control_system_job_move_bottom),
    (
        "bazarr_empty_system_job_queue",
        empty_system_job_queue_pending,
    ),
    (
        "bazarr_empty_system_job_queue",
        empty_system_job_queue_failed,
    ),
    (
        "bazarr_empty_system_job_queue",
        empty_system_job_queue_completed,
    ),
    ("bazarr_delete_system_job", delete_system_job_sends_the_id),
    (
        "bazarr_list_system_backups",
        list_system_backups_wraps_the_backups,
    ),
    (
        "bazarr_create_system_backup",
        create_system_backup_says_queued,
    ),
    (
        "bazarr_delete_system_backup",
        delete_system_backup_sends_the_filename,
    ),
    (
        "bazarr_delete_system_backup",
        delete_system_backup_explains_a_400,
    ),
    (
        "bazarr_list_system_announcements",
        list_system_announcements_wraps_the_announcements,
    ),
    (
        "bazarr_dismiss_system_announcement",
        dismiss_system_announcement_sends_the_hash,
    ),
    (
        "bazarr_test_system_webhook",
        system_webhook_returns_a_failed_test_as_a_result,
    ),
    (
        "bazarr_browse_system_filesystem",
        browse_system_filesystem_defaults_to_the_bazarr_root,
    ),
    (
        "bazarr_browse_system_filesystem",
        browse_system_filesystem_sends_the_source_and_path,
    ),
];

#[tokio::test]
async fn get_system_status_unwraps_the_envelope() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/system/status", fixtures::SYSTEM_STATUS);

    let result = harness.call("bazarr_get_system_status", json!({})).await;

    harness.expect_request(request_of(async |c| c.system().status().await).await);
    let status = result.structured();
    assert_eq!(status["bazarr_version"], "v1.6.0");
    assert_eq!(status["python_version"], "3.11.0");
    assert_eq!(status["cpu_cores"], 4);
    assert_eq!(status["start_time"], 1_620_000_000.123);
}

#[tokio::test]
async fn list_system_health_issues_wraps_the_issues() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/system/health", fixtures::SYSTEM_HEALTH);

    let result = harness
        .call("bazarr_list_system_health_issues", json!({}))
        .await;

    harness.expect_request(request_of(async |c| c.system().health().await).await);
    assert_eq!(
        result.structured(),
        &json!({
            "items": [{"object": "/tv/Show", "issue": "Sonarr root folder not accessible"}],
            "count": 1,
            "page": 1,
            "page_size": 25,
            "total_records": 1
        })
    );
}

#[tokio::test]
async fn get_system_ping_relays_the_bare_status() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/system/ping", fixtures::SYSTEM_PING);

    let result = harness.call("bazarr_get_system_ping", json!({})).await;

    harness.expect_request(request_of(async |c| c.system().ping().await).await);
    assert_eq!(result.structured(), &json!({"status": "OK"}));
}

#[tokio::test]
async fn list_system_releases_wraps_the_releases() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/system/releases",
        fixtures::SYSTEM_RELEASES,
    );

    let result = harness.call("bazarr_list_system_releases", json!({})).await;

    harness.expect_request(request_of(async |c| c.system().releases().await).await);
    let releases = result.structured();
    assert_eq!(releases["count"], 1);
    assert_eq!(releases["items"][0]["name"], "v1.6.0");
    assert_eq!(releases["items"][0]["current"], true);
    assert_eq!(releases["items"][0].get("body"), None, "compact by default");
}

#[tokio::test]
async fn get_system_badges_relays_the_counts() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/badges", fixtures::BADGES);

    let result = harness.call("bazarr_get_system_badges", json!({})).await;

    harness.expect_request(request_of(async |c| c.system().badges().await).await);
    let badges = result.structured();
    assert_eq!(badges["episodes"], 3);
    assert_eq!(badges["status"], 2);
    assert_eq!(badges["sonarr_signalr"], "LIVE");
    assert_eq!(badges["radarr_signalr"], "DOWN");
}

#[tokio::test]
async fn list_system_tasks_wraps_the_tasks() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/system/tasks", fixtures::SYSTEM_TASKS);

    let result = harness.call("bazarr_list_system_tasks", json!({})).await;

    harness.expect_request(request_of(async |c| c.tasks().list().await).await);
    let tasks = result.structured();
    assert_eq!(tasks["count"], 1);
    assert_eq!(tasks["items"][0]["job_id"], "update_series");
    assert_eq!(tasks["items"][0]["job_running"], false);
    assert_eq!(tasks["items"][0]["next_run_in"], "in 42 minutes");
}

#[tokio::test]
async fn run_system_task_passes_the_taskid() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/system/tasks");

    let result = harness
        .call("bazarr_run_system_task", json!({"taskid": "update_series"}))
        .await;

    harness.expect_request(request_of(async |c| c.tasks().run("update_series").await).await);
    result.assert_receipt(&json!({"operation": "run_system_task", "taskIds": ["update_series"], "count": 1, "queued": true}));
}

#[tokio::test]
async fn list_system_logs_wraps_the_entries() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/system/logs", fixtures::SYSTEM_LOGS);

    let result = harness
        .call("bazarr_list_system_logs", json!({"verbose": true}))
        .await;

    harness.expect_request(request_of(async |c| c.logs().list().await).await);
    let logs = result.structured();
    assert_eq!(logs["count"], 2);
    assert_eq!(logs["items"][0]["type"], "INFO");
    assert_eq!(logs["items"][0]["exception"], json!(null));
    assert_eq!(logs["items"][1]["exception"], "Traceback...\n  line 1");
}

#[tokio::test]
async fn list_system_logs_pages_the_lines_in_the_adapter() {
    let harness = ToolHarness::start();
    let lines: Vec<_> = (1..=60)
        .map(|n| {
            json!({
                "timestamp": "2026-10-19 10:00:00",
                "type": "ERROR",
                "message": format!("line {n}"),
                "exception": "Traceback"
            })
        })
        .collect();
    harness.respond_json(Method::GET, "/api/system/logs", &json!({ "data": lines }));

    let result = harness
        .call(
            "bazarr_list_system_logs",
            json!({"page": 3, "page_size": 25}),
        )
        .await;

    harness.expect_request(request_of(async |c| c.logs().list().await).await);
    let logs = result.structured();
    assert_eq!(logs["count"], 10);
    assert_eq!(logs["page"], 3);
    assert_eq!(logs["page_size"], 25);
    assert_eq!(logs["total_records"], 60);
    assert_eq!(logs["items"].as_array().map(Vec::len), Some(10));
    assert_eq!(logs["items"][0]["message"], "line 51");
    assert_eq!(logs["items"][9]["message"], "line 60");
    assert_eq!(
        logs["items"][0].get("exception"),
        None,
        "compact by default"
    );
}

/// Lines outside the page are counted but not decoded, so one that is not a
/// log entry fails only the page that holds it.
#[tokio::test]
async fn list_system_logs_decodes_only_the_page_asked_for() {
    let harness = ToolHarness::start();
    harness.respond_json(
        Method::GET,
        "/api/system/logs",
        &json!({"data": [{"message": "a"}, {"message": "b"}, "not an entry"]}),
    );

    let result = harness
        .call("bazarr_list_system_logs", json!({"page_size": 2}))
        .await;
    let logs = result.structured();
    assert_eq!(logs["items"], json!([{"message": "a"}, {"message": "b"}]));
    assert_eq!(logs["total_records"], 3);

    let failed = harness
        .call(
            "bazarr_list_system_logs",
            json!({"page": 2, "page_size": 2}),
        )
        .await;
    assert!(
        failed.error_text().contains("decode"),
        "{}",
        failed.error_text()
    );
}

/// An upstream error body past the response budget arrives as Bazarr's text
/// cut to 1024 bytes, still flagged as the failure it was.
#[tokio::test]
async fn list_system_logs_caps_an_oversized_upstream_error() {
    const BUDGET: usize = 1024 * 1024;
    let harness = ToolHarness::start();
    harness.respond(
        Method::GET,
        "/api/system/logs",
        Canned::status(500.try_into().unwrap(), "x".repeat(BUDGET + 1)),
    );

    let result = harness.call("bazarr_list_system_logs", json!({})).await;

    harness.expect_request(request_of(async |c| c.logs().list().await).await);
    let text = result.error_text();
    let message = text
        .strip_prefix("Bazarr rejected the request (HTTP 500): ")
        .expect("an API error message");
    assert_eq!(message, format!("{}…", "x".repeat(1024)));
}

#[tokio::test]
async fn clear_system_logs_calls_the_core_clear() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::DELETE, "/api/system/logs");

    let result = harness.call("bazarr_clear_system_logs", json!({})).await;

    harness.expect_request(request_of(async |c| c.logs().clear().await).await);
    result.assert_receipt(&json!({"operation": "clear_system_logs", "count": 0, "queued": false}));
}

#[tokio::test]
async fn list_system_jobs_without_filters() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/system/jobs", fixtures::SYSTEM_JOBS);

    let result = harness
        .call("bazarr_list_system_jobs", json!({"verbose": true}))
        .await;

    harness.expect_request(request_of(async |c| c.jobs().list(None, None).await).await);
    let jobs = result.structured();
    assert_eq!(jobs["count"], 1);
    assert_eq!(
        jobs["items"][0],
        fixture_json(fixtures::SYSTEM_JOBS)["data"][0]
    );
}

#[tokio::test]
async fn list_system_jobs_with_filters() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/system/jobs", fixtures::SYSTEM_JOBS);

    let result = harness
        .call(
            "bazarr_list_system_jobs",
            json!({"id": 5, "status": "running"}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.jobs()
                .list(Some(JobId::new(5).unwrap()), Some(JobStatus::Running))
                .await
        })
        .await,
    );
    assert_eq!(result.structured()["items"][0]["job_id"], 5);
}

/// Calls `bazarr_control_system_job` on job 5 with the literal MCP `input`,
/// checks the typed core `action`, and verifies the receipt.
async fn control_job(input: &str, action: JobAction) {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/system/jobs");

    let result = harness
        .call(
            "bazarr_control_system_job",
            json!({"id": 5, "action": input}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| c.jobs().control(JobId::new(5).unwrap(), action).await).await,
    );
    result.assert_receipt(
        &json!({"operation": "control_system_job", "jobIds": [5], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn control_system_job_force_start() {
    control_job("force_start", JobAction::ForceStart).await;
}

#[tokio::test]
async fn control_system_job_move_top() {
    control_job("move_top", JobAction::MoveTop).await;
}

#[tokio::test]
async fn control_system_job_move_bottom() {
    control_job("move_bottom", JobAction::MoveBottom).await;
}

/// Calls `bazarr_empty_system_job_queue` and checks the typed queue.
async fn empty_queue(input: &str, queue: JobQueue) {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/system/jobs");

    let result = harness
        .call(
            "bazarr_empty_system_job_queue",
            json!({"queue_name": input}),
        )
        .await;

    harness.expect_request(request_of(async |c| c.jobs().empty(queue).await).await);
    result.assert_receipt(&json!({
        "operation": "empty_system_job_queue",
        "queueNames": [input],
        "count": 1,
        "queued": false,
    }));
}

#[tokio::test]
async fn empty_system_job_queue_pending() {
    empty_queue("pending", JobQueue::Pending).await;
}

#[tokio::test]
async fn empty_system_job_queue_failed() {
    empty_queue("failed", JobQueue::Failed).await;
}

#[tokio::test]
async fn empty_system_job_queue_completed() {
    empty_queue("completed", JobQueue::Completed).await;
}

#[tokio::test]
async fn delete_system_job_sends_the_id() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::DELETE, "/api/system/jobs");

    let result = harness
        .call("bazarr_delete_system_job", json!({"id": 5}))
        .await;

    harness
        .expect_request(request_of(async |c| c.jobs().delete(JobId::new(5).unwrap()).await).await);
    result.assert_receipt(
        &json!({"operation": "delete_system_job", "jobIds": [5], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn list_system_backups_wraps_the_backups() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/system/backups", fixtures::SYSTEM_BACKUPS);

    let result = harness
        .call("bazarr_list_system_backups", json!({"verbose": true}))
        .await;

    harness.expect_request(request_of(async |c| c.backups().list().await).await);
    let backups = result.structured();
    assert_eq!(
        backups["items"],
        fixture_json(fixtures::SYSTEM_BACKUPS)["data"]
    );
}

#[tokio::test]
async fn create_system_backup_says_queued() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/system/backups");

    let result = harness.call("bazarr_create_system_backup", json!({})).await;

    harness.expect_request(request_of(async |c| c.backups().create().await).await);
    result
        .assert_receipt(&json!({"operation": "create_system_backup", "count": 0, "queued": true}));
}

#[tokio::test]
async fn delete_system_backup_sends_the_filename() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::DELETE, "/api/system/backups");

    let result = harness
        .call(
            "bazarr_delete_system_backup",
            json!({"filename": "bazarr_backup_v1.6.2.2026.10.20.zip"}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.backups()
                .delete("bazarr_backup_v1.6.2.2026.10.20.zip")
                .await
        })
        .await,
    );
    result.assert_receipt(&json!({"operation": "delete_system_backup", "backupNames": ["bazarr_backup_v1.6.2.2026.10.20.zip"], "count": 1, "queued": false}));
}

#[tokio::test]
async fn delete_system_backup_explains_a_400() {
    let harness = ToolHarness::start();
    harness.respond(
        Method::DELETE,
        "/api/system/backups",
        Canned::status(400.try_into().unwrap(), "Filename not provided"),
    );

    let result = harness
        .call(
            "bazarr_delete_system_backup",
            json!({"filename": "bazarr_backup_v1.6.2.missing.zip"}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| c.backups().delete("bazarr_backup_v1.6.2.missing.zip").await).await,
    );
    assert_eq!(
        result.error_text(),
        "Bazarr rejected the request (HTTP 400): Filename not provided; backup \
         bazarr_backup_v1.6.2.missing.zip does not exist or Bazarr could not delete it; use a \
         filename from bazarr_list_system_backups"
    );
}

#[tokio::test]
async fn delete_system_backup_passes_a_500_through() {
    let harness = ToolHarness::start();
    harness.respond(
        Method::DELETE,
        "/api/system/backups",
        Canned::status(500.try_into().unwrap(), "Internal Server Error"),
    );

    let result = harness
        .call(
            "bazarr_delete_system_backup",
            json!({"filename": "bazarr_backup_v1.6.2.missing.zip"}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| c.backups().delete("bazarr_backup_v1.6.2.missing.zip").await).await,
    );
    let error = result.error_text();
    assert_eq!(
        error,
        "Bazarr rejected the request (HTTP 500): Internal Server Error"
    );
}

#[tokio::test]
async fn list_system_announcements_wraps_the_announcements() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/system/announcements",
        fixtures::SYSTEM_ANNOUNCEMENTS,
    );

    let result = harness
        .call("bazarr_list_system_announcements", json!({"verbose": true}))
        .await;

    harness.expect_request(request_of(async |c| c.announcements().list().await).await);
    let announcements = result.structured();
    assert_eq!(announcements["count"], 2);
    assert_eq!(announcements["items"][0]["text"], "Bazarr v1.6.2 is out.");
    assert_eq!(announcements["items"][1]["dismissible"], false);
}

#[tokio::test]
async fn dismiss_system_announcement_sends_the_hash() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/system/announcements");

    let result = harness
        .call(
            "bazarr_dismiss_system_announcement",
            json!({"hash": "79fa36b4da826cdfa5c6ac4645d7f30bee2a421202212f6386b2262b75ee843f"}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.announcements()
                .dismiss("79fa36b4da826cdfa5c6ac4645d7f30bee2a421202212f6386b2262b75ee843f")
                .await
        })
        .await,
    );
    result.assert_receipt(&json!({"operation": "dismiss_system_announcement", "announcementHashes": ["79fa36b4da826cdfa5c6ac4645d7f30bee2a421202212f6386b2262b75ee843f"], "count": 1, "queued": false}));
}

#[tokio::test]
async fn system_webhook_returns_a_failed_test_as_a_result() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::POST,
        "/api/system/webhooks/test",
        fixtures::WEBHOOK_TEST_FAILED,
    );

    let result = harness.call("bazarr_test_system_webhook", json!({})).await;

    harness.expect_request(request_of(async |c| c.webhooks().test().await).await);
    assert_eq!(
        result.structured(),
        &fixture_json(fixtures::WEBHOOK_TEST_FAILED)["data"]
    );
}

#[tokio::test]
async fn browse_system_filesystem_defaults_to_the_bazarr_root() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/files", fixtures::DIRECTORY_ENTRIES);

    let result = harness
        .call("bazarr_browse_system_filesystem", json!({}))
        .await;

    harness.expect_request(
        request_of(async |c| c.filesystem().browse(FileBrowserSource::Bazarr, None).await).await,
    );
    assert_eq!(
        result.structured(),
        &json!({
            "items": fixture_json(fixtures::DIRECTORY_ENTRIES),
            "count": 2,
            "page": 1,
            "page_size": 25,
            "total_records": 2
        })
    );
}

#[tokio::test]
async fn browse_system_filesystem_sends_the_source_and_path() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/files/radarr",
        fixtures::DIRECTORY_ENTRIES,
    );

    let result = harness
        .call(
            "bazarr_browse_system_filesystem",
            json!({"source": "radarr", "path": "/movies/"}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.filesystem()
                .browse(FileBrowserSource::Radarr, Some("/movies/"))
                .await
        })
        .await,
    );
    let entries = result.structured();
    assert_eq!(entries["count"], 2);
    assert_eq!(entries["items"][0]["name"], "movies");
    assert_eq!(entries["items"][0]["path"], "/media/movies/");
    assert_eq!(entries["items"][0]["children"], true);
}
