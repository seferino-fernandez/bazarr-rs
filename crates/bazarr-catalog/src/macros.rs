//! The declaration macro behind every operation type in [`ops`](crate::ops).

/// Declares one operation as a zero-sized type and its [`Spec`](crate::Spec).
///
/// `about` doubles as the type's documentation. A destructive operation, and no
/// other, states its `consequence`. Each `cli` entry is one leaf
/// command path and the `CliArgs` type that parses it; `shortcut` names a
/// top-level alias of the first path and its help; `examples` are runnable
/// command lines, each shown by the `--help` of the leaf or shortcut it runs.
macro_rules! operation {
    (
        $ty:ident {
            name: $name:literal,
            title: $title:literal,
            about: $about:literal,
            $(long_about: $long_about:literal,)?
            policy: $policy:ident,
            $(consequence: $consequence:literal,)?
            queued: $queued:literal,
            cli: [$([$($segment:literal),+ $(,)?] => $args:ty),+ $(,)?],
            $(shortcut: ($shortcut:literal, $shortcut_about:literal),)?
            $(examples: [$($example:literal),+ $(,)?],)?
            mcp: $description:literal $(,)?
        }
    ) => {
        #[doc = $about]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        pub struct $ty;

        impl $crate::Operation for $ty {
            const SPEC: $crate::Spec = $crate::Spec {
                name: $name,
                title: $title,
                about: $about,
                long_about: $crate::macros::operation!(@option $($long_about)?),
                policy: $crate::Policy::$policy,
                consequence: $crate::macros::operation!(@option $($consequence)?),
                queued: $queued,
                #[cfg(feature = "cli")]
                cli: Some($crate::CliFace {
                    paths: &[$(&[$($segment),+]),+],
                    shortcut: $crate::macros::operation!(
                        @shortcut $($shortcut, $shortcut_about)?
                    ),
                    display_order: None,
                    examples: &[$($($example),+)?],
                }),
                #[cfg(feature = "mcp")]
                mcp: Some($crate::McpFace {
                    description: $description,
                }),
            };
        }

        #[cfg(feature = "cli")]
        impl $crate::cli::CliOperation for $ty {
            fn leaves(visitor: &mut impl $crate::Visitor) {
                $($crate::cli::leaf::<Self, $args>(visitor, &[$($segment),+]);)+
            }
        }
    };
    (@option) => {
        None
    };
    (@option $value:literal) => {
        Some($value)
    };
    (@shortcut) => {
        None
    };
    (@shortcut $shortcut:literal, $about:literal) => {
        Some($crate::Shortcut {
            name: $shortcut,
            about: $about,
        })
    };
}

pub(crate) use operation;

#[cfg(feature = "mcp")]
/// Implements [`crate::McpOperation`] for operations whose tool takes the
/// operation's own parameters and returns its own output.
macro_rules! plain {
    ($($op:ty),+ $(,)?) => {
        $(
            impl McpOperation for $op {
                type Args = <Self as Run>::Params;
                type Shape = ();
                type Result = <Self as Run>::Output;

                fn params(args: Self::Args) -> Result<(Self::Params, ())> {
                    Ok((args, ()))
                }

                fn result(output: Self::Output, (): ()) -> Self::Result {
                    output
                }
            }
        )+
    };
}

#[cfg(feature = "mcp")]
pub(crate) use plain;

#[cfg(feature = "mcp")]
/// Implements [`crate::McpOperation`] for a list tool that Bazarr does not page,
/// whose operation takes `params` and returns every record as a `Vec`.
///
/// `compact` returns compact views unless `verbose` is set; `whole` returns
/// whole records.
macro_rules! sliced {
    (compact $op:ty, $params:expr) => {
        impl $crate::mcp::McpOperation for $op {
            type Args = $crate::mcp::ListArgs;
            type Shape = $crate::mcp::ListArgs;
            type Result = $crate::mcp::Items<
                $crate::mcp::Record<<<Self as $crate::Run>::Output as IntoIterator>::Item>,
            >;

            fn params(args: Self::Args) -> $crate::Result<(Self::Params, Self::Shape)> {
                Ok(($params, args))
            }

            fn result(output: Self::Output, args: Self::Shape) -> Self::Result {
                args.window().slice(output).records(args.verbose)
            }
        }
    };
    (whole $op:ty, $params:expr) => {
        impl $crate::mcp::McpOperation for $op {
            type Args = $crate::mcp::PageArgs;
            type Shape = $crate::mcp::Window;
            type Result = $crate::mcp::Items<<<Self as $crate::Run>::Output as IntoIterator>::Item>;

            fn params(args: Self::Args) -> $crate::Result<(Self::Params, Self::Shape)> {
                Ok(($params, args.window()))
            }

            fn result(output: Self::Output, window: Self::Shape) -> Self::Result {
                window.slice(output)
            }
        }
    };
}

#[cfg(feature = "mcp")]
pub(crate) use sliced;
