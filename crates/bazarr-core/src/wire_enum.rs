//! The `wire_enum!` macro behind every string-coded Bazarr enum.

/// Defines a string-coded enum from its variants' wire strings.
///
/// The first token picks the form:
///
/// - `open`: a response value. The macro appends `Other(String)`, which keeps
///   a value this crate does not know verbatim, so a newer Bazarr never fails
///   a whole response and the value writes back unchanged.
/// - `closed`: a value with a fixed set of spellings; decoding an unknown
///   string is an error.
/// - `request`: an input value sent to Bazarr, closed like `closed`.
///
/// An optional `clap` after the form derives `clap::ValueEnum` behind the
/// `clap` feature. Its spellings are clap's defaults, the kebab-cased variant
/// names; a variant overrides its name or help with a
/// `#[cfg_attr(feature = "clap", value(...))]` attribute, and `Other` is
/// never offered.
///
/// Each variant is written `Variant = "wire",`, optionally with
/// `| "alias"` spellings it also accepts when decoded or parsed. Every form
/// generates `as_str` and `Display` (the canonical wire string), `FromStr`,
/// `Serialize`, `Deserialize`, and `schemars::JsonSchema` behind the
/// `schema` feature: a string enum of the known values for `closed` and
/// `request`, and any string for `open`. Doc comments and other attributes on
/// the enum and its variants pass through.
macro_rules! wire_enum {
    (open clap $($rest:tt)*) => {
        $crate::wire_enum::wire_enum!(@open
            [#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]]
            [#[cfg_attr(feature = "clap", value(skip))]]
            $($rest)*);
    };
    (open $($rest:tt)*) => {
        $crate::wire_enum::wire_enum!(@open [] [] $($rest)*);
    };
    (closed clap $($rest:tt)*) => {
        $crate::wire_enum::wire_enum!(@closed
            [#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]]
            $($rest)*);
    };
    (closed $($rest:tt)*) => {
        $crate::wire_enum::wire_enum!(@closed [] $($rest)*);
    };
    (request clap $($rest:tt)*) => {
        $crate::wire_enum::wire_enum!(@closed
            [#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]]
            $($rest)*);
    };
    (request $($rest:tt)*) => {
        $crate::wire_enum::wire_enum!(@closed [] $($rest)*);
    };
    (@open [$($derive:tt)*] [$($skip:tt)*]
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident = $wire:literal $(| $alias:literal)*,
            )+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        $($derive)*
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant,
            )+
            /// Keeps a value this crate does not recognize, verbatim.
            $($skip)*
            Other(String),
        }

        impl $name {
            /// Returns the wire string: a known variant's canonical spelling,
            /// or an [`Other`](Self::Other) value verbatim.
            #[must_use]
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $wire,)+
                    Self::Other(raw) => raw,
                }
            }

            fn from_known_wire(value: &str) -> Option<Self> {
                match value {
                    $($wire $(| $alias)* => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }

        impl std::str::FromStr for $name {
            type Err = std::convert::Infallible;

            fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
                Ok(Self::from_known_wire(value).unwrap_or_else(|| Self::Other(value.to_owned())))
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
                let value = String::deserialize(deserializer)?;
                Ok(Self::from_known_wire(&value).unwrap_or(Self::Other(value)))
            }
        }

        // The catch-all string branch keeps strict schema clients from rejecting
        // a value Bazarr adds later; the enum branch documents the known ones.
        #[cfg(feature = "schema")]
        impl schemars::JsonSchema for $name {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                std::borrow::Cow::Borrowed(stringify!($name))
            }

            fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({
                    "anyOf": [
                        { "type": "string", "enum": [$($wire),+] },
                        { "type": "string" },
                    ],
                })
            }
        }

        $crate::wire_enum::wire_enum!(@common $name);
    };
    (@closed [$($derive:tt)*]
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident = $wire:literal $(| $alias:literal)*,
            )+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        $($derive)*
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant,
            )+
        }

        impl $name {
            /// Returns the canonical wire string.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $wire,)+
                }
            }

            fn from_known_wire(value: &str) -> Option<Self> {
                match value {
                    $($wire $(| $alias)* => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }

        impl std::str::FromStr for $name {
            type Err = crate::Error;

            /// Parses a wire string or one of its aliases.
            ///
            /// # Errors
            ///
            /// Returns [`Error::InvalidInput`](crate::Error::InvalidInput)
            /// for any other string.
            fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
                Self::from_known_wire(value).ok_or_else(|| {
                    crate::Error::invalid_input(
                        stringify!($name),
                        concat!("expected one of: ", $($wire, ", ",)+)
                            .trim_end_matches(", ")
                            .to_owned(),
                    )
                })
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
                let value = String::deserialize(deserializer)?;
                Self::from_known_wire(&value)
                    .ok_or_else(|| serde::de::Error::unknown_variant(&value, &[$($wire),+]))
            }
        }

        // Inline, so a schema consumer sees the allowed spellings at the field
        // and can reject an unknown value before any request is sent.
        #[cfg(feature = "schema")]
        impl schemars::JsonSchema for $name {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> std::borrow::Cow<'static, str> {
                std::borrow::Cow::Borrowed(stringify!($name))
            }

            fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({ "type": "string", "enum": [$($wire),+] })
            }
        }

        $crate::wire_enum::wire_enum!(@common $name);
    };
    (@common $name:ident) => {
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }
    };
}

pub(crate) use wire_enum;
