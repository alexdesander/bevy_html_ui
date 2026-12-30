//! Selects: the picker opening and closing, keys and navigation actions, and the
//! picker in the top layer.

use super::*;
use crate::{css::PseudoElement, paint::SCENES_BUILT};

const CSS: &str = "html { font: 10px/1 Ahem } body { margin: 0 } \
    select, ::picker(select) { appearance: base-select } \
    select { position: absolute; margin: 0; left: 20px; top: 20px; width: 60px; height: 24px }";

const BODY: &str = "<select id=\"s\"><option id=\"a\">aa</option><option id=\"b\" selected>bbbb</option>\
    <option id=\"c\" disabled>c</option><option id=\"d\">dd</option></select>";

/// A key pressed and released, with the navigation action the plugin adds
/// when the document did not use it.
fn key(document: &mut Document, key: Key) {
    for pressed in [true, false] {
        let input = Input::Key(key_input(key.clone(), pressed));
        let used = handle(document, input.clone()).key_used;
        if let Input::Key(key) = &input
            && let Some(nav) = nav_for_key(key).filter(|_| !used)
        {
            handle(document, Input::Navigate(nav));
        }
        document.paint();
    }
}

fn nav(document: &mut Document, nav: Nav) {
    handle(document, Input::Navigate(nav));
    document.paint();
}

fn open(document: &Document) -> bool {
    document
        .dom()
        .state(id(document, "s"))
        .contains(ElementState::OPEN)
}

fn selected(document: &Document) -> Option<usize> {
    document.dom().selected_index(id(document, "s"))
}

fn ready() -> Document {
    let mut document = new_document(CSS, BODY, VIEWPORT);
    document.paint();
    document
}

#[test]
fn a_press_opens_the_picker_under_the_select_and_focuses_the_selected_option() {
    let mut document = ready();
    down(&mut document, 25.0, 25.0, 1);
    up(&mut document, 25.0, 25.0);
    document.paint();
    assert!(open(&document));
    assert_eq!(document.focused(), Some(id(&document, "b")));
    assert_eq!(
        log(&mut document),
        [
            "pointerover #s",
            "pointerenter html",
            "pointerenter body",
            "pointerenter #s",
            "pointerdown #s",
            "focus #b",
            "focusin #b",
            "pointerup #s",
            "click #s"
        ]
    );
    // Recorded: the options are 24 px tall, under the 1 px border of the
    // picker, which starts at the select's bottom edge.
    let at = |document: &Document, y: f32| -> Vec<String> {
        let dom = document.dom();
        document
            .elements_at(30.0, y)
            .into_iter()
            .map(|node| dom.tag(node).unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        document.border_box(id(&document, "a")).map(|r| r.y),
        Some(45.0)
    );
    assert_eq!(at(&document, 50.0), ["option", "select", "html"]);
    assert_eq!(document.hit_test(30.0, 72.0), Some(id(&document, "b")));
    assert_eq!(document.hit_test(30.0, 120.0), Some(id(&document, "d")));
    // A click on an enabled option picks it and closes the picker.
    down(&mut document, 30.0, 120.0, 1);
    up(&mut document, 30.0, 120.0);
    document.paint();
    assert!(!open(&document));
    assert_eq!(selected(&document), Some(3));
    assert_eq!(document.focused(), Some(id(&document, "s")));
    let events = log(&mut document);
    assert!(
        events.ends_with(&[
            "input #s".to_owned(),
            "change #s".to_owned(),
            "blur #d".to_owned(),
            "focusout #d".to_owned(),
            "focus #s".to_owned(),
            "focusin #s".to_owned(),
            "click #d".to_owned()
        ]),
        "{events:?}"
    );
    // The options no longer show.
    assert_eq!(
        document.hit_test(30.0, 120.0),
        document.dom().document_element()
    );
}

#[test]
fn a_click_on_the_content_of_an_option_picks_it() {
    let body = BODY.replace(">dd<", "><span>dd</span><");
    let mut document = new_document(CSS, &body, VIEWPORT);
    document.paint();
    down(&mut document, 25.0, 25.0, 1);
    up(&mut document, 25.0, 25.0);
    document.paint();
    let dom = document.dom();
    let span = dom
        .descendants(dom.root())
        .find(|&node| dom.tag(node) == Some("span"))
        .unwrap();
    let rect = document.border_box(span).unwrap();
    let (x, y) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    assert_eq!(document.hit_test(x, y), Some(span));
    down(&mut document, x, y, 1);
    up(&mut document, x, y);
    document.paint();
    assert!(!open(&document));
    assert_eq!(selected(&document), Some(3));
}

#[test]
fn keys_move_the_highlight_over_enabled_options_and_pick_or_close() {
    let mut document = ready();
    document.focus(id(&document, "s"));
    document.update_bindings(&Named::default(), &Formatters::new());
    log(&mut document);
    key(&mut document, Key::Space);
    assert!(open(&document));
    assert_eq!(document.focused(), Some(id(&document, "b")));
    // Down skips the disabled option, and stops at the last.
    key(&mut document, Key::ArrowDown);
    assert_eq!(document.focused(), Some(id(&document, "d")));
    key(&mut document, Key::ArrowDown);
    assert_eq!(document.focused(), Some(id(&document, "d")));
    log(&mut document);
    key(&mut document, Key::Escape);
    assert!(!open(&document));
    assert_eq!(selected(&document), Some(1));
    assert_eq!(document.focused(), Some(id(&document, "s")));
    assert!(
        !log(&mut document)
            .iter()
            .any(|event| event.starts_with("change"))
    );
    key(&mut document, Key::Enter);
    key(&mut document, Key::ArrowUp);
    assert_eq!(document.focused(), Some(id(&document, "a")));
    log(&mut document);
    key(&mut document, Key::Enter);
    assert!(!open(&document));
    assert_eq!(selected(&document), Some(0));
    assert_eq!(
        log(&mut document),
        [
            "keydown #a",
            "input #s",
            "change #s",
            "blur #a",
            "focusout #a",
            "focus #s",
            "focusin #s",
            "keyup #s"
        ]
    );
    // Tab closes the picker and gives the select focus back.
    key(&mut document, Key::Enter);
    key(&mut document, Key::Tab);
    assert!(!open(&document));
    assert_eq!(document.focused(), Some(id(&document, "s")));
}

#[test]
fn left_and_right_pick_on_a_closed_select_and_up_and_down_move_focus() {
    let mut document = new_document(
        CSS,
        &format!(
            "{BODY}<button id=\"x\" style=\"position: absolute; top: 80px; left: 20px\">x</button>"
        ),
        VIEWPORT,
    );
    document.paint();
    document.focus(id(&document, "s"));
    document.update_bindings(&Named::default(), &Formatters::new());
    log(&mut document);
    nav(&mut document, Nav::Right);
    // The disabled option is passed over.
    assert_eq!(selected(&document), Some(3));
    assert_eq!(log(&mut document), ["input #s", "change #s"]);
    nav(&mut document, Nav::Right);
    assert_eq!(selected(&document), Some(3));
    assert!(log(&mut document).is_empty());
    nav(&mut document, Nav::Left);
    nav(&mut document, Nav::Left);
    assert_eq!(selected(&document), Some(0));
    assert!(!open(&document));
    nav(&mut document, Nav::Down);
    assert_eq!(document.focused(), Some(id(&document, "x")));
    nav(&mut document, Nav::Up);
    assert_eq!(document.focused(), Some(id(&document, "s")));
}

#[test]
fn navigation_actions_on_an_open_picker_do_what_its_keys_do() {
    let mut document = ready();
    document.focus(id(&document, "s"));
    document.paint();
    nav(&mut document, Nav::ActivatePress);
    nav(&mut document, Nav::ActivateRelease);
    assert!(open(&document));
    assert_eq!(document.focused(), Some(id(&document, "b")));
    nav(&mut document, Nav::Down);
    assert_eq!(document.focused(), Some(id(&document, "d")));
    // Left and Right do nothing while the picker is open.
    nav(&mut document, Nav::Left);
    assert_eq!(document.focused(), Some(id(&document, "d")));
    nav(&mut document, Nav::Cancel);
    assert!(!open(&document));
    assert_eq!(selected(&document), Some(1));
    nav(&mut document, Nav::ActivateRelease);
    nav(&mut document, Nav::Up);
    nav(&mut document, Nav::ActivatePress);
    nav(&mut document, Nav::ActivateRelease);
    assert!(!open(&document));
    assert_eq!(selected(&document), Some(0));
    assert_eq!(document.focused(), Some(id(&document, "s")));
}

/// Escape and a press where a disabled option showed, before a paint: the
/// press lands on the option of the old picture and opens the picker
/// again, and hover is the option alone, as a move over the open picker
/// gives.
#[test]
fn a_picker_opened_again_by_a_press_before_a_paint_hovers_the_option_alone() {
    let mut document = ready();
    down(&mut document, 25.0, 25.0, 1);
    up(&mut document, 25.0, 25.0);
    document.paint();
    handle(&mut document, Input::Navigate(Nav::Cancel));
    assert!(!open(&document));
    down(&mut document, 30.0, 100.0, 1);
    up(&mut document, 30.0, 100.0);
    document.paint();
    assert!(open(&document));
    let dom = document.dom();
    let hovered: Vec<NodeId> = dom
        .descendants(dom.root())
        .filter(|&node| dom.state(node).contains(ElementState::HOVER))
        .collect();
    assert_eq!(hovered, [id(&document, "c")]);
}

#[test]
fn a_press_outside_blur_and_the_select_going_away_close_the_picker_without_a_change() {
    let mut document = ready();
    down(&mut document, 25.0, 25.0, 1);
    up(&mut document, 25.0, 25.0);
    document.paint();
    down(&mut document, 300.0, 250.0, 1);
    up(&mut document, 300.0, 250.0);
    document.paint();
    assert!(!open(&document));
    assert_eq!(document.focused(), None);
    assert_eq!(selected(&document), Some(1));
    down(&mut document, 25.0, 25.0, 1);
    document.paint();
    assert!(open(&document));
    document.blur();
    document.paint();
    assert!(!open(&document));
    down(&mut document, 25.0, 25.0, 1);
    document.paint();
    let select = id(&document, "s");
    document.dom_mut().remove(select);
    document.paint();
    assert_eq!(document.dom().open_select(), None);
    assert_eq!(document.focused(), None);
    assert!(!dump::display_list(&document).contains("option"));
}

#[test]
fn the_picker_of_a_select_in_its_default_look_paints_that_look_above_everything() {
    let css = "html { font: 10px/1 Ahem } body { margin: 0 } \
        select { position: absolute; margin: 0; left: 20px; top: 20px; accent-color: rgb(255, 0, 0) } \
        #over { position: absolute; z-index: 10; left: 0; top: 40px; width: 200px; height: 200px; background: blue }";
    let body = "<div id=\"clip\" style=\"overflow: hidden; height: 40px\">\
        <select id=\"s\"><option id=\"a\">aa</option><option id=\"b\" selected>bb</option></select></div>\
        <div id=\"over\"></div>";
    let mut document = new_document(css, body, VIEWPORT);
    document.paint();
    document.focus(id(&document, "s"));
    key(&mut document, Key::Enter);
    assert!(open(&document));
    let list = dump::display_list(&document);
    // The picker paints last, unclipped, over the box of `z-index: 10`.
    let picker = list.find("::picker(select)").expect("the picker paints");
    let over = list.find("div#over").unwrap();
    assert!(picker > over, "{list}");
    let tail = &list[picker..];
    // A dark framed surface, the focused option lighter, the selected one
    // marked in the accent color, its text in the light text color.
    let lines: Vec<&str> = tail.lines().collect();
    assert!(
        lines[0].ends_with("#2b2d31ff radii 4 4 4 4 4 4 4 4"),
        "{list}"
    );
    assert!(
        lines[1].starts_with("border select#s::picker(select)"),
        "{list}"
    );
    assert!(
        lines[2].starts_with("fill option#b") && lines[2].contains("#36393fff"),
        "{list}"
    );
    assert!(
        lines[3].starts_with("fill option#b") && lines[3].contains("#ff0000ff"),
        "{list}"
    );
    assert!(
        lines[4].starts_with("text option#a") && lines[4].ends_with("#e6e6e6ff"),
        "{list}"
    );
    // It is hit first, though `#over` is above the select.
    let (x, y) = {
        let rect = document.border_box(id(&document, "a")).unwrap();
        (rect.x + 2.0, rect.y + 2.0)
    };
    assert_eq!(document.hit_test(x, y), Some(id(&document, "a")));
}

#[test]
fn opening_and_closing_a_picker_paints_its_items_alone_at_the_end_of_the_kept_list() {
    let css = format!("{CSS} p {{ margin: 0 }} option:checked {{ color: red }}");
    let body = format!("<p>before</p>{BODY}<p>after</p>");
    let mut document = new_document(&css, &body, VIEWPORT);
    document.paint();
    let fresh = |document: &Document| {
        let mut fresh = Document::new(document.dom().clone());
        fresh.set_sheets(vec![sheet(&css)]);
        fresh.set_viewport(VIEWPORT);
        fresh.paint();
        fresh
    };
    for (x, y, opens) in [(25.0, 25.0, true), (300.0, 300.0, false)] {
        let before = document.display_list().items.len();
        let scenes = SCENES_BUILT.get();
        down(&mut document, x, y, 1);
        up(&mut document, x, y);
        document.paint();
        assert_eq!(open(&document), opens);
        assert_eq!(
            SCENES_BUILT.get(),
            scenes,
            "the whole list was painted again"
        );
        let list = document.display_list();
        let change = list.change.as_ref().expect("painted in part");
        let last = change.splices.last().expect("a splice of the top layer");
        assert_eq!((last.old.end, last.new.end), (before, list.items.len()));
        assert!(change.appended.is_some(), "{change:?}");
        assert!(list.same_content(fresh(&document).display_list()));
    }
}

const RANDOM_CSS: &str = "html { font: 10px/1 Ahem } body { margin: 0 } \
    select { position: absolute; margin: 0; left: 20px } \
    .base, .base::picker(select) { appearance: base-select } \
    .base::picker(select) { background: rgb(200, 220, 240); border-color: green } \
    option:hover { background: yellow } option:checked { color: red } \
    option::checkmark { content: \"x\" } select:open { border-color: red }";

/// Selects at random places with random options, some disabled.
fn random_selects(random: &mut Random) -> String {
    let mut body = String::new();
    for index in 0..1 + random.below(3) {
        let top = 10 + index * 90 + random.below(3) * 60;
        let class = random.pick(&["base", ""]);
        body += &format!("<select id=\"s{index}\" class=\"{class}\" style=\"top: {top}px\">");
        for option in 0..1 + random.below(6) {
            let disabled = if random.below(4) == 0 {
                " disabled"
            } else {
                ""
            };
            let selected = if random.below(5) == 0 {
                " selected"
            } else {
                ""
            };
            let text = "o".repeat(1 + random.below(8));
            body += &format!("<option{disabled}{selected}>{text}{option}</option>");
        }
        body += "</select>";
    }
    body
}

/// A random input over the selects: presses, releases, moves, keys and
/// navigation actions.
fn random_select_input(random: &mut Random) -> Vec<Input> {
    let x = random.below(140) as f32;
    let y = random.below(300) as f32;
    let button = Button::Primary;
    match random.below(8) {
        0 | 1 => vec![
            Input::PointerDown {
                x,
                y,
                button,
                clicks: 1,
            },
            Input::PointerUp { x, y, button },
        ],
        2 => vec![Input::PointerMove { x, y }],
        3 | 4 => {
            let keys = [
                Key::ArrowUp,
                Key::ArrowDown,
                Key::Enter,
                Key::Space,
                Key::Escape,
                Key::Tab,
            ];
            let key = keys[random.below(keys.len())].clone();
            vec![
                Input::Key(key_input(key.clone(), true)),
                Input::Key(key_input(key, false)),
            ]
        }
        _ => {
            let navs = [
                Nav::Next,
                Nav::Up,
                Nav::Down,
                Nav::Left,
                Nav::Right,
                Nav::ActivatePress,
                Nav::ActivateRelease,
                Nav::Cancel,
            ];
            vec![Input::Navigate(navs[random.below(navs.len())])]
        }
    }
}

#[test]
fn random_opens_picks_and_closes_leave_states_and_pictures_equal_to_a_fresh_build() {
    for seed in 0..80 {
        let mut random = Random::new(seed);
        let body = random_selects(&mut random);
        let mut document = new_document(RANDOM_CSS, &body, VIEWPORT);
        document.paint();
        for step in 0..40 {
            for input in random_select_input(&mut random) {
                handle(&mut document, input);
            }
            if random.below(3) == 0 {
                document.paint();
                // A fresh build of the same tree, so with the same selection,
                // open picker and states, paints the same.
                let mut fresh = Document::new(document.dom().clone());
                fresh.set_sheets(vec![sheet(RANDOM_CSS)]);
                fresh.set_viewport(VIEWPORT);
                fresh.paint();
                let dom = document.dom();
                for node in dom.descendants(dom.root()) {
                    assert_eq!(
                        document.style(node),
                        fresh.style(node),
                        "seed {seed} step {step}"
                    );
                    for pseudo in [PseudoElement::Picker, PseudoElement::Checkmark] {
                        assert_eq!(
                            document.pseudo_style(node, pseudo),
                            fresh.pseudo_style(node, pseudo),
                            "seed {seed} step {step}"
                        );
                    }
                }
                assert_eq!(
                    dump::display_list(&document),
                    dump::display_list(&fresh),
                    "seed {seed} step {step}"
                );
            }
            // At most one picker is open, that of the select with focus or
            // holding it.
            let dom = document.dom();
            let open: Vec<NodeId> = dom
                .descendants(dom.root())
                .filter(|&node| dom.state(node).contains(ElementState::OPEN))
                .collect();
            assert!(open.len() <= 1, "seed {seed} step {step}");
            if let Some(&select) = open.first() {
                let focused = document.focused().unwrap();
                assert!(
                    focused == select || dom.parent(focused) == Some(select),
                    "seed {seed} step {step}"
                );
            }
            // `change` follows an `input` at the same select.
            let events = document.take_events();
            for (at, event) in events.iter().enumerate() {
                if event.kind == EventKind::Change {
                    assert_eq!(events[at - 1].kind, EventKind::Input);
                    assert_eq!(events[at - 1].target, event.target);
                }
            }
        }
    }
}

#[test]
fn a_closed_base_select_sizes_to_its_label_and_draws_its_arrow_in_its_picker_icon() {
    let css = "html { font: 10px/1 Ahem } body { margin: 0 } \
        select { appearance: base-select; color: rgb(0, 0, 200) }";
    let body = "<select id=\"s\"><option>xx</option><option>xxxx</option></select>";
    let mut document = new_document(css, body, VIEWPORT);
    document.paint();
    // 1 px borders, 5 px paddings, the label, a 5 px gap and the icon.
    let width = |document: &Document| {
        let rect = document.border_box(id(document, "s")).unwrap();
        (rect.width, rect.height)
    };
    assert_eq!(width(&document), (2.0 + 10.0 + 20.0 + 5.0 + 6.59375, 24.0));
    let list = dump::display_list(&document);
    let arrow: Vec<&str> = list
        .lines()
        .filter(|line| line.contains("::picker-icon") && line.contains("#0000c8ff"))
        .collect();
    assert!(arrow.len() > 3, "{list}");
    // Picking the longer option widens the select by its label alone.
    document.focus(id(&document, "s"));
    nav(&mut document, Nav::Right);
    assert_eq!(selected(&document), Some(1));
    document.paint();
    assert_eq!(width(&document), (2.0 + 10.0 + 40.0 + 5.0 + 6.59375, 24.0));
}

#[test]
fn an_option_outside_a_select_is_followed_by_its_parents_after() {
    let css = "html { font: 10px/1 Ahem } #d::after { content: \"z\" }";
    let body = "<div id=\"d\"><option id=\"o\">x</option></div>";
    let mut document = new_document(css, body, VIEWPORT);
    document.paint();
    // The option's line, then that of the `::after`.
    let height = |id_: &str| document.border_box(id(&document, id_)).unwrap().height;
    assert_eq!(height("d"), height("o") + 10.0);
}

#[test]
fn an_open_picker_keeps_its_scroll_through_changes_elsewhere() {
    let options: String = (0..30)
        .map(|index| format!("<option>o{index}</option>"))
        .collect();
    let body = format!("<p id=\"p\">text</p><select id=\"s\">{options}</select>");
    let mut document = new_document(CSS, &body, VIEWPORT);
    document.paint();
    let select = id(&document, "s");
    document.focus(select);
    key(&mut document, Key::Enter);
    assert!(open(&document));
    handle(
        &mut document,
        Input::Wheel {
            x: 30.0,
            y: 100.0,
            dx: 0.0,
            dy: 50.0,
        },
    );
    document.paint();
    let scrolled = document.scroll_offset(select);
    assert_eq!(scrolled.map(|(_, y)| y > 0.0), Some(true));
    let p = id(&document, "p");
    document
        .dom_mut()
        .set_text_content(p, "other text")
        .unwrap();
    document.paint();
    assert!(open(&document));
    assert_eq!(document.scroll_offset(select), scrolled);
}

#[test]
fn a_select_that_leaves_the_document_closes_its_picker() {
    let mut document = ready();
    down(&mut document, 25.0, 25.0, 1);
    up(&mut document, 25.0, 25.0);
    document.paint();
    assert!(open(&document));
    let select = id(&document, "s");
    let holder = document.dom_mut().create_element("div").unwrap();
    document.dom_mut().append_child(holder, select).unwrap();
    document.paint();
    let body = document.dom().body().unwrap();
    document.dom_mut().append_child(body, holder).unwrap();
    document.paint();
    assert!(!open(&document));
    assert!(!dump::display_list(&document).contains("option"));
}

/// A press where a select showed, after it left the document and before a
/// paint, lands on it in the old picture but opens no picker.
#[test]
fn a_press_on_a_select_out_of_the_document_before_a_paint_opens_no_picker() {
    let mut document = ready();
    let select = id(&document, "s");
    let holder = document.dom_mut().create_element("div").unwrap();
    document.dom_mut().append_child(holder, select).unwrap();
    down(&mut document, 25.0, 25.0, 1);
    up(&mut document, 25.0, 25.0);
    document.paint();
    assert!(!document.dom().state(select).contains(ElementState::OPEN));
}

#[test]
fn the_arrow_of_a_huge_base_select_paints_a_few_items() {
    let css =
        "html { font: 2000px/1 Ahem } select { appearance: base-select; color: rgb(0, 0, 200) }";
    let body = "<select><option>x</option></select>";
    let mut document = new_document(css, body, VIEWPORT);
    document.paint();
    let list = dump::display_list(&document);
    let arrow = list
        .lines()
        .filter(|line| line.contains("::picker-icon") && line.contains("#0000c8ff"))
        .count();
    // At most 64 strips, and the icon's text.
    assert!((2..=65).contains(&arrow), "{arrow}");
}

/// A select moved out of the document and back in one frame, while its
/// picker shows, is closed after the update, as one moved out and back
/// with an update between.
#[test]
fn an_open_select_moved_out_and_back_before_an_update_closes_its_picker() {
    let mut document = ready();
    down(&mut document, 25.0, 25.0, 1);
    up(&mut document, 25.0, 25.0);
    document.paint();
    assert!(open(&document));
    let select = id(&document, "s");
    let holder = document.dom_mut().create_element("div").unwrap();
    document.dom_mut().append_child(holder, select).unwrap();
    let body = document.dom().body().unwrap();
    document.dom_mut().append_child(body, select).unwrap();
    document.paint();
    assert!(!open(&document));
    assert!(!dump::display_list(&document).contains("option"));
}

/// A press on an option of the old picture, after its open select left
/// the document and before a paint, picks nothing and fires no `change`.
#[test]
fn a_press_on_an_option_of_a_select_out_of_the_document_before_a_paint_picks_nothing() {
    let mut document = ready();
    down(&mut document, 25.0, 25.0, 1);
    up(&mut document, 25.0, 25.0);
    document.paint();
    log(&mut document);
    let select = id(&document, "s");
    let holder = document.dom_mut().create_element("div").unwrap();
    document.dom_mut().append_child(holder, select).unwrap();
    down(&mut document, 30.0, 120.0, 1);
    up(&mut document, 30.0, 120.0);
    document.paint();
    let dom = document.dom();
    assert_eq!(dom.selected_index(select), Some(1));
    assert!(!dom.state(select).contains(ElementState::OPEN));
    let events = log(&mut document);
    assert!(
        !events.iter().any(|event| event.starts_with("change")),
        "{events:?}"
    );
}

/// A press on a select hidden by `display: none` before a paint lands on
/// it in the old picture but leaves no picker open after the update.
#[test]
fn a_press_on_a_select_hidden_before_a_paint_leaves_no_picker_open() {
    for style in ["display: none", "visibility: hidden"] {
        let mut document = ready();
        let select = id(&document, "s");
        document
            .dom_mut()
            .set_attribute(select, "style", style)
            .unwrap();
        down(&mut document, 25.0, 25.0, 1);
        up(&mut document, 25.0, 25.0);
        document.paint();
        assert!(!open(&document), "{style}");
        assert!(!dump::display_list(&document).contains("option"), "{style}");
    }
}
