/// Implements [`crate::views::View`] for writes, whose outcome is their receipt, each
/// with the confirmation description its parameters give, if any.
macro_rules! receipt_views {
    ($($op:ty $(=> $describe:expr)?),+ $(,)?) => {
        $(impl $crate::views::View for $op {
            $(fn describe(params: &<Self as bazarr_catalog::Run>::Params) -> String {
                $describe(params)
            })?

            fn outcome(
                output: bazarr_catalog::Receipt,
                _params: &<Self as bazarr_catalog::Run>::Params,
            ) -> $crate::output::Outcome {
                $crate::output::Outcome::Receipt(output)
            }
        })+
    };
}

pub(crate) use receipt_views;

/// Declares `wrap_for` over every operation with a [`crate::views::View`].
///
/// A visitor only knows an operation as some
/// [`bazarr_catalog::cli::CliOperation`], so its [`crate::views::View`] is
/// found by type id.
macro_rules! views {
    ($($op:ty),+ $(,)?) => {
        /// Returns how to wrap the parameters of the operation whose type id
        /// is `id`, or `None` when it has no [`View`].
        pub(crate) fn wrap_for(id: TypeId) -> Option<Wrap> {
            $(if id == TypeId::of::<$op>() {
                return Some(ready::<$op>);
            })+
            None
        }
    };
}

pub(crate) use views;
