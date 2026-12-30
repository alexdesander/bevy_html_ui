//! The value parsers of the longhands, by group of properties.

pub(in crate::css) mod border;
pub(in crate::css) mod layout;
pub(super) mod motion;
pub(in crate::css) mod paint;
pub(in crate::css) mod text;

use crate::css::parsing::Fail;

/// Defines the parsers of properties whose value is a single keyword. The type
/// of the keyword and the variant of [`PropertyValue`](super::PropertyValue)
/// have the same name.
macro_rules! keyword_properties {
    ($($parser:ident => $type:ident),+ $(,)?) => {
        $(pub(in crate::css) fn $parser(
            input: &mut ::cssparser::Parser,
        ) -> $crate::css::properties::parse::Parsed {
            $crate::css::values::$type::parse(input)
                .map($crate::css::properties::PropertyValue::$type)
        })+
    };
}
use keyword_properties;

type Parsed = Result<super::PropertyValue, Fail>;
