//! The macro that declares an enum of CSS keywords.

/// Declares an enum with one variant per CSS keyword, and how it is parsed
/// and written.
///
/// A keyword after a `|` is an alias, which computes to the one before it.
/// The `unsupported` keywords are those that CSS has for the property and that
/// are refused as not supported rather than as invalid.
macro_rules! keywords {
    (
        $(#[$meta:meta])*
        $name:ident { $($variant:ident = $css:literal $(| $alias:literal)?),+ $(,)? }
        $(unsupported [$($unsupported:literal),* $(,)?])?
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum $name {
            $(#[doc = concat!("`", $css, "`")] $variant),+
        }

        impl $name {
            /// The keyword as `getComputedStyle` gives it.
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $css),+
                }
            }

            pub(crate) fn from_ident(ident: &str) -> Result<Self, $crate::css::parsing::Fail> {
                $(if ident.eq_ignore_ascii_case($css)
                    $(|| ident.eq_ignore_ascii_case($alias))?
                {
                    return Ok(Self::$variant);
                })+
                $($(if ident.eq_ignore_ascii_case($unsupported) {
                    return Err($crate::css::parsing::Fail::unsupported_keyword(ident));
                })*)?
                Err($crate::css::parsing::Fail::Invalid)
            }

            #[allow(dead_code, reason = "some keyword sets are only parsed as part of a value")]
            pub(crate) fn parse(
                input: &mut ::cssparser::Parser,
            ) -> Result<Self, $crate::css::parsing::Fail> {
                Self::from_ident(input.expect_ident()?)
            }
        }
    };
}

pub(super) use keywords;
