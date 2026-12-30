use serde_json::{Value, json};

use crate::{
    screenshot::base64,
    session::key_event,
    shared::{InputStep, typed_key},
};

#[test]
fn keys_reach_chromium_with_their_dom_key_code_and_text() {
    let key = |text: &str| match InputStep::parse(&format!("key {text}")).unwrap() {
        InputStep::Key(key) => key,
        _ => unreachable!(),
    };
    let tab = key_event(key("Shift+Tab"), true);
    assert_eq!(
        tab,
        json!({ "type": "rawKeyDown", "key": "Tab", "code": "Tab", "windowsVirtualKeyCode": 9, "nativeVirtualKeyCode": 9, "modifiers": 8 })
    );
    let space = key_event(key("Space"), true);
    assert_eq!(
        (
            space["type"].as_str(),
            space["key"].as_str(),
            space["text"].as_str()
        ),
        (Some("keyDown"), Some(" "), Some(" "))
    );
    assert_eq!(key_event(key("Enter"), true)["text"], "\r");
    assert_eq!(key_event(key("Enter"), false)["text"], Value::Null);
    assert_eq!(
        key_event(key("ArrowDown"), false)["windowsVirtualKeyCode"],
        40
    );
    let a = key_event(key("a"), true);
    assert_eq!(
        (
            a["code"].as_str(),
            a["windowsVirtualKeyCode"].as_u64(),
            a["text"].as_str()
        ),
        (Some("KeyA"), Some(65), Some("a"))
    );
    assert_eq!(key_event(key("7"), true)["code"], "Digit7");
    assert_eq!(key_event(key("#"), false)["type"], "keyUp");
    // Alt 1, Ctrl 2, Shift 8; a chord with Ctrl types nothing, one with
    // Alt alone types its text.
    let chord = key_event(key("Ctrl+Shift+ArrowLeft"), true);
    assert_eq!(
        (chord["modifiers"].as_u64(), chord["type"].as_str()),
        (Some(10), Some("rawKeyDown"))
    );
    let select_all = key_event(key("Ctrl+a"), true);
    assert_eq!(
        (
            select_all["modifiers"].as_u64(),
            select_all["type"].as_str(),
            &select_all["text"]
        ),
        (Some(2), Some("rawKeyDown"), &Value::Null)
    );
    assert_eq!(key_event(key("Alt+x"), true)["modifiers"], 1);
    assert_eq!(key_event(key("Alt+x"), true)["text"], "x");
    assert_eq!(key_event(key("Ctrl+Alt+x"), true)["text"], Value::Null);
    for (name, code) in [("Backspace", 8), ("Delete", 46), ("Insert", 45)] {
        let event = key_event(key(name), true);
        assert_eq!(
            (
                event["key"].as_str(),
                event["code"].as_str(),
                event["windowsVirtualKeyCode"].as_u64(),
                event["type"].as_str()
            ),
            (Some(name), Some(name), Some(code), Some("rawKeyDown"))
        );
    }
    // Typing sends each character as a key with its text, a space as Space.
    let typed = key_event(typed_key('x'), true);
    assert_eq!(
        (typed["type"].as_str(), typed["text"].as_str()),
        (Some("keyDown"), Some("x"))
    );
    assert_eq!(key_event(typed_key(' '), true)["code"], "Space");
    assert_eq!(key_event(typed_key('é'), true)["text"], "é");
}

#[test]
fn base64_decodes_with_and_without_padding_and_refuses_anything_else() {
    assert_eq!(base64("").unwrap(), b"");
    assert_eq!(base64("TWFu").unwrap(), b"Man");
    assert_eq!(base64("TWE=").unwrap(), b"Ma");
    assert_eq!(base64("TQ==").unwrap(), b"M");
    assert_eq!(base64("+/8A").unwrap(), [0xfb, 0xff, 0x00]);
    for bad in ["TWF", "T===", "TQ==TWFu", "TW!u", "TWFu\n"] {
        assert_eq!(base64(bad), None, "{bad}");
    }
}
