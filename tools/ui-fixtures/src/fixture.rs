//! The fixture of a case after its load, in the format that
//! [`Fixture`](crate::shared::Fixture) reads.

use bevy_html_ui::dump::{escape_name, quote};
use serde_json::Value;

use crate::{
    shared::fixture_header,
    values::{list, number, path, push_paths, rect},
};

/// The fixture's text for the recording script's `result`.
///
/// It has the header, then the tree as `bevy_html_ui::dump::tree` prints
/// it, with computed properties and, unless `tree_only`, with boxes. Then come
/// the matches of each selector, and the elements at each of `points`, topmost
/// first.
pub fn fixture(
    version: &str,
    result: &Value,
    selectors: &[String],
    points: &[[f64; 2]],
    tree_only: bool,
) -> Result<String, String> {
    let mut out = fixture_header(version) + "\n";
    for node in list(&result["tree"])? {
        write_node(&mut out, node, 0, tree_only)?;
    }
    let matches = list(&result["selectors"])?;
    for (selector, matched) in selectors.iter().zip(matches) {
        out.push_str(&format!("? {selector}\n"));
        if matched.is_null() {
            out.push_str("! invalid\n");
            continue;
        }
        for found in list(matched)? {
            out.push_str(&path(found)?);
            out.push('\n');
        }
    }
    if points.is_empty() {
        return Ok(out);
    }
    for ([x, y], elements) in points.iter().zip(at_points(result, points)?) {
        out.push_str(&format!("at {} {}:", number(*x), number(*y)));
        push_paths(&mut out, elements)?;
    }
    Ok(out)
}

/// The lists of elements that the script found at each of `points`.
pub fn at_points<'a>(result: &'a Value, points: &[[f64; 2]]) -> Result<&'a Vec<Value>, String> {
    let found = list(&result["points"])?;
    if found.len() != points.len() {
        return Err("the script found elements for another number of points".into());
    }
    Ok(found)
}

fn write_node(out: &mut String, node: &Value, depth: usize, tree_only: bool) -> Result<(), String> {
    let indent = "  ".repeat(depth);
    out.push_str(&indent);
    if let Some(text) = node["text"].as_str() {
        quote(out, text);
        let rects = list(&node["rects"])?
            .iter()
            .map(rect)
            .collect::<Result<Vec<_>, _>>()?;
        if !rects.is_empty() && !tree_only {
            out.push_str(&format!(" @ {}", rects.join("; ")));
        }
        out.push('\n');
        return Ok(());
    }

    out.push_str(node["tag"].as_str().ok_or("a node without a tag")?);
    write_attributes(out, &node["attributes"])?;
    if !node["rect"].is_null() && !tree_only {
        out.push_str(&format!(" @ {}", rect(&node["rect"])?));
    }
    out.push('\n');
    for prop in list(&node["props"])? {
        let name = prop[0].as_str().ok_or("a property without a name")?;
        let value = prop[1].as_str().ok_or("a property without a value")?;
        out.push_str(&format!("{indent}  | {name}: {value}\n"));
    }
    for child in list(&node["children"])? {
        write_node(out, child, depth + 1, tree_only)?;
    }
    Ok(())
}

/// Appends the id as `#id`, each class once as `.class`, and the other
/// attributes sorted by name as ` [name="value" ...]`.
fn write_attributes(out: &mut String, attributes: &Value) -> Result<(), String> {
    let mut named = Vec::new();
    for attribute in list(attributes)? {
        let name = attribute[0].as_str().ok_or("an attribute without a name")?;
        let value = attribute[1]
            .as_str()
            .ok_or("an attribute without a value")?;
        named.push((name, value));
    }
    if let Some((_, id)) = named.iter().find(|(name, _)| *name == "id")
        && !id.is_empty()
    {
        out.push('#');
        escape_name(out, id);
    }
    if let Some((_, class)) = named.iter().find(|(name, _)| *name == "class") {
        let mut classes: Vec<&str> = Vec::new();
        for class in class.split(['\t', '\n', '\x0C', '\r', ' ']) {
            if !class.is_empty() && !classes.contains(&class) {
                classes.push(class);
            }
        }
        for class in classes {
            out.push('.');
            escape_name(out, class);
        }
    }
    named.retain(|(name, _)| !matches!(*name, "id" | "class"));
    named.sort_unstable();
    for (index, (name, value)) in named.iter().enumerate() {
        out.push_str(if index == 0 { " [" } else { " " });
        out.push_str(name);
        out.push('=');
        quote(out, value);
    }
    if !named.is_empty() {
        out.push(']');
    }
    Ok(())
}

/// Fails if the tree that Chromium built has a `script` element or an
/// attribute whose name starts with `on` in any case, as those of event
/// handlers do. Chromium runs them and this crate does not. The recording
/// script itself is not in the tree.
pub fn scripted_node(node: &Value) -> Result<(), String> {
    let Some(tag) = node["tag"].as_str() else {
        return Ok(());
    };
    if tag.eq_ignore_ascii_case("script") {
        return Err("a case holds no <script>".into());
    }
    for attribute in list(&node["attributes"])? {
        let name = attribute[0].as_str().unwrap_or_default();
        if name
            .get(..2)
            .is_some_and(|start| start.eq_ignore_ascii_case("on"))
        {
            return Err(format!(
                "a case holds no event-handler attribute (`{name}` on <{tag}>)"
            ));
        }
    }
    list(&node["children"])?.iter().try_for_each(scripted_node)
}
