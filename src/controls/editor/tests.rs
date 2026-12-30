use super::{text_units::*, *};
use crate::test_support::Random;

#[test]
fn word_moves_follow_the_recorded_linux_rules() {
    let text = "one two.three  four-five six_seven, (eight)";
    let mut at = text.len();
    let mut lefts = Vec::new();
    while at > 0 {
        at = previous_word(text, at, false);
        lefts.push(at);
    }
    assert_eq!(lefts, [42, 37, 36, 34, 25, 20, 19, 15, 8, 7, 4, 0]);
    let mut rights = Vec::new();
    while at < text.len() {
        at = next_word(text, at, false);
        rights.push(at);
    }
    assert_eq!(rights, [3, 7, 8, 13, 19, 20, 24, 34, 35, 37, 42, 43]);
}

#[test]
fn a_password_is_one_word() {
    assert_eq!(previous_word("se cr.e", 6, true), 0);
    assert_eq!(next_word("se cr.e", 1, true), 7);
}

#[test]
fn graphemes_keep_combining_marks_and_joined_emoji_together() {
    let text = "ae\u{301}x\u{1F468}\u{200D}\u{1F469}y";
    let mut at = 0;
    let mut stops = Vec::new();
    while at < text.len() {
        at = next_grapheme(text, at);
        stops.push(at);
    }
    assert_eq!(stops, [1, 4, 5, 16, 17]);
    let mut back = Vec::new();
    while at > 0 {
        at = previous_grapheme(text, at);
        back.push(at);
    }
    assert_eq!(back, [16, 5, 4, 1, 0]);
}

#[test]
fn a_flag_and_a_hangul_syllable_of_jamo_are_one_grapheme_each() {
    let text = "\u{1F1E9}\u{1F1EA}\u{1100}\u{1161}\u{11A8}.";
    assert_eq!(next_grapheme(text, 0), 8);
    assert_eq!(next_grapheme(text, 8), 17);
    assert_eq!(previous_grapheme(text, 17), 8);
    assert_eq!(previous_grapheme(text, 8), 0);
    assert_eq!(previous_word(text, 17, false), 8);
    assert_eq!(next_word("", 0, false), 0);
    assert_eq!(previous_word("", 0, false), 0);
}

#[test]
fn typing_keeps_to_maxlength_in_utf16_units_and_drops_control_characters() {
    let mut editor = Editor::default();
    let edited = editor.edit("", Edit::Insert("a\u{1F600}b\nc"), Some(3), false);
    assert_eq!(edited, Edited::Changed("a\u{1F600}".to_owned()));
    assert_eq!(editor.caret, 5);
    let mut editor = Editor::default();
    assert_eq!(
        editor.edit("ab", Edit::Insert("\t\u{7}"), None, false),
        Edited::Nothing
    );
}

#[test]
fn typed_text_replaces_the_selection_within_maxlength() {
    let mut editor = Editor {
        caret: 3,
        anchor: 1,
        ..Editor::default()
    };
    let edited = editor.edit("abcd", Edit::Insert("xyz"), Some(4), false);
    assert_eq!(edited, Edited::Changed("axyd".to_owned()));
    assert_eq!(editor.selection(), (3, 3));
}

#[test]
fn text_past_the_value_limit_is_cut_and_said_so() {
    let mut editor = Editor::default();
    let long = "x".repeat(MAX_FIELD_VALUE + 10);
    let Edited::Cut(value) = editor.edit("", Edit::Insert(&long), None, false) else {
        panic!("not cut");
    };
    assert_eq!(value.len(), MAX_FIELD_VALUE);
    let full = value.clone();
    assert_eq!(
        editor.edit(&full, Edit::Insert("y"), None, false),
        Edited::Cut(full)
    );
}

/// The model: a string of ASCII letters and spaces and an index, with
/// the same operations written plainly.
fn model_step(value: &mut Vec<char>, caret: &mut usize, op: usize, letter: char) {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let left_word = |value: &[char], mut at: usize| {
        while at > 0 && value[at - 1] == ' ' {
            at -= 1;
        }
        if at > 0 && !word(value[at - 1]) {
            return at - 1;
        }
        while at > 0 && word(value[at - 1]) {
            at -= 1;
        }
        at
    };
    let right_word = |value: &[char], mut at: usize| {
        while at < value.len() && value[at] == ' ' {
            at += 1;
        }
        if at < value.len() && !word(value[at]) {
            return at + 1;
        }
        while at < value.len() && word(value[at]) {
            at += 1;
        }
        at
    };
    match op {
        0 => {
            value.insert(*caret, letter);
            *caret += 1;
        }
        1 if *caret > 0 => {
            *caret -= 1;
            value.remove(*caret);
        }
        2 if *caret < value.len() => {
            value.remove(*caret);
        }
        3 => *caret = caret.saturating_sub(1),
        4 => *caret = (*caret + 1).min(value.len()),
        5 => *caret = 0,
        6 => *caret = value.len(),
        7 => *caret = left_word(value, *caret),
        8 => *caret = right_word(value, *caret),
        9 => {
            let start = left_word(value, *caret);
            value.drain(start..*caret);
            *caret = start;
        }
        10 => {
            let end = right_word(value, *caret);
            value.drain(*caret..end);
        }
        _ => {}
    }
}

#[test]
fn random_typing_and_editing_keys_equal_a_simple_model() {
    let letters = ['a', 'b', ' ', ' ', '.', 'z', '_'];
    for seed in 0..300 {
        let mut random = Random::new(seed);
        let mut model: Vec<char> = Vec::new();
        let mut model_caret = 0;
        let mut value = String::new();
        let mut editor = Editor::default();
        for _ in 0..60 {
            let op = random.below(11);
            let letter = letters[random.below(letters.len())];
            model_step(&mut model, &mut model_caret, op, letter);
            let mut buffer = [0; 4];
            let edit = match op {
                0 => Some(Edit::Insert(letter.encode_utf8(&mut buffer))),
                1 => Some(Edit::Back(By::Grapheme)),
                2 => Some(Edit::Forward(By::Grapheme)),
                9 => Some(Edit::Back(By::Word)),
                10 => Some(Edit::Forward(By::Word)),
                _ => None,
            };
            match edit {
                Some(edit) => {
                    if let Edited::Changed(new) = editor.edit(&value, edit, None, false) {
                        value = new;
                    }
                }
                None => {
                    let how = match op {
                        3 => Move::Left(By::Grapheme),
                        4 => Move::Right(By::Grapheme),
                        5 => Move::Home,
                        6 => Move::End,
                        7 => Move::Left(By::Word),
                        _ => Move::Right(By::Word),
                    };
                    editor.move_caret(&value, how, false);
                }
            }
            let expected: String = model.iter().collect();
            assert_eq!(value, expected, "seed {seed}");
            assert_eq!(editor.caret, model_caret, "seed {seed} in {value:?}");
        }
    }
}
