//! The command context and its confirmation gate.

use bazarr_catalog::Operation;
use bazarr_core::BazarrClient;

use crate::{Input, Output};

/// Configuration and handles shared by every API command.
pub(crate) struct Ctx<'a> {
    pub(crate) client: BazarrClient,
    pub(crate) yes: bool,
    pub(crate) stdin: &'a mut dyn Input,
    pub(crate) err: &'a mut dyn Output,
}

impl Ctx<'_> {
    /// Confirms operation `O` before its client call when its policy is
    /// destructive.
    pub(crate) fn confirm<O: Operation>(
        &mut self,
        description: &str,
    ) -> Result<(), crate::error::CliError> {
        crate::utils::confirm::confirm_with(
            O::SPEC.policy,
            description,
            self.yes,
            self.stdin,
            self.err,
        )
    }
}
