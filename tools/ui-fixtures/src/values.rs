//! Values of the scripts' results, as fixtures write them.

use serde_json::Value;

use crate::shared::path_text;

pub fn list(value: &Value) -> Result<&Vec<Value>, String> {
    value
        .as_array()
        .ok_or_else(|| format!("expected a list, found {value}"))
}

/// A path of child indices, as `0/1/3`.
pub fn path(value: &Value) -> Result<String, String> {
    let indices = list(value)?
        .iter()
        .map(|index| {
            let index = index.as_u64().and_then(|index| usize::try_from(index).ok());
            index.ok_or_else(|| format!("a path with a non-index: {value}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(path_text(&indices))
}

/// Appends each path of the list `paths` after a space, and ends the line.
pub fn push_paths(out: &mut String, paths: &Value) -> Result<(), String> {
    for element in list(paths)? {
        out.push(' ');
        out.push_str(&path(element)?);
    }
    out.push('\n');
    Ok(())
}

/// A number in the shortest form that parses back to it, with `-0` as `0`.
pub fn number(number: f64) -> String {
    if number == 0.0 {
        "0".to_owned()
    } else {
        number.to_string()
    }
}

/// A rectangle as `x y width height`.
pub fn rect(value: &Value) -> Result<String, String> {
    let numbers = list(value)?
        .iter()
        .map(|side| {
            Ok(number(
                side.as_f64().ok_or("a rectangle with a non-number")?,
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(numbers.join(" "))
}
