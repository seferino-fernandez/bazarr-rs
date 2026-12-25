//! Declaration macros the operation modules share.

/// Implements [`crate::cli::CliArgs`] for the action leaves of one kind, each with its
/// own help.
#[cfg(feature = "cli")]
macro_rules! action_args {
    (@long_about $about:literal) => { None };
    (@long_about $about:literal, $more:literal) => {
        Some(concat!($about, ".\n\n", $more).to_owned())
    };
    ($args:ty, $kind:ident, $id:ident = $field:ident:
        $($op:ty => $about:literal $(+ $more:literal)?),+ $(,)?) => {
        $(impl CliArgs<$op> for $args {
            fn help() -> Option<LeafHelp> {
                Some(LeafHelp {
                    about: $about.to_owned(),
                    long_about: action_args!(@long_about $about $(, $more)?),
                })
            }

            fn params(self) -> Result<LibraryActionParams> {
                Ok(LibraryActionParams {
                    media_type: LibraryKind::$kind,
                    $id: Some(self.$field),
                    ..LibraryActionParams::none(LibraryKind::$kind)
                })
            }
        })+
    };
}

#[cfg(feature = "cli")]
pub(crate) use action_args;

/// Declares the arguments of one `system jobs` leaf that runs `action` on a
/// job, with the leaf's help.
#[cfg(feature = "cli")]
macro_rules! job_control_args {
    ($(#[$doc:meta])* $name:ident, $action:ident, $about:literal) => {
        $(#[$doc])*
        #[derive(Debug, clap::Args)]
        pub struct $name {
            /// Job id.
            id: JobId,
        }

        impl CliArgs<ControlSystemJob> for $name {
            fn help() -> Option<LeafHelp> {
                Some(LeafHelp {
                    about: $about.to_owned(),
                    long_about: Some(
                        concat!(
                            $about,
                            ".\n\nBazarr reports success even when the job is not pending, and \
                             then changes nothing; check `bazarr system jobs list`."
                        )
                        .to_owned(),
                    ),
                })
            }

            fn params(self) -> Result<ControlJobParams> {
                Ok(ControlJobParams {
                    id: self.id,
                    action: JobAction::$action,
                })
            }
        }
    };
}

#[cfg(feature = "cli")]
pub(crate) use job_control_args;
