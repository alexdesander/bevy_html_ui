//! Random changes of controls, compared with documents built afresh.

use super::*;
use crate::{dump, test_support::Random};

const NAMES: &[&str] = &["g", "h", ""];

const ATTRIBUTES: &[&str] = &[
    "checked",
    "selected",
    "disabled",
    "value",
    "name",
    "min",
    "max",
    "step",
    "type",
    "readonly",
    "placeholder",
    "label",
    "size",
    "rows",
    "cols",
];

const VALUES: &[&str] = &[
    "", "1", "3.5", "-2", "abc", "g", "h", "radio", "checkbox", "range", "text", "any",
];

/// A random document of controls with random attributes.
fn random_controls(random: &mut Random) -> Dom {
    let mut html = String::new();
    for _ in 0..1 + random.below(10) {
        match random.below(7) {
            0 | 1 => {
                let kind = random.pick(&["radio", "checkbox", "range", "text"]);
                let name = random.pick(&["g", "h"]);
                let extra = random.pick(&["", " checked", " value=7", " disabled"]);
                html.push_str(&format!("<input type={kind} name={name}{extra}>"));
            }
            2 => {
                html.push_str("<select>");
                for _ in 0..random.below(4) {
                    let extra = random.pick(&["", " selected", " disabled"]);
                    let label = random.below(3);
                    html.push_str(&format!("<option{extra}>o{label}</option>"));
                }
                html.push_str("</select>");
            }
            3 => {
                let extra = random.pick(&["", " value=0.3"]);
                html.push_str(&format!("<progress{extra}></progress>"));
            }
            4 => {
                let extra = random.pick(&["", " placeholder=p", " readonly", " cols=3"]);
                let text = random.pick(&["", "\n", "a\nb", "x\r\n&lt;"]);
                html.push_str(&format!("<textarea{extra}>{text}</textarea>"));
            }
            5 => html.push_str("<div><input type=radio name=g checked></div>"),
            _ => html.push_str("<button>b</button>"),
        }
    }
    body(&html)
}

/// The tree a parser builds from the attributes of `dom`, with the values
/// of `dom`'s controls given through the API.
fn rebuilt(dom: &Dom) -> Dom {
    let mut fresh = Dom::new();
    let mut pairs = vec![(dom.root(), fresh.root())];
    let mut next = 0;
    while let Some(&(node, copy)) = pairs.get(next) {
        next += 1;
        for child in dom.children(node).collect::<Vec<_>>() {
            let new = match dom.kind(child) {
                Some(crate::NodeKind::Text(text)) => fresh.create_text(text).unwrap(),
                Some(crate::NodeKind::Element { tag }) => {
                    let new = fresh.create_element(tag).unwrap();
                    for (name, value) in dom.attributes(child) {
                        fresh.set_attribute(new, name, value).unwrap();
                    }
                    new
                }
                _ => continue,
            };
            fresh.append_child(copy, new).unwrap();
            pairs.push((child, new));
        }
    }
    for &(node, copy) in &pairs {
        match dom.control_kind(node) {
            Some(
                ControlKind::Text
                | ControlKind::Textarea
                | ControlKind::Password
                | ControlKind::Range,
            ) => {
                fresh.set_value(copy, &dom.value(node).unwrap());
            }
            Some(ControlKind::Checkbox) => {
                fresh.set_checked(copy, dom.checked(node));
                let indeterminate = dom.state(node).contains(ElementState::INDETERMINATE);
                fresh.set_indeterminate(copy, indeterminate);
            }
            _ => {}
        }
    }
    // The checked radios last, so that none unchecks another.
    for &(node, copy) in &pairs {
        if dom.control_kind(node) == Some(ControlKind::Radio) {
            fresh.set_checked(copy, false);
        }
    }
    for &(node, copy) in &pairs {
        if dom.control_kind(node) == Some(ControlKind::Radio) && dom.checked(node) {
            fresh.set_checked(copy, true);
        }
        if dom.control_kind(node) == Some(ControlKind::Select) {
            fresh.set_selected_index(copy, dom.selected_index(node));
        }
    }
    fresh
}

fn states(dom: &Dom) -> Vec<ElementState> {
    dom.descendants(dom.root())
        .map(|node| dom.state(node))
        .collect()
}

#[test]
fn random_attribute_and_value_changes_leave_the_state_a_fresh_build_with_the_values_has() {
    for seed in 0..300 {
        let mut random = Random::new(seed);
        let mut dom = random_controls(&mut random);
        let mut log = Vec::new();
        for _ in 0..12 {
            let nodes: Vec<NodeId> = dom
                .descendants(dom.root())
                .filter(|&node| dom.control_kind(node).is_some())
                .collect();
            if nodes.is_empty() {
                break;
            }
            let node = nodes[random.below(nodes.len())];
            match random.below(8) {
                0 => {
                    let (name, value) = (random.pick(ATTRIBUTES), random.pick(VALUES));
                    let _ = dom.set_attribute(node, name, value);
                    log.push(format!("set {name}={value}"));
                }
                1 => {
                    let name = random.pick(ATTRIBUTES);
                    let _ = dom.remove_attribute(node, name);
                    log.push(format!("remove {name}"));
                }
                2 => {
                    let value = random.pick(VALUES);
                    dom.set_value(node, value);
                    log.push(format!("value {value}"));
                }
                3 => {
                    dom.set_checked(node, random.below(2) == 0);
                    log.push("checked".into());
                }
                4 => {
                    dom.set_selected_index(node, Some(random.below(4)).filter(|&i| i < 3));
                    log.push("selected index".into());
                }
                5 if dom.control_kind(node) == Some(ControlKind::Textarea) => {
                    let text = random.pick(&["", "x\r\ny", "z"]);
                    let _ = match (random.below(3), dom.first_child(node)) {
                        (0, Some(child)) => dom.set_text(child, text),
                        (1, Some(child)) => {
                            dom.remove(child);
                            Ok(())
                        }
                        (_, _) => {
                            let child = dom.create_text(text).unwrap();
                            dom.append_child(node, child)
                        }
                    };
                    log.push(format!("content {text:?}"));
                }
                5 | 6 => {
                    dom.remove(node);
                    log.push("remove".into());
                }
                _ => {
                    let name = random.pick(NAMES);
                    let input = dom.create_element("input").unwrap();
                    let _ = dom.set_attribute(input, "type", "radio");
                    let _ = dom.set_attribute(input, "name", name);
                    let _ = dom.set_attribute(input, "checked", "");
                    let _ = dom.append_child(dom.body().unwrap(), input);
                    log.push(format!("new radio {name}"));
                }
            }
            let fresh = rebuilt(&dom);
            assert_eq!(
                (dump::controls(&dom), states(&dom)),
                (dump::controls(&fresh), states(&fresh)),
                "seed {seed}: {}",
                log.join(", ")
            );
        }
    }
}
