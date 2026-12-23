use bazarr_catalog::cli::{CliArgs, CliOperation};
use bazarr_catalog::{Failure, Visitor, visit};
use clap::error::ErrorKind;
use clap::{ArgMatches, Command};

use super::tree::shortcut_of;
use crate::views::{self, Invocation};

/// Parses the leaf the root `matches` name into its invocation.
///
/// The leaf's parameters are built here, before any configuration loads, so
/// arguments they reject are a usage error.
///
/// # Errors
///
/// Returns clap's error when no leaf matched, its arguments do not parse, or
/// its parameters reject them.
pub(crate) fn invocation(matches: &ArgMatches) -> Result<Box<dyn Invocation>, clap::Error> {
    struct Find<'a> {
        path: Vec<&'a str>,
        matches: &'a ArgMatches,
        found: Option<Result<Box<dyn Invocation>, clap::Error>>,
    }
    impl Visitor for Find<'_> {
        fn cli<O: CliOperation, A: CliArgs<O>>(&mut self, path: &'static [&'static str]) {
            let shortcut = shortcut_of::<O>(path).map(|shortcut| [shortcut.name]);
            if self.found.is_none()
                && (self.path == path || shortcut.is_some_and(|name| self.path == name))
            {
                self.found = Some(parse::<O, A>(&self.path, self.matches));
            }
        }
    }
    let mut path = Vec::new();
    let mut leaf = matches;
    while let Some((name, sub)) = leaf.subcommand() {
        path.push(name);
        leaf = sub;
    }
    let mut find = Find {
        path,
        matches: leaf,
        found: None,
    };
    visit(&mut find);
    find.found
        .unwrap_or_else(|| Err(clap::Error::new(ErrorKind::InvalidSubcommand)))
}

/// Parses leaf `path`'s `matches` into the arguments `A`, then into `O`'s
/// parameters.
fn parse<O: CliOperation, A: CliArgs<O>>(
    path: &[&str],
    matches: &ArgMatches,
) -> Result<Box<dyn Invocation>, clap::Error> {
    let args = A::from_arg_matches(matches)?;
    let params = A::params(args).map_err(|failure| usage_error(path, &failure))?;
    views::invocation::<O>(params).ok_or_else(|| clap::Error::new(ErrorKind::InvalidSubcommand))
}

/// Reports `failure` as a usage error of the command at `path`.
fn usage_error(path: &[&str], failure: &Failure) -> clap::Error {
    let mut root = crate::cli::command();
    root.build();
    error_at(&mut root, path, failure)
}

/// Reports `failure` with the usage of the deepest command along `path`.
fn error_at(command: &mut Command, path: &[&str], failure: &Failure) -> clap::Error {
    if let Some((name, rest)) = path.split_first()
        && let Some(child) = command.find_subcommand_mut(name)
    {
        return error_at(child, rest, failure);
    }
    command.error(ErrorKind::ValueValidation, failure)
}
