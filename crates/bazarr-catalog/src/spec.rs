//! What both adapters know about one operation: its names, its safety policy
//! and its CLI and MCP faces.

/// Everything the adapters share about one operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec {
    /// Names the MCP tool (`bazarr_<verb>_<noun>`).
    ///
    /// Unique across the catalogue, so it also names the operation in a
    /// [`Receipt`](crate::Receipt).
    pub name: &'static str,
    /// Sentence-case title, advertised in the MCP tool annotations.
    pub title: &'static str,
    /// One-line summary of what the operation does.
    pub about: &'static str,
    /// Longer help, when the summary is not enough.
    pub long_about: Option<&'static str>,
    /// The safety policy both adapters gate and annotate with.
    pub policy: Policy,
    /// What a destructive operation does to the user's data, for an adapter to
    /// say when it asks to confirm one; `None` for every other operation.
    ///
    /// It says "cannot be undone" only when Bazarr keeps nothing to restore
    /// from.
    pub consequence: Option<&'static str>,
    /// Whether Bazarr answers before it does what was asked for, so success
    /// means the work was accepted, not that it is done.
    pub queued: bool,
    /// Where the operation appears in the CLI, if the CLI exposes it.
    #[cfg(feature = "cli")]
    pub cli: Option<CliFace>,
    /// How the operation appears as an MCP tool, if the server exposes it.
    #[cfg(feature = "mcp")]
    pub mcp: Option<McpFace>,
}

/// An operation's safety policy: the only source of the MCP tool hints and
/// of the CLI's confirmation prompt.
///
/// Only the presets below are used. A read leaves `destructive` unset, which
/// MCP clients read differently from an explicit `false`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    /// The operation changes no state anywhere.
    pub read_only: bool,
    /// Whether the operation's purpose is to remove or rewrite something.
    ///
    /// `Some(true)` is what both adapters confirm before running. A write
    /// meant to add a subtitle (a download, grab, upload, translation or
    /// extraction) is not destructive, even though it can replace a file for
    /// the same language. The help of a download, grab or upload says so.
    /// Running a system task is, because some tasks remove data.
    pub destructive: Option<bool>,
    /// Repeating the operation with the same input has no further effect.
    pub idempotent: bool,
    /// The operation reaches a service outside Bazarr, such as a subtitle
    /// provider, Sonarr or Radarr.
    pub open_world: bool,
}

impl Policy {
    /// Reads Bazarr's own state.
    pub const READ: Self = Self {
        read_only: true,
        destructive: None,
        idempotent: true,
        open_world: false,
    };
    /// Reads through an outside service, such as a subtitle-provider search.
    pub const SEARCH: Self = Self {
        open_world: true,
        ..Self::READ
    };
    /// Changes Bazarr's own state; repeating it changes nothing more.
    pub const CLOSED_UPDATE: Self = Self {
        read_only: false,
        destructive: Some(false),
        idempotent: true,
        open_world: false,
    };
    /// Makes an outside service act: searches and downloads from providers,
    /// webhook tests, and the jobs Bazarr queues.
    pub const EXTERNAL_ACTION: Self = Self {
        read_only: false,
        destructive: Some(false),
        idempotent: false,
        open_world: true,
    };
    /// A [`Policy::CLOSED_UPDATE`] that loses data, such as clearing a
    /// profile.
    pub const DESTRUCTIVE_UPDATE: Self = Self {
        destructive: Some(true),
        ..Self::CLOSED_UPDATE
    };
    /// Rewrites data, such as modding a subtitle file; repeating it changes the
    /// data again.
    pub const DESTRUCTIVE_EDIT: Self = Self {
        idempotent: false,
        ..Self::DESTRUCTIVE_UPDATE
    };
    /// A [`Policy::EXTERNAL_ACTION`] that also loses data.
    pub const DESTRUCTIVE_EXTERNAL_ACTION: Self = Self {
        destructive: Some(true),
        ..Self::EXTERNAL_ACTION
    };
    /// Permanently removes something.
    pub const DELETE: Self = Self {
        read_only: false,
        destructive: Some(true),
        idempotent: true,
        open_world: false,
    };

    /// Returns whether the operation needs confirmation before it runs.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_catalog::Policy;
    ///
    /// assert!(!Policy::READ.is_destructive());
    /// assert!(!Policy::CLOSED_UPDATE.is_destructive());
    /// assert!(Policy::DELETE.is_destructive());
    /// assert!(Policy::DESTRUCTIVE_UPDATE.is_destructive());
    /// ```
    pub const fn is_destructive(self) -> bool {
        matches!(self.destructive, Some(true))
    }
}

/// Where an operation appears in the CLI's command tree.
#[cfg(feature = "cli")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CliFace {
    /// Lists every leaf command that runs the operation, as its path from the root.
    ///
    /// An operation the CLI splits per media kind lists one path per leaf.
    pub paths: &'static [&'static [&'static str]],
    /// A top-level command that runs the operation's first path outside its
    /// group.
    pub shortcut: Option<Shortcut>,
    /// An explicit position among the group's commands; otherwise the
    /// declaration order decides.
    pub display_order: Option<usize>,
    /// Lists runnable command lines, such as `bazarr -o json series list`.
    ///
    /// Each example is shown after the options by the `--help` of the leaf or
    /// shortcut it runs.
    pub examples: &'static [&'static str],
}

/// A top-level command that runs an operation outside its group.
#[cfg(feature = "cli")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    /// The command name.
    pub name: &'static str,
    /// The command's one-line help.
    pub about: &'static str,
}

/// Describes how an operation appears as an MCP tool.
///
/// The tool name and title come from [`Spec::name`] and [`Spec::title`].
#[cfg(feature = "mcp")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McpFace {
    /// The tool description the model reads.
    pub description: &'static str,
}
