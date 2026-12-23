use std::collections::HashMap;

use bazarr_catalog::cli::{CliArgs, CliOperation};
use bazarr_catalog::{Operation, Visitor, visit};
use clap::Command;

use super::examples::{examples_for, valued_globals};
use super::groups::{GROUPS, Group};

/// Builds the leaf or shortcut at `path` of operation `O` from its arguments
/// `A`, with the leaf's own help or else its operation's, and the examples
/// that run it. `valued` names the global options that take a value.
fn leaf<O: CliOperation, A: CliArgs<O>>(path: &[&'static str], valued: &[String]) -> Command {
    let name = path.last().copied().unwrap_or_default();
    let command = A::augment_args(Command::new(name));
    let command = match A::help() {
        Some(help) => {
            let command = command.about(help.about);
            match help.long_about {
                Some(long_about) => command.long_about(long_about),
                None => command.long_about(None),
            }
        }
        None => command.about(O::SPEC.about).long_about(O::SPEC.long_about),
    };
    let examples = O::SPEC
        .cli
        .and_then(|face| examples_for(face.examples, path, valued));
    let command = match examples {
        Some(examples) => command.after_long_help(examples),
        None => command,
    };
    match O::SPEC.cli.and_then(|face| face.display_order) {
        Some(order) => command.display_order(order),
        None => command,
    }
}

/// Adds every shortcut and command group to `root`.
pub(crate) fn augment(root: Command) -> Command {
    struct Tree {
        valued: Vec<String>,
        shortcuts: Vec<Command>,
        leaves: HashMap<&'static [&'static str], Command>,
    }
    impl Visitor for Tree {
        fn cli<O: CliOperation, A: CliArgs<O>>(&mut self, path: &'static [&'static str]) {
            if let Some(shortcut) = shortcut_of::<O>(path) {
                self.shortcuts.push(
                    leaf::<O, A>(&[shortcut.name], &self.valued)
                        .about(shortcut.about)
                        .long_about(None),
                );
            }
            self.leaves.insert(path, leaf::<O, A>(path, &self.valued));
        }
    }
    let mut tree = Tree {
        valued: valued_globals(&root),
        shortcuts: Vec::new(),
        leaves: HashMap::new(),
    };
    visit(&mut tree);
    let groups: Vec<Command> = GROUPS
        .iter()
        .filter(|group| group.path.len() == 1)
        .filter_map(|group| build_group(group, &mut tree.leaves))
        .collect();
    root.subcommands(tree.shortcuts).subcommands(groups)
}

/// Returns the shortcut that runs leaf `path` of `O`, if any: a shortcut
/// runs its operation's first path.
pub(super) fn shortcut_of<O: Operation>(path: &[&str]) -> Option<bazarr_catalog::Shortcut> {
    let face = O::SPEC.cli?;
    (face.paths.first() == Some(&path))
        .then_some(face.shortcut)
        .flatten()
}

/// Builds `group` with its commands in display order, taking its leaves from
/// `leaves`.
fn build_group(
    group: &Group,
    leaves: &mut HashMap<&'static [&'static str], Command>,
) -> Option<Command> {
    let name = group.path.last()?;
    let commands = group.commands.iter().filter_map(|command| {
        let path: Vec<&str> = group.path.iter().copied().chain([*command]).collect();
        match GROUPS.iter().find(|child| child.path == path.as_slice()) {
            Some(child) => build_group(child, leaves),
            None => leaves.remove(path.as_slice()),
        }
    });
    let commands: Vec<Command> = commands.collect();
    Some(
        Command::new(name)
            .about(group.about)
            .subcommand_required(true)
            .arg_required_else_help(true)
            .subcommands(commands),
    )
}

/// Returns whether `name` is a shortcut or top-level group.
pub(crate) fn has_command(name: &str) -> bool {
    struct Shortcut<'a>(&'a str, bool);
    impl Visitor for Shortcut<'_> {
        fn operation<O: Operation>(&mut self) {
            self.1 |= O::SPEC
                .cli
                .and_then(|face| face.shortcut)
                .is_some_and(|shortcut| shortcut.name == self.0);
        }
    }
    let mut shortcut = Shortcut(name, false);
    visit(&mut shortcut);
    shortcut.1 || GROUPS.iter().any(|group| group.path == [name])
}
