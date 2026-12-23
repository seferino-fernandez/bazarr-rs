/// Declares each fixture's constant and its row in [`crate::testing::fixtures::ALL`].
macro_rules! fixtures {
    ($($name:ident = $file:literal, $method:ident $route:literal $(| $more:literal)*;)*) => {
        $(
            #[doc = concat!(
                "Answers `", stringify!($method), " ", $route, "`",
                $(" and `", stringify!($method), " ", $more, "`",)*
                " (`", $file, ".json`)."
            )]
            pub const $name: &str = include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/v1.6.2/",
                $file,
                ".json"
            ));
        )*

        /// Lists every fixture with the method and routes it answers.
        pub static ALL: &[Fixture] = &[$(Fixture {
            name: $file,
            method: Method::$method,
            routes: &[$route $(, $more)*],
            body: $name,
        }),*];
    };
}

pub(crate) use fixtures;
