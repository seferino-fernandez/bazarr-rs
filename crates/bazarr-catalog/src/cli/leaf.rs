//! [`CliOperation`] and [`CliArgs`]: how each CLI leaf parses into its
//! operation's parameters.

use crate::{Failure, NoArgs, Result, Run, Visitor};

/// An operation the CLI exposes: every leaf of its
/// [`CliFace`](crate::CliFace) has a [`CliArgs`] type.
pub trait CliOperation: Run<Params: 'static, Output: 'static> {
    /// Hands each leaf to [`Visitor::cli`], in
    /// [`CliFace::paths`](crate::CliFace::paths) order, with its path and
    /// arguments type.
    fn leaves(visitor: &mut impl Visitor);
}

/// The clap arguments of one leaf command of operation `O`.
///
/// An operation the CLI splits per media kind has one arguments type per
/// leaf, each converting to the same parameters with its kind set.
pub trait CliArgs<O: Run>: clap::Args + clap::FromArgMatches + Send + 'static {
    /// Returns leaf-specific [`LeafHelp`] when it differs from the operation spec.
    ///
    /// Overrides [`Spec::about`](crate::Spec::about) and
    /// [`Spec::long_about`](crate::Spec::long_about) when a per-kind leaf
    /// names its kind.
    fn help() -> Option<LeafHelp> {
        None
    }

    /// Converts the parsed arguments into the operation's parameters.
    ///
    /// The CLI calls this before it loads any configuration, so a rejection
    /// is a usage error.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Input`] for a combination
    /// of arguments clap cannot reject itself.
    fn params(self) -> Result<O::Params>;
}

/// Help text for one leaf command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeafHelp {
    /// One-line summary.
    pub about: String,
    /// Longer help, when the summary is not enough.
    pub long_about: Option<String>,
}

/// Rejects arguments core refused to build a request from, naming the
/// offending input.
pub(crate) fn rejected(error: &bazarr_core::Error) -> Failure {
    Failure::input(error.to_string())
}

/// Hands leaf `path` of operation `O`, parsed by `A`, to `visitor`.
pub(crate) fn leaf<O: CliOperation, A: CliArgs<O>>(
    visitor: &mut impl Visitor,
    path: &'static [&'static str],
) {
    visitor.cli::<O, A>(path);
}

impl<O: Run<Params = NoArgs>> CliArgs<O> for NoArgs {
    fn params(self) -> Result<NoArgs> {
        Ok(self)
    }
}
