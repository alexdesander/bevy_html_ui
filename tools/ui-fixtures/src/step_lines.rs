//! The lines of a fixture about one step, in the format that
//! [`StepRecord`](crate::shared::StepRecord) reads.

use bevy_html_ui::dump::quote;
use serde_json::Value;

use crate::{
    fixture::at_points,
    shared::InputStep,
    values::{list, number, path, push_paths},
};

/// The pseudo-classes that every step has a line for, and their keys in the
/// script's record.
const STATES: [(&str, &str); 5] = [
    (":hover", "hover"),
    (":active", "active"),
    (":focus", "focus"),
    (":focus-visible", "focusVisible"),
    (":focus-within", "focusWithin"),
];

/// The pseudo-classes of controls, in the order of their lines.
const CONTROL_STATES: [&str; 7] = [
    ":checked",
    ":disabled",
    ":enabled",
    ":placeholder-shown",
    ":indeterminate",
    ":read-write",
    ":open",
];

/// The lines for what the recording script found after `step`, or after the
/// load if there is none. `points` are those of the case.
pub fn step_lines(
    step: Option<&InputStep>,
    record: &Value,
    points: &[[f64; 2]],
) -> Result<String, String> {
    let mut out = match step {
        Some(step) => format!("- {step}\n"),
        None => "- load\n".to_owned(),
    };
    for event in list(&record["events"])? {
        event_line(&mut out, event)?;
    }
    for (name, key) in STATES {
        out.push_str(&format!("  {name}"));
        push_paths(&mut out, &record[key])?;
    }
    let active = match &record["activeElement"] {
        Value::Null => "none".to_owned(),
        element => path(element)?,
    };
    out.push_str(&format!("  activeElement {active}\n"));
    for offset in list(&record["offsets"])? {
        offset_line(&mut out, offset)?;
    }
    if !record["at"].is_null() {
        out.push_str("  at");
        push_paths(&mut out, &record["at"])?;
    }
    for (&[x, y], elements) in points.iter().zip(at_points(record, points)?) {
        out.push_str(&format!("  point {} {}:", number(x), number(y)));
        push_paths(&mut out, elements)?;
    }
    if !record["props"].is_null() {
        for prop in list(&record["props"])? {
            let name = prop[1].as_str().ok_or("a property without a name")?;
            let value = prop[2].as_str().ok_or("a property without a value")?;
            out.push_str(&format!("  | {} {name}: {value}\n", path(&prop[0])?));
        }
    }
    // Only a case with controls has these.
    if !record["states"].is_null() {
        control_state_lines(&mut out, &record["states"])?;
        for control in list(&record["controls"])? {
            control_line(&mut out, control)?;
        }
    }
    Ok(out)
}

/// Appends the line of an event, which the script gives as
/// `[type, target, motion, details]`.
fn event_line(out: &mut String, event: &Value) -> Result<(), String> {
    let kind = event[0].as_str().ok_or("an event without a type")?;
    let target = match event[1].as_str() {
        Some(target @ ("window" | "document")) => target.to_owned(),
        _ => path(&event[1]).map_err(|_| format!("`{kind}` went outside the tree"))?,
    };
    out.push_str(&format!("  event {kind} {target}"));
    if let Some(details) = event[3].as_object() {
        if kind == "input" {
            let composing = details
                .get("isComposing")
                .and_then(Value::as_bool)
                .ok_or("missing isComposing")?;
            out.push_str(&format!(" isComposing {composing}"));
        }
        out.push_str(" data ");
        match details.get("data") {
            Some(Value::Null) if kind == "input" => out.push_str("null"),
            Some(Value::String(data)) => quote(out, data),
            _ => return Err(format!("invalid data for {kind}")),
        }
    }
    if !event[2].is_null() {
        motion(out, &event[2])
            .ok_or_else(|| format!("`{kind}` tells no name, elapsed time and pseudo-element"))?;
    }
    out.push('\n');
    Ok(())
}

/// Appends what a transition or animation event tells, which the script gives
/// as `[name, elapsedTime, pseudoElement]`.
fn motion(out: &mut String, motion: &Value) -> Option<()> {
    let name = motion[0]
        .as_str()
        .filter(|name| !name.is_empty() && !name.contains(char::is_whitespace))?;
    let elapsed = motion[1].as_f64()?;
    let pseudo = motion[2].as_str()?;
    out.push_str(&format!(" {name} {}", number(elapsed)));
    if !pseudo.is_empty() {
        out.push_str(&format!(" {pseudo}"));
    }
    Some(())
}

/// Appends the line of a scrolled box, which the script gives as
/// `[element, x, y]`.
fn offset_line(out: &mut String, offset: &Value) -> Result<(), String> {
    let element = match offset[0].as_str() {
        Some("viewport") => "viewport".to_owned(),
        _ => path(&offset[0])?,
    };
    let [x, y] =
        [&offset[1], &offset[2]].map(|side| side.as_f64().ok_or("an offset with a non-number"));
    out.push_str(&format!(
        "  offset {element} {} {}\n",
        number(x?),
        number(y?)
    ));
    Ok(())
}

/// Appends a line for each of [`CONTROL_STATES`].
fn control_state_lines(out: &mut String, states: &Value) -> Result<(), String> {
    let states = list(states)?;
    if states.len() != CONTROL_STATES.len() {
        return Err("the script found another number of control states".into());
    }
    for (name, state) in CONTROL_STATES.iter().zip(states) {
        if state[0] != *name {
            return Err(format!("the script gave `{}` for `{name}`", state[0]));
        }
        if state[1].is_null() {
            return Err(format!(
                "Chromium does not know `{name}`, so the case cannot be recorded"
            ));
        }
        out.push_str(&format!("  {name}"));
        push_paths(out, &state[1])?;
    }
    Ok(())
}

/// Appends the line of a control, in the format that
/// [`ControlRecord`](crate::shared::ControlRecord) reads.
fn control_line(out: &mut String, control: &Value) -> Result<(), String> {
    let element = path(&control["path"]).map_err(|_| "a control outside the tree")?;
    out.push_str(&format!("  control {element}"));
    for name in ["checked", "indeterminate"] {
        match &control[name] {
            Value::Null => {}
            Value::Bool(state) => out.push_str(&format!(" {name} {state}")),
            other => return Err(format!("`{name}` is {other}")),
        }
    }
    if !control["selectedIndex"].is_null() {
        let index = control["selectedIndex"]
            .as_i64()
            .ok_or("a selectedIndex that is no integer")?;
        out.push_str(&format!(" selectedIndex {index}"));
    }
    if !control["selection"].is_null() {
        let selection = match &list(&control["selection"])?[..] {
            [start, end, direction] => (start.as_u64(), end.as_u64(), direction.as_str()),
            _ => (None, None, None),
        };
        let (Some(start), Some(end), Some(direction)) = selection else {
            return Err("a malformed selection".into());
        };
        out.push_str(&format!(" selection {start} {end} {direction}"));
    }
    if !control["scrollLeft"].is_null() {
        let left = control["scrollLeft"]
            .as_f64()
            .ok_or("a scrollLeft that is no number")?;
        out.push_str(&format!(" scrollLeft {}", number(left)));
    }
    let value = control["value"]
        .as_str()
        .ok_or("a control without a value")?;
    out.push_str(" value ");
    quote(out, value);
    out.push('\n');
    Ok(())
}
