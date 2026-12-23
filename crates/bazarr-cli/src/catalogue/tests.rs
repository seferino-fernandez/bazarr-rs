use std::collections::BTreeSet;

use bazarr_catalog::cli::{CliArgs, CliOperation};
use bazarr_catalog::{Operation, Visitor, visit};

use super::GROUPS;
use crate::views::wrap_for;

/// Collects the space-joined path of every leaf command under `command`,
/// skipping clap's auto-generated `help`.
fn leaf_paths(command: &clap::Command, prefix: &str, out: &mut Vec<String>) {
    for sub in command.get_subcommands() {
        if sub.get_name() == "help" {
            continue;
        }
        let path = if prefix.is_empty() {
            sub.get_name().to_string()
        } else {
            format!("{prefix} {}", sub.get_name())
        };
        if sub.has_subcommands() {
            leaf_paths(sub, &path, out);
        } else {
            out.push(path);
        }
    }
}

/// The sorted path of every leaf of the command tree.
fn tree_leaves() -> Vec<String> {
    let mut leaves = Vec::new();
    leaf_paths(&crate::cli::command(), "", &mut leaves);
    leaves.sort();
    leaves
}

/// Every leaf command path; a new or removed command must update this list.
const APPROVED_LEAVES: &[&str] = &[
    "completions",
    "episodes blacklist add",
    "episodes blacklist delete",
    "episodes blacklist list",
    "episodes history list",
    "episodes list",
    "episodes subtitles delete",
    "episodes subtitles download",
    "episodes subtitles grab",
    "episodes subtitles search",
    "episodes subtitles upload",
    "episodes wanted list",
    "history stats",
    "languages list",
    "library search",
    "man",
    "movies blacklist add",
    "movies blacklist delete",
    "movies blacklist list",
    "movies clear-profile",
    "movies history list",
    "movies list",
    "movies scan-disk",
    "movies search-missing",
    "movies search-wanted",
    "movies set-profile",
    "movies subtitles delete",
    "movies subtitles download",
    "movies subtitles grab",
    "movies subtitles search",
    "movies subtitles upload",
    "movies sync",
    "movies tags list",
    "movies wanted list",
    "profiles list",
    "providers list",
    "providers reset",
    "search",
    "series clear-profile",
    "series list",
    "series scan-disk",
    "series search-missing",
    "series search-wanted",
    "series set-profile",
    "series sync",
    "series tags list",
    "status",
    "subtitles apply-mod",
    "subtitles cues list",
    "subtitles extract",
    "subtitles guess-info",
    "subtitles sync",
    "subtitles tracks list",
    "subtitles translate",
    "system announcements dismiss",
    "system announcements list",
    "system backups create",
    "system backups delete",
    "system backups list",
    "system badges",
    "system filesystem browse",
    "system health",
    "system jobs delete",
    "system jobs empty",
    "system jobs force-start",
    "system jobs list",
    "system jobs move-bottom",
    "system jobs move-top",
    "system logs clear",
    "system logs list",
    "system ping",
    "system releases",
    "system status",
    "system tasks list",
    "system tasks run",
    "system webhooks test",
];

#[test]
fn command_tree_matches_approved_leaf_set() {
    assert_eq!(tree_leaves(), APPROVED_LEAVES);
}

/// The CRUD verbs a leaf may end in.
const CRUD_VERBS: &[&str] = &["list", "get", "create", "update", "delete", "test"];

/// The Bazarr actions a leaf may end in, besides the CRUD verbs.
const ACTION_VERBS: &[&str] = &[
    "scan-disk",
    "search-missing",
    "search-wanted",
    "sync",
    "set-profile",
    "clear-profile",
    "grab",
    "download",
    "upload",
    "search",
    "apply-mod",
    "extract",
    "translate",
    "guess-info",
    "reset",
    "empty",
    "force-start",
    "move-top",
    "move-bottom",
    "run",
    "dismiss",
    "browse",
    "add",
    "clear",
];

/// The one-record reads, named by the noun alone.
const SINGLETON_NOUNS: &[&str] = &["status", "health", "badges", "releases", "ping", "stats"];

#[test]
fn every_catalogue_leaf_ends_in_a_verb_or_a_singleton_noun() {
    let odd: Vec<String> = catalogue_leaves()
        .into_iter()
        .filter(|leaf| !LOCAL_LEAVES.contains(&leaf.as_str()))
        .filter(|leaf| {
            let last = leaf.rsplit(' ').next().unwrap_or_default();
            ![CRUD_VERBS, ACTION_VERBS, SINGLETON_NOUNS]
                .iter()
                .any(|words| words.contains(&last))
        })
        .collect();
    assert_eq!(odd, Vec::<String>::new());
}

/// The leaves that run no Bazarr operation.
const LOCAL_LEAVES: [&str; 2] = ["completions", "man"];

/// Every leaf the catalogue declares, its shortcuts and the local commands.
fn catalogue_leaves() -> Vec<String> {
    struct Leaves(Vec<String>);
    impl Visitor for Leaves {
        fn operation<O: Operation>(&mut self) {
            if let Some(cli) = O::SPEC.cli {
                self.0.extend(cli.paths.iter().map(|path| path.join(" ")));
                self.0
                    .extend(cli.shortcut.map(|shortcut| shortcut.name.to_owned()));
            }
        }
    }
    let mut leaves = Leaves(LOCAL_LEAVES.map(str::to_owned).to_vec());
    visit(&mut leaves);
    leaves.0.sort();
    leaves.0
}

#[test]
fn command_tree_leaves_are_the_catalogue_paths_shortcuts_and_local_commands() {
    assert_eq!(tree_leaves(), catalogue_leaves());
}

#[test]
fn every_catalogue_leaf_has_arguments_and_its_operation_a_view() {
    #[derive(Default)]
    struct Leaves {
        args: BTreeSet<String>,
        missing_views: Vec<&'static str>,
    }
    impl Visitor for Leaves {
        fn cli<O: CliOperation, A: CliArgs<O>>(&mut self, path: &'static [&'static str]) {
            self.args.insert(path.join(" "));
            if wrap_for(std::any::TypeId::of::<O>()).is_none() {
                self.missing_views.push(O::SPEC.name);
            }
        }
    }
    let mut leaves = Leaves::default();
    visit(&mut leaves);
    assert_eq!(leaves.missing_views, Vec::<&str>::new());
    let declared: BTreeSet<String> = catalogue_leaves()
        .into_iter()
        .filter(|leaf| !LOCAL_LEAVES.contains(&leaf.as_str()))
        .filter(|leaf| !matches!(leaf.as_str(), "status" | "search"))
        .collect();
    assert_eq!(leaves.args, declared);
}

#[test]
fn every_group_lists_exactly_its_commands() {
    let declared: BTreeSet<String> = catalogue_leaves()
        .into_iter()
        .chain(GROUPS.iter().map(|group| group.path.join(" ")))
        .collect();
    for group in GROUPS {
        let prefix = group.path.join(" ");
        let children: BTreeSet<String> = declared
            .iter()
            .filter_map(|path| path.strip_prefix(&prefix)?.strip_prefix(' '))
            .filter(|rest| !rest.contains(' '))
            .map(str::to_owned)
            .collect();
        let listed: BTreeSet<String> = group.commands.iter().map(|&name| name.to_owned()).collect();
        assert_eq!(listed, children, "{prefix}");
        assert_eq!(
            listed.len(),
            group.commands.len(),
            "{prefix} repeats a command"
        );
    }
}

#[test]
fn group_commands_require_a_subcommand() {
    fn walk(command: &clap::Command) {
        for sub in command.get_subcommands() {
            if sub.has_subcommands() {
                assert!(sub.is_subcommand_required_set(), "{}", sub.get_name());
                assert!(sub.is_arg_required_else_help_set(), "{}", sub.get_name());
                walk(sub);
            }
        }
    }
    walk(&crate::cli::command());
}
