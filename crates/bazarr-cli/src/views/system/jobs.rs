//! The views of `system jobs`.

use bazarr_catalog::ops::system::{self, DeleteJobParams, EmptyQueueParams, ListJobsParams};
use bazarr_core::models::{AsSent, Paging, SystemJob};

use crate::output::Outcome;
use crate::output::{self, ListView};
use crate::views::{View, receipt_views};

const JOB_HEADERS: [&str; 5] = ["Id", "Name", "Status", "Progress", "Last Run"];

const JOB_VIEW: ListView<[AsSent<SystemJob>], 5> = ListView {
    headers: JOB_HEADERS,
    rows: job_rows,
    empty: "No jobs.",
};

impl View for system::ListSystemJobs {
    fn outcome(output: Vec<AsSent<SystemJob>>, params: &ListJobsParams) -> Outcome {
        let filtered = params.id.is_some() || params.status.is_some();
        Outcome::part_of_list(
            &JOB_VIEW,
            output,
            |items| items,
            Paging::default(),
            filtered,
        )
    }
}

receipt_views!(
    system::ControlSystemJob,
    system::EmptySystemJobQueue => |params: &EmptyQueueParams| {
        format!("empty the {} jobs queue", params.queue_name.as_str())
    },
    system::DeleteSystemJob => |params: &DeleteJobParams| format!("delete job {}", params.id),
);

fn job_rows(jobs: &[AsSent<SystemJob>]) -> Vec<[String; 5]> {
    jobs.iter()
        .map(|j| {
            [
                j.job_id.to_string(),
                output::cell(j.job_name.as_ref()),
                output::cell(j.status.as_ref()),
                job_progress(j),
                output::cell(j.last_run_time.as_ref()),
            ]
        })
        .collect()
}

/// Progress cell: `value/max` when the job is progressing (falling back to the
/// progress message), else empty.
fn job_progress(j: &SystemJob) -> String {
    if j.is_progress == Some(true) {
        match (j.progress_value, j.progress_max) {
            (Some(v), Some(m)) => format!("{v}/{m}"),
            _ => output::cell(j.progress_message.as_ref()),
        }
    } else {
        String::new()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use bazarr_core::models::{JobId, JobStatus};

    use super::*;
    use crate::test_support::sent;

    fn jobs() -> Vec<AsSent<SystemJob>> {
        sent(&[
            SystemJob {
                job_id: JobId::new(4).unwrap(),
                job_name: Some("Sync".to_string()),
                status: Some(JobStatus::Running),
                last_run_time: Some("2026-10-19 09:00:00".to_string()),
                is_progress: Some(true),
                is_signalr: Some(false),
                progress_value: None,
                progress_max: Some(10),
                progress_message: Some("Syncing".to_string()),
            },
            SystemJob {
                job_id: JobId::new(5).unwrap(),
                job_name: Some(String::new()),
                status: Some(JobStatus::Pending),
                last_run_time: None,
                is_progress: Some(false),
                is_signalr: Some(false),
                progress_value: None,
                progress_max: None,
                progress_message: None,
            },
        ])
    }

    #[test]
    fn job_rows_fall_back_to_progress_message_and_leave_absent_fields_empty() {
        assert_eq!(
            job_rows(&jobs()),
            vec![
                ["4", "Sync", "running", "Syncing", "2026-10-19 09:00:00"],
                ["5", "", "pending", "", ""],
            ]
        );
    }

    #[test]
    fn job_progress_formats_value_over_max_when_progressing() {
        let mut j = SystemJob {
            job_id: JobId::new(1).unwrap(),
            job_name: Some("Sync".to_string()),
            status: Some(JobStatus::Running),
            last_run_time: None,
            is_progress: Some(true),
            is_signalr: Some(false),
            progress_value: Some(3),
            progress_max: Some(10),
            progress_message: Some("3/10".to_string()),
        };
        assert_eq!(job_progress(&j), "3/10");
        j.is_progress = Some(false);
        assert_eq!(job_progress(&j), "");
    }
}
