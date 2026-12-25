//! Checks clap's command structure and help rendering for every leaf.

use std::process::ExitCode;

use bazarr_catalog::{Operation, Visitor, visit};

#[test]
fn command_structure_is_valid() {
    bazarr_cli::command().debug_assert();
}

#[test]
fn every_leaf_renders_help() {
    fn walk(command: &clap::Command, path: &mut Vec<String>) {
        let children: Vec<_> = command
            .get_subcommands()
            .filter(|child| child.get_name() != "help")
            .collect();
        if children.is_empty() {
            let mut argv = vec!["bazarr".to_string()];
            argv.extend(path.iter().cloned());
            argv.push("--help".to_string());
            let mut out = Vec::new();
            let mut err = Vec::new();
            let code = bazarr_cli::run(
                argv,
                bazarr_cli::Stdio {
                    out: &mut out,
                    err: &mut err,
                    stdin: &mut &b""[..],
                },
            );
            assert_eq!(
                format!("{code:?}"),
                format!("{:?}", ExitCode::SUCCESS),
                "{path:?}"
            );
            assert!(!out.is_empty(), "{path:?}: empty help");
            assert!(err.is_empty(), "{path:?}: {err:?}");
        } else {
            for child in children {
                path.push(child.get_name().to_string());
                walk(child, path);
                path.pop();
            }
        }
    }

    walk(&bazarr_cli::command(), &mut Vec::new());
}

/// Renders `--help` for the root and every command under it, each block
/// headed by its path.
fn every_help() -> String {
    fn walk(command: &clap::Command, path: &mut Vec<String>, all: &mut String) {
        let mut argv = vec!["bazarr".to_string()];
        argv.extend(path.iter().cloned());
        argv.push("--help".to_string());
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = bazarr_cli::run(
            argv,
            bazarr_cli::Stdio {
                out: &mut out,
                err: &mut err,
                stdin: &mut &b""[..],
            },
        );
        assert_eq!(
            format!("{code:?}"),
            format!("{:?}", ExitCode::SUCCESS),
            "{path:?}"
        );
        all.push_str("==== bazarr ");
        all.push_str(&path.join(" "));
        all.push('\n');
        all.push_str(&String::from_utf8_lossy(&out));
        for child in command
            .get_subcommands()
            .filter(|child| child.get_name() != "help")
        {
            path.push(child.get_name().to_string());
            walk(child, path, all);
            path.pop();
        }
    }

    let mut all = String::new();
    walk(&bazarr_cli::command(), &mut Vec::new(), &mut all);
    all
}

/// Pins `--help` output for every command against `tests/it/help.txt`.
#[test]
fn every_help_matches_the_capture() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/it/help.txt");
    let actual = every_help();
    if std::env::var_os("BAZARR_UPDATE_HELP").is_some() {
        std::fs::write(path, &actual).expect("write the help capture");
    }
    let expected = std::fs::read_to_string(path).expect("read the help capture");
    assert!(
        actual == expected,
        "help differs from tests/it/help.txt; rerun with BAZARR_UPDATE_HELP=1 to update it and review the diff"
    );
}

/// Renders the output of `bazarr <args>`, which must succeed.
fn help_of(args: &[&str]) -> String {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = bazarr_cli::run(
        std::iter::once("bazarr").chain(args.iter().copied()),
        bazarr_cli::Stdio {
            out: &mut out,
            err: &mut err,
            stdin: &mut &b""[..],
        },
    );
    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::SUCCESS));
    String::from_utf8(out).expect("UTF-8 help")
}

/// The long flag of every option line in the help section headed `heading`.
fn section_flags(help: &str, heading: &str) -> Vec<String> {
    help.lines()
        .skip_while(|line| *line != heading)
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with(' '))
        .filter_map(|line| {
            let text = line.trim_start();
            // Option lines are indented at most six spaces; their help deeper.
            let indent = line.len().saturating_sub(text.len());
            (text.starts_with('-') && indent <= 6).then(|| {
                text.split([' ', ','])
                    .find(|word| word.starts_with("--"))
                    .unwrap_or(text)
                    .trim_end_matches("...")
                    .to_owned()
            })
        })
        .collect()
}

#[test]
fn a_leaf_lists_its_own_options_above_the_six_global_options() {
    let help = help_of(&["series", "list", "--help"]);
    assert_eq!(
        section_flags(&help, "Global options:"),
        [
            "--output",
            "--config",
            "--base-url",
            "--api-key",
            "--yes",
            "--verbose",
            "--quiet"
        ]
    );
    let own = section_flags(&help, "Options:");
    assert!(own.contains(&"--page".to_owned()), "{own:?}");
    assert!(!own.contains(&"--output".to_owned()), "{own:?}");
    assert!(
        help.find("Options:") < help.find("Global options:"),
        "{help}"
    );
}

#[test]
fn global_options_name_the_variables_that_feed_them() {
    let help = help_of(&["--help"]);
    for (flag, note) in [
        ("--config <CONFIG>", "[env: BAZARR_CONFIG]"),
        ("--base-url <BASE_URL>", "[env: BAZARR_BASE_URL]"),
        (
            "--api-key <API_KEY>",
            "[env: BAZARR_API_KEY, BAZARR_API_KEY_FILE]",
        ),
        ("--verbose...", "[env: BAZARR_LOG_LEVEL]"),
        ("--quiet...", "[env: BAZARR_LOG_LEVEL]"),
    ] {
        let (_, after) = help
            .split_once(flag)
            .unwrap_or_else(|| panic!("{flag}: {help}"));
        let first_help_line = after.lines().nth(1).unwrap_or_default();
        assert!(first_help_line.contains(note), "{flag}: {first_help_line}");
    }
    assert!(help.contains("process listings"), "{help}");
}

#[test]
fn listed_leaves_end_their_long_help_with_examples() {
    let mut root = bazarr_cli::command();
    root.build();
    for path in [
        &["status"][..],
        &["system", "status"],
        &["series", "list"],
        &["movies", "list"],
        &["episodes", "list"],
        &["episodes", "subtitles", "search"],
        &["movies", "subtitles", "search"],
        &["episodes", "subtitles", "download"],
        &["movies", "subtitles", "download"],
        &["subtitles", "sync"],
        &["system", "jobs", "list"],
        &["history", "stats"],
    ] {
        let leaf = path.iter().fold(&root, |command, name| {
            command
                .find_subcommand(name)
                .unwrap_or_else(|| panic!("{path:?}"))
        });
        let examples = leaf
            .get_after_long_help()
            .map_or_default(ToString::to_string);
        assert!(
            examples.starts_with("Examples:\n"),
            "{path:?}: {examples:?}"
        );
        assert!(examples.lines().count() >= 3, "{path:?}: {examples:?}");
        for example in examples.lines().skip(1) {
            let parsed = bazarr_cli::command().try_get_matches_from(example.split_whitespace());
            let matches = parsed.unwrap_or_else(|error| panic!("{example}: {error}"));
            assert_eq!(leaf_path(&matches), path, "{path:?} shows {example}");
        }
    }
}

#[test]
fn every_declared_example_runs_its_own_operation() {
    struct Examples(Vec<(&'static str, Vec<Vec<&'static str>>)>);
    impl Visitor for Examples {
        fn operation<O: Operation>(&mut self) {
            let Some(face) = O::SPEC.cli else { return };
            let mut paths: Vec<Vec<&str>> = face.paths.iter().map(|path| path.to_vec()).collect();
            paths.extend(face.shortcut.map(|shortcut| vec![shortcut.name]));
            for example in face.examples {
                self.0.push((example, paths.clone()));
            }
        }
    }
    let mut examples = Examples(Vec::new());
    visit(&mut examples);
    assert_ne!(examples.0, Vec::new());
    for (example, paths) in examples.0 {
        let matches = bazarr_cli::command()
            .try_get_matches_from(example.split_whitespace())
            .unwrap_or_else(|error| panic!("{example}: {error}"));
        let path = leaf_path(&matches);
        assert!(
            paths.contains(&path),
            "{example} runs {path:?}, not one of {paths:?}"
        );
    }
}

/// Returns the subcommand path `matches` names, such as `["series", "list"]`.
pub(crate) fn leaf_path(matches: &clap::ArgMatches) -> Vec<&str> {
    let mut path = Vec::new();
    let mut leaf = matches;
    while let Some((name, sub)) = leaf.subcommand() {
        path.push(name);
        leaf = sub;
    }
    path
}
