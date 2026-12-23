macro_rules! handles {
    ($($(#[$doc:meta])* $accessor:ident => $name:ident;)+) => {
        $(
            $(#[$doc])*
            #[derive(Debug, Clone, Copy)]
            pub struct $name<'a> {
                pub(crate) client: &'a BazarrClient,
            }
        )+

        impl BazarrClient {
            $(
                $(#[$doc])*
                #[must_use]
                pub const fn $accessor(&self) -> $name<'_> {
                    $name { client: self }
                }
            )+
        }
    };
}

pub(crate) use handles;
