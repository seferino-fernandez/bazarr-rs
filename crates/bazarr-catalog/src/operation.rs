//! The [`Operation`] trait and the [`Visitor`] that walks every operation.

use crate::Spec;

/// One Bazarr operation the adapters expose: a zero-sized type whose
/// [`Spec`] is its single declaration.
pub trait Operation: 'static {
    /// The operation's names, policy and adapter faces.
    const SPEC: Spec;
}

/// Receives every operation of the catalogue, in [`visit`](crate::visit())
/// order.
pub trait Visitor {
    /// Visits each operation once.
    fn operation<O: Operation>(&mut self) {}

    /// Visits each CLI leaf command of an operation, right after [`Visitor::operation`].
    ///
    /// Receives the leaf's command path and the arguments type that parses it.
    #[cfg(feature = "cli")]
    fn cli<O: crate::cli::CliOperation, A: crate::cli::CliArgs<O>>(
        &mut self,
        _path: &'static [&'static str],
    ) {
    }

    /// Visits each operation exposed as an MCP tool, right after [`Visitor::operation`].
    #[cfg(feature = "mcp")]
    fn mcp<O: crate::McpOperation>(&mut self) {}
}
