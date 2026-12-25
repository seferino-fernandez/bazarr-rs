/// Emits `CASES`, every case listed, and for each `module => CASE` a module
/// holding the two uniform gate tests: `fails_closed_without_yes` and
/// `sends_with_yes`.
macro_rules! gate_tests {
    ($($module:ident => $case:ident),+ $(,)?) => {
        const CASES: &[&Case] = &[$(&$case),+];

        $(
            mod $module {
                #[tokio::test(flavor = "multi_thread")]
                async fn fails_closed_without_yes() {
                    super::assert_fails_closed(&super::$case).await;
                }

                #[tokio::test(flavor = "multi_thread")]
                async fn sends_with_yes() {
                    super::assert_proceeds_with("--yes", &super::$case).await;
                }
            }
        )+
    };
}

pub(crate) use gate_tests;
