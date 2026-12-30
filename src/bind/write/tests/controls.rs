//! Every kind of control shows its data and writes back.

use super::*;

#[test]
fn a_textarea_reads_and_writes_multiline_values() {
    let mut data = Data::new();
    data.change(|settings| settings.name = "a\r\nb".into());
    let (mut document, diagnostics) = page(
        "<textarea id=t data-value=\"settings.name\">default</textarea>",
        &data,
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(value(&document, "t"), "a\nb");
    type_into(&mut document, &data, "t", "c");
    let (writes, _) = frame(&mut document, &mut data);
    assert_eq!(kinds(&writes), [None]);
    assert_eq!(data.settings.name, "a\nbc");
    press(&mut document, &data, Key::Enter);
    let (writes, _) = frame(&mut document, &mut data);
    assert_eq!(kinds(&writes), [None]);
    assert_eq!(data.settings.name, "a\nbc\n");
}

#[test]
fn a_bound_textarea_stays_scrolled_until_its_data_shows_another_value() {
    let mut data = Data::new();
    // The line break never equals the value's, so the binding writes it at each change.
    data.change(|settings| settings.name = "a\r\nb\nc\nd\ne\nf".into());
    let (mut document, _) = page(
        "<textarea id=t style='display: block; font: 10px Ahem' data-value=\"settings.name\"></textarea>",
        &data,
    );
    let field = id(&document, "t");
    for typed in [false, true] {
        if typed {
            press(&mut document, &data, Key::Home);
            handle(&mut document, &data, Input::Text("x".into()));
        } else {
            document.focus(field);
        }
        frame(&mut document, &mut data);
        let (x, y, dx) = (10., 10., 0.);
        handle(&mut document, &data, Input::Wheel { x, y, dx, dy: 30. });
        frame(&mut document, &mut data);
        let scrolled = document.scroll_offset(field).unwrap();
        assert!(scrolled.1 >= 30., "{scrolled:?}");
        data.change(|settings| settings.count += 1);
        frame(&mut document, &mut data);
        assert_eq!(document.scroll_offset(field), Some(scrolled));
    }
    // The caret is on the first line.
    data.change(|settings| settings.name = "a\nb\nc\nd\ne\nf\ng".into());
    frame(&mut document, &mut data);
    let (_, y) = document.scroll_offset(field).unwrap();
    assert!(y < 10., "{y}");
}

#[test]
fn textareas_of_a_loop_bind_their_entries_and_a_fresh_copy_takes_its_default_text() {
    let mut data = Data::new();
    let (mut document, diagnostics) = page(
        "<div data-for=\"channel, i : settings.channels\">\
         <textarea data-value=\"channel.name\" data-attr-id=\"'n' + i\" placeholder=\"{{ i }}\"></textarea></div>\
         <textarea id=c data-if=\"settings.music\">x\ny</textarea>",
        &data,
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    type_into(&mut document, &data, "n1", "!");
    press(&mut document, &data, Key::Enter);
    type_into(&mut document, &data, "c", "z");
    assert_eq!(value(&document, "c"), "x\nyz");
    let (writes, _) = frame(&mut document, &mut data);
    assert_eq!(kinds(&writes), [None]);
    assert_eq!(data.settings.channels[0].name, "music");
    assert_eq!(data.settings.channels[1].name, "voice!\n");
    let second = id(&document, "n1");
    assert_eq!(document.dom().attribute(second, "placeholder"), Some("1"));
    for music in [false, true] {
        data.change(|settings| settings.music = music);
        frame(&mut document, &mut data);
    }
    assert_eq!(value(&document, "c"), "x\ny");
}

#[test]
fn text_and_password_fields_show_their_strings_and_write_each_edit_back() {
    let mut data = Data::new();
    let (mut document, diagnostics) = page(
        "<input id=a data-value=\"settings.name\"><input id=b type=password data-value=\"settings.secret\">\
         <input id=c data-value=\"settings.title\">",
        &data,
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(
        [
            value(&document, "a"),
            value(&document, "b"),
            value(&document, "c")
        ],
        ["Ann", "pw", "Hi"]
    );
    type_into(&mut document, &data, "a", "e");
    type_into(&mut document, &data, "b", "d");
    type_into(&mut document, &data, "c", "!");
    let (results, _) = frame(&mut document, &mut data);
    assert_eq!(kinds(&results), [None, None, None]);
    assert_eq!(data.settings.name, "Anne");
    assert_eq!(data.settings.secret, "pwd");
    assert_eq!(data.settings.title, "Hi!");
    // Data changed from Rust shows; the focused field keeps its caret, clamped.
    data.change(|settings| settings.title = Cow::Borrowed("H"));
    frame(&mut document, &mut data);
    assert_eq!(value(&document, "c"), "H");
    assert_eq!(
        document.dom().selection_range(id(&document, "c")),
        Some((1, 1))
    );
    // As after `set_value`, the edits before the data's value are not undone.
    let undo = KeyInput {
        key: Key::Character("z".into()),
        code: "KeyZ".into(),
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
    };
    data.change(|settings| settings.title = Cow::Borrowed("Hi!?"));
    frame(&mut document, &mut data);
    handle(&mut document, &data, Input::Key(undo));
    let (results, _) = frame(&mut document, &mut data);
    assert!(results.is_empty(), "{results:?}");
    assert_eq!(value(&document, "c"), "Hi!?");
    assert_eq!(data.settings.title, "Hi!?");
    // Text the game takes back before the bindings read it again shows its
    // value in the focused field.
    type_into(&mut document, &data, "a", "?");
    for write in document.take_writes() {
        assert_eq!(write.apply(&mut data.settings), Ok(()));
    }
    data.change(|settings| settings.name = "Anne".into());
    frame(&mut document, &mut data);
    assert_eq!(value(&document, "a"), "Anne");
}

#[test]
fn a_range_writes_numbers_into_integers_and_floats_and_shows_them() {
    let mut data = Data::new();
    let (mut document, _) = page(
        "<input id=v type=range min=0 max=1 step=0.25 data-value=\"settings.volume\">\
         <input id=l type=range min=0 max=1000 data-value=\"settings.level\">\
         <input id=c type=range min=-10 max=10 data-value=\"settings.count\">\
         <input id=s type=range min=0 max=4 step=any data-value=\"settings.scale\">\
         <input id=g type=range min=0 max=4 step=0.5 data-value=\"settings.gamma\">",
        &data,
    );
    assert_eq!(value(&document, "v"), "0.5");
    assert_eq!(value(&document, "l"), "3");
    assert_eq!(value(&document, "c"), "-2");
    assert_eq!(value(&document, "s"), "1.5");
    // A null `Option` shows as an empty value, which is the default.
    assert_eq!(value(&document, "g"), "2");
    step(&mut document, &data, "v", Nav::Right);
    step(&mut document, &data, "l", Nav::Right);
    step(&mut document, &data, "c", Nav::Left);
    step(&mut document, &data, "s", Nav::Right);
    step(&mut document, &data, "g", Nav::Right);
    let (results, _) = frame(&mut document, &mut data);
    assert_eq!(kinds(&results), [None; 5]);
    assert_eq!(data.settings.volume, 0.75);
    assert_eq!(data.settings.level, 4);
    assert_eq!(data.settings.count, -3);
    assert_eq!(data.settings.scale, 1.54);
    assert_eq!(data.settings.gamma, Some(2.5));
    data.change(|settings| {
        settings.volume = 0.25;
        settings.level = 200;
    });
    frame(&mut document, &mut data);
    assert_eq!(value(&document, "v"), "0.25");
    assert_eq!(value(&document, "l"), "200");
}

#[test]
fn checkboxes_write_booleans_and_radios_write_their_values_into_enums() {
    let mut data = Data::new();
    let (mut document, _) = page(
        "<input id=m type=checkbox data-checked=\"settings.music\">\
         <input id=p type=checkbox data-checked=\"settings.pair.1\">\
         <input id=e type=radio name=d value=Easy data-checked=\"settings.difficulty\">\
         <input id=n type=radio name=d value=Normal data-checked=\"settings.difficulty\">\
         <input id=h type=radio name=d value=Hard data-checked=\"settings.difficulty\">",
        &data,
    );
    assert!(checked(&document, "m") && !checked(&document, "p"));
    assert_eq!(
        [
            checked(&document, "e"),
            checked(&document, "n"),
            checked(&document, "h")
        ],
        [false, true, false]
    );
    activate(&mut document, &data, "m");
    activate(&mut document, &data, "p");
    activate(&mut document, &data, "h");
    let (results, _) = frame(&mut document, &mut data);
    // The radio unchecked by the click fires no `input`, so writes nothing.
    assert_eq!(kinds(&results), [None, None, None]);
    assert!(!data.settings.music);
    assert!(data.settings.pair.1);
    assert_eq!(data.settings.difficulty, Difficulty::Hard);
    data.change(|settings| {
        settings.difficulty = Difficulty::Easy;
        settings.music = true;
    });
    frame(&mut document, &mut data);
    assert!(checked(&document, "m"));
    assert_eq!(
        [
            checked(&document, "e"),
            checked(&document, "n"),
            checked(&document, "h")
        ],
        [true, false, false]
    );
    // A variant with fields shows no radio checked.
    data.change(|settings| settings.difficulty = Difficulty::Custom(2));
    let (_, diagnostics) = frame(&mut document, &mut data);
    assert_eq!(diagnostics.len(), 3, "{diagnostics:?}");
    assert!(!checked(&document, "e") && !checked(&document, "n") && !checked(&document, "h"));
}

#[test]
fn a_select_shows_its_value_and_writes_the_chosen_options_value() {
    let mut data = Data::new();
    let (mut document, _) = page(
        "<select id=s data-value=\"settings.difficulty\"><option>Easy</option><option>Normal</option>\
         <option value=Hard>Very hard</option></select>",
        &data,
    );
    assert_eq!(value(&document, "s"), "Normal");
    let select = id(&document, "s");
    // As the picker does: the value changes, then `input` fires.
    document.dom_mut().set_selected_index(select, Some(2));
    assert!(
        document
            .queue_write(select, &data, &Formatters::new())
            .is_none()
    );
    let (results, _) = frame(&mut document, &mut data);
    assert_eq!(kinds(&results), [None]);
    assert_eq!(data.settings.difficulty, Difficulty::Hard);
    data.change(|settings| settings.difficulty = Difficulty::Easy);
    frame(&mut document, &mut data);
    assert_eq!(document.dom().selected_index(select), Some(0));
}

#[test]
fn a_loop_entry_writes_into_its_list_at_its_index() {
    let mut data = Data::new();
    let (mut document, diagnostics) = page(
        "<div data-for=\"channel, i : settings.channels\">\
         <input type=range min=0 max=1 step=0.25 data-value=\"channel.volume\" data-attr-id=\"'v' + i\">\
         <input data-value=\"settings.channels[i].name\" data-attr-id=\"'n' + i\"></div>",
        &data,
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(value(&document, "v0"), "0.25");
    assert_eq!(value(&document, "v1"), "0.75");
    step(&mut document, &data, "v1", Nav::Left);
    type_into(&mut document, &data, "n0", "!");
    let (results, _) = frame(&mut document, &mut data);
    assert_eq!(kinds(&results), [None, None]);
    assert_eq!(data.settings.channels[1].volume, 0.5);
    assert_eq!(data.settings.channels[0].name, "music!");
    assert_eq!(data.settings.channels[0].volume, 0.25);
}

#[test]
fn reading_a_write_back_changes_nothing_in_the_document() {
    let mut data = Data::new();
    let (mut document, _) = page(
        "<input id=a data-value=\"settings.name\"><input id=v type=range data-value=\"settings.level\">",
        &data,
    );
    type_into(&mut document, &data, "a", "x");
    step(&mut document, &data, "v", Nav::Right);
    document.paint();
    let before = *document.work();
    let tree = dump::controls(document.dom());
    let (results, _) = frame(&mut document, &mut data);
    assert_eq!(kinds(&results), [None, None]);
    let work = *document.work() - before;
    assert_eq!(work.evaluated, 2);
    assert_eq!((work.styled, work.laid_out, work.painted), (0, 0, 0));
    assert_eq!(dump::controls(document.dom()), tree);
}
