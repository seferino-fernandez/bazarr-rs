//! [`Run`]: how an operation runs against a [`BazarrClient`].

use std::borrow::Cow;
use std::fmt;
use std::future::Future;

use bazarr_core::BazarrClient;
use serde::{Deserialize, Serialize};

use crate::Operation;

/// An operation that runs: its parameters, its output and the call that
/// turns one into the other.
pub trait Run: Operation {
    /// The operation's input; [`NoArgs`] for an operation without one.
    type Params: Send;
    /// What a successful call returns.
    type Output: Serialize + Send;

    /// Refuses parameters that are each valid but do not fit together, such as
    /// an episode without its series id, so an adapter can refuse the call
    /// before it asks anyone to confirm it.
    ///
    /// Sends no request. [`call`](Run::call) refuses the same parameters.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Input`], or the client's own refusal as
    /// [`Failure::Bazarr`].
    fn check(params: &Self::Params) -> Result<()> {
        let _ = params;
        Ok(())
    }

    /// Runs the operation with `params`.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Input`] for parameters the operation rejects
    /// before any request, and [`Failure::Bazarr`] for a failed call.
    ///
    /// # Cancel safety
    ///
    /// Dropping the returned future aborts any in-flight HTTP request.
    /// Operations with [`Policy::read_only`](crate::Policy::read_only) set are
    /// cancel safe; write operations are **not** cancel safe because Bazarr
    /// may already have applied or queued the change.
    fn call(
        client: &BazarrClient,
        params: Self::Params,
    ) -> impl Future<Output = Result<Self::Output>> + Send;
}

/// The parameters of an operation that takes none. Any key is rejected, and
/// its CLI leaf takes no arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "cli", derive(clap::Args))]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NoArgs {}

/// Why an operation did not run to completion.
#[derive(Debug)]
pub enum Failure {
    /// Rejects parameters before any request is sent.
    ///
    /// The message names the offending parameter.
    Input(Cow<'static, str>),
    /// The client call failed.
    Bazarr(bazarr_core::Error),
}

impl Failure {
    /// Builds a [`Failure::Input`] with `message`.
    pub fn input(message: impl Into<Cow<'static, str>>) -> Self {
        Self::Input(message.into())
    }
}

impl From<bazarr_core::Error> for Failure {
    fn from(error: bazarr_core::Error) -> Self {
        Self::Bazarr(error)
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Input(message) => f.write_str(message),
            Self::Bazarr(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Failure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Input(_) => None,
            Self::Bazarr(error) => Some(error),
        }
    }
}

/// The result of running an operation.
pub type Result<T, E = Failure> = std::result::Result<T, E>;

#[cfg(test)]
mod tests {
    use super::NoArgs;

    #[test]
    fn no_args_accepts_only_an_empty_object() {
        assert_eq!(serde_json::from_str::<NoArgs>("{}").ok(), Some(NoArgs {}));
        let error = serde_json::from_str::<NoArgs>(r#"{"id": 1}"#)
            .err()
            .map(|error| error.to_string());
        assert!(
            error
                .as_deref()
                .is_some_and(|error| error.contains("unknown field `id`")),
            "{error:?}"
        );
    }
}
