use clap::Command;

/// Returns the global options of `root` that take a value, such as `-o` and
/// `--base-url`, as an example spells them.
pub(super) fn valued_globals(root: &Command) -> Vec<String> {
    root.get_arguments()
        .filter(|arg| arg.is_global_set() && arg.get_action().takes_values())
        .flat_map(|arg| {
            let short = arg.get_short().map(|short| format!("-{short}"));
            let long = arg.get_long().map(|long| format!("--{long}"));
            short.into_iter().chain(long)
        })
        .collect()
}

/// Returns the `--help` examples section of the command at `path`: the
/// `examples` that run it, or `None` when none do.
pub(super) fn examples_for(examples: &[&str], path: &[&str], valued: &[String]) -> Option<String> {
    let lines: Vec<&str> = examples
        .iter()
        .copied()
        .filter(|example| runs(example, path, valued))
        .collect();
    (!lines.is_empty()).then(|| format!("Examples:\n  {}", lines.join("\n  ")))
}

/// Returns whether `example` runs the command at `path`, skipping the
/// program name and any global options before the command.
fn runs(example: &str, path: &[&str], valued: &[String]) -> bool {
    let mut words = example.split_whitespace().skip(1);
    while let Some(word) = words.next() {
        if valued.iter().any(|option| option == word) {
            words.next();
        } else if !word.starts_with('-') {
            return std::iter::once(word)
                .chain(words)
                .take(path.len())
                .eq(path.iter().copied());
        }
    }
    false
}
