//! Form controls: their values, states and default look.

use super::*;

/// A sheet for controls. It changes their fonts and sizes, takes their default
/// look away, and styles their states.
const CONTROL_SHEET: &str = "input, select, button { font-family: Ahem } \
    .n { appearance: none } .w { width: 40px } .b { background-color: rgb(9, 9, 9) } \
    .f { font-size: 20px } progress::-webkit-progress-value { background-color: rgb(0, 0, 200) } \
    input:checked + * { color: rgb(200, 0, 0) } :disabled { opacity: 0.5 } \
    :indeterminate { margin-left: 3px } input::before { content: 'x' } \
    :placeholder-shown { padding-left: 4px } :read-write { border-color: lime }";

/// Makes one random change to a control: to its value, its attributes, its
/// classes or its text.
fn change_control(random: &mut Random, document: &mut Document, log: &mut Vec<String>) {
    let dom = document.dom_mut();
    let nodes: Vec<NodeId> = dom
        .descendants(dom.root())
        .filter(|&node| dom.control_kind(node).is_some())
        .collect();
    if nodes.is_empty() {
        return;
    }
    let node = nodes[random.below(nodes.len())];
    let values = ["", "1", "xxx", "70", "o1", "-5"];
    match random.below(8) {
        0 => {
            let value = random.pick(&values);
            dom.set_value(node, value);
            log.push(format!("value {value:?} of {node:?}"));
        }
        1 => {
            dom.set_checked(node, random.below(2) == 0);
            log.push(format!("check {node:?}"));
        }
        2 => {
            dom.set_indeterminate(node, random.below(2) == 0);
            log.push(format!("indeterminate {node:?}"));
        }
        3 => {
            let index = Some(random.below(3)).filter(|&index| index < 2);
            dom.set_selected_index(node, index);
            log.push(format!("select {index:?} of {node:?}"));
        }
        4 => {
            let class = random.pick(&["n", "w", "b", "f"]);
            let on = random.below(2) == 0;
            let _ = dom.toggle_class(node, class, on);
            log.push(format!("class {class} {on} of {node:?}"));
        }
        5 => {
            let name = random.pick(&["disabled", "checked", "placeholder", "size", "max", "label"]);
            let value = random.pick(&values);
            let _ = if random.below(3) == 0 {
                dom.remove_attribute(node, name)
            } else {
                dom.set_attribute(node, name, value)
            };
            log.push(format!("attribute {name}={value:?} of {node:?}"));
        }
        6 => {
            let text = dom
                .descendants(node)
                .find(|&below| dom.text(below).is_some());
            if let Some(text) = text {
                let text_value = random.pick(&values);
                let _ = dom.set_text(text, text_value);
                log.push(format!("text {text_value:?} in {node:?}"));
            }
        }
        _ => {
            let kind = random.pick(&["radio", "checkbox", "range", "text", "password"]);
            let _ = dom.set_attribute(node, "type", kind);
            log.push(format!("type {kind} of {node:?}"));
        }
    }
}

#[test]
fn random_value_and_attribute_changes_of_controls_equal_fresh_builds() {
    let source = "<div><input id=a placeholder=p><input type=checkbox><input type=radio name=g checked>\
                  <input type=radio name=g><span>s</span></div><select><option>o1</option>\
                  <option>xxxx</option></select><progress value=0.25></progress><progress></progress>\
                  <input type=range><button>b</button><label>l</label>";
    for seed in 0..120 {
        let mut random = Random::new(seed);
        let mut fonts = TestFonts::ahem();
        let sheets = vec![crate::test_support::sheet(CONTROL_SHEET)];
        let document_source =
            format!("<!DOCTYPE html>\n<html><head></head><body>{source}</body></html>");
        let mut document = Document::new(html::parse(&document_source).unwrap().dom);
        document.set_sheets(sheets.clone());
        document.set_viewport(VIEWPORTS[random.below(VIEWPORTS.len())]);
        document.update(&mut fonts.env());
        let mut log = Vec::new();
        for _ in 0..6 {
            for _ in 0..1 + random.below(3) {
                change_control(&mut random, &mut document, &mut log);
            }
            checked_update(&mut document, &mut fonts)
                .and_then(|()| compare(&document, &sheets, &mut fonts))
                .unwrap_or_else(|error| {
                    panic!("seed {seed}, after\n  {}\n{error}", log.join("\n  "))
                });
        }
    }
}

#[test]
fn checkedness_a_range_value_and_accent_color_repaint_without_layout() {
    let css = "input { accent-color: rgb(1, 2, 3) } .hot { accent-color: rgb(200, 0, 0) }";
    let (mut document, mut fonts, sheets) =
        updated(css, "<input type=checkbox id=c><input type=range id=r>");
    let id = |document: &Document, id: &str| document.dom().element_by_id(id).unwrap();
    let (c, r) = (id(&document, "c"), id(&document, "r"));
    for step in 0..3 {
        let dom = document.dom_mut();
        match step {
            0 => assert!(dom.set_checked(c, true)),
            1 => assert!(dom.set_value(r, "70")),
            _ => dom.add_class(c, "hot").unwrap(),
        }
        let (work, _) = update(&mut document, &mut fonts);
        assert_eq!((work.laid_out, work.painted), (0, 1), "step {step}");
        compare(&document, &sheets, &mut fonts).unwrap();
    }
}

#[test]
fn hover_and_active_of_a_progress_restyle_its_parts_as_a_fresh_build() {
    let css = "progress { appearance: none } \
               progress::-webkit-progress-value:hover { background-color: rgb(200, 0, 0) } \
               progress::-webkit-progress-bar:active { background-color: rgb(0, 200, 0) }";
    let (mut document, mut fonts, sheets) = updated(css, "<progress id=p value=0.5></progress>");
    let p = document.dom().element_by_id("p").unwrap();
    let fills = |document: &Document, color: [u8; 4]| {
        let items = &document.display_list().items;
        items
            .iter()
            .filter(|item| matches!(item, Item::Fill { color: found, .. } if *found == color))
            .count()
    };
    for (flag, on, red, green) in [
        (ElementState::HOVER, true, 1, 0),
        (ElementState::ACTIVE, true, 1, 1),
        (ElementState::HOVER, false, 0, 1),
    ] {
        document.dom_mut().set_state(p, flag, on).unwrap();
        checked_update(&mut document, &mut fonts).unwrap();
        compare(&document, &sheets, &mut fonts).unwrap();
        assert_eq!(fills(&document, [200, 0, 0, 255]), red, "{flag:?} {on}");
        assert_eq!(fills(&document, [0, 200, 0, 255]), green, "{flag:?} {on}");
    }
}

#[test]
fn an_indeterminate_progress_sweeps_its_part_on_the_clock_by_painting_its_box_alone() {
    let css = "body { margin: 0 } \
               progress { display: block; width: 100px; height: 10px; accent-color: rgb(1, 2, 3) }";
    let (mut document, mut fonts, _) = updated(css, "<progress id=p></progress>");
    let p = document.dom().element_by_id("p").unwrap();
    let part = |document: &Document| {
        let items = &document.display_list().items;
        let found = items.iter().find_map(|item| match item {
            Item::Fill { rect, color, .. } if *color == [1, 2, 3, 255] => Some(*rect),
            _ => None,
        });
        found.map(|rect| (rect.x, rect.width))
    };
    assert!(document.is_animating());
    assert_eq!(part(&document), Some((0.0, 20.0)));
    // The part moves there and back in 2.5 s, as in Chromium.
    for (seconds, x) in [
        (0.625, 40.0),
        (1.25, 80.0),
        (1.875, 40.0),
        (2.5, 0.0),
        (3.125, 40.0),
    ] {
        let time = std::time::Duration::from_secs_f64(seconds);
        document.set_clock(crate::Clock {
            scene: time,
            real: time,
        });
        let before = *document.work();
        checked_update(&mut document, &mut fonts).unwrap();
        let work = *document.work() - before;
        assert_eq!(
            (work.styled, work.laid_out, work.painted),
            (0, 0, 1),
            "{seconds}"
        );
        assert_eq!(part(&document), Some((x, 20.0)), "{seconds}");
    }
    document.dom_mut().set_value(p, "0.5");
    document.update(&mut fonts.env());
    assert!(!document.is_animating());
    let time = std::time::Duration::from_secs(4);
    document.set_clock(crate::Clock {
        scene: time,
        real: time,
    });
    let (work, _) = update(&mut document, &mut fonts);
    assert_eq!(work.painted, 0);
    assert_eq!(part(&document), Some((0.0, 50.0)));
}
