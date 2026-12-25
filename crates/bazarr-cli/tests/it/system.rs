//! `bazarr status` and `bazarr system ...` against an in-memory Bazarr: the
//! request each command sends and what it prints.

use bazarr_core::Method;
use bazarr_core::testing::{Canned, fixtures, request_of};
use bazarr_core::{
    models::FileBrowserSource, models::JobAction, models::JobId, models::JobQueue,
    models::JobStatus,
};

use crate::common::{MemoryBazarr, assert_write, cells, fixture_json, spawn, with_started_masked};
use serde_json::json;

const STATUS_CARD: &str = "\
Bazarr   v1.6.0
  Runtime    Python 3.11.0
  OS         Linux-6.0
  Database   SQLite 3.40.0
  Package    v1.6.0
  CPU cores  4
Integrations
  Sonarr  4.0.0
  Radarr  5.0.0
Paths
  Config  /config
  App     /app/bazarr
Build
  Migration  abc123
  Started    2021-05-03 00:00
  Timezone   UTC
";

/// Runs `args` against a Bazarr answering the status fixture and asserts
/// the detail card it prints.
async fn assert_status_card(args: &[&str]) {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/status",
        Canned::ok(fixtures::SYSTEM_STATUS),
    );
    let run = bazarr.run("table", args).await;
    assert_eq!(
        with_started_masked(run.success()),
        STATUS_CARD.replace("2021-05-03 00:00", "<local time>")
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().status().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn status_prints_detail_card() {
    assert_status_card(&["status"]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn status_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/status",
        Canned::ok(fixtures::SYSTEM_STATUS),
    );
    let parsed = bazarr.run("json", &["status"]).await.json();
    assert_eq!(parsed, fixture_json(fixtures::SYSTEM_STATUS)["data"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().status().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_status_prints_detail_card() {
    assert_status_card(&["system", "status"]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn system_status_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/status",
        Canned::ok(fixtures::SYSTEM_STATUS),
    );
    let parsed = bazarr.run("json", &["system", "status"]).await.json();
    assert_eq!(parsed, fixture_json(fixtures::SYSTEM_STATUS)["data"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().status().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_status_prints_csv() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/status",
        Canned::ok(fixtures::SYSTEM_STATUS),
    );
    let run = bazarr.run("csv", &["system", "status"]).await;
    assert_eq!(
        run.success(),
        "Bazarr version,Package version,Sonarr version,Radarr version,Operating system,\
         Python version,Database engine,Database migration,Bazarr directory,\
         Config directory,Start time,Timezone,CPU cores\n\
         v1.6.0,v1.6.0,4.0.0,5.0.0,Linux-6.0,3.11.0,SQLite 3.40.0,abc123,/app/bazarr,\
         /config,1620000000.123,UTC,4\n"
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().status().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn status_surfaces_plain_text_upstream_error() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/status",
        Canned::status(500.try_into().unwrap(), "database is locked"),
    );
    let run = bazarr.run("table", &["status"]).await;
    assert_eq!(
        run.failure(),
        "bazarr: Bazarr rejected the request (HTTP 500): database is locked\n"
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().status().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_health_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/health",
        Canned::ok(fixtures::SYSTEM_HEALTH),
    );
    let table = bazarr.run("table", &["system", "health"]).await.table();
    assert_eq!(
        table,
        [
            cells(&["Object", "Issue"]),
            cells(&["/tv/Show", "Sonarr root folder not accessible"])
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().health().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_health_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/health",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["system", "health"])
        .await
        .assert_line("No health issues.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().health().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_health_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/health",
        Canned::ok(fixtures::SYSTEM_HEALTH),
    );
    let parsed = bazarr.run("json", &["system", "health"]).await.json();
    assert_eq!(parsed, fixture_json(fixtures::SYSTEM_HEALTH)["data"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().health().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_ping_prints_status() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/ping",
        Canned::ok(fixtures::SYSTEM_PING),
    );
    bazarr
        .run("table", &["system", "ping"])
        .await
        .assert_line("OK");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().ping().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_ping_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/ping",
        Canned::ok(fixtures::SYSTEM_PING),
    );
    let parsed = bazarr.run("json", &["system", "ping"]).await.json();
    assert_eq!(parsed, fixture_json(fixtures::SYSTEM_PING));
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().ping().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_releases_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/releases",
        Canned::ok(fixtures::SYSTEM_RELEASES),
    );
    let table = bazarr.run("table", &["system", "releases"]).await.table();
    assert_eq!(
        table,
        [
            cells(&["Name", "Date", "Pre-release", "Current"]),
            cells(&["v1.6.0", "2026-01-15", "No", "Yes"]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().releases().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_releases_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/releases",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["system", "releases"])
        .await
        .assert_line("No releases.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().releases().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_releases_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/releases",
        Canned::ok(fixtures::SYSTEM_RELEASES),
    );
    let parsed = bazarr.run("json", &["system", "releases"]).await.json();
    assert_eq!(parsed, fixture_json(fixtures::SYSTEM_RELEASES)["data"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().releases().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_badges_prints_detail_card() {
    let bazarr =
        MemoryBazarr::with_response(Method::GET, "/api/badges", Canned::ok(fixtures::BADGES));
    let run = bazarr.run("table", &["system", "badges"]).await;
    assert_eq!(
        run.success(),
        "\
Badges
  Wanted episodes      3
  Wanted movies        1
  Throttled providers  0
  Health issues        2
  Announcements        0
SignalR
  Sonarr  Live
  Radarr  Down
"
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().badges().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_badges_prints_json() {
    let bazarr =
        MemoryBazarr::with_response(Method::GET, "/api/badges", Canned::ok(fixtures::BADGES));
    let parsed = bazarr.run("json", &["system", "badges"]).await.json();
    assert_eq!(parsed, fixture_json(fixtures::BADGES));
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().badges().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_tasks_list_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/tasks",
        Canned::ok(fixtures::SYSTEM_TASKS),
    );
    let table = bazarr
        .run("table", &["system", "tasks", "list"])
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&["Task Id", "Name", "Interval", "Next Run", "Running"]),
            cells(&[
                "update_series",
                "Update Series list from Sonarr",
                "every 1 hour",
                "17:00",
                "No",
            ]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.tasks().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_tasks_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/tasks",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["system", "tasks", "list"])
        .await
        .assert_line("No tasks.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.tasks().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_tasks_list_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/tasks",
        Canned::ok(fixtures::SYSTEM_TASKS),
    );
    let parsed = bazarr
        .run("json", &["system", "tasks", "list"])
        .await
        .json();
    assert_eq!(parsed, fixture_json(fixtures::SYSTEM_TASKS)["data"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.tasks().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_tasks_run_posts_taskid() {
    let expected = request_of(async |c| c.tasks().run("update_series").await).await;
    assert_write(
        expected,
        &["system", "tasks", "run", "update_series"],
        &json!({"operation": "run_system_task", "taskIds": ["update_series"], "count": 1, "queued": true}), "Queued run_system_task for task update_series",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn system_logs_list_prints_table_without_exception() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/logs",
        Canned::ok(fixtures::SYSTEM_LOGS),
    );
    let run = bazarr.run("table", &["system", "logs", "list"]).await;
    assert_eq!(
        run.table(),
        [
            cells(&["Timestamp", "Type", "Message"]),
            cells(&["2026-07-12 10:00:00", "INFO", "Started"]),
            cells(&["2026-07-12 10:01:00", "ERROR", "Boom"]),
        ]
    );
    assert!(!run.stdout.contains("Traceback"), "{}", run.stdout);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.logs().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_logs_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/logs",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["system", "logs", "list"])
        .await
        .assert_line("No log entries.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.logs().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_logs_list_prints_json_with_exception() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/logs",
        Canned::ok(fixtures::SYSTEM_LOGS),
    );
    let parsed = bazarr.run("json", &["system", "logs", "list"]).await.json();
    assert_eq!(parsed, fixture_json(fixtures::SYSTEM_LOGS)["data"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.logs().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_logs_clear_deletes_logs() {
    let expected = request_of(async |c| c.logs().clear().await).await;
    assert_write(
        expected,
        &["system", "logs", "clear", "--yes"],
        &json!({"operation": "clear_system_logs", "count": 0, "queued": false}),
        "Done clear_system_logs",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn system_jobs_list_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/jobs",
        Canned::ok(fixtures::SYSTEM_JOBS),
    );
    let table = bazarr
        .run("table", &["system", "jobs", "list"])
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&["Id", "Name", "Status", "Progress", "Last Run"]),
            cells(&[
                "5",
                "Sync Subtitles",
                "running",
                "3/10",
                "2026-07-12 09:00:00",
            ]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.jobs().list(None, None).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_jobs_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/jobs",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["system", "jobs", "list"])
        .await
        .assert_line("No jobs.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.jobs().list(None, None).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_jobs_list_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/jobs",
        Canned::ok(fixtures::SYSTEM_JOBS_NULL_PROGRESS),
    );
    let parsed = bazarr.run("json", &["system", "jobs", "list"]).await.json();
    assert_eq!(
        parsed,
        fixture_json(fixtures::SYSTEM_JOBS_NULL_PROGRESS)["data"]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.jobs().list(None, None).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_jobs_list_filters_by_status() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/jobs",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["system", "jobs", "list", "--status", "failed"])
        .await
        .assert_line("No jobs.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.jobs().list(None, Some(JobStatus::Failed)).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_jobs_list_id_and_status_send_both_filters() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/jobs",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run(
            "table",
            &[
                "system", "jobs", "list", "--id", "42", "--status", "running",
            ],
        )
        .await
        .assert_line("No jobs.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.jobs()
                .list(Some(JobId::new(42).unwrap()), Some(JobStatus::Running))
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_jobs_force_start_posts_action() {
    let expected = request_of(async |c| {
        c.jobs()
            .control(JobId::new(42).unwrap(), JobAction::ForceStart)
            .await
    })
    .await;
    assert_write(
        expected,
        &["system", "jobs", "force-start", "42"],
        &json!({"operation": "control_system_job", "jobIds": [42], "count": 1, "queued": false}),
        "Done control_system_job for job 42",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn system_jobs_move_top_posts_action() {
    let expected = request_of(async |c| {
        c.jobs()
            .control(JobId::new(42).unwrap(), JobAction::MoveTop)
            .await
    })
    .await;
    assert_write(
        expected,
        &["system", "jobs", "move-top", "42"],
        &json!({"operation": "control_system_job", "jobIds": [42], "count": 1, "queued": false}),
        "Done control_system_job for job 42",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn system_jobs_move_bottom_posts_action() {
    let expected = request_of(async |c| {
        c.jobs()
            .control(JobId::new(42).unwrap(), JobAction::MoveBottom)
            .await
    })
    .await;
    assert_write(
        expected,
        &["system", "jobs", "move-bottom", "42"],
        &json!({"operation": "control_system_job", "jobIds": [42], "count": 1, "queued": false}),
        "Done control_system_job for job 42",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn system_jobs_empty_selects_queue() {
    let expected = request_of(async |c| c.jobs().empty(JobQueue::Failed).await).await;
    assert_write(
        expected,
        &["system", "jobs", "empty", "--yes", "failed"],
        &json!({"operation": "empty_system_job_queue", "queueNames": ["failed"], "count": 1, "queued": false}), "Done empty_system_job_queue for queue failed",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn system_jobs_delete_deletes_job() {
    let expected = request_of(async |c| c.jobs().delete(JobId::new(42).unwrap()).await).await;
    assert_write(
        expected,
        &["system", "jobs", "delete", "--yes", "42"],
        &json!({"operation": "delete_system_job", "jobIds": [42], "count": 1, "queued": false}),
        "Done delete_system_job for job 42",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn system_backups_list_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/backups",
        Canned::ok(fixtures::SYSTEM_BACKUPS),
    );
    let table = bazarr
        .run("table", &["system", "backups", "list"])
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&["Filename", "Date", "Size"]),
            cells(&[
                "bazarr_backup_v1.6.2.2026.10.20.zip",
                "Oct 20 2026",
                "12.3 MB",
            ]),
            cells(&[
                "bazarr_backup_v1.6.2.2026.10.18.zip",
                "Oct 18 2026",
                "980.1 kB",
            ]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.backups().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_backups_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/backups",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["system", "backups", "list"])
        .await
        .assert_line("No backups.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.backups().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_backups_list_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/backups",
        Canned::ok(fixtures::SYSTEM_BACKUPS),
    );
    let parsed = bazarr
        .run("json", &["system", "backups", "list"])
        .await
        .json();
    assert_eq!(parsed, fixture_json(fixtures::SYSTEM_BACKUPS)["data"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.backups().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_backups_create_says_queued() {
    let expected = request_of(async |c| c.backups().create().await).await;
    assert_write(
        expected,
        &["system", "backups", "create"],
        &json!({"operation": "create_system_backup", "count": 0, "queued": true}),
        "Queued create_system_backup",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn system_backups_delete_deletes_backup() {
    let expected = request_of(async |c| {
        c.backups()
            .delete("bazarr_backup_v1.6.2.2026.10.20.zip")
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "system",
            "backups",
            "delete",
            "--yes",
            "bazarr_backup_v1.6.2.2026.10.20.zip",
        ],
        &json!({"operation": "delete_system_backup", "backupNames": ["bazarr_backup_v1.6.2.2026.10.20.zip"], "count": 1, "queued": false}), "Done delete_system_backup for backup bazarr_backup_v1.6.2.2026.10.20.zip",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn system_backups_delete_reports_a_400_as_not_found_without_upstream_body() {
    let bazarr = MemoryBazarr::with_response(
        Method::DELETE,
        "/api/system/backups",
        Canned::status(400.try_into().unwrap(), "Filename not provided"),
    );
    let run = bazarr
        .run(
            "table",
            &[
                "system",
                "backups",
                "delete",
                "--yes",
                "bazarr_backup_v1.6.2.missing.zip",
            ],
        )
        .await;
    let stderr = run.failure();
    assert_eq!(
        stderr,
        "bazarr: backup bazarr_backup_v1.6.2.missing.zip not found\n\
         bazarr: hint: list the resource to find valid ids\n"
    );
    assert!(!stderr.contains("Filename not provided"), "{stderr}");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.backups().delete("bazarr_backup_v1.6.2.missing.zip").await })
            .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_backups_delete_passes_non_400_errors_through() {
    let bazarr = MemoryBazarr::with_response(
        Method::DELETE,
        "/api/system/backups",
        Canned::status(500.try_into().unwrap(), "Internal Server Error"),
    );
    let run = bazarr
        .run(
            "table",
            &[
                "system",
                "backups",
                "delete",
                "--yes",
                "bazarr_backup_v1.6.2.missing.zip",
            ],
        )
        .await;
    let stderr = run.failure();
    assert!(
        stderr.contains("Bazarr rejected the request (HTTP 500)"),
        "{stderr}"
    );
    assert!(!stderr.contains("not found"), "{stderr}");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.backups().delete("bazarr_backup_v1.6.2.missing.zip").await })
            .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_announcements_list_prints_table_with_full_hash() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/announcements",
        Canned::ok(fixtures::SYSTEM_ANNOUNCEMENTS),
    );
    let table = bazarr
        .run("table", &["system", "announcements", "list"])
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&["When", "Dismissible", "Text", "Link", "Hash"]),
            cells(&[
                "2 days ago",
                "Yes",
                "Bazarr v1.6.2 is out.",
                "https://www.bazarr.media/",
                "79fa36b4da826cdfa5c6ac4645d7f30bee2a421202212f6386b2262b75ee843f",
            ]),
            cells(&[
                "a month ago",
                "No",
                "Python 3.8 support ends soon.",
                "",
                "b5b48c39cf396db0ebb565fbcfd36c7336058051698b0dbbbf1b1c9687fc8889",
            ]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.announcements().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_announcements_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/announcements",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["system", "announcements", "list"])
        .await
        .assert_line("No announcements.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.announcements().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_announcements_list_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/announcements",
        Canned::ok(fixtures::SYSTEM_ANNOUNCEMENTS),
    );
    let parsed = bazarr
        .run("json", &["system", "announcements", "list"])
        .await
        .json();
    let mut expected = fixture_json(fixtures::SYSTEM_ANNOUNCEMENTS)["data"].clone();
    // An announcement's `date` is not part of the model, so it is not printed.
    expected[0].as_object_mut().unwrap().remove("date");
    assert_eq!(parsed, expected);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.announcements().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_announcements_dismiss_sends_hash_without_confirmation() {
    let expected = request_of(async |c| {
        c.announcements()
            .dismiss("79fa36b4da826cdfa5c6ac4645d7f30bee2a421202212f6386b2262b75ee843f")
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "system",
            "announcements",
            "dismiss",
            "79fa36b4da826cdfa5c6ac4645d7f30bee2a421202212f6386b2262b75ee843f",
        ],
        &json!({
            "operation": "dismiss_system_announcement",
            "announcementHashes": ["79fa36b4da826cdfa5c6ac4645d7f30bee2a421202212f6386b2262b75ee843f"],
            "count": 1,
            "queued": false,
        }),
        "Done dismiss_system_announcement for announcement 79fa36b4da826cdfa5c6ac4645d7f30bee2a421202212f6386b2262b75ee843f",
    )
    .await;
}

/// Builds an in-memory Bazarr that answers `POST /api/system/webhooks/test`
/// with `body`.
fn expect_webhook_test(body: &'static str) -> MemoryBazarr {
    MemoryBazarr::with_response(Method::POST, "/api/system/webhooks/test", Canned::ok(body))
}

#[tokio::test(flavor = "multi_thread")]
async fn system_webhook_test_prints_success_and_exits_zero() {
    let bazarr = expect_webhook_test(fixtures::WEBHOOK_TEST_SUCCESS);
    bazarr
        .run("table", &["system", "webhooks", "test"])
        .await
        .assert_line("Webhook test succeeded: External webhook connection successful");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.webhooks().test().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_webhook_test_prints_failure_and_exits_three() {
    let bazarr = expect_webhook_test(fixtures::WEBHOOK_TEST_FAILED);
    let run = bazarr.run("table", &["system", "webhooks", "test"]).await;
    assert_eq!(run.check_failed(), "bazarr: external webhook test failed\n");
    assert_eq!(
        run.stdout,
        "Webhook test failed: Authentication failed - check username and password\n"
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.webhooks().test().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_webhook_test_prints_json_for_a_failed_test_and_exits_three() {
    let bazarr = expect_webhook_test(fixtures::WEBHOOK_TEST_FAILED);
    let run = bazarr.run("json", &["system", "webhooks", "test"]).await;
    assert_eq!(run.check_failed(), "bazarr: external webhook test failed\n");
    let parsed: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(parsed, fixture_json(fixtures::WEBHOOK_TEST_FAILED)["data"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.webhooks().test().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_webhook_test_prints_csv() {
    let bazarr = expect_webhook_test(fixtures::WEBHOOK_TEST_SUCCESS);
    let run = bazarr.run("csv", &["system", "webhooks", "test"]).await;
    assert_eq!(
        run.success(),
        "Success,Message\nYes,External webhook connection successful\n"
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.webhooks().test().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_filesystem_browse_as_sonarr_sends_path_and_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/files/sonarr",
        Canned::ok(fixtures::DIRECTORY_ENTRIES),
    );
    let table = bazarr
        .run(
            "table",
            &["system", "filesystem", "browse", "--as", "sonarr", "/tv/"],
        )
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&["Name", "Path"]),
            cells(&["movies", "/media/movies/"]),
            cells(&["tv", "/media/tv/"]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.filesystem()
                .browse(FileBrowserSource::Sonarr, Some("/tv/"))
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_filesystem_browse_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/files/sonarr",
        Canned::ok(fixtures::DIRECTORY_ENTRIES),
    );
    let parsed = bazarr
        .run(
            "json",
            &["system", "filesystem", "browse", "--as", "sonarr", "/tv/"],
        )
        .await
        .json();
    assert_eq!(parsed, fixture_json(fixtures::DIRECTORY_ENTRIES));
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.filesystem()
                .browse(FileBrowserSource::Sonarr, Some("/tv/"))
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_filesystem_browse_prints_csv() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/files/radarr",
        Canned::ok(fixtures::DIRECTORY_ENTRIES),
    );
    let stdout = bazarr
        .run("csv", &["system", "filesystem", "browse", "--as", "radarr"])
        .await
        .success()
        .to_string();
    assert_eq!(stdout, "Name,Path\nmovies,/media/movies/\ntv,/media/tv/\n");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.filesystem().browse(FileBrowserSource::Radarr, None).await })
            .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_filesystem_browse_without_args_lists_bazarr_root() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/files",
        Canned::ok(fixtures::DIRECTORY_ENTRIES),
    );
    let table = bazarr
        .run("table", &["system", "filesystem", "browse"])
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&["Name", "Path"]),
            cells(&["movies", "/media/movies/"]),
            cells(&["tv", "/media/tv/"]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.filesystem().browse(FileBrowserSource::Bazarr, None).await })
            .await
    );
    assert_eq!(bazarr.single_request().query, [] as [(&str, String); 0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn system_filesystem_browse_warns_that_empty_may_be_an_error() {
    let bazarr =
        MemoryBazarr::with_response(Method::GET, "/api/files/radarr", Canned::json(&json!([])));
    bazarr
        .run(
            "table",
            &[
                "system",
                "filesystem",
                "browse",
                "--as",
                "radarr",
                "/movies/",
            ],
        )
        .await
        .assert_line(
            "No directories. Bazarr also returns an empty list on any error (path missing or \
             unreadable, Sonarr or Radarr unreachable or misconfigured), so this may be an error.",
        );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.filesystem()
                .browse(FileBrowserSource::Radarr, Some("/movies/"))
                .await
        })
        .await
    );
}

/// The flag's key is used without reading the key file, so the run gets as
/// far as the refused connection instead of failing on the missing file.
#[test]
fn api_key_flag_wins_without_opening_the_env_key_file() {
    let run = spawn(
        "table",
        &["status"],
        &[("BAZARR_API_KEY_FILE", "/nonexistent")],
    );
    let stderr = run.failure();
    assert!(stderr.contains("connection refused"), "{stderr}");
    assert!(!stderr.contains("nonexistent"), "{stderr}");
}
