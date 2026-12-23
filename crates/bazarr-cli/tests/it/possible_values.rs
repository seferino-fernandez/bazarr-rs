//! Pins the advertised possible values and variant help for every CLI flag.

fn advertised_values(path: &[&str], argument: &str) -> Vec<String> {
    let mut command = bazarr_cli::command();
    command.build();
    let mut leaf = &command;
    for name in path {
        leaf = leaf.find_subcommand(name).unwrap();
    }
    let arg = leaf
        .get_arguments()
        .find(|arg| {
            if let Some(long) = argument.strip_prefix("--") {
                arg.get_long() == long.split_whitespace().next()
            } else {
                arg.get_value_names()
                    .is_some_and(|names| names.iter().any(|name| format!("<{name}>") == argument))
            }
        })
        .unwrap();
    let values: Vec<_> = arg
        .get_possible_values()
        .into_iter()
        .filter(|value| !value.is_hide_set())
        .map(|value| match value.get_help() {
            Some(help) => format!("{}: {help}", value.get_name()),
            None => value.get_name().to_string(),
        })
        .collect();
    assert!(!values.is_empty(), "missing possible values for {argument}");
    values
}

#[test]
fn status_possible_values_are_unchanged() {
    let path = &["system", "jobs", "list"];
    assert_eq!(
        advertised_values(path, "--status <STATUS>"),
        ["pending", "running", "failed", "completed"]
    );
}

#[test]
fn queue_possible_values_are_unchanged() {
    let path = &["system", "jobs", "empty"];
    assert_eq!(
        advertised_values(path, "<QUEUE>"),
        ["pending", "failed", "completed"]
    );
}

#[test]
fn source_possible_values_are_unchanged() {
    let path = &["system", "filesystem", "browse"];
    assert_eq!(
        advertised_values(path, "--as <SOURCE>"),
        [
            "bazarr: The filesystem as the Bazarr process sees it",
            "sonarr: The filesystem as Sonarr sees it",
            "radarr: The filesystem as Radarr sees it"
        ]
    );
}

#[test]
fn time_possible_values_are_unchanged() {
    let path = &["history", "stats"];
    assert_eq!(
        advertised_values(path, "--time-frame <TIME_FRAME>"),
        ["week", "month", "trimester", "year"]
    );
}

#[test]
fn series_possible_values_are_unchanged() {
    let path = &["series", "list"];
    assert_eq!(
        advertised_values(path, "--sort <SORT>"),
        [
            "title: Sort by title",
            "year: Sort by year",
            "episode-file-count: Sort by episode file count",
            "episode-missing-count: Sort by episode missing-subtitle count",
            "profile-id: Sort by language-profile id",
            "created-at: Sort by when the series was added"
        ]
    );
}

#[test]
fn movies_possible_values_are_unchanged() {
    let path = &["movies", "list"];
    assert_eq!(
        advertised_values(path, "--sort <SORT>"),
        [
            "title: Sort by title",
            "year: Sort by year",
            "profile-id: Sort by language-profile id",
            "audio-language: Sort by audio language",
            "created-at: Sort by when the movie was added"
        ]
    );
}

#[test]
fn sync_possible_values_are_unchanged() {
    let path = &["subtitles", "sync"];
    assert_eq!(
        advertised_values(path, "--type <MEDIA_TYPE>"),
        [
            "episode: A Sonarr episode (addressed by its episode id)",
            "movie: A Radarr movie (addressed by its movie id)"
        ]
    );
}

#[test]
fn translate_possible_values_are_unchanged() {
    let path = &["subtitles", "translate"];
    assert_eq!(
        advertised_values(path, "--type <MEDIA_TYPE>"),
        [
            "episode: A Sonarr episode (addressed by its episode id)",
            "movie: A Radarr movie (addressed by its movie id)"
        ]
    );
}

#[test]
fn extract_possible_values_are_unchanged() {
    let path = &["subtitles", "extract"];
    assert_eq!(
        advertised_values(path, "--type <MEDIA_TYPE>"),
        [
            "episode: A Sonarr episode (addressed by its episode id)",
            "movie: A Radarr movie (addressed by its movie id)"
        ]
    );
}

#[test]
fn mod_possible_values_are_unchanged() {
    let path = &["subtitles", "apply-mod"];
    assert_eq!(
        advertised_values(path, "--type <MEDIA_TYPE>"),
        [
            "episode: A Sonarr episode (addressed by its episode id)",
            "movie: A Radarr movie (addressed by its movie id)"
        ]
    );
}
