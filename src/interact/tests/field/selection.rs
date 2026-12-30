//! Selections, the clipboard and undo.

use std::time::Duration;

use super::*;
use crate::{
    Owner,
    css::PseudoElement,
    limits::{MAX_CLIPBOARD_TEXT, MAX_FIELD_VALUE, MAX_UNDO_STEPS},
    paint::Item,
};

/// A press and release of `key` with Control if `ctrl` and Shift if
/// `shift`, with `clipboard`.
fn chord(
    document: &mut Document,
    key: Key,
    ctrl: bool,
    shift: bool,
    clipboard: &mut MemoryClipboard,
) {
    for pressed in [true, false] {
        let input = KeyInput {
            key: key.clone(),
            code: "Key".into(),
            pressed,
            repeat: false,
            modifiers: Modifiers {
                ctrl,
                shift,
                ..Modifiers::default()
            },
        };
        handle_with(document, Input::Key(input), clipboard);
    }
}

fn ctrl(document: &mut Document, letter: &str, clipboard: &mut MemoryClipboard) {
    chord(
        document,
        Key::Character(letter.into()),
        true,
        false,
        clipboard,
    );
}

fn reports(document: &mut Document, needle: &str) -> usize {
    let reports = document.update_bindings(&Named::default(), &Formatters::new());
    reports
        .iter()
        .filter(|report| report.message.contains(needle))
        .count()
}

#[test]
fn clipboard_chords_copy_cut_and_paste_through_the_given_clipboard() {
    let (mut document, field) = field_document("<input id=t value='one two'>");
    let mut clipboard = MemoryClipboard::default();
    document.set_selection_range(field, 0, 3);
    ctrl(&mut document, "c", &mut clipboard);
    assert_eq!(clipboard.text.as_deref(), Some("one"));
    assert_eq!(document.dom().value(field).as_deref(), Some("one two"));
    document.take_events();
    document.set_selection_range(field, 3, 7);
    chord(&mut document, Key::Delete, false, true, &mut clipboard);
    assert_eq!(clipboard.text.as_deref(), Some(" two"));
    assert_eq!(document.dom().value(field).as_deref(), Some("one"));
    let events = document.take_events();
    assert!(events.iter().any(|event| event.kind == EventKind::Input));
    chord(&mut document, Key::Home, false, false, &mut clipboard);
    ctrl(&mut document, "v", &mut clipboard);
    assert_eq!(document.dom().value(field).as_deref(), Some(" twoone"));
    assert_eq!(document.dom().selection_range(field), Some((4, 4)));
    let insert = Key::Other("Insert".into());
    chord(&mut document, insert.clone(), false, true, &mut clipboard);
    assert_eq!(document.dom().value(field).as_deref(), Some(" two twoone"));
    ctrl(&mut document, "a", &mut clipboard);
    chord(&mut document, insert, true, false, &mut clipboard);
    assert_eq!(clipboard.text.as_deref(), Some(" two twoone"));
    ctrl(&mut document, "x", &mut clipboard);
    assert_eq!(document.dom().value(field).as_deref(), Some(""));
    // Nothing selected: nothing copied or cut.
    clipboard.text = Some("kept".into());
    ctrl(&mut document, "c", &mut clipboard);
    ctrl(&mut document, "x", &mut clipboard);
    assert_eq!(clipboard.text.as_deref(), Some("kept"));
    document.paint();
}

#[test]
fn a_password_field_copies_and_cuts_nothing_but_takes_a_paste() {
    let (mut document, field) = field_document("<input id=t type=password value=secret>");
    let mut clipboard = MemoryClipboard {
        text: Some("old".into()),
    };
    ctrl(&mut document, "a", &mut clipboard);
    ctrl(&mut document, "c", &mut clipboard);
    ctrl(&mut document, "x", &mut clipboard);
    assert_eq!(clipboard.text.as_deref(), Some("old"));
    assert_eq!(document.dom().value(field).as_deref(), Some("secret"));
    ctrl(&mut document, "v", &mut clipboard);
    assert_eq!(document.dom().value(field).as_deref(), Some("old"));
    document.paint();
}

#[test]
fn paste_keeps_normalized_line_breaks_only_in_a_textarea() {
    for (html, expected) in [
        ("<textarea id=t></textarea>", "a\nb\nc\nd"),
        ("<input id=t>", "abcd"),
    ] {
        let (mut document, field) = field_document(html);
        let mut clipboard = MemoryClipboard {
            text: Some("a\r\nb\rc\nd".into()),
        };
        ctrl(&mut document, "v", &mut clipboard);
        assert_eq!(document.dom().value(field).as_deref(), Some(expected));
        ctrl(&mut document, "z", &mut clipboard);
        assert_eq!(document.dom().value(field).as_deref(), Some(""));
    }
}

#[test]
fn a_pasted_line_break_has_normalized_input_data() {
    for text in ["\n", "\r\n", "\r"] {
        let (mut document, field) = field_document("<textarea id=t></textarea>");
        let mut clipboard = MemoryClipboard {
            text: Some(text.into()),
        };
        ctrl(&mut document, "v", &mut clipboard);
        assert_eq!(document.dom().value(field).as_deref(), Some("\n"));
        let events = document.take_events();
        let input = events
            .iter()
            .find(|event| event.kind == EventKind::Input)
            .unwrap();
        assert_eq!(input.info.data.as_deref(), Some("\n"));
    }
}

#[test]
fn a_textarea_copies_and_cuts_line_breaks_and_pastes_them_up_to_maxlength() {
    let (mut document, field) = field_document("<textarea id=t maxlength=6>ab\ncd</textarea>");
    let mut clipboard = MemoryClipboard::default();
    document.set_selection_range(field, 1, 4);
    ctrl(&mut document, "c", &mut clipboard);
    assert_eq!(clipboard.text.as_deref(), Some("b\nc"));
    ctrl(&mut document, "x", &mut clipboard);
    assert_eq!(document.dom().value(field).as_deref(), Some("ad"));
    // A CRLF takes one unit of the four left.
    clipboard.text = Some("1\r\n2\r\n3".into());
    ctrl(&mut document, "v", &mut clipboard);
    assert_eq!(document.dom().value(field).as_deref(), Some("a1\n2\nd"));
    assert_eq!(document.dom().selection_range(field), Some((5, 5)));
    let events = document.take_events();
    let pasted = events
        .iter()
        .rfind(|event| event.kind == EventKind::Input)
        .unwrap();
    assert_eq!(pasted.info.data.as_deref(), Some("1\n2\n"));
    ctrl(&mut document, "z", &mut clipboard);
    ctrl(&mut document, "z", &mut clipboard);
    assert_eq!(document.dom().value(field).as_deref(), Some("ab\ncd"));
    assert_eq!(document.dom().selection_range(field), Some((1, 4)));
}

#[test]
fn a_selection_highlights_each_line_it_covers() {
    let (mut document, field) = field_document(
        "<textarea id=t cols=4 rows=5 style='display: block; font: 20px Ahem'>abcdef\n\nghi</textarea>",
    );
    document.set_selection_range(field, 2, 10);
    document.paint();
    let selected = Owner::pseudo_of(field, PseudoElement::Selection);
    let lines: Vec<(f32, f32)> = document
        .display_list()
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Fill { node, rect, .. } if *node == selected => Some((rect.y, rect.x)),
            _ => None,
        })
        .collect();
    // The soft-wrapped line, its rest, the empty line and the last.
    assert_eq!(lines, [(3., 43.), (23., 3.), (43., 3.), (63., 3.)]);
}

#[test]
fn pasted_text_loses_line_breaks_and_keeps_to_maxlength() {
    let (mut document, field) = field_document("<input id=t maxlength=8 value=ab>");
    let mut clipboard = MemoryClipboard {
        text: Some("x\r\ny\nz\tw-long".into()),
    };
    chord(&mut document, Key::End, false, false, &mut clipboard);
    ctrl(&mut document, "v", &mut clipboard);
    assert_eq!(document.dom().value(field).as_deref(), Some("abxyzw-l"));
    // A paste replaces the selection, within maxlength.
    document.set_selection_range(field, 2, 8);
    clipboard.text = Some("\u{1F600}\u{1F600}\u{1F600}\u{1F600}".into());
    ctrl(&mut document, "v", &mut clipboard);
    assert_eq!(
        document.dom().value(field).as_deref(),
        Some("ab\u{1F600}\u{1F600}\u{1F600}")
    );
    document.paint();
}

#[test]
fn huge_clipboard_text_is_cut_with_one_diagnostic() {
    let (mut document, field) = field_document("<input id=t>");
    let mut clipboard = MemoryClipboard {
        text: Some("\u{e9}".repeat(MAX_CLIPBOARD_TEXT)),
    };
    ctrl(&mut document, "v", &mut clipboard);
    let value = document.dom().value(field).unwrap();
    assert_eq!(value.len(), MAX_CLIPBOARD_TEXT.min(MAX_FIELD_VALUE));
    assert_eq!(reports(&mut document, "longer than"), 1);
    // Pasted again into the full field: the field's limit, said once more.
    ctrl(&mut document, "v", &mut clipboard);
    assert_eq!(document.dom().value(field).unwrap().len(), MAX_FIELD_VALUE);
    assert_eq!(reports(&mut document, "longer than"), 1);
    // Typing into the full field is cut silently, the same run of cuts;
    // a huge paste after it still says so.
    handle(&mut document, Input::Text("x".into()));
    assert_eq!(reports(&mut document, "longer than"), 0);
    ctrl(&mut document, "v", &mut clipboard);
    assert_eq!(reports(&mut document, "longer than"), 1);
    document.paint();
}

#[test]
fn a_readonly_field_copies_but_does_not_cut_paste_or_undo() {
    let (mut document, field) = field_document("<input id=t readonly value=abc>");
    let mut clipboard = MemoryClipboard::default();
    ctrl(&mut document, "a", &mut clipboard);
    ctrl(&mut document, "c", &mut clipboard);
    assert_eq!(clipboard.text.as_deref(), Some("abc"));
    ctrl(&mut document, "x", &mut clipboard);
    ctrl(&mut document, "v", &mut clipboard);
    ctrl(&mut document, "z", &mut clipboard);
    assert_eq!(document.dom().value(field).as_deref(), Some("abc"));
}

#[test]
fn the_undo_history_keeps_its_last_steps_and_set_value_clears_it() {
    let (mut document, field) = field_document("<input id=t>");
    let mut clipboard = MemoryClipboard {
        text: Some("p".into()),
    };
    for _ in 0..MAX_UNDO_STEPS + 5 {
        ctrl(&mut document, "v", &mut clipboard);
    }
    assert_eq!(reports(&mut document, "undo history"), 1);
    for _ in 0..MAX_UNDO_STEPS + 5 {
        ctrl(&mut document, "z", &mut clipboard);
    }
    assert_eq!(document.dom().value(field).as_deref(), Some("ppppp"));
    ctrl(&mut document, "y", &mut clipboard);
    assert_eq!(document.dom().value(field).unwrap().len(), 6);
    document.dom_mut().set_value(field, "new");
    ctrl(&mut document, "z", &mut clipboard);
    chord(
        &mut document,
        Key::Character("z".into()),
        true,
        true,
        &mut clipboard,
    );
    assert_eq!(document.dom().value(field).as_deref(), Some("new"));
}

#[test]
fn a_pause_closes_the_open_typing_step() {
    let (mut document, field) = field_document("<input id=t>");
    let mut clipboard = MemoryClipboard::default();
    handle(&mut document, Input::Text("ab".into()));
    document.set_time(Duration::from_millis(900));
    handle(&mut document, Input::Text("c".into()));
    document.set_time(Duration::from_millis(1900));
    handle(&mut document, Input::Text("d".into()));
    ctrl(&mut document, "z", &mut clipboard);
    assert_eq!(document.dom().value(field).as_deref(), Some("abc"));
    ctrl(&mut document, "z", &mut clipboard);
    assert_eq!(document.dom().value(field).as_deref(), Some(""));
}

/// The fills owned by the selection of `field`, as the dump prints them.
fn selection_fills(document: &Document) -> Vec<String> {
    dump::display_list(document)
        .lines()
        .filter(|line| line.contains("::selection") || line.contains(" selected "))
        .map(str::to_owned)
        .collect()
}

#[test]
fn textarea_selection_colors_only_the_selected_glyphs_on_each_line() {
    let (mut document, field) =
        field_document("<textarea id=t style='font: 20px Ahem'>abcd\nefgh</textarea>");
    document.set_selection_range(field, 2, 6);
    document.paint();
    let mut colors = Vec::new();
    for item in &document.display_list().items {
        if let Item::Text { inline, origin, .. } = item {
            let runs = document.text_runs(inline.root, *origin, true);
            for run in runs.of(*inline) {
                for glyph in run.glyph_run.positioned_glyphs() {
                    let x = run.origin.0 + glyph.x - run.glyph_run.offset();
                    colors.push(run.selected.as_ref().is_some_and(|selected| {
                        selected
                            .spans
                            .iter()
                            .any(|&(start, end)| start <= x && x < end)
                    }));
                }
            }
        }
    }
    assert_eq!(
        colors,
        [false, false, true, true, true, false, false, false]
    );
}

#[test]
fn a_selection_paints_in_its_colors_without_the_caret_only_while_focused() {
    let (mut document, field) = field_document("<input id=t value='ab cd'>");
    document.set_selection_range(field, 1, 4);
    document.paint();
    let painted = selection_fills(&document);
    // The default colors, without a `::selection` rule.
    assert_eq!(painted.len(), 2, "{painted:?}");
    assert!(painted[0].contains("#4c8dffff"), "{painted:?}");
    assert!(painted[1].contains("selected #ffffffff"), "{painted:?}");
    assert!(!dump::display_list(&document).contains("caret"));
    document.blur();
    document.paint();
    assert!(selection_fills(&document).is_empty());
    assert!(document.focus(field));
    document.paint();
    assert_eq!(selection_fills(&document).len(), 2);
    document.set_sheets(vec![sheet(&format!(
        "{SHEET} #t::selection {{ color: rgb(1, 2, 3); background-color: rgb(4, 5, 6) }}"
    ))]);
    document.paint();
    let painted = selection_fills(&document);
    assert!(painted[0].contains("#040506ff"), "{painted:?}");
    assert!(painted[1].contains("selected #010203ff"), "{painted:?}");
    assert!(
        document
            .pseudo_style(field, PseudoElement::Selection)
            .is_some()
    );
    let fresh = document.whole_display_list();
    assert!(document.display_list().same_content(&fresh));
    assert_eq!(document.display_list().text, fresh.text);
}

#[test]
fn a_drag_past_the_edge_scrolls_the_line_a_grapheme_every_50_ms() {
    let (mut document, field) =
        field_document("<input id=t size=4 value='abcdefghijklmnopqrstuvwxyzabcdefgh'>");
    let press = |x: f32| Input::PointerDown {
        x,
        y: 15.0,
        button: Button::Primary,
        clicks: 1,
    };
    handle(&mut document, press(15.0));
    document.paint();
    handle(&mut document, Input::PointerMove { x: 400.0, y: 15.0 });
    document.paint();
    assert_eq!(document.scroll_offset(field), Some((0.0, 0.0)));
    let (_, end) = document.dom().selection_range(field).unwrap();
    for step in 1..=3 {
        document.set_time(Duration::from_millis(50 * step));
        document.paint();
    }
    assert_eq!(document.dom().selection_range(field), Some((0, end + 3)));
    assert!(document.scroll_offset(field).unwrap().0 > 0.0);
    handle(
        &mut document,
        Input::PointerUp {
            x: 400.0,
            y: 15.0,
            button: Button::Primary,
        },
    );
    document.set_time(Duration::from_millis(400));
    document.paint();
    assert_eq!(document.dom().selection_range(field), Some((0, end + 3)));
}

/// The model: an ASCII value with a caret and an anchor, an undo stack of
/// whole states, and a clipboard, with the operations written plainly.
#[derive(Clone, Default)]
struct Model {
    value: String,
    caret: usize,
    anchor: usize,
    undo: Vec<[(String, usize, usize); 2]>,
    redo: Vec<[(String, usize, usize); 2]>,
    open: Option<u8>,
    edited_at: u64,
    clipboard: Option<String>,
}

impl Model {
    fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    /// Replaces the selection, or `before..after` of an empty one, by
    /// `text`, as an edit of `group` at `now` (0 typing, 1 Backspace,
    /// 2 Delete, 3 alone).
    fn edit(&mut self, text: &str, back: bool, forward: bool, group: u8, now: u64) {
        let (mut start, mut end) = self.selection();
        if start == end && back {
            start = start.saturating_sub(1);
        }
        if start == end && forward {
            end = (end + 1).min(self.value.len());
        }
        if start == end && text.is_empty() {
            return;
        }
        let before = (self.value.clone(), self.caret, self.anchor);
        self.value.replace_range(start..end, text);
        self.caret = start + text.len();
        self.anchor = self.caret;
        let after = (self.value.clone(), self.caret, self.anchor);
        let paused = now - self.edited_at >= 1000;
        self.edited_at = now;
        self.redo.clear();
        let joins = !paused && matches!(self.open, Some(open) if group == 0 || open == group);
        match self.undo.last_mut() {
            Some(step) if joins => step[1] = after,
            _ => {
                self.undo.push([before, after]);
                self.open = (group != 3).then_some(group);
                if self.undo.len() > MAX_UNDO_STEPS {
                    self.undo.remove(0);
                }
            }
        }
    }

    fn step(&mut self, op: usize, letter: char, now: u64) {
        let len = self.value.len();
        let moved = |model: &mut Model, at: usize, extend: bool| {
            model.open = None;
            model.caret = at;
            if !extend {
                model.anchor = at;
            }
        };
        let (start, end) = self.selection();
        match op {
            0 => self.edit(&letter.to_string(), false, false, 0, now),
            1 => self.edit("", true, false, 1, now),
            2 => self.edit("", false, true, 2, now),
            3 => moved(
                self,
                if start != end {
                    start
                } else {
                    self.caret.saturating_sub(1)
                },
                false,
            ),
            4 => moved(
                self,
                if start != end {
                    end
                } else {
                    (self.caret + 1).min(len)
                },
                false,
            ),
            5 => moved(self, self.caret.saturating_sub(1), true),
            6 => moved(self, (self.caret + 1).min(len), true),
            7 => moved(self, 0, true),
            8 => moved(self, len, true),
            9 => {
                moved(self, len, false);
                self.anchor = 0;
            }
            10 if start != end => self.clipboard = Some(self.value[start..end].to_owned()),
            11 if start != end => {
                self.clipboard = Some(self.value[start..end].to_owned());
                self.edit("", false, false, 3, now);
            }
            12 => {
                if let Some(text) = self.clipboard.clone() {
                    self.edit(&text, false, false, 3, now);
                }
            }
            13 => {
                self.open = None;
                if let Some(step) = self.undo.pop() {
                    (self.value, self.caret, self.anchor) = step[0].clone();
                    self.redo.push(step);
                }
            }
            14 => {
                self.open = None;
                if let Some(step) = self.redo.pop() {
                    (self.value, self.caret, self.anchor) = step[1].clone();
                    self.undo.push(step);
                }
            }
            _ => {}
        }
    }
}

#[test]
fn random_selection_clipboard_and_undo_sequences_equal_a_simple_model() {
    let letters = ['a', 'b', ' ', 'z'];
    for seed in 0..150 {
        let mut random = Random::new(seed);
        let (mut document, field) = field_document("<input id=t size=5>");
        let mut clipboard = MemoryClipboard::default();
        let mut model = Model::default();
        let mut now = 0;
        for _ in 0..80 {
            if random.below(6) == 0 {
                now += [300, 1200][random.below(2)];
                document.set_time(Duration::from_millis(now));
            }
            let op = random.below(15);
            let letter = letters[random.below(letters.len())];
            model.step(op, letter, now);
            let key = |key: Key| (key, false, false);
            let shift = |key: Key| (key, false, true);
            let (pressed, ctrl, with_shift) = match op {
                0 => {
                    handle_with(
                        &mut document,
                        Input::Text(letter.to_string().into()),
                        &mut clipboard,
                    );
                    continue_check(&document, field, &model, seed);
                    continue;
                }
                1 => key(Key::Backspace),
                2 => key(Key::Delete),
                3 => key(Key::ArrowLeft),
                4 => key(Key::ArrowRight),
                5 => shift(Key::ArrowLeft),
                6 => shift(Key::ArrowRight),
                7 => shift(Key::Home),
                8 => shift(Key::End),
                9 => (Key::Character("a".into()), true, false),
                10 => (Key::Character("c".into()), true, false),
                11 => (Key::Character("x".into()), true, false),
                12 => (Key::Character("v".into()), true, false),
                13 => (Key::Character("z".into()), true, false),
                _ => (Key::Character("Z".into()), true, true),
            };
            chord(&mut document, pressed, ctrl, with_shift, &mut clipboard);
            assert_eq!(clipboard.text, model.clipboard, "seed {seed}");
            continue_check(&document, field, &model, seed);
            if random.below(4) == 0 {
                document.paint();
                let fresh = document.whole_display_list();
                let list = document.display_list();
                assert!(
                    list.same_content(&fresh) && list.text == fresh.text,
                    "seed {seed}"
                );
            }
        }
    }
}

fn continue_check(document: &Document, field: NodeId, model: &Model, seed: u64) {
    assert_eq!(
        document.dom().value(field).unwrap(),
        model.value,
        "seed {seed}"
    );
    assert_eq!(
        document.dom().selection_range(field),
        Some(model.selection()),
        "seed {seed} in {:?}",
        model.value
    );
    let editor = document.dom().editor(field).unwrap();
    assert_eq!(
        (editor.caret, editor.anchor),
        (model.caret, model.anchor),
        "seed {seed}"
    );
}
