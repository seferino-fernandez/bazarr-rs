//! Checks the catalogue's own invariants: unique names, sentence-case titles,
//! and both adapter faces on every operation.

use std::collections::BTreeSet;

use crate::common::specs;

#[test]
fn tool_names_are_unique_and_follow_the_naming_rule() {
    let specs = specs();
    let names: BTreeSet<&str> = specs.iter().map(|spec| spec.name).collect();
    assert_eq!(names.len(), specs.len(), "two operations share a name");
    for name in names {
        let rest = name.strip_prefix("bazarr_").unwrap_or_default();
        assert!(
            rest.split('_').count() >= 2
                && rest
                    .split('_')
                    .all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase())),
            "{name} is not bazarr_<verb>_<noun>"
        );
    }
}

#[test]
fn titles_are_sentence_case() {
    for spec in specs() {
        let mut words = spec.title.split(' ');
        let first = words.next().unwrap_or_default();
        assert!(
            first.chars().next().is_some_and(char::is_uppercase)
                && first.chars().skip(1).all(|c| !c.is_uppercase()),
            "{} title {:?} must start with one capital",
            spec.name,
            spec.title
        );
        for word in words {
            assert!(
                word.chars().all(|c| !c.is_uppercase()),
                "{} title {:?} must be sentence case",
                spec.name,
                spec.title
            );
        }
    }
}

#[test]
fn every_operation_has_a_one_line_about() {
    for spec in specs() {
        assert!(
            !spec.about.is_empty() && !spec.about.contains('\n'),
            "{} about",
            spec.name
        );
    }
}

#[cfg(all(feature = "cli", feature = "mcp"))]
#[test]
fn every_operation_has_a_cli_face_and_an_mcp_face() {
    for spec in specs() {
        let cli = spec
            .cli
            .unwrap_or_else(|| panic!("{} has no CLI face", spec.name));
        assert!(!cli.paths.is_empty(), "{} has no CLI path", spec.name);
        let mcp = spec
            .mcp
            .unwrap_or_else(|| panic!("{} has no MCP face", spec.name));
        assert!(!mcp.description.is_empty(), "{} description", spec.name);
    }
}

#[cfg(feature = "cli")]
#[test]
fn no_two_operations_share_a_cli_path_or_shortcut() {
    let mut seen = BTreeSet::new();
    for spec in specs() {
        let Some(cli) = spec.cli else { continue };
        for path in cli.paths {
            assert!(
                seen.insert(path.join(" ")),
                "{} repeats {path:?}",
                spec.name
            );
        }
        if let Some(shortcut) = cli.shortcut {
            assert!(
                seen.insert(shortcut.name.to_owned()),
                "{} repeats {}",
                spec.name,
                shortcut.name
            );
        }
    }
}

#[cfg(feature = "cli")]
#[test]
fn every_cli_path_has_its_arguments_in_declaration_order() {
    use bazarr_catalog::cli::{CliArgs, CliOperation};
    use bazarr_catalog::{Operation, Visitor, visit};

    #[derive(Default)]
    struct Leaves {
        declared: Vec<&'static [&'static str]>,
        visited: Vec<&'static [&'static str]>,
    }
    impl Visitor for Leaves {
        fn operation<O: Operation>(&mut self) {
            if let Some(cli) = O::SPEC.cli {
                self.declared.extend(cli.paths);
            }
        }

        fn cli<O: CliOperation, A: CliArgs<O>>(&mut self, path: &'static [&'static str]) {
            self.visited.push(path);
        }
    }
    let mut leaves = Leaves::default();
    visit(&mut leaves);
    assert_eq!(leaves.visited, leaves.declared);
}
