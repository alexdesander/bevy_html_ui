//! Checkedness, radio groups, selects and state flags.

use super::*;

#[test]
fn checking_a_radio_unchecks_the_others_of_its_group_in_the_document() {
    let mut dom = body(
        "<input id=a type=radio name=g checked><input id=b type=radio name=g checked>\
         <div><input id=c type=radio name=g></div><input id=d type=radio name=G checked>\
         <input id=e type=radio checked><input id=f type=radio checked>",
    );
    let [a, b, c, d, e, f] = ["a", "b", "c", "d", "e", "f"].map(|name| id(&dom, name));
    // The last checked one in the source wins; names are case-sensitive and
    // radios without a name are groups of their own.
    assert_eq!(
        [a, b, c, d, e, f].map(|n| dom.checked(n)),
        [false, true, false, true, true, true]
    );
    assert!(dom.set_checked(c, true));
    assert_eq!([a, b, c].map(|n| dom.checked(n)), [false, false, true]);
    // A detached radio is a group of its own until it comes back.
    let detached = dom.create_element("input").unwrap();
    dom.set_attribute(detached, "type", "radio").unwrap();
    dom.set_attribute(detached, "name", "g").unwrap();
    dom.set_attribute(detached, "checked", "").unwrap();
    assert!(dom.checked(c) && dom.checked(detached));
    dom.append_child(dom.body().unwrap(), detached).unwrap();
    assert!(!dom.checked(c) && dom.checked(detached));
    // Renaming moves a checked radio into another group.
    dom.set_attribute(b, "name", "G").unwrap();
    dom.set_checked(b, true);
    assert!(!dom.checked(d));
    // A removed checked radio leaves its group without a checked one.
    dom.remove(detached);
    assert!(dom.indeterminate(a) && dom.indeterminate(c));
}

#[test]
fn radios_of_a_group_without_a_checked_one_are_indeterminate() {
    let mut dom = body("<input id=a type=radio name=g><input id=b type=radio name=g>");
    let [a, b] = ["a", "b"].map(|name| id(&dom, name));
    assert!(dom.indeterminate(a) && dom.indeterminate(b));
    dom.set_checked(b, true);
    assert!(!dom.indeterminate(a) && !dom.indeterminate(b));
    dom.set_checked(b, false);
    assert!(dom.indeterminate(a) && dom.indeterminate(b));
}

#[test]
fn a_checked_attribute_moves_checkedness_only_until_it_is_dirty() {
    let mut dom = body("<input id=c type=checkbox>");
    let c = id(&dom, "c");
    dom.set_attribute(c, "checked", "").unwrap();
    assert!(dom.checked(c));
    dom.set_checked(c, false);
    dom.remove_attribute(c, "checked").unwrap();
    dom.set_attribute(c, "checked", "").unwrap();
    assert!(!dom.checked(c));
    assert_eq!(dom.value(c).as_deref(), Some("on"));
    dom.set_value(c, "yes");
    assert_eq!(dom.attribute(c, "value"), Some("yes"));
}

#[test]
fn a_select_selects_the_last_selected_option_else_the_first_enabled_one() {
    let mut dom = body(
        "<select id=s><option disabled>a</option><option id=b>b</option><option id=c value=cv>c</option></select>\
         <select id=t><option selected>a</option><option id=u selected label=U>u</option></select>",
    );
    let [s, b, c, t, u] = ["s", "b", "c", "t", "u"].map(|name| id(&dom, name));
    assert_eq!(dom.selected_index(s), Some(1));
    assert_eq!(dom.value(s).as_deref(), Some("b"));
    assert_eq!(dom.selected_index(t), Some(1));
    assert!(dom.state(u).contains(ElementState::CHECKED));
    assert_eq!(dom.option_label(u), "U");
    assert!(dom.set_value(s, "cv"));
    assert_eq!(dom.selected_index(s), Some(2));
    assert!(
        dom.state(c).contains(ElementState::CHECKED)
            && !dom.state(b).contains(ElementState::CHECKED)
    );
    assert!(dom.set_selected_index(s, None));
    assert_eq!(
        (dom.selected_index(s), dom.value(s).as_deref()),
        (None, Some(""))
    );
    assert!(dom.set_selected_index(s, Some(7)));
    assert_eq!(dom.selected_index(s), None);
    // Removing the selected option selects another.
    dom.remove(u);
    assert_eq!(dom.selected_index(t), Some(0));
    // An option inserted selected takes the selection.
    let option = dom.create_element("option").unwrap();
    dom.set_attribute(option, "selected", "").unwrap();
    dom.append_child(t, option).unwrap();
    assert_eq!(dom.selected_index(t), Some(1));
}

#[test]
#[cfg_attr(debug_assertions, should_panic(expected = "control flags"))]
fn set_state_refuses_the_control_flags() {
    let mut dom = body("<input id=t>");
    let t = id(&dom, "t");
    let before = dom.state(t);
    dom.set_state(t, ElementState::DISABLED, true).unwrap();
    assert_eq!(dom.state(t), before);
}

#[test]
fn the_new_pseudo_classes_follow_attributes_and_values() {
    let mut dom = body(
        "<div id=d></div><button id=b disabled></button><input id=t placeholder=p>\
         <input id=r readonly><input id=x disabled><input id=c type=checkbox>\
         <select id=s><option id=o disabled>a</option></select><progress id=p></progress>\
         <input id=n placeholder=\"&#10;\">",
    );
    let matched = |dom: &Dom, selector: &str| -> Vec<String> {
        let list = crate::css::SelectorList::parse(selector).unwrap();
        dom.query_selector_all(dom.root(), &list)
            .into_iter()
            .filter_map(|node| dom.id(node).map(str::to_owned))
            .collect()
    };
    assert_eq!(matched(&dom, ":enabled"), ["t", "r", "c", "s", "n"]);
    assert_eq!(matched(&dom, ":disabled"), ["b", "x", "o"]);
    assert_eq!(matched(&dom, ":read-write"), ["t", "n"]);
    // Recorded: a placeholder of line breaks only counts.
    assert_eq!(matched(&dom, ":placeholder-shown"), ["t", "n"]);
    assert_eq!(matched(&dom, ":indeterminate"), ["p"]);
    assert!(matched(&dom, ":read-only").contains(&"d".to_owned()));
    assert!(matched(&dom, ":open").is_empty());
    let [t, c] = ["t", "c"].map(|name| id(&dom, name));
    dom.set_value(t, "v");
    dom.set_indeterminate(c, true);
    assert_eq!(matched(&dom, ":placeholder-shown"), ["n"]);
    assert_eq!(matched(&dom, ":indeterminate"), ["c", "p"]);
}
