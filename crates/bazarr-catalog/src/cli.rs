//! The CLI face of each operation: the clap arguments of every leaf command
//! and how they become the operation's [`Run::Params`](crate::Run::Params).

mod args;
mod leaf;

pub(crate) use args::{
    DownloadWording, ExistingWording, GrabWording, TranslateWording, UploadWording, tri_state,
    wire_id,
};
pub use args::{
    EpisodeKind, EpisodeRef, EpisodeTarget, FlagWording, IdFilterPagingArgs, KindLeaf, LeafKind,
    LibraryListArgs, LibraryListKind, MediaArgs, MovieKind, MovieTarget, PagingArgs, SeriesKind,
    SeriesTarget, SubtitleFlagArgs,
};
pub use leaf::{CliArgs, CliOperation, LeafHelp};
pub(crate) use leaf::{leaf, rejected};
