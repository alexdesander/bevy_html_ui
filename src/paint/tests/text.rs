//! Text items and their glyph runs.

use super::*;

#[test]
fn each_layer_of_an_inline_root_paints_its_own_text_on_every_line_it_is_on() {
    let document = painted(
        "div { width: 40px } span { position: relative; top: 1px }",
        "<div>aa <span id=\"s\">bb cc</span> dd <span id=\"t\">ee</span></div>",
    );
    // `top` moves the elements 1 px down from the text of the root.
    assert_eq!(
        lines(&document, "text"),
        [
            "text div 0 0 scale 1: \"aa \" 0 8 30 10 #000000ff; \" \" 20 28 10 10 #000000ff; \"dd \" 0 38 30 10 #000000ff",
            "text span#s 0 0 scale 1: \"bb \" 0 19 30 10 #000000ff; \"cc\" 0 29 20 10 #000000ff",
            "text span#t 0 0 scale 1: \"ee\" 0 49 20 10 #000000ff",
        ]
    );
}

#[test]
fn decorations_reach_text_through_inline_elements_in_the_decorating_color_but_not_atomic_or_out_of_flow_boxes()
 {
    let document = painted(
        "#d { text-decoration: underline; color: rgb(1, 0, 0) } \
         #s { text-decoration: line-through; color: rgb(2, 0, 0) } \
         #b { display: inline-block; color: rgb(3, 0, 0) } \
         #a { position: absolute; color: rgb(4, 0, 0) }",
        "<div id=\"o\" style=\"text-decoration: underline; color: rgb(5, 0, 0)\">\
         <div id=\"d\">a<span id=\"s\">b<i>c</i></span><span id=\"b\">e</span>\
         <span id=\"a\">f</span></div></div>",
    );
    let text: Vec<String> = lines(&document, "text")
        .iter()
        .flat_map(|line| {
            line.split(": ")
                .nth(1)
                .unwrap()
                .split("; ")
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .map(|run| {
            let words: Vec<&str> = run.split(' ').collect();
            let mut kept = vec![words[0], words[5]];
            kept.extend(words[6..].chunks(4).map(|chunk| chunk[1]));
            kept.join(" ")
        })
        .collect();
    assert_eq!(
        text,
        [
            "\"a\" #010000ff #050000ff #010000ff",
            "\"b\" #020000ff #050000ff #010000ff #020000ff",
            "\"c\" #020000ff #050000ff #010000ff #020000ff",
            "\"e\" #030000ff",
            "\"f\" #040000ff",
        ]
    );
    let line_through = lines(&document, "text").join("\n");
    assert!(
        line_through.contains("line-through #020000ff"),
        "{line_through}"
    );
}

#[test]
fn text_runs_are_in_pixels_with_whole_baselines_and_whole_decorations_at_every_scale() {
    let css = "body { margin: 0; font: 10px Ahem } \
               #a { margin: 3.3px 0 0 10.3px; text-decoration: underline line-through }";
    let text = |scale| {
        let document = painted_at(css, "<div id=\"a\">xy</div>", scale);
        lines(&document, "text").remove(0)
    };
    // Laid out in 64ths of a px, the baseline is at 11.296875 CSS px:
    // whole at every scale, while x keeps its fraction. Ahem's lines
    // are under a CSS px thick, a whole pixel here at every scale.
    assert_eq!(
        text(1.0),
        "text div#a 10.296875 3.296875 scale 1: \"xy\" 10.296875 11 20 10 #000000ff \
         underline #000000ff 12 1 line-through #000000ff 8 1"
    );
    assert_eq!(
        text(2.0),
        "text div#a 20.59375 6.59375 scale 2: \"xy\" 20.59375 23 40 20 #000000ff \
         underline #000000ff 26 1 line-through #000000ff 18 1"
    );
    assert_eq!(
        text(1.5),
        "text div#a 15.4453125 4.9453125 scale 1.5: \"xy\" 15.4453125 17 30 15 #000000ff \
         underline #000000ff 19 1 line-through #000000ff 13 1"
    );
}

#[test]
fn the_text_of_an_inline_root_is_walked_once_for_all_its_layers() {
    let spans = "<span>a</span>".repeat(10_000);
    let document = painted(
        "div { white-space: nowrap } span { position: relative }",
        &format!("<div>{spans}</div>"),
    );
    let texts: Vec<InlineKey> = document
        .display_list()
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { inline, .. } => Some(*inline),
            _ => None,
        })
        .collect();
    // Past the limit of spans, the rest is text of the root.
    assert!(texts.len() > 8_000, "{}", texts.len());
    let visits = || crate::layout::RUN_VISITS.with(std::cell::Cell::get);
    let before = visits();
    let runs = document.text_runs(texts[0].root, (0.0, 0.0), true);
    let painted: usize = texts.iter().map(|&key| runs.of(key).count()).sum();
    assert!(painted >= texts.len());
    // A few line items per span (its text, its edges), walked once, not
    // once per layer.
    assert!(visits() - before < 40_000, "{}", visits() - before);
}

#[test]
fn text_runs_leave_out_what_inline_layout_adds_to_the_text() {
    let document = painted(
        "b { padding: 0 2px } #p { white-space: pre }",
        "<div>a<b>b</b>c<br>d</div><div id=\"p\">e\tf</div>",
    );
    let texts: Vec<String> = lines(&document, "text")
        .iter()
        .flat_map(|line| {
            line.split(": ")
                .nth(1)
                .unwrap()
                .split("; ")
                .map(|run| run.split(' ').next().unwrap().to_owned())
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        texts,
        ["\"a\"", "\"b\"", "\"c\"", "\"d\"", "\"e\"", "\"f\""]
    );
}

#[test]
fn a_hidden_inline_root_without_visible_text_has_no_text_item() {
    let document = painted(
        "#h { visibility: hidden } span { visibility: hidden }",
        "<div id=\"h\">a<span>b</span></div><div>c<span>d</span></div>",
    );
    assert_eq!(
        lines(&document, "text"),
        ["text div 0 10 scale 1: \"c\" 0 18 10 10 #000000ff"]
    );
}
