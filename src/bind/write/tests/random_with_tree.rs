//! Random input, changes of the data and changes of the tree on every kind
//! of control. The data and the controls have to agree, and the document has
//! to equal a fresh build.

use super::*;

/// Every control kind, bound and unbound, with labels (one for itself, one
/// for a label), radios without a name and a select with a disabled option.
const MIXED_PAGE: &str = "<div id=box>\
    <label id=ln for=name>Name</label>\
    <input id=name size=8 placeholder=who data-value=\"settings.name\">\
    <input id=free value=\"hello world\" maxlength=12>\
    <input id=secret type=password data-value=\"settings.secret\">\
    <input id=count data-value=\"settings.count\">\
    <input id=volume type=range min=0 max=1 step=0.25 data-value=\"settings.volume\">\
    <input id=odd type=range min=0 max=10 step=3 value=4>\
    <label id=lm><input id=music type=checkbox data-checked=\"settings.music\">music</label>\
    <input id=loose type=checkbox>\
    <input id=Easy type=radio name=d value=Easy data-checked=\"settings.difficulty\">\
    <input id=Normal type=radio name=d value=Normal data-checked=\"settings.difficulty\">\
    <input id=Hard type=radio name=d value=Hard data-checked=\"settings.difficulty\">\
    <input id=r1 type=radio><input id=r2 type=radio checked>\
    <select id=pick data-value=\"settings.difficulty\"><option>Easy</option>\
    <option>Normal</option><option>Hard</option></select>\
    <select id=other class=base><option disabled>a</option><option>bb</option>\
    <option><span id=inner>c</span>cc</option></select>\
    <progress id=prog value=0.3></progress>\
    <textarea id=title rows=2 cols=6 placeholder='a b c d e f' data-value=\"settings.title\"></textarea>\
    <textarea id=area cols=5 maxlength=14>one\ntwo three</textarea>\
    <button id=btn>go</button>\
    <label id=self for=self>self</label><label id=lab for=ln>lab</label>\
    </div>";

// `overflow-y: scroll`: where text fits only without a bar, an `auto` bar
// depends on the text before.
const MIXED_CSS: &str = "body { margin: 0; font: 10px Ahem } \
    input, textarea, select, button, progress, label { display: block; font: 10px Ahem } \
    textarea { overflow-y: scroll } \
    textarea:hover { color: rgb(0, 0, 200) } textarea:placeholder-shown { padding: 5px } \
    input:hover, label:hover { color: rgb(200, 0, 0) } input:focus-visible { border-color: blue } \
    input:active { background-color: rgb(0, 90, 0) } input::placeholder { color: green } \
    input::selection { background-color: yellow } :disabled { opacity: 0.5 } \
    input:checked + * { color: red } input:indeterminate { outline: 2px solid blue } \
    input:read-write:focus { caret-color: red } input:placeholder-shown { padding-left: 3px } \
    .base, .base::picker(select) { appearance: base-select } \
    option:hover { background: yellow } option:checked { color: red } \
    select:open { border-color: red } progress:hover::-webkit-progress-value { background: red }";

/// The ids of the controls a random step aims at.
const MIXED_IDS: [&str; 23] = [
    "ln", "name", "free", "secret", "count", "volume", "odd", "lm", "music", "loose", "Easy",
    "Normal", "Hard", "r1", "r2", "pick", "other", "prog", "btn", "self", "lab", "title", "area",
];

/// A change to the tree, made the same way in a fresh build.
#[derive(Clone, Debug)]
enum TreeChange {
    Attribute(&'static str, &'static str, Option<String>),
    Style(&'static str, Option<&'static str>),
    Detach(&'static str),
    Attach(&'static str),
    AddOption(String),
}

/// A document of [`MIXED_PAGE`] and the holder its detached controls go to.
struct Mixed {
    document: Document,
    holder: NodeId,
}

impl Mixed {
    fn new(data: &Data) -> Mixed {
        let source =
            format!("<!DOCTYPE html>\n<html><head></head><body>{MIXED_PAGE}</body></html>");
        let mut document = bound_source(&source);
        document.set_sheets(vec![sheet(MIXED_CSS)]);
        document.set_viewport(VIEWPORT);
        let holder = document.dom_mut().create_element("div").unwrap();
        document.update_bindings(data, &Formatters::new());
        document.paint();
        Mixed { document, holder }
    }

    /// The element with the id `name`, in the document or detached.
    fn find(&self, name: &str) -> NodeId {
        let dom = self.document.dom();
        dom.element_by_id(name)
            .or_else(|| {
                dom.descendants(self.holder)
                    .find(|&node| dom.attribute(node, "id") == Some(name))
            })
            .unwrap()
    }

    fn change(&mut self, change: &TreeChange) {
        let dom_node = |mixed: &Mixed, name: &str| mixed.find(name);
        match change {
            TreeChange::Attribute(name, attribute, value) => {
                let node = dom_node(self, name);
                let dom = self.document.dom_mut();
                match value {
                    Some(value) => dom.set_attribute(node, attribute, value).unwrap(),
                    None => {
                        let _ = dom.remove_attribute(node, attribute);
                    }
                }
            }
            TreeChange::Style(name, style) => {
                let node = dom_node(self, name);
                let dom = self.document.dom_mut();
                match style {
                    Some(style) => dom.set_attribute(node, "style", style).unwrap(),
                    None => {
                        let _ = dom.remove_attribute(node, "style");
                    }
                }
            }
            TreeChange::Detach(name) => {
                let node = dom_node(self, name);
                let holder = self.holder;
                self.document.dom_mut().append_child(holder, node).unwrap();
            }
            TreeChange::Attach(name) => {
                let node = dom_node(self, name);
                let parent = self.document.dom().element_by_id("box").unwrap();
                self.document.dom_mut().append_child(parent, node).unwrap();
            }
            TreeChange::AddOption(text) => {
                let select = dom_node(self, "other");
                let dom = self.document.dom_mut();
                let option = dom.create_element("option").unwrap();
                let text = dom.create_text(text).unwrap();
                dom.append_child(option, text).unwrap();
                dom.append_child(select, option).unwrap();
            }
        }
    }
}

/// A random change to the tree, among those [`TreeChange`] names.
fn random_tree_change(random: &mut Random, mixed: &Mixed) -> TreeChange {
    let name = MIXED_IDS[random.below(MIXED_IDS.len())];
    match random.below(11) {
        0 => TreeChange::Attribute(name, "disabled", (random.below(2) == 0).then(String::new)),
        1 => TreeChange::Style(
            random.pick(&[name, "box"]).to_owned().leak(),
            [
                None,
                Some("display: none"),
                Some("visibility: hidden"),
                Some("width: 30px"),
            ][random.below(4)],
        ),
        2 => TreeChange::Attribute(
            random.pick(&["free", "odd", "loose"]).to_owned().leak(),
            "value",
            Some(
                random
                    .pick(&["", "7", "zz top", "\u{e9}t\u{e9}", "-3"])
                    .to_owned(),
            ),
        ),
        3 => TreeChange::Attribute(
            "odd",
            random.pick(&["min", "max", "step"]),
            [None, Some("8"), Some("2"), Some("0.5"), Some("any")][random.below(5)]
                .map(str::to_owned),
        ),
        4 => TreeChange::Attribute(
            "free",
            "type",
            Some(
                random
                    .pick(&["text", "password", "checkbox", "range", "radio", ""])
                    .to_owned(),
            ),
        ),
        5 => TreeChange::Attribute(
            random.pick(&["free", "name", "secret"]).to_owned().leak(),
            "maxlength",
            [None, Some("0"), Some("3")][random.below(3)].map(str::to_owned),
        ),
        6 => {
            let name = random.pick(&["free", "odd", "loose", "r1", "other", "btn", "area"]);
            let detached = mixed.document.dom().element_by_id(name).is_none();
            if detached {
                TreeChange::Attach(name.to_owned().leak())
            } else {
                TreeChange::Detach(name.to_owned().leak())
            }
        }
        9 => TreeChange::Attribute(
            random.pick(&["title", "area"]).to_owned().leak(),
            random.pick(&["rows", "cols", "readonly", "maxlength"]),
            [None, Some("1"), Some("4")][random.below(3)].map(str::to_owned),
        ),
        7 => TreeChange::AddOption("o".repeat(1 + random.below(4))),
        8 => TreeChange::Attribute(
            random.pick(&["ln", "lab", "self"]).to_owned().leak(),
            "for",
            Some(MIXED_IDS[random.below(MIXED_IDS.len())].to_owned()),
        ),
        _ => TreeChange::Attribute(
            random.pick(&["r1", "r2", "loose"]).to_owned().leak(),
            "checked",
            (random.below(2) == 0).then(String::new),
        ),
    }
}

/// A random input aimed at the controls: presses, drags and moves over
/// them, keys with random modifiers, typed text, navigation actions,
/// the window's blur and focus and the wheel.
fn random_mixed_input(random: &mut Random, mixed: &Mixed) -> Vec<Input> {
    let node = mixed.find(MIXED_IDS[random.below(MIXED_IDS.len())]);
    let (x, y) = match mixed.document.border_box(node) {
        Some(rect) if random.below(4) != 0 => (
            rect.x - 4.0 + random.below(rect.width as usize + 9) as f32,
            rect.y + random.below(rect.height as usize + 1) as f32,
        ),
        _ => (random.below(200) as f32, random.below(500) as f32),
    };
    let button = crate::Button::Primary;
    let modifiers = Modifiers {
        shift: random.below(4) == 0,
        ctrl: random.below(4) == 0,
        ..Modifiers::default()
    };
    let key = |key: Key, pressed: bool| {
        Input::Key(KeyInput {
            key,
            code: "".into(),
            pressed,
            repeat: false,
            modifiers,
        })
    };
    match random.below(12) {
        0 => vec![Input::PointerDown {
            x,
            y,
            button,
            clicks: 1 + random.below(3) as u8,
        }],
        1 => vec![Input::PointerUp { x, y, button }],
        2 => vec![Input::PointerMove { x, y }],
        3 => vec![
            Input::PointerDown {
                x,
                y,
                button,
                clicks: 1,
            },
            Input::PointerUp { x, y, button },
        ],
        4 | 5 => {
            let keys = [
                Key::Character("a".into()),
                Key::Character("c".into()),
                Key::Character("x".into()),
                Key::Character("v".into()),
                Key::Character("z".into()),
                Key::Character("y".into()),
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::ArrowUp,
                Key::ArrowDown,
                Key::Home,
                Key::End,
                Key::PageUp,
                Key::Backspace,
                Key::Delete,
                Key::Enter,
                Key::Space,
                Key::Escape,
                Key::Tab,
                Key::Other("Insert".into()),
            ];
            let pressed = keys[random.below(keys.len())].clone();
            let mut inputs = vec![key(pressed.clone(), true)];
            if random.below(3) != 0 {
                inputs.push(key(pressed, false));
            }
            inputs
        }
        6 => vec![Input::Text(
            random
                .pick(&["a", "b c", "1", "-", ".", "7", "\u{e9}", "\r", "\u{1f600}"])
                .into(),
        )],
        7 | 8 => {
            let navs = [
                Nav::Next,
                Nav::Previous,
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
        9 => vec![if random.below(2) == 0 {
            Input::Blur
        } else {
            Input::Focus
        }],
        10 => vec![Input::Wheel {
            x,
            y,
            dx: 0.0,
            dy: random.below(3) as f32 * 20.0 - 20.0,
        }],
        _ => vec![Input::PointerLeave],
    }
}

/// A change from Rust: values, checkedness and selected options of the
/// unbound controls, selections and focus of any; the change to the tree a
/// value made, where the value is the `value` attribute.
fn random_rust_change(random: &mut Random, mixed: &mut Mixed) -> Option<TreeChange> {
    // Changes from Rust fire no `input`, so bound controls would leave
    // their data behind.
    let unbound = [
        "ln", "free", "odd", "lm", "loose", "r1", "r2", "other", "prog", "btn", "area",
    ];
    let name = match random.below(5) {
        0..3 => unbound[random.below(unbound.len())],
        _ => MIXED_IDS[random.below(MIXED_IDS.len())],
    };
    let node = mixed.find(name);
    let document = &mut mixed.document;
    match random.below(5) {
        0 if !unbound.contains(&name) => {}
        1 | 2 if !unbound.contains(&name) => {}
        0 => {
            use crate::ControlKind;
            let value = random.pick(&["", "5", "abc def", "0.6", "Hard", "bb", "a\r\nb\nc\n"]);
            document.dom_mut().set_value(node, value);
            let kind = document.dom().control_kind(node);
            if !matches!(
                kind,
                None | Some(
                    ControlKind::Text
                        | ControlKind::Textarea
                        | ControlKind::Password
                        | ControlKind::Range
                        | ControlKind::Select
                        | ControlKind::Label
                )
            ) {
                let name = name.to_owned().leak();
                return Some(TreeChange::Attribute(name, "value", Some(value.to_owned())));
            }
        }
        1 => {
            let on = random.below(2) == 0;
            document.dom_mut().set_checked(node, on);
        }
        2 => {
            let index = random.below(5);
            document.dom_mut().set_selected_index(node, Some(index));
        }
        3 => {
            let (start, end) = (random.below(6), random.below(14));
            document.set_selection_range(node, start, end);
        }
        _ => {
            if random.below(3) == 0 {
                document.blur();
            } else {
                document.focus(node);
            }
        }
    }
    None
}

/// Whether the bound data equals what the controls of [`MIXED_PAGE`] show.
fn mixed_agrees(mixed: &Mixed, data: &Settings) -> Result<(), String> {
    let dom = mixed.document.dom();
    let value = |name: &str| dom.value(mixed.find(name)).unwrap();
    let checked = |name: &str| dom.checked(mixed.find(name));
    let difficulty = match data.difficulty {
        Difficulty::Easy => "Easy",
        Difficulty::Normal => "Normal",
        Difficulty::Hard => "Hard",
        Difficulty::Custom(_) => "",
    };
    // Half-typed or unfit numbers are not written.
    let count = value("count").parse::<i32>().unwrap_or(data.count);
    let shown = (
        value("name"),
        value("secret"),
        count,
        value("volume").parse::<f32>().unwrap(),
        checked("music"),
        ["Easy", "Normal", "Hard"].map(checked),
        value("pick"),
        value("title"),
    );
    let wanted = (
        data.name.clone(),
        data.secret.to_string(),
        data.count,
        data.volume,
        data.music,
        ["Easy", "Normal", "Hard"].map(|name| name == difficulty),
        difficulty.to_owned(),
        data.title.to_string(),
    );
    if shown == wanted {
        Ok(())
    } else {
        Err(format!("{shown:?} != {wanted:?}"))
    }
}

/// A fresh build of [`MIXED_PAGE`] with the same data and tree changes,
/// given `mixed`'s values, checkedness, selected options, focus, caret and
/// selection, open picker, time and offsets through the Rust API, lays out
/// and paints as `mixed` does.
fn assert_mixed_fresh(
    mixed: &Mixed,
    data: &Data,
    changes: &[TreeChange],
    pointer: Option<(f32, f32)>,
    at: &str,
) {
    use crate::{ControlKind, ElementState, css::PseudoElement};
    let document = &mixed.document;
    let mut fresh = Mixed::new(data);
    for change in changes {
        fresh.change(change);
    }
    fresh.document.update_bindings(data, &Formatters::new());
    fresh.document.paint();
    let dom = document.dom();
    assert_eq!(
        dump::tree(dom),
        dump::tree(fresh.document.dom()),
        "{at}: the trees differ"
    );
    let nodes: Vec<NodeId> = dom
        .descendants(dom.root())
        .chain(dom.descendants(mixed.holder))
        .collect();
    let theirs: Vec<NodeId> = {
        let fresh_dom = fresh.document.dom();
        fresh_dom
            .descendants(fresh_dom.root())
            .chain(fresh_dom.descendants(fresh.holder))
            .collect()
    };
    assert_eq!(nodes.len(), theirs.len(), "{at}");
    let map: HashMap<NodeId, NodeId> = nodes.iter().copied().zip(theirs.iter().copied()).collect();
    let target = &mut fresh.document;
    target.set_time(document.interaction().now);
    for &node in &nodes {
        if dom.control_kind(node) == Some(ControlKind::Checkbox) {
            target
                .dom_mut()
                .set_indeterminate(map[&node], dom.indeterminate(node));
        }
    }
    for on in [false, true] {
        for &node in &nodes {
            if matches!(
                dom.control_kind(node),
                Some(ControlKind::Checkbox | ControlKind::Radio)
            ) && dom.checked(node) == on
            {
                target.dom_mut().set_checked(map[&node], on);
            }
        }
    }
    for &node in &nodes {
        match dom.control_kind(node) {
            Some(
                ControlKind::Text
                | ControlKind::Textarea
                | ControlKind::Password
                | ControlKind::Range,
            ) => {
                target
                    .dom_mut()
                    .set_value(map[&node], &dom.value(node).unwrap());
            }
            Some(ControlKind::Select) => {
                target
                    .dom_mut()
                    .set_selected_index(map[&node], dom.selected_index(node));
            }
            _ => {}
        }
    }
    if let Some(select) = dom.open_select() {
        target.dom_mut().set_open(map[&select], true);
    }
    target.paint();
    if let Some(node) = document.focused() {
        assert!(target.focus(map[&node]), "{at}: {node:?} takes no focus");
        let visible = dom.state(node).contains(ElementState::FOCUS_VISIBLE);
        target
            .dom_mut()
            .set_owned_state(map[&node], ElementState::FOCUS_VISIBLE, visible)
            .unwrap();
    }
    target.paint();
    if document.interaction().window_blurred {
        target.handle(
            Input::Blur,
            data,
            &Formatters::new(),
            &mut crate::MemoryClipboard::default(),
        );
    }
    for &node in &nodes {
        if let Some((start, end)) = dom.selection_range(node) {
            assert!(target.set_selection_range(map[&node], start, end));
            assert_eq!(
                target.dom().selection_range(map[&node]),
                Some((start, end)),
                "{at}: {node:?}"
            );
            // The selection's direction, the blink's phase and the line's
            // scroll follow the input before, which a fresh build lacks.
            *target.dom_mut().editor_mut(map[&node]).unwrap() = dom.editor(node).unwrap().clone();
        }
    }
    target.paint();
    for &node in &nodes {
        if let Some((x, y)) = document.scroll_offset(node) {
            target.scroll_to(map[&node], x, y);
        }
    }
    if let Some(pointer) = pointer {
        target.handle(
            Input::PointerMove {
                x: pointer.0,
                y: pointer.1,
            },
            data,
            &Formatters::new(),
            &mut crate::MemoryClipboard::default(),
        );
    }
    target.paint();
    let fresh_dom = target.dom();
    assert_eq!(
        dump::controls(dom),
        dump::controls(fresh_dom),
        "{at}: the controls differ"
    );
    assert_eq!(
        document.focused().map(|node| map[&node]),
        target.focused(),
        "{at}"
    );
    let pseudos = [
        PseudoElement::Placeholder,
        PseudoElement::Selection,
        PseudoElement::SliderTrack,
        PseudoElement::SliderThumb,
        PseudoElement::ProgressValue,
        PseudoElement::Picker,
        PseudoElement::PickerIcon,
        PseudoElement::Checkmark,
    ];
    for &node in &nodes {
        let other = map[&node];
        assert_eq!(dom.state(node), fresh_dom.state(other), "{at}: {node:?}");
        assert_eq!(dom.selected_index(node), fresh_dom.selected_index(other));
        assert_eq!(
            dom.selection_range(node),
            fresh_dom.selection_range(other),
            "{at}: {node:?}"
        );
        assert!(
            document.style(node) == target.style(other),
            "{at}: {node:?}"
        );
        for pseudo in pseudos {
            assert!(
                document.pseudo_style(node, pseudo) == target.pseudo_style(other, pseudo),
                "{at}: {node:?} {pseudo:?}"
            );
        }
        assert_eq!(
            document.scroll_offset(node),
            target.scroll_offset(other),
            "{at}: {node:?}"
        );
    }
    assert_eq!(
        dump::display_list(document),
        dump::display_list(target),
        "{at}: the pictures differ"
    );
}

/// Random input, tree changes, changes from Rust and data changes on
/// [`MIXED_PAGE`]; after each frame, the bound data equals the controls,
/// the display list equals a whole build of the same tree, and now and
/// then (with no press held) the document equals a fresh build given its
/// values and states through the Rust API.
fn mixed_sequences(seeds: std::ops::Range<u64>, steps: usize) {
    use crate::ControlKind;
    let names = ["Bo", "Cy", "", "Dee"];
    let difficulties = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];
    let volumes = [0.0, 0.25, 0.5, 0.75, 1.0];
    for seed in seeds {
        let mut random = Random::new(seed);
        let mut data = Data::new();
        let mut mixed = Mixed::new(&data);
        let mut changes = Vec::new();
        let mut clipboard = crate::MemoryClipboard::default();
        let mut now = std::time::Duration::ZERO;
        let mut log = Vec::new();
        let mut pointer = None;
        let mut held = false;
        for step in 0..steps {
            // The kinds at the step's start: a `type` change within it may
            // follow a text field's commit.
            let dom = mixed.document.dom();
            let kinds: Vec<_> = dom
                .descendants(dom.root())
                .chain(dom.descendants(mixed.holder))
                .map(|node| (node, dom.control_kind(node)))
                .collect();
            for _ in 0..1 + random.below(3) {
                match random.below(16) {
                    0..3 => {
                        let change = random_tree_change(&mut random, &mixed);
                        mixed.change(&change);
                        log.push(format!("{change:?}"));
                        changes.push(change);
                    }
                    3 => {
                        log.push("rust".into());
                        changes.extend(random_rust_change(&mut random, &mut mixed));
                    }
                    4 => {
                        let name = random.pick(&names).to_owned();
                        let volume = volumes[random.below(volumes.len())];
                        let difficulty = difficulties[random.below(3)].clone();
                        let music = random.below(2) == 0;
                        let count = random.below(30) as i32 - 10;
                        let which = random.below(6);
                        log.push(format!("data {which}"));
                        data.change(|settings| match which {
                            0 => settings.name = name,
                            1 => settings.volume = volume,
                            2 => settings.difficulty = difficulty,
                            3 => settings.count = count,
                            4 => settings.title = Cow::Owned(format!("{name}\n{name} to\n")),
                            _ => settings.music = music,
                        });
                    }
                    5 => {
                        now += std::time::Duration::from_millis(random.below(800) as u64);
                        log.push(format!("time {now:?}"));
                        mixed.document.set_time(now);
                    }
                    6 => {
                        clipboard.text = [None, Some("pasted"), Some("a\nb"), Some("")]
                            [random.below(4)]
                        .map(str::to_owned);
                    }
                    _ => {
                        for input in random_mixed_input(&mut random, &mixed) {
                            log.push(format!("{input:?}"));
                            match input {
                                Input::PointerDown { x, y, .. } => {
                                    (pointer, held) = (Some((x, y)), true)
                                }
                                Input::PointerUp { x, y, .. } => {
                                    (pointer, held) = (Some((x, y)), false)
                                }
                                Input::PointerMove { x, y } | Input::Wheel { x, y, .. } => {
                                    pointer = Some((x, y))
                                }
                                Input::PointerLeave => pointer = None,
                                Input::Blur => (pointer, held) = (None, false),
                                _ => {}
                            }
                            mixed
                                .document
                                .handle(input, &data, &Formatters::new(), &mut clipboard);
                        }
                    }
                }
            }
            let at = format!(
                "seed {seed} step {step} after {:?}",
                &log[log.len().saturating_sub(6)..]
            );
            frame(&mut mixed.document, &mut data);
            // The `change` of a checkbox, radio or select comes right after
            // its `input` (a text field's and a range's commit edits made
            // before).
            let events = mixed.document.take_events();
            let dom = mixed.document.dom();
            for (index, event) in events.iter().enumerate() {
                let kind = dom.control_kind(event.target);
                if event.kind == crate::EventKind::Change
                    && kinds.contains(&(event.target, kind))
                    && matches!(
                        kind,
                        Some(ControlKind::Checkbox | ControlKind::Radio | ControlKind::Select)
                    )
                {
                    let before = index.checked_sub(1).map(|index| &events[index]);
                    assert!(
                        before.is_some_and(|before| before.kind == crate::EventKind::Input
                            && before.target == event.target),
                        "{at}: {kind:?} {events:?}"
                    );
                }
            }
            mixed.document.take_actions();
            // A picker shows only while its select or one of its options
            // has focus.
            let dom = mixed.document.dom();
            if let Some(select) = dom.open_select() {
                let focused = mixed.document.focused();
                assert!(
                    focused.is_some_and(|node| node == select || dom.parent(node) == Some(select)),
                    "{at}: {focused:?} with {select:?} open"
                );
            }
            if let Err(message) = mixed_agrees(&mixed, &data.settings) {
                panic!("{at}: {message}");
            }
            let whole = mixed.document.whole_display_list();
            let list = mixed.document.display_list();
            assert!(list.same_content(&whole) && list.text == whole.text, "{at}");
            let dom = mixed.document.dom();
            let active = dom
                .descendants(dom.root())
                .chain(dom.descendants(mixed.holder))
                .any(|node| dom.state(node).contains(crate::ElementState::ACTIVE));
            if !held && !active && random.below(2) == 0 {
                // Hover follows a new picture at the next frame.
                frame(&mut mixed.document, &mut data);
                if let Err(message) = mixed_agrees(&mixed, &data.settings) {
                    panic!("{at}: {message}");
                }
                assert_mixed_fresh(&mixed, &data, &changes, pointer, &at);
            }
        }
    }
}

#[test]
fn random_input_tree_and_data_changes_on_every_control_kind_equal_fresh_builds_and_keep_data_equal()
{
    mixed_sequences(0..40, 40);
}

#[test]
#[ignore = "about a minute in release mode"]
fn longer_random_input_tree_and_data_changes_on_every_control_kind_equal_fresh_builds() {
    mixed_sequences(0..2000, 80);
}
