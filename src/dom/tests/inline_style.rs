//! Single properties of the `style` attribute.

use super::*;
use crate::{Location, css::parse_declarations};

#[test]
fn style_properties_edit_the_style_attribute_and_keep_the_other_declarations() {
    let mut dom = Dom::new();
    let root = dom.root();
    let a = element(&mut dom, root, "a");
    dom.set_attribute(a, "style", "color: red; MARGIN: 1px; --x: (a; b)")
        .unwrap();
    dom.clear_dirt();
    dom.set_style_property(a, "padding-left", "2px").unwrap();
    assert_eq!(
        dom.attribute(a, "style"),
        Some("color: red; MARGIN: 1px; --x: (a; b); padding-left: 2px")
    );
    assert!(dom.dirt(a).contains(Dirt::STYLE | Dirt::ATTRIBUTE));
    // The old declaration goes; a shorthand takes its longhands along.
    dom.set_style_property(a, "color", "blue").unwrap();
    dom.set_style_property(a, "padding", "3px").unwrap();
    assert_eq!(
        dom.attribute(a, "style"),
        Some("MARGIN: 1px; --x: (a; b); color: blue; padding: 3px")
    );
    dom.remove_style_property(a, "margin").unwrap();
    dom.remove_style_property(a, "--X").unwrap();
    assert_eq!(
        dom.attribute(a, "style"),
        Some("--x: (a; b); color: blue; padding: 3px")
    );
    dom.remove_style_property(a, "--x").unwrap();
    dom.set_style_property(a, "--y", "var(--z, 1px)").unwrap();
    assert_eq!(
        dom.attribute(a, "style"),
        Some("color: blue; padding: 3px; --y: var(--z, 1px)")
    );
}

#[test]
fn an_invalid_style_property_or_value_is_refused_and_changes_nothing() {
    let mut dom = Dom::new();
    let root = dom.root();
    let a = element(&mut dom, root, "a");
    let text = dom.create_text("t").unwrap();
    dom.set_attribute(a, "style", "color: red").unwrap();
    for (property, value) in [
        ("colr", "red"),
        ("color", "1px"),
        ("color", "red; width: 1px"),
        ("color", "red /*"),
        ("color", "\"red"),
        ("width", "calc(1px"),
        ("color", ""),
    ] {
        let error = dom.set_style_property(a, property, value);
        assert!(error.is_err(), "{property}: {value}");
    }
    assert_eq!(dom.attribute(a, "style"), Some("color: red"));
    assert!(dom.set_style_property(text, "color", "red").is_err());
    assert_eq!(
        dom.remove_style_property(text, "color"),
        Err(DomError::NotAnElement)
    );
}

#[test]
fn a_style_attribute_left_open_is_closed_before_a_property_is_added() {
    let mut dom = Dom::new();
    let root = dom.root();
    let a = element(&mut dom, root, "a");
    dom.set_attribute(a, "style", "color: red /* note").unwrap();
    dom.set_style_property(a, "width", "1px").unwrap();
    let style = dom.attribute(a, "style").unwrap();
    assert_eq!(style, "color: red /* note*/; width: 1px");
    let (block, _) = parse_declarations(style, Location::START);
    assert_eq!(block.declarations.len(), 2);
}

#[test]
fn a_shorthand_takes_the_shorthands_for_some_of_its_longhands_along() {
    // As `style.removeProperty` and `style.setProperty` in Chromium 158.
    let mut dom = Dom::new();
    let root = dom.root();
    let a = element(&mut dom, root, "a");
    let style = "border-top: 1px solid red !important; Border-Width: 3px; color: blue";
    dom.set_attribute(a, "style", style).unwrap();
    dom.set_style_property(a, "border", "2px solid green")
        .unwrap();
    assert_eq!(
        dom.attribute(a, "style"),
        Some("color: blue; border: 2px solid green")
    );
    dom.set_attribute(a, "style", style).unwrap();
    dom.remove_style_property(a, "border").unwrap();
    assert_eq!(dom.attribute(a, "style"), Some("color: blue"));
    // A shorthand that sets more than the property's longhands stays.
    dom.set_attribute(a, "style", "border: 1px solid; margin: 0")
        .unwrap();
    dom.remove_style_property(a, "border-top").unwrap();
    dom.remove_style_property(a, "margin-top").unwrap();
    assert_eq!(
        dom.attribute(a, "style"),
        Some("border: 1px solid; margin: 0")
    );
}

#[test]
fn declarations_are_found_by_their_names_as_css_reads_them() {
    let mut dom = Dom::new();
    let root = dom.root();
    let a = element(&mut dom, root, "a");
    dom.set_attribute(
        a,
        "style",
        "/* size */ width: 10px; height/**/: 5px;\n\tw\\69 dth : 1px; color: red",
    )
    .unwrap();
    dom.remove_style_property(a, "width").unwrap();
    assert_eq!(
        dom.attribute(a, "style"),
        Some("height/**/: 5px; color: red")
    );
    // The property is read the same way, so setting it again replaces it.
    dom.set_style_property(a, " color", "blue").unwrap();
    dom.set_style_property(a, "/**/COLOR ", "green").unwrap();
    dom.set_style_property(a, "height", "6px").unwrap();
    assert_eq!(
        dom.attribute(a, "style"),
        Some("/**/COLOR : green; height: 6px")
    );
    dom.remove_style_property(a, "").unwrap();
    dom.remove_style_property(a, "1px").unwrap();
    assert_eq!(
        dom.attribute(a, "style"),
        Some("/**/COLOR : green; height: 6px")
    );
}

#[test]
fn a_no_break_space_before_a_name_stays_part_of_it() {
    let mut dom = Dom::new();
    let root = dom.root();
    let a = element(&mut dom, root, "a");
    // `\u{A0}color` is an unknown property, not `color`.
    dom.set_attribute(a, "style", "\u{A0}color: red; width: 1px")
        .unwrap();
    dom.remove_style_property(a, "color").unwrap();
    dom.set_style_property(a, "height", "2px").unwrap();
    assert_eq!(
        dom.attribute(a, "style"),
        Some("\u{A0}color: red; width: 1px; height: 2px")
    );
}

#[test]
fn a_property_added_after_a_malformed_declaration_still_counts() {
    let declared = |style: &str| -> Vec<String> {
        let (block, _) = parse_declarations(style, Location::START);
        let names = block.declarations.iter();
        names
            .map(|declaration| declaration.property.name().to_owned())
            .collect()
    };
    for (style, before) in [
        // A line break ends the string, so `width` is a declaration.
        ("color: 'red\n; width: 1px", vec!["width"]),
        // An escaped space before the `;`.
        ("--x: a\\ ; width: 1px", vec!["--x", "width"]),
        // A `\` at the end, outside and inside a string.
        ("width: 1px; --x: a\\", vec!["width", "--x"]),
        ("width: 1px; --x: 'a\\", vec!["width", "--x"]),
    ] {
        assert_eq!(declared(style), before, "{style:?}");
        let mut dom = Dom::new();
        let root = dom.root();
        let a = element(&mut dom, root, "a");
        dom.set_attribute(a, "style", style).unwrap();
        dom.set_style_property(a, "height", "2px").unwrap();
        let mut after = before.clone();
        after.push("height");
        let style = dom.attribute(a, "style").unwrap();
        assert_eq!(declared(style), after, "{style:?}");
    }
}
