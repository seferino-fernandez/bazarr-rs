/// Defines a `Copy` positive id over [`NonZeroU32`](std::num::NonZeroU32)
/// that is an integer on the wire and in JSON schemas.
macro_rules! positive_id {
    ($(#[$doc:meta])* $name:ident, $field:literal, $example:literal) => {
        $(#[$doc])*
        ///
        /// The id is always positive: parsing, converting or deserializing
        /// `0` or a negative value fails.
        ///
        /// # Examples
        ///
        /// ```
        #[doc = concat!("use bazarr_core::models::", stringify!($name), ";")]
        ///
        #[doc = concat!("let id: ", stringify!($name), " = \"", $example, "\".parse()?;")]
        #[doc = concat!("assert_eq!(id.get(), ", $example, ");")]
        #[doc = concat!("assert_eq!(serde_json::to_string(&id)?, \"", $example, "\");")]
        #[doc = concat!("assert!(\"0\".parse::<", stringify!($name), ">().is_err());")]
        /// # Ok::<(), Box<dyn std::error::Error>>(())
        /// ```
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(std::num::NonZeroU32);

        impl $name {
            /// Wraps `raw`, or returns `None` when it is `0`.
            #[must_use]
            pub const fn new(raw: u32) -> Option<Self> {
                match std::num::NonZeroU32::new(raw) {
                    Some(raw) => Some(Self(raw)),
                    None => None,
                }
            }

            /// Returns the raw upstream id.
            #[must_use]
            pub const fn get(self) -> u32 {
                self.0.get()
            }
        }

        impl TryFrom<i64> for $name {
            type Error = crate::Error;

            /// Converts a raw upstream id.
            ///
            /// # Errors
            ///
            /// Returns [`Error::InvalidInput`](crate::Error::InvalidInput)
            /// when `raw` is not a positive 32-bit integer.
            fn try_from(raw: i64) -> std::result::Result<Self, Self::Error> {
                u32::try_from(raw)
                    .ok()
                    .and_then(Self::new)
                    .ok_or_else(|| crate::Error::invalid_input($field, "must be a positive integer"))
            }
        }

        impl From<$name> for i64 {
            fn from(id: $name) -> Self {
                i64::from(id.get())
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                std::fmt::Display::fmt(&self.0, f)
            }
        }

        impl std::str::FromStr for $name {
            type Err = crate::Error;

            /// Parses a positive decimal integer.
            ///
            /// # Errors
            ///
            /// Returns [`Error::InvalidInput`](crate::Error::InvalidInput)
            /// when `s` is not a positive 32-bit decimal integer.
            fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
                s.parse::<u32>()
                    .ok()
                    .and_then(Self::new)
                    .ok_or_else(|| crate::Error::invalid_input($field, "must be a positive integer"))
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
                serializer.serialize_u32(self.get())
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
                let raw = i64::deserialize(deserializer)?;
                Self::try_from(raw).map_err(serde::de::Error::custom)
            }
        }

        // Inline rather than a `$ref`, so every id field reads as a plain
        // positive integer in a tool schema.
        #[cfg(feature = "schema")]
        impl schemars::JsonSchema for $name {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> std::borrow::Cow<'static, str> {
                std::borrow::Cow::Borrowed(stringify!($name))
            }

            fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({ "type": "integer", "minimum": 1 })
            }
        }
    };
}

pub(crate) use positive_id;
