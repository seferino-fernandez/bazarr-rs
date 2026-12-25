//! The views of `system tasks`.

use bazarr_catalog::NoArgs;
use bazarr_catalog::ops::system::{self, RunTaskParams};
use bazarr_core::models::SystemTask;

use crate::output::Outcome;
use crate::output::{self, ListView};
use crate::views::{View, receipt_views};

const TASK_HEADERS: [&str; 5] = ["Task Id", "Name", "Interval", "Next Run", "Running"];

const TASK_VIEW: ListView<[SystemTask], 5> = ListView {
    headers: TASK_HEADERS,
    rows: task_rows,
    empty: "No tasks.",
};

impl View for system::ListSystemTasks {
    fn outcome(output: Vec<SystemTask>, _params: &NoArgs) -> Outcome {
        Outcome::list(&TASK_VIEW, output, |items| items, None)
    }
}

receipt_views!(
    system::RunSystemTask => |params: &RunTaskParams| format!("run system task {}", params.taskid),
);

fn task_rows(tasks: &[SystemTask]) -> Vec<[String; 5]> {
    tasks
        .iter()
        .map(|t| {
            [
                t.job_id.clone(),
                output::cell(t.name.as_ref()),
                output::cell(t.interval.as_ref()),
                output::cell(t.next_run_time.as_ref()),
                output::bool_label(t.job_running).to_string(),
            ]
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn tasks() -> Vec<SystemTask> {
        vec![SystemTask {
            interval: Some(String::new()),
            job_id: "update_series".to_string(),
            job_running: Some(false),
            name: Some("Update Series".to_string()),
            next_run_in: None,
            next_run_time: None,
        }]
    }

    #[test]
    fn task_rows_lead_with_id_and_render_running() {
        let tasks = vec![SystemTask {
            interval: Some("every 1 hour".to_string()),
            job_id: "update_series".to_string(),
            job_running: Some(true),
            name: Some("Update Series".to_string()),
            next_run_in: Some("in 5 minutes".to_string()),
            next_run_time: Some("17:00".to_string()),
        }];
        let rows = task_rows(&tasks);
        assert_eq!(rows[0][0], "update_series");
        assert_eq!(rows[0][3], "17:00");
        assert_eq!(rows[0][4], "Yes");
    }

    #[test]
    fn list_rows_keep_empty_and_absent_fields_as_empty_cells() {
        assert_eq!(
            task_rows(&tasks()),
            vec![["update_series", "Update Series", "", "", "No"]]
        );
    }
}
