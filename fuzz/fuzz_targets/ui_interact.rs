//! A document that takes input equals one that is built anew, and input keeps
//! its states and queues in order.
//!
//! An input is a style sheet and a sequence of steps ([`sheet_and_steps`]) for
//! the document of `ui_mutate`, with actions and more controls ([`source`]). A
//! step is one of these:
//!
//! - a change of `ui_mutate`,
//! - input ([`input`]): the pointer, the wheel, keys, text, compositions,
//!   navigation, and focus or blur of the window. Places are often on
//!   scrollbars, range sliders, selects and their pickers, and some are not
//!   finite.
//! - a call from Rust ([`rust_call`]): focus, blur, scrolling, a selection or
//!   the time,
//! - pass-through or smooth scrolling turned on or off,
//! - a step of the real clock, so that glides run, end and get new targets.
//!
//! After every update the document equals one that is built anew from a clone
//! of its tree, with the same sheets, viewport, fonts and scroll offsets
//! ([`check`] names what is left out). Scroll offsets are finite and within
//! their range, and the queues stay within their limits. Hover is a chain from
//! the root element down, and so is `:focus-within`.
//!
//! The size of an input and the number of its steps have a limit.
//!
//! To seed the corpus, from the repository root:
//!
//! ```sh
//! mkdir -p fuzz/corpus/ui_interact
//! printf '.a:hover { padding: 3px } .b:active { color: red } .d:hover + * { display: none } li:hover::before { content: "h" }\0\x10\x05\x05\x00\x11\x05\x05\x00\x10\x30\x10\x00\x12\x30\x10\x00\x0b\x00\x00\x00\x08\x03\x00\x00\x10\x02\x02\x00\x13\x00\x00\x00\x0b\x00\x00\x00' > fuzz/corpus/ui_interact/sequence
//! printf 'html { overflow: auto } body { height: 3000px } html::-webkit-scrollbar-thumb:active { background: red }\0\x10\xf8\x0a\x00\x11\xf8\x0a\x00\x10\xf8\x60\x00\x12\xf8\x60\x00\x11\xf8\xc0\x00\x12\xf8\xc0\x00' > fuzz/corpus/ui_interact/viewport-bars
//! printf 'html { overflow: auto } body { height: 3000px }\0\x1f\x00\x00\x00\x14\x40\x40\x05\x1e\x08\x00\x00\x14\x40\x40\x05\x1e\x10\x00\x00\x1e\xff\x00\x00' > fuzz/corpus/ui_interact/glides
//! printf '.s::-webkit-slider-runnable-track { height: 6px; background: gray } .s::-webkit-slider-thumb { appearance: none; width: 12px; height: 12px } .s::-webkit-slider-thumb:hover { background: red } .s::-webkit-slider-thumb:active { width: 20px }\0\x10\xb4\x01\x00\x11\xb4\x01\x00\x10\xbc\x01\x00\x12\xbc\x01\x00\x11\xb8\x00\x00\x10\xc2\x00\x00\x12\xc2\x00\x00' > fuzz/corpus/ui_interact/sliders
//! ```

#![no_main]

mod shared {
    pub mod changes;
    pub mod fonts;
    pub mod rebuild;
    pub mod steps;
}

use std::time::Duration;

use bevy_html_ui::{
    Button, Clock, ControlKind, Document, Dom, ElementState, Formatters, Input, Key, KeyInput,
    MemoryClipboard, Modifiers, Nav, NodeId, Rect, ScrollBehavior, ScrollbarPart, SliderPart,
    Sources,
    css::SheetEntry,
    dump, html,
    limits::{MAX_CLIPBOARD_TEXT, MAX_INPUT_EVENTS, MAX_QUEUED_EVENTS},
    nav_for_key,
};
use libfuzzer_sys::fuzz_target;
use shared::{
    changes::{DOCUMENT, Subject, nodes},
    fonts::{FONTS, Fonts},
    rebuild::{assert_same_styles, fail_loading_images, rebuilt, sheet_sets_without_transitions},
    steps::{sheet_and_steps, steps},
};

/// The most steps that one input takes.
const MAX_STEPS: usize = 64;

fuzz_target!(|bytes: &[u8]| {
    let Some((css, step_bytes)) = sheet_and_steps(bytes) else {
        return;
    };
    let sets = sheet_sets_without_transitions(&css);
    let first = step_bytes.first().copied();
    let mut session = Session::new(&sets, first.unwrap_or(0));
    FONTS.with_borrow_mut(|fonts| {
        check(&mut session.subject, fonts);
        // A document that is built anew would repeat autofocus even after a
        // blur.
        if first.is_some_and(|kind| matches!(kind % 32, 22..=24)) {
            let document = &mut session.subject.document;
            document.focus(document.dom().element_by_id("t").unwrap());
        }
        for step in steps(step_bytes, MAX_STEPS) {
            session.step(step, fonts);
        }
        check(&mut session.subject, fonts);
    });
});

/// A document, and what a game has beside it.
struct Session<'a> {
    subject: Subject<'a>,
    formatters: Formatters,
    clipboard: MemoryClipboard,
    clock: Clock,
    pass_through: bool,
    smooth: bool,
    /// Whether a change may have set hover. Only input sets it before that.
    rust_states: bool,
}

impl<'a> Session<'a> {
    /// `first` picks what the clipboard holds.
    fn new(sets: &'a [Vec<SheetEntry>], first: u8) -> Session<'a> {
        let parsed = html::parse(&source()).expect("the document parses");
        let subject = Subject::new(parsed.dom, sets, |dom| {
            Document::new(dom).with_binding_locations(parsed.binding_locations)
        });
        let text = match first % 3 {
            0 => "a\nb c\r\n".to_owned(),
            1 => "\u{1F600}x\u{301}".to_owned(),
            _ => "y".repeat(MAX_CLIPBOARD_TEXT + 7),
        };
        Session {
            subject,
            formatters: Formatters::new(),
            clipboard: MemoryClipboard { text: Some(text) },
            clock: Clock::default(),
            pass_through: false,
            smooth: false,
            rust_states: false,
        }
    }

    fn step(&mut self, [kind, a, b, c]: [usize; 4], fonts: &mut Fonts) {
        let document = &mut self.subject.document;
        match kind % 32 {
            kind @ 0..16 => {
                self.rust_states |= kind == 8;
                if !self.subject.change([kind, a, b, c]) {
                    check(&mut self.subject, fonts);
                }
            }
            25 => {
                self.pass_through = !self.pass_through;
                document.set_pass_through(self.pass_through);
            }
            30 => {
                // Up to about 1.3 s of real time, so that glides run and end.
                // The scene clock stays, because a new document has it at 0.
                self.clock.real += Duration::from_millis((a * 5) as u64);
                document.set_clock(self.clock);
                check(&mut self.subject, fonts);
            }
            31 => {
                self.smooth = !self.smooth;
                document.set_smooth_scrolling(self.smooth);
            }
            kind @ 26.. => {
                let all = nodes(document.dom());
                rust_call(document, kind - 26, all[a % all.len()], b, c);
            }
            kind => self.input(kind - 16, a, b, c),
        }
    }

    fn input(&mut self, kind: usize, a: usize, b: usize, c: usize) {
        let document = &mut self.subject.document;
        let dom = document.dom();
        let container = dom
            .descendants(dom.root())
            .find(|&node| dom.tag(node) == Some("section"))
            .and_then(|node| document.border_box(node));
        let input = input(kind, a, b, c, container);
        let nav = match &input {
            Input::Key(key) => nav_for_key(key),
            _ => None,
        };
        let handled = document.handle(input, &NoSources, &self.formatters, &mut self.clipboard);
        if let Some(nav) = nav.filter(|_| !handled.key_used) {
            document.handle(
                Input::Navigate(nav),
                &NoSources,
                &self.formatters,
                &mut self.clipboard,
            );
        }
        assert!(document.take_events().len() <= MAX_INPUT_EVENTS);
        assert!(document.take_actions().len() <= MAX_QUEUED_EVENTS);
        // Keys and navigation do not move hover.
        if !self.rust_states && kind < 6 {
            assert!(hover_is_a_chain(document.dom()));
        }
    }
}

/// Sources without values, so an argument of an action that reads one is null.
struct NoSources;

impl Sources for NoSources {
    fn revision(&self, _: &str) -> Option<u64> {
        None
    }

    fn value(&self, _: &str) -> Option<&dyn bevy_reflect::PartialReflect> {
        None
    }
}

/// `ui_mutate`'s document with actions, focusable elements, a scroll container
/// and more controls: a radio group across subtrees, labels by `for` and by
/// wrapping, disabled controls, text fields and a textarea, a range slider in
/// its default look and one without it, and a select in its default look and a
/// customizable one.
fn source() -> String {
    DOCUMENT
        .replacen(
            "<div class=\"a\">",
            "<div class=\"a\" tabindex=\"0\" data-on-click=\"go(1, 'x')\" data-on-pointerover=\"over\" data-stop-pointerdown data-on-cancel=\"back\">",
            1,
        )
        .replacen(
            "<li>x</li>",
            "<li tabindex=\"2\" data-on-pointerdown=\"press(missing.y)\" data-on-dblclick=\"twice\" data-on-pointerenter=\"in(\" data-on-focus=\"f\">x</li>",
            1,
        )
        .replacen(
            "<section>",
            "<section tabindex=\"-1\" style=\"overflow: auto; height: 40px; width: 60px\" data-on-scroll=\"s\"><div style=\"height: 120px; width: 90px\"></div>",
            1,
        )
        .replacen("<b>", "<button>", 1)
        .replacen("</b>", "</button>", 1)
        .replacen(
            "<label>l</label>",
            "<label>l</label><label for=\"k\">k</label><input type=\"checkbox\" id=\"k\" data-on-change=\"v(value, checked)\">\
             <input type=\"radio\" name=\"g\" disabled><label><span>w</span><input type=\"radio\" name=\"g\" data-on-input=\"i(value)\"></label>\
             <input type=\"checkbox\" disabled checked><label for=\"k\"><a href=\"#\">a</a></label>\
             <input type=\"range\" style=\"position: fixed; left: 300px; top: 10px\" data-on-change=\"r(value)\">\
             <input type=\"range\" class=\"s\" min=\"-5\" max=\"5\" step=\"0.5\" style=\"position: fixed; left: 300px; top: 40px; appearance: none; padding: 2px\">\
             <select style=\"position: fixed; left: 300px; top: 70px\" data-on-change=\"c(value)\"><option>o</option><option disabled>p</option><option selected>q</option><option>r</option></select>\
             <select style=\"position: fixed; left: 380px; top: 70px; appearance: base-select\"><option>s</option><option>t</option></select>",
            1,
        )
        .replacen(
            "<li class=\"e\">y",
            "<li class=\"e\"><input type=\"radio\" name=\"g\" checked>y",
            1,
        )
        .replacen(
            "<section ",
            "<input value=\"ab cd.e\" maxlength=\"12\" size=\"4\"><input type=\"password\" placeholder=\"p q\"><input readonly value=\"r\">\
             <textarea id=\"t\" cols=\"5\" rows=\"2\" maxlength=\"96\">abcdefghi\nx\nab cd</textarea><section ",
            1,
        )
}

/// The place of a pointer. It is mostly in the viewport, and sometimes beyond
/// it or not finite.
///
/// From 180 on, `a` picks a place that is worth more tries: the sliders and
/// selects, from 200 the scrollbars of `container`, and from 240 the scrollbar
/// of the viewport, at its right edge.
fn place(a: usize, b: usize, container: Option<Rect>) -> (f32, f32) {
    let y = b as f32 * 3.0 - 20.0;
    match (a, container) {
        (180..200, _) => {
            // The sliders, the selects, and their pickers below them.
            let rows = [18.0, 50.0, 80.0, 105.0, 130.0, 160.0];
            (300.0 + (a - 180) as f32 * 7.0, rows[b % 6])
        }
        (200..240, Some(rect)) => {
            let inset = (a - 200) as f32 % 16.0;
            if a < 228 {
                (rect.x + rect.width - inset, rect.y + b as f32 % rect.height)
            } else {
                (rect.x + b as f32 % rect.width, rect.y + rect.height - inset)
            }
        }
        (240..255, _) => (800.0 - (a - 240) as f32, y),
        (255, _) if b == 255 => (f32::NAN, f32::INFINITY),
        (255, _) => (-1e30, b as f32),
        _ => (a as f32 * 4.0 - 20.0, y),
    }
}

/// The input of a step, with places in the sense of [`place`].
fn input(kind: usize, a: usize, b: usize, c: usize, container: Option<Rect>) -> Input {
    let (x, y) = place(a, b, container);
    let button = [
        Button::Primary,
        Button::Secondary,
        Button::Middle,
        Button::Other(7),
    ][c % 4];
    match kind {
        0 => Input::PointerMove { x, y },
        1 => Input::PointerDown {
            x,
            y,
            button,
            clicks: (c / 4 % 4) as u8,
        },
        2 => Input::PointerUp { x, y, button },
        3 => Input::PointerLeave,
        4 => Input::Wheel {
            x,
            y,
            dx: if c % 3 == 0 { c as f32 - 128.0 } else { 0.0 },
            dy: match c {
                0 => f32::NAN,
                255 => f32::INFINITY,
                _ => (c % 7) as f32 * 40.0 - 120.0,
            },
        },
        5 if c % 2 == 0 => Input::Blur,
        5 => Input::Focus,
        6 => Input::Key(key(b, c)),
        // Also control characters and a long run.
        7 if c % 2 == 0 => {
            let texts = [
                "x",
                "a b",
                "\u{301}",
                "\n\t",
                "\u{1F600}",
                "zzzzzzzzzzzzzzzzzzzz",
            ];
            Input::Text(texts[c / 2 % 6].into())
        }
        8 if c % 2 == 0 => composition(a, b, c),
        _ => Input::Navigate(
            [
                Nav::Next,
                Nav::Previous,
                Nav::Up,
                Nav::Down,
                Nav::Left,
                Nav::Right,
                Nav::ActivatePress,
                Nav::ActivateRelease,
                Nav::Cancel,
            ][c % 9],
        ),
    }
}

/// The input of an input method.
fn composition(a: usize, b: usize, c: usize) -> Input {
    match c / 2 % 6 {
        0..=2 => Input::Preedit {
            text: ["", "a", "に本", "a😀b", "e\u{301}", "a\nb"][a % 6].into(),
            cursor: (b % 4 != 0).then_some((b % 8, c % 8)),
        },
        3 => Input::Commit(["é", "日本", "", "ok", "a\r\nb"][b % 5].into()),
        4 => Input::DeleteSurrounding {
            before: a,
            after: b,
        },
        _ => Input::ImeDisabled,
    }
}

/// A key from `c`, with modifiers from `b`, so that every key comes with every
/// chord.
fn key(b: usize, c: usize) -> KeyInput {
    let keys = [
        Key::Tab,
        Key::Enter,
        Key::Space,
        Key::Escape,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::Character("a".into()),
        Key::Other("F1".into()),
        Key::PageUp,
        Key::PageDown,
        Key::Home,
        Key::End,
        Key::Backspace,
        Key::Delete,
        // For the chords of the clipboard and of undo.
        Key::Character("c".into()),
        Key::Character("x".into()),
        Key::Character("v".into()),
        Key::Character("z".into()),
        Key::Character("y".into()),
        Key::Other("Insert".into()),
    ];
    KeyInput {
        key: keys[c % keys.len()].clone(),
        code: "KeyA".into(),
        pressed: c / 10 % 2 == 0,
        repeat: c / 20 % 2 == 1,
        modifiers: Modifiers {
            shift: b % 2 == 1,
            ctrl: b / 2 % 2 == 1,
            ..Modifiers::default()
        },
    }
}

/// Focus, blur, a scroll call, a selection or the time, from Rust. Amounts may
/// not be finite.
fn rust_call(document: &mut Document, kind: usize, node: NodeId, b: usize, c: usize) {
    let amount = |byte: usize| match byte {
        255 => f32::NAN,
        254 => f32::INFINITY,
        _ => byte as f32 - 100.0,
    };
    let behavior = [
        ScrollBehavior::Auto,
        ScrollBehavior::Instant,
        ScrollBehavior::Smooth,
    ][(b ^ c) % 3];
    match kind {
        0 if c % 2 == 0 => {
            document.focus(node);
        }
        0 => document.blur(),
        1 => document.scroll_to_with(node, amount(b), amount(c), behavior),
        2 => document.scroll_by_with(node, amount(b), amount(c), behavior),
        _ if b % 3 == 0 => {
            document.set_selection_range(node, c, b);
        }
        // For the pauses that end an undo step, and for auto-scroll.
        _ if b % 3 == 1 => document.set_time(Duration::from_millis(c as u64 * 40)),
        _ => document.scroll_into_view_with(node, behavior),
    }
}

/// Updates the document and compares it with one that is built anew.
///
/// Some states cannot be given to a new document, so they are left out:
///
/// - The hovered or pressed part of a scrollbar or a slider. While there is
///   one, the styles of such parts and the display lists are not compared.
/// - The time and the focus of the window, by which the caret blinks, the
///   selection and the composition. The display lists are compared without
///   them.
fn check(subject: &mut Subject, fonts: &mut Fonts) {
    let mut env = fonts.env(subject.generation);
    subject
        .document
        .update_bindings(&NoSources, &Formatters::new());
    subject.document.update(&mut env);
    fail_loading_images(&mut subject.document);
    subject.document.update(&mut env);

    let mut fresh = rebuilt(subject);
    fresh.update(&mut env);
    let document = &subject.document;
    let dom = document.dom();
    for node in dom.descendants(dom.root()) {
        if let Some((x, y)) = document.scroll_offset(node) {
            fresh.scroll_to_with(node, x, y, ScrollBehavior::Instant);
        }
    }
    fresh.update(&mut env);

    assert!(focus_is_a_chain(document));
    for node in dom.descendants(dom.root()) {
        if let (Some(offset), Some(range)) =
            (document.scroll_offset(node), document.scroll_range(node))
        {
            let within = |at: f32, end: f32| at.is_finite() && (0.0..=end).contains(&at);
            assert!(within(offset.0, range.0) && within(offset.1, range.1));
        }
    }
    let scrollbar_part = dom
        .descendants(dom.root())
        .any(|node| document.scrollbar_part(node) != ScrollbarPart::default());
    let slider_part = dom
        .descendants(dom.root())
        .any(|node| document.slider_part(node) != SliderPart::default());
    assert_same_styles(document, &fresh, |pseudo| {
        (scrollbar_part && pseudo.is_scrollbar()) || (slider_part && pseudo.is_slider_part())
    });
    if !scrollbar_part && !slider_part {
        assert_eq!(
            without_editing(&dump::display_list(document)),
            without_editing(&dump::display_list(&fresh))
        );
    }
    for (x, y) in [(5.0, 5.0), (30.0, 12.0), (100.0, 40.0)] {
        assert_eq!(document.elements_at(x, y), fresh.elements_at(x, y));
    }
}

/// A dumped display list without the caret, the selection and the composition
/// of a text field.
fn without_editing(list: &str) -> String {
    list.lines()
        .filter(|line| {
            !line.contains(" caret ")
                && !line.contains("::selection ")
                && !line.contains(" composition ")
        })
        .map(without_selected)
        .collect::<Vec<_>>()
        .join("\n")
}

/// A line of a display list without the selection colors of its text runs.
fn without_selected(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find(" selected #") {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let end = ["; ", " underline", " line-through"]
            .iter()
            .filter_map(|mark| rest.find(mark))
            .min()
            .unwrap_or(rest.len());
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Whether `FOCUS` is on the focused element alone, and `FOCUS_WITHIN` on it and
/// its ancestors alone.
fn focus_is_a_chain(document: &Document) -> bool {
    let dom = document.dom();
    let chain: Vec<NodeId> = document
        .focused()
        .map(|node| {
            // An option of an open picker is in the top layer, so it has the
            // state alone.
            let open = dom.parent(node).is_some_and(|select| {
                dom.tag(select) == Some("select") && dom.state(select).contains(ElementState::OPEN)
            });
            if open && dom.tag(node) == Some("option") {
                return vec![node];
            }
            std::iter::successors(Some(node), |&up| dom.parent(up))
                .filter(|&up| dom.tag(up).is_some())
                .collect()
        })
        .unwrap_or_default();
    dom.descendants(dom.root()).all(|node| {
        let state = dom.state(node);
        state.contains(ElementState::FOCUS_WITHIN) == chain.contains(&node)
            && state.contains(ElementState::FOCUS) == (document.focused() == Some(node))
    })
}

/// Whether the parent of each hovered element is hovered too, up to the root
/// element. The control of a hovered label may be hovered without its parent.
fn hover_is_a_chain(dom: &Dom) -> bool {
    let hovered = |node: NodeId| dom.state(node).contains(ElementState::HOVER);
    let labeled: Vec<NodeId> = dom
        .descendants(dom.root())
        .filter(|&node| hovered(node) && dom.control_kind(node) == Some(ControlKind::Label))
        .filter_map(|label| match dom.attribute(label, "for") {
            Some(id) => dom.element_by_id(id),
            None => dom.descendants(label).find(|&node| {
                dom.control_kind(node)
                    .is_some_and(|kind| !matches!(kind, ControlKind::Option | ControlKind::Label))
            }),
        })
        .collect();
    dom.descendants(dom.root())
        .filter(|&node| hovered(node))
        .all(|node| {
            labeled.contains(&node)
                || dom
                    .parent(node)
                    .is_none_or(|parent| parent == dom.root() || hovered(parent))
        })
}
