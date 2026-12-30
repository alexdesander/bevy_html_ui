//! Which elements are controls, and what the parser refuses in them.

use super::*;
use crate::dump;

#[test]
fn every_control_parses_with_its_kind() {
    let dom = body(
        "<button id=a>b</button><input id=b><input id=c type=PASSWORD><input id=d type=checkbox>\
         <input id=e type=radio><input id=f type=range><input id=g type=\"\"><select id=h> <option id=i>x</option> </select>\
         <progress id=j></progress><label id=k>l</label><option id=l>o</option>",
    );
    let kinds: Vec<std::option::Option<ControlKind>> =
        ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"]
            .iter()
            .map(|name| dom.control_kind(id(&dom, name)))
            .collect();
    use ControlKind::*;
    assert_eq!(
        kinds,
        [
            Button, Text, Password, Checkbox, Radio, Range, Text, Select, Option, Progress, Label,
            Option
        ]
        .map(Some)
    );
    assert_eq!(dom.control_kind(dom.body().unwrap()), None);
}

#[test]
fn unsupported_input_types_and_what_a_browser_moves_out_of_a_select_are_errors() {
    assert!(error("<input type=number>").contains("`<input type=\"number\">` is not supported"));
    assert!(error("<input type=submit>").contains("is not supported"));
    assert!(error("<select>x<option>a</option></select>").contains("text directly in `<select>`"));
    assert!(error("<select><div></div></select>").contains("`<div>` directly in `<select>`"));
    assert!(
        error("<select><option><input></option></select>").contains("`<input>` inside `<select>`")
    );
    assert!(error("<option><option></option></option>").contains("`<option>` inside `<option>`"));
    // Phrasing content is fine in an option.
    body("<select><option><b>x</b> y</option></select>");
}

#[test]
fn textarea_parses_escapable_raw_text_and_refuses_bindings() {
    let dom = body("<textarea id=t>\r\n\n<b>&amp;&#65;</b></TEXTAREA>");
    let t = id(&dom, "t");
    assert_eq!(dom.control_kind(t), Some(ControlKind::Textarea));
    assert_eq!(dom.text_content(t), "\n<b>&A</b>");
    assert_eq!(dom.value(t).as_deref(), Some("\n<b>&A</b>"));
    assert!(dump::controls(&dom).contains("Textarea value=\"\\n<b>&A</b>\""));
    assert!(error("<textarea>{{ settings.note }}</textarea>").contains("data-value"));
    assert!(error("<textarea>unclosed").contains("missing its"));
}

#[test]
fn a_textarea_ends_only_at_its_own_end_tag_and_may_be_empty() {
    let dom = body(
        "<textarea id=a placeholder=p>\n</textarea><textarea id=b></textareas></div><!-- x --></textarea ><p id=c>y</p>",
    );
    let a = id(&dom, "a");
    assert_eq!(dom.value(a).as_deref(), Some(""));
    assert!(dom.state(a).contains(ElementState::PLACEHOLDER_SHOWN));
    let b = dom.value(id(&dom, "b"));
    assert_eq!(b.as_deref(), Some("</textareas></div><!-- x -->"));
    assert_eq!(dom.text_content(id(&dom, "c")), "y");
    assert!(error("<select><textarea></textarea></select>").contains("`<textarea>`"));
    // Written as references, a binding is one all the same.
    assert!(error("<textarea>&#123;{ a }}</textarea>").contains("data-value"));
}
