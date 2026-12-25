use crate::Result;
use crate::client::Tasks;
use crate::models::AsSent;
use serde::Deserialize;
use serde::Serialize;

/// Describes one scheduled task returned by `GET /api/system/tasks`.
///
/// This payload appears inside a `{"data": ...}` envelope.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SystemTask {
    /// Describes the schedule interval, such as `every 1 hour`.
    pub interval: Option<String>,
    /// Identifies the scheduler job for use as the `taskid` execution parameter.
    pub job_id: String,
    /// Indicates whether the task is executing.
    pub job_running: Option<bool>,
    /// Names the task for display.
    pub name: Option<String>,
    /// Reports the time until the next run, or remains absent when unscheduled.
    pub next_run_in: Option<String>,
    /// Reports the next-run timestamp, or remains absent when unscheduled.
    pub next_run_time: Option<String>,
}

impl Tasks<'_> {
    /// Fetches Bazarr's scheduled tasks.
    ///
    /// Sends `GET /api/system/tasks` and unwraps the `data` envelope.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// [`crate::Error::Api`] for any other non-success response, and
    /// [`crate::Error::Deserialization`] if the success body does not decode.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping the future aborts the in-flight HTTP request with no
    /// server-side effect.
    pub async fn list(self) -> Result<Vec<AsSent<SystemTask>>> {
        self.client.send(build::system_tasks()).await
    }

    /// Schedules a task to run now.
    ///
    /// Sends `POST /api/system/tasks` with `taskid`, which is a task's `job_id`.
    /// Bazarr answers before the task runs, and skips a task that is already
    /// running without an error. An unknown id gets HTTP 500.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have started the task;
    /// inspect tasks before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have started the scheduled task.
    pub async fn run(self, taskid: &str) -> Result<()> {
        self.client.send(build::system_task_run(taskid)).await
    }
}

/// Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
///
/// Every function here is pure: it encodes its arguments into a [`Call`](crate::call::Call)
/// and performs no I/O, so the endpoint's exact wire shape can be checked
/// without a server.
pub(crate) mod build {
    use crate::call::Call;
    use crate::models::{AsSent, SystemTask};
    use crate::wire::Query;
    use reqwest::Method;

    pub(crate) fn system_tasks() -> Call<Vec<AsSent<SystemTask>>> {
        Call::envelope(Method::GET, &["api", "system", "tasks"])
    }

    pub(crate) fn system_task_run(taskid: &str) -> Call<()> {
        let mut q = Query::new();
        q.str("taskid", taskid);
        Call::empty(Method::POST, &["api", "system", "tasks"]).query(q)
    }
}
