//! The values of controls.

use super::*;
use crate::dump;

#[test]
fn a_textarea_follows_its_text_until_dirty_and_normalizes_line_breaks() {
    let mut dom = body("<textarea id=t value=ignored placeholder=hint>first</textarea>");
    let t = id(&dom, "t");
    assert!(!dom.state(t).contains(ElementState::PLACEHOLDER_SHOWN));
    dom.set_text_content(t, "").unwrap();
    assert!(dom.state(t).contains(ElementState::PLACEHOLDER_SHOWN));
    dom.set_text_content(t, "a\r\nb\rc").unwrap();
    assert_eq!(dom.value(t).as_deref(), Some("a\nb\nc"));
    let child = dom.first_child(t).unwrap();
    dom.set_text(child, "edited").unwrap();
    assert_eq!(dom.value(t).as_deref(), Some("edited"));
    assert!(dom.set_value(t, "x\r\ny\rz"));
    dom.set_text_content(t, "later").unwrap();
    assert_eq!(dom.value(t).as_deref(), Some("x\ny\nz"));
}

#[test]
fn a_textarea_follows_text_added_moved_and_removed_until_dirty() {
    let mut dom = body("<textarea id=t placeholder=p>a</textarea><textarea id=u></textarea>");
    let (t, u) = (id(&dom, "t"), id(&dom, "u"));
    let more = dom.create_text("\r\nb").unwrap();
    dom.append_child(t, more).unwrap();
    assert_eq!(dom.value(t).as_deref(), Some("a\nb"));
    dom.append_child(u, more).unwrap();
    assert_eq!(dom.value(t).as_deref(), Some("a"));
    assert_eq!(dom.value(u).as_deref(), Some("\nb"));
    let first = dom.first_child(t).unwrap();
    dom.remove(first);
    assert_eq!(dom.value(t).as_deref(), Some(""));
    assert!(dom.state(t).contains(ElementState::PLACEHOLDER_SHOWN));
    // An empty value from Rust is dirty too.
    assert!(dom.set_value(u, ""));
    dom.set_text(more, "c").unwrap();
    assert_eq!(dom.value(u).as_deref(), Some(""));
    // A textarea has no `type`.
    dom.set_attribute(u, "type", "checkbox").unwrap();
    assert_eq!(dom.control_kind(u), Some(ControlKind::Textarea));
}

#[test]
fn a_text_value_follows_its_attribute_until_it_is_dirty_and_loses_line_breaks() {
    let mut dom = body("<input id=t value=\"a&#10;b\" maxlength=1>");
    let t = id(&dom, "t");
    assert_eq!(dom.value(t).as_deref(), Some("ab"));
    dom.set_attribute(t, "value", "c").unwrap();
    assert_eq!(dom.value(t).as_deref(), Some("c"));
    // `maxlength` bounds what the user types, not what Rust sets.
    assert!(dom.set_value(t, "x\r\nyz"));
    assert_eq!(dom.value(t).as_deref(), Some("xyz"));
    dom.set_attribute(t, "value", "d").unwrap();
    assert_eq!(dom.value(t).as_deref(), Some("xyz"));
}

#[test]
fn a_range_is_clamped_and_snapped_as_chromium_does() {
    let cases: &[(&str, &str, &str)] = &[
        ("", "", "50"),
        ("", "7.4", "7"),
        ("", "7.5", "8"),
        ("", "-7.5", "0"),
        ("min=-10", "-7.5", "-7"),
        ("max=5", "9", "5"),
        ("min=10 max=5", "1", "10"),
        ("min=0 max=10 step=3", "10", "9"),
        ("min=0 max=10 step=3", "", "6"),
        ("min=1 max=10 step=3", "3", "4"),
        ("step=any", "7.25", "7.25"),
        ("step=0", "7.4", "7"),
        ("step=-1", "7.4", "7"),
        ("min=0 max=1 step=0.1", "0.35", "0.4"),
        ("value=0.5", "", "0.5"),
        ("value=0.5", "7", "7.5"),
        ("", "1e1", "10"),
        ("", "+5", "50"),
        ("", "5.", "50"),
    ];
    for (attributes, value, expected) in cases {
        let mut dom = body(&format!("<input id=r type=range {attributes}>"));
        let r = id(&dom, "r");
        if !value.is_empty() {
            dom.set_value(r, value);
        }
        assert_eq!(
            dom.value(r).as_deref(),
            Some(*expected),
            "{attributes} {value}"
        );
    }
}

#[test]
fn a_range_with_bounds_near_the_largest_number_stays_finite() {
    let mut dom = body("<input id=r type=range min=-1e308 max=1e308>");
    let r = id(&dom, "r");
    assert_eq!(dom.value(r).as_deref(), Some("0"));
    assert_eq!(dom.control_look(r).unwrap().position, Some(0.5));
    dom.set_value(r, "1e308");
    assert_eq!(dom.control_look(r).unwrap().position, Some(1.0));
}

#[test]
fn a_dirty_range_value_is_clamped_again_when_its_bounds_change() {
    let mut dom = body("<input id=r type=range>");
    let r = id(&dom, "r");
    dom.set_value(r, "90");
    dom.set_attribute(r, "max", "40").unwrap();
    assert_eq!(dom.value(r).as_deref(), Some("40"));
}

/// HTML's type change steps: between kinds whose value is in the value
/// mode (text, password, range), the value and its dirty flag stay, then
/// the new kind sanitizes it.
#[test]
fn a_type_change_between_text_password_and_range_keeps_the_dirty_value() {
    let mut dom = body("<input id=t value=a><input id=r type=range value=10>");
    let (t, r) = (id(&dom, "t"), id(&dom, "r"));
    assert!(dom.set_value(t, "abc"));
    dom.set_attribute(t, "type", "password").unwrap();
    assert_eq!(dom.value(t).as_deref(), Some("abc"));
    // Still dirty: the attribute no longer moves it.
    dom.set_attribute(t, "value", "z").unwrap();
    assert_eq!(dom.value(t).as_deref(), Some("abc"));
    assert!(dom.set_value(r, "70"));
    dom.set_attribute(r, "type", "text").unwrap();
    assert_eq!(dom.value(r).as_deref(), Some("70"));
    // Back to a range, the text is sanitized to a number.
    assert!(dom.set_value(r, "x"));
    dom.set_attribute(r, "type", "range").unwrap();
    assert_eq!(dom.value(r).as_deref(), Some("50"));
}

#[test]
fn a_progress_without_a_value_is_indeterminate_and_its_value_is_clamped() {
    let mut dom = body("<progress id=p max=4></progress>");
    let p = id(&dom, "p");
    assert!(dom.indeterminate(p));
    assert_eq!(dom.value(p).as_deref(), Some("0"));
    dom.set_value(p, "9");
    assert!(!dom.indeterminate(p));
    assert_eq!(dom.value(p).as_deref(), Some("4"));
    dom.set_attribute(p, "max", "-1").unwrap();
    assert_eq!(dom.value(p).as_deref(), Some("1"));
}

#[test]
fn the_value_api_refuses_the_wrong_kinds_without_a_change() {
    let mut dom = body("<div id=d></div><label id=l>x</label><input id=t><select id=s></select>");
    let [d, l, t, s] = ["d", "l", "t", "s"].map(|name| id(&dom, name));
    assert!(!dom.set_value(d, "x") && !dom.set_value(l, "x"));
    assert!(!dom.set_checked(t, true) && !dom.checked(t));
    assert!(!dom.set_indeterminate(t, true) && !dom.indeterminate(t));
    assert!(!dom.set_selected_index(t, Some(0)));
    assert_eq!(
        (dom.value(d), dom.value(l), dom.selected_index(s)),
        (None, None, None)
    );
}

#[test]
fn numbers_print_as_javascript_prints_them() {
    for (number, text) in [
        (0.0, "0"),
        (-0.0, "0"),
        (50.0, "50"),
        (0.1, "0.1"),
        (1e21, "1e+21"),
        (1.5e-7, "1.5e-7"),
        (-2.5, "-2.5"),
    ] {
        assert_eq!(format_number(number), text);
    }
    assert_eq!(parse_number("1."), None);
    assert_eq!(parse_number(".5"), Some(0.5));
    assert_eq!(parse_number(" 1"), None);
    assert_eq!(parse_number("1e999"), None);
}

#[test]
fn the_controls_dump_shows_kind_value_and_checkedness() {
    let dom = body("<input type=checkbox checked><select><option>a</option></select>");
    let dump = dump::controls(&dom);
    assert!(
        dump.contains("input [checked=\"\" type=\"checkbox\"] { Checkbox value=\"on\" checked }"),
        "{dump}"
    );
    assert!(dump.contains("select { Select value=\"a\" }"), "{dump}");
    assert!(
        dump.contains("option { Option value=\"a\" checked }"),
        "{dump}"
    );
}
