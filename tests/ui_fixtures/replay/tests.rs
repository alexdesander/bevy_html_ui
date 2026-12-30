//! The cases that are replayed, by topic.

use std::{ffi::OsStr, fs, path::PathBuf};

use super::{CONTROL_GROUP, props::compare_step_props, replay};
use crate::{
    case_files::all_cases,
    styles::ListedProperties,
    ui_common::{AhemFonts, Fixture, InputStep, cases_dir, input_steps, sidecar, styled_document},
};

/// Replays each case and fails with everything that differs from Chromium.
fn assert_replays(cases: impl IntoIterator<Item = PathBuf>) {
    let mut fonts = AhemFonts::new();
    let mut problems = Vec::new();
    for case in cases {
        match replay(&case, &mut fonts) {
            Ok(differences) => problems.extend(differences),
            Err(failure) => problems.push(failure),
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

fn cases_of<'a>(group: &str, names: &'a [&str]) -> impl Iterator<Item = PathBuf> + use<'a> {
    let dir = cases_dir().join(group);
    names
        .iter()
        .map(move |name| dir.join(format!("{name}.html")))
}

/// The cases of `interact` that use only the pointer.
const POINTER_CASES: [&str; 8] = [
    "hover-nested-boxes",
    "hover-overlapping-boxes",
    "click-and-active-on-the-same-element",
    "click-on-common-ancestor",
    "double-click",
    "right-button-press",
    "pointer-events-between-siblings",
    "pointer-events-into-nested-children",
];

#[test]
fn every_pointer_case_replays_chromiums_events_hover_and_active_after_each_step() {
    assert_replays(cases_of("interact", &POINTER_CASES));
}

/// The cases of `interact` about focus and keys.
///
/// None of them presses Tab past the last element. There Chromium moves focus
/// out of the page, and this crate wraps around.
const FOCUS_CASES: [&str; 10] = [
    "autofocus-at-load",
    "focus-visible-after-tab-and-after-press",
    "focus-within-chains",
    "focused-element-hidden",
    "focused-element-removed",
    "key-chords-on-a-focused-element",
    "keys-go-to-the-focused-element-or-body",
    "press-focuses-the-nearest-focusable-ancestor",
    "press-on-buttons-focuses-them",
    "tab-order-with-tabindex",
];

#[test]
fn every_focus_and_key_case_replays_chromiums_events_and_focus_after_each_step() {
    assert_replays(cases_of("interact", &FOCUS_CASES));
}

/// The cases of `interact` about scrolling by input.
///
/// `scrollbar-thumb-drag-and-track-press` is left out. Chromium's default
/// scrollbars have arrow buttons and this crate's do not, so the thumb
/// travels farther here. `styled-scrollbar-drag-and-track-press` has the same
/// steps with styled scrollbars, which have no buttons.
const SCROLL_CASES: [&str; 6] = [
    "wheel-chains-through-nested-scrollers",
    "wheel-scrolls-horizontally",
    "wheel-scrolls-the-viewport",
    "keyboard-scrolls-the-focused-scroller",
    "styled-scrollbar-drag-and-track-press",
    "styled-viewport-scrollbar-drag-and-track-press",
];

#[test]
fn every_scroll_case_replays_chromiums_events_states_and_offsets_after_each_step() {
    assert_replays(cases_of("interact", &SCROLL_CASES));
}

/// All cases of [`CONTROL_GROUP`], sorted.
const CONTROL_CASES: [&str; 23] = [
    "checkbox-clicks-toggle",
    "checkbox-removed-while-space-is-held",
    "checkbox-removed-while-the-pointer-holds-it",
    "disabled-controls",
    "labels-around-interactive-content",
    "labels-forward-clicks",
    "radio-arrows-move-in-the-group",
    "radio-groups-by-name",
    "select-picker-against-the-right-edge",
    "select-picker-as-wide-as-its-options-and-a-scrollbar",
    "select-picker-clicks-on-options",
    "select-picker-flips-above",
    "select-picker-hover-inside-an-option",
    "select-picker-keys-and-presses",
    "select-picker-scrolled-by-the-wheel",
    "select-picker-scrolls",
    "select-picker-scrolls-below",
    "select-picker-under-a-transformed-select",
    "slider-drags-and-track-presses",
    "slider-keys",
    "slider-thumb-not-displayed",
    "space-on-checkbox-and-radio",
    "tab-through-radio-groups",
];

#[test]
fn every_control_case_replays_chromiums_events_states_and_values_after_each_step() {
    let mut names: Vec<String> = fs::read_dir(cases_dir().join(CONTROL_GROUP))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension() == Some(OsStr::new("html")))
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, CONTROL_CASES);
    assert_replays(cases_of(CONTROL_GROUP, &CONTROL_CASES));
}

/// The cases of `text-fields` with input.
const TEXT_FIELD_CASES: [&str; 16] = [
    "typing-and-editing-keys",
    "alt-chords-type-their-text",
    "placeholder-while-typing-and-clearing",
    "word-moves",
    "maxlength-and-readonly",
    "password-typing",
    "commits-on-enter-and-blur",
    "scroll-keeps-the-caret-in-view",
    "press-places-the-caret",
    "keyboard-selections",
    "undo-and-redo",
    "double-and-triple-click",
    "drag-selection",
    "drag-after-a-double-click",
    "select-steps",
    "autofocus-puts-the-caret-at-the-start",
];

/// The cases of `text-fields-ime`.
const IME_CASES: [&str; 9] = [
    "compose-and-commit",
    "cancel",
    "replace-and-undo",
    "cursor",
    "maxlength",
    "readonly",
    "blur",
    "blur-maxlength",
    "click",
];

/// The cases of `textarea` with input, but for those with a test of their
/// own.
const TEXTAREA_CASES: [&str; 29] = [
    "content",
    "typing",
    "maxlength",
    "wrapping",
    "scroll",
    "composition",
    "enter-and-undo",
    "wheel-and-hover",
    "selection-across-lines",
    "tab-keeps-the-caret",
    "scroll-up",
    "white-space",
    "focus-keeps-the-caret",
    "white-space-changes",
    "scrollbar-focus",
    "composition-presses",
    "lines-move",
    "lines-wrap",
    "lines-words",
    "lines-pointer",
    "lines-edges",
    "lines-drag",
    "lines-scroll",
    "lines-hidden",
    "lines-undo",
    "lines-end",
    "lines-range",
    "lines-drag-words",
    "lines-compose",
];

#[test]
fn every_text_field_case_replays_chromiums_values_selections_events_and_scrolling() {
    assert_replays(
        cases_of("text-fields", &TEXT_FIELD_CASES)
            .chain(cases_of("text-fields-ime", &IME_CASES))
            .chain(cases_of("textarea", &TEXTAREA_CASES)),
    );
}

#[test]
fn up_and_down_between_centered_lines_half_a_character_apart_land_as_in_chromium() {
    assert_replays(cases_of("textarea", &["lines-center"]));
}

#[test]
fn home_and_end_stay_on_a_line_that_starts_with_right_to_left_text() {
    assert_replays(cases_of("textarea", &["lines-rtl"]));
}

/// The cases of any group whose steps change classes, the `style` attribute
/// or the clock.
fn step_cases() -> Vec<PathBuf> {
    all_cases()
        .filter(|case| {
            let steps = sidecar(case, "input").and_then(|lines| input_steps(&lines));
            steps.unwrap_or_default().iter().any(|step| {
                matches!(
                    step,
                    InputStep::Wait(_)
                        | InputStep::Class { .. }
                        | InputStep::Style { .. }
                        | InputStep::Show(_)
                )
            })
        })
        .collect()
}

#[test]
fn every_case_of_class_style_and_clock_steps_replays_chromiums_values_after_each_step() {
    let cases = step_cases();
    assert!(!cases.is_empty(), "no case has class, style or wait steps");
    assert_replays(cases);
}

#[test]
fn a_step_recorded_without_the_values_of_the_props_file_or_with_values_it_lacks_is_stale() {
    let case = cases_dir().join("interact/class-style-and-show-steps.html");
    let document = styled_document(&case).unwrap();
    let mut record = Fixture::of(&case).unwrap().steps.swap_remove(0);
    let none = ListedProperties::default();
    assert!(compare_step_props("case", "load", &document, &none, &record).is_err());
    let listed = ListedProperties::of(&case, "case").unwrap();
    record.props.clear();
    assert!(compare_step_props("case", "load", &document, &listed, &record).is_err());
}
