//! Converts what a control writes to the type of the data it goes into.

use std::{any::TypeId, borrow::Cow};

use bevy_reflect::{
    PartialReflect, TypeInfo,
    enums::{DynamicEnum, DynamicVariant, EnumInfo, VariantInfo},
    tuple::DynamicTuple,
};
use smol_str::SmolStr;

use super::{WriteError, WriteErrorKind, WriteValue, no_type_info};
use crate::{
    bind::reflect::is_option,
    controls::{format_number, parse_number},
};

type Converted = Result<Box<dyn PartialReflect>, WriteError>;

/// `value` as a value of the type that `info` describes.
pub(super) fn to_type(info: &TypeInfo, value: &WriteValue) -> Converted {
    let id = info.type_id();
    macro_rules! integers {
        ($($type:ty),*) => {
            $(if id == TypeId::of::<$type>() {
                return to_integer::<$type>(value, stringify!($type));
            })*
        };
    }
    integers!(
        i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize
    );
    if id == TypeId::of::<f64>() {
        return Ok(Box::new(number(value)?));
    }
    if id == TypeId::of::<f32>() {
        return to_f32(value);
    }
    if id == TypeId::of::<bool>() {
        return to_bool(value);
    }
    if id == TypeId::of::<String>() {
        return Ok(Box::new(text(value)?.to_owned()));
    }
    if id == TypeId::of::<SmolStr>() {
        return Ok(Box::new(SmolStr::new(text(value)?)));
    }
    if id == TypeId::of::<Cow<'static, str>>() {
        let text = text(value)?.to_owned();
        return Ok(Box::new(Cow::<'static, str>::Owned(text)));
    }
    match info {
        TypeInfo::Enum(info) if is_option(info.type_path()) => to_some(info, value),
        TypeInfo::Enum(info) => to_variant(info, value),
        _ => Err(wrong_type(format!(
            "`{}` takes no value of a control",
            info.type_path()
        ))),
    }
}

fn wrong_type(message: impl Into<String>) -> WriteError {
    WriteError::new(WriteErrorKind::Type, message)
}

fn does_not_fit(number: f64, type_name: &str) -> WriteError {
    WriteError::new(
        WriteErrorKind::Range,
        format!("{} does not fit in {type_name}", format_number(number)),
    )
}

fn to_integer<T: PartialReflect + TryFrom<i128>>(value: &WriteValue, type_name: &str) -> Converted {
    let number = number(value)?;
    // NaN and the infinities have a fraction of NaN.
    if number.fract() != 0.0 {
        return Err(WriteError::new(
            WriteErrorKind::Range,
            format!("{} is not an integer", format_number(number)),
        ));
    }
    // The bound is a power of two, so the cast below is exact.
    if number.abs() >= 2f64.powi(127) {
        return Err(does_not_fit(number, type_name));
    }
    match T::try_from(number as i128) {
        Ok(integer) => Ok(Box::new(integer)),
        Err(_) => Err(does_not_fit(number, type_name)),
    }
}

fn to_f32(value: &WriteValue) -> Converted {
    let number = number(value)?;
    let narrow = number as f32;
    if !narrow.is_finite() {
        return Err(does_not_fit(number, "f32"));
    }
    Ok(Box::new(narrow))
}

fn to_bool(value: &WriteValue) -> Converted {
    let on = match value {
        WriteValue::Bool(on) => *on,
        WriteValue::Text(text) | WriteValue::Typed(text) if text == "true" => true,
        WriteValue::Text(text) | WriteValue::Typed(text) if text == "false" => false,
        _ => {
            return Err(wrong_type(
                "only a boolean, `true` or `false` goes into a bool",
            ));
        }
    };
    Ok(Box::new(on))
}

/// `Some` of the value, for the `Option` that `info` describes.
fn to_some(info: &EnumInfo, value: &WriteValue) -> Converted {
    let content = match info.variant("Some") {
        Some(VariantInfo::Tuple(some)) => some.field_at(0).and_then(|field| field.type_info()),
        _ => None,
    };
    let content = content.ok_or_else(|| no_type_info(info.type_path()))?;
    let mut fields = DynamicTuple::default();
    fields.insert_boxed(to_type(content, value)?);
    let some = DynamicEnum::new("Some", DynamicVariant::Tuple(fields));
    Ok(Box::new(some))
}

/// The variant without fields that the value names.
fn to_variant(info: &EnumInfo, value: &WriteValue) -> Converted {
    let name = text(value)?;
    match info.variant(name) {
        Some(VariantInfo::Unit(_)) => Ok(Box::new(DynamicEnum::new(name, DynamicVariant::Unit))),
        Some(_) => Err(wrong_type(format!(
            "the variant `{name}` of {} has fields",
            info.type_path()
        ))),
        None => Err(WriteError::new(
            WriteErrorKind::Variant,
            format!("{} has no variant `{name}`", info.type_path()),
        )),
    }
}

/// The value as a number, for a number field.
fn number(value: &WriteValue) -> Result<f64, WriteError> {
    match value {
        WriteValue::Number(number) => Ok(*number),
        WriteValue::Typed(text) => parse_number(text).ok_or_else(|| {
            WriteError::new(
                WriteErrorKind::Unfinished,
                format!("`{text}` is no number yet"),
            )
        }),
        WriteValue::Text(text) => {
            parse_number(text).ok_or_else(|| wrong_type(format!("`{text}` is not a number")))
        }
        WriteValue::Bool(_) => Err(wrong_type("a boolean does not go into a number")),
    }
}

/// The value as text, for a text field or the name of a variant.
fn text(value: &WriteValue) -> Result<&str, WriteError> {
    match value {
        WriteValue::Text(text) | WriteValue::Typed(text) => Ok(text),
        WriteValue::Number(number) => Err(wrong_type(format!(
            "the number {} does not go into text",
            format_number(*number)
        ))),
        WriteValue::Bool(_) => Err(wrong_type("a boolean does not go into text")),
    }
}
