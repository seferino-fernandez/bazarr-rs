use crate::Result;
use crate::client::Jobs;
use crate::models::{AsSent, JobId};
use crate::wire_enum::wire_enum;
use serde::Deserialize;
use serde::Serialize;

/// Describes one background job returned by `GET /api/system/jobs`.
///
/// This payload appears inside a `{"data": ...}` envelope.
///
/// The progress fields and `last_run_time` are marshaled as `null` for a job
/// that is not progressing or has never run.
// No `Default`: a job always has its id, and an id is never zero.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SystemJob {
    /// Identifies the job within its queue.
    pub job_id: JobId,
    /// Names the job for display.
    pub job_name: Option<String>,
    /// Reports the job's status, keeping an unrecognised value verbatim.
    pub status: Option<JobStatus>,
    /// Records the last execution timestamp, or remains absent before the first run.
    pub last_run_time: Option<String>,
    /// Indicates whether the job reports progress.
    pub is_progress: Option<bool>,
    /// Indicates whether progress is pushed over `SignalR`.
    pub is_signalr: Option<bool>,
    /// Reports the progress counter, or remains absent when not progressing.
    pub progress_value: Option<i32>,
    /// Reports the progress ceiling, or remains absent when not progressing.
    pub progress_max: Option<i32>,
    /// Describes progress for display, or remains absent when not progressing.
    pub progress_message: Option<String>,
}

wire_enum! {
    open clap
    /// Names a background job's status: a `status` filter for
    /// `GET /api/system/jobs`, and each job's status in the response.
    ///
    /// A status this crate does not know is kept in
    /// [`Other`](Self::Other) and written back verbatim; query filters offer
    /// only the known statuses.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::JobStatus;
    ///
    /// assert_eq!(JobStatus::Running.as_str(), "running");
    /// let status: JobStatus = serde_json::from_str(r#""canceled""#)?;
    /// assert_eq!(status, JobStatus::Other("canceled".to_owned()));
    /// assert_eq!(serde_json::to_string(&status)?, r#""canceled""#);
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    pub enum JobStatus {
        /// Selects jobs that are queued but have not started.
        #[cfg_attr(feature = "clap", value(help = None))]
        Pending = "pending",
        /// Selects jobs that are executing.
        #[cfg_attr(feature = "clap", value(help = None))]
        Running = "running",
        /// Selects jobs that finished with an error.
        #[cfg_attr(feature = "clap", value(help = None))]
        Failed = "failed",
        /// Selects jobs that finished successfully.
        #[cfg_attr(feature = "clap", value(help = None))]
        Completed = "completed",
    }
}

wire_enum! {
    request
    /// Selects an action for a pending job through `POST /api/system/jobs`.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::JobAction;
    ///
    /// assert_eq!(JobAction::ForceStart.as_str(), "force_start");
    /// assert_eq!(JobAction::MoveTop.as_str(), "move_top");
    /// assert_eq!(JobAction::MoveBottom.as_str(), "move_bottom");
    /// ```
    pub enum JobAction {
        /// Runs a pending job immediately.
        ForceStart = "force_start",
        /// Moves a pending job to the top of the queue.
        MoveTop = "move_top",
        /// Moves a pending job to the bottom of the queue.
        MoveBottom = "move_bottom",
    }
}

wire_enum! {
    request clap
    /// Selects the queue emptied by `PATCH /api/system/jobs`, sent as
    /// `queueName`.
    ///
    /// Bazarr accepts the pending, failed, and completed queues, but not the
    /// running queue.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::models::JobQueue;
    ///
    /// assert_eq!(JobQueue::Pending.as_str(), "pending");
    /// assert_eq!(JobQueue::Failed.as_str(), "failed");
    /// assert_eq!(JobQueue::Completed.as_str(), "completed");
    /// ```
    pub enum JobQueue {
        /// Selects the pending queue.
        #[cfg_attr(feature = "clap", value(help = None))]
        Pending = "pending",
        /// Selects the failed queue.
        #[cfg_attr(feature = "clap", value(help = None))]
        Failed = "failed",
        /// Selects the completed queue.
        #[cfg_attr(feature = "clap", value(help = None))]
        Completed = "completed",
    }
}

impl Jobs<'_> {
    /// Fetches Bazarr's background jobs, optionally filtered by identifier or status.
    ///
    /// Sends `GET /api/system/jobs` and unwraps the `data` envelope. `id`
    /// narrows the result to one job, while `status` filters by state.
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
    pub async fn list(
        self,
        id: Option<JobId>,
        status: Option<JobStatus>,
    ) -> Result<Vec<AsSent<SystemJob>>> {
        self.client
            .send(build::system_jobs(id, status.as_ref()))
            .await
    }

    /// Applies a queue action to a pending Bazarr job.
    ///
    /// Sends `POST /api/system/jobs` to force-start `id` or move it to the top
    /// or bottom of the queue. Bazarr answers with success even when the job
    /// is not pending or does not exist, and then changes nothing;
    /// [`list`](Self::list) shows whether the action took effect.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have updated the job;
    /// inspect the jobs list before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have applied the queue action.
    pub async fn control(self, id: JobId, action: JobAction) -> Result<()> {
        self.client
            .send(build::system_job_control(id, action))
            .await
    }

    /// Empties the selected Bazarr queue, deleting every job in it.
    ///
    /// Sends `PATCH /api/system/jobs` for a pending, failed, or completed
    /// `queue`.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have emptied the queue;
    /// inspect the jobs list before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have emptied the queue.
    pub async fn empty(self, queue: JobQueue) -> Result<()> {
        self.client.send(build::system_jobs_empty(queue)).await
    }

    /// Deletes a pending job from Bazarr's queue.
    ///
    /// Sends `DELETE /api/system/jobs` for `id`. Bazarr answers HTTP 400 with
    /// `Job ID not provided` for any job outside its pending queue, so that
    /// status becomes [`crate::Error::JobNotPending`].
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// [`crate::Error::JobNotPending`] if the job is not pending or does not exist, and
    /// [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have deleted the job;
    /// inspect the jobs list before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have deleted the job.
    pub async fn delete(self, id: JobId) -> Result<()> {
        self.client.send(build::system_job_delete(id)).await
    }
}

/// Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
///
/// Every function here is pure: it encodes its arguments into a [`Call`](crate::call::Call)
/// and performs no I/O, so the endpoint's exact wire shape can be checked
/// without a server.
pub(crate) mod build {
    use crate::call::{Call, StatusError};
    use crate::models::{AsSent, JobAction, JobId, JobQueue, JobStatus, SystemJob};
    use crate::wire::Query;
    use reqwest::{Method, StatusCode};

    pub(crate) fn system_jobs(
        id: Option<JobId>,
        status: Option<&JobStatus>,
    ) -> Call<Vec<AsSent<SystemJob>>> {
        let mut q = Query::new();
        q.opt_int("id", id)
            .opt_str("status", status.map(JobStatus::as_str));
        Call::envelope(Method::GET, &["api", "system", "jobs"]).query(q)
    }

    pub(crate) fn system_job_control(id: JobId, action: JobAction) -> Call<()> {
        let mut q = Query::new();
        q.int("id", id).fixed("action", action.as_str());
        Call::empty(Method::POST, &["api", "system", "jobs"]).query(q)
    }

    pub(crate) fn system_jobs_empty(queue: JobQueue) -> Call<()> {
        let mut q = Query::new();
        q.fixed("queueName", queue.as_str());
        Call::empty(Method::PATCH, &["api", "system", "jobs"]).query(q)
    }

    pub(crate) fn system_job_delete(id: JobId) -> Call<()> {
        let mut q = Query::new();
        q.int("id", id);
        Call::empty(Method::DELETE, &["api", "system", "jobs"])
            .query(q)
            .status_error(StatusCode::BAD_REQUEST, StatusError::JobNotPending { id })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::JobId;
    use crate::test_support::*;
    use serde_json::json;

    #[test]
    fn job_status_display_matches_every_wire_value() {
        use super::JobStatus;

        for value in [
            JobStatus::Pending,
            JobStatus::Running,
            JobStatus::Failed,
            JobStatus::Completed,
        ] {
            assert_eq!(value.to_string(), value.as_str());
        }
    }

    #[test]
    fn job_action_display_matches_every_wire_value() {
        use super::JobAction;

        for value in [
            JobAction::ForceStart,
            JobAction::MoveTop,
            JobAction::MoveBottom,
        ] {
            assert_eq!(value.to_string(), value.as_str());
        }
    }

    #[test]
    fn job_queue_display_matches_every_wire_value() {
        use super::JobQueue;

        for value in [JobQueue::Pending, JobQueue::Failed, JobQueue::Completed] {
            assert_eq!(value.to_string(), value.as_str());
        }
    }

    #[test]
    fn job_statuses_round_trip_without_losing_status_text() {
        for (wire, expected) in [
            ("pending", JobStatus::Pending),
            ("running", JobStatus::Running),
            ("failed", JobStatus::Failed),
            ("completed", JobStatus::Completed),
            ("cancelled", JobStatus::Other("cancelled".to_owned())),
        ] {
            let encoded = serde_json::to_string(wire).unwrap();
            let status: JobStatus = serde_json::from_str(&encoded).unwrap();
            assert_eq!(status, expected);
            assert_eq!(status.as_str(), wire);
            assert_eq!(status.to_string(), wire);
            assert_eq!(serde_json::to_string(&status).unwrap(), encoded);
        }
    }

    #[test]
    fn decodes_an_unknown_job_status_and_writes_it_back_verbatim() {
        let jobs = decode(&build::system_jobs(None, None), "system_jobs_canceled");
        assert_eq!(
            jobs[0].status,
            Some(JobStatus::Other("canceled".to_owned()))
        );
        assert_eq!(
            serde_json::to_value(&jobs[0]).unwrap()["status"],
            json!("canceled")
        );
    }

    #[test]
    fn decodes_system_jobs_with_and_without_progress() {
        let jobs = decode(&build::system_jobs(None, None), "system_jobs");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].job_id, JobId::new(5).unwrap());
        assert_eq!(jobs[0].status, Some(JobStatus::Running));
        assert_eq!(jobs[0].is_progress, Some(true));
        assert_eq!(jobs[0].progress_max, Some(10));
        assert_eq!(
            jobs[0].last_run_time.as_deref(),
            Some("2026-07-12 09:00:00")
        );

        let null_progress_jobs =
            decode(&build::system_jobs(None, None), "system_jobs_null_progress");
        assert_eq!(null_progress_jobs.len(), 1);
        assert!(null_progress_jobs[0].last_run_time.is_none());
        assert!(null_progress_jobs[0].progress_value.is_none());
        assert!(null_progress_jobs[0].progress_message.is_none());
    }
}
