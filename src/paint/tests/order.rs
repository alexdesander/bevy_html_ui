//! In which order boxes and their parts paint.

use super::*;

#[test]
fn painting_order_follows_css_2_appendix_e() {
    let positioned = "position: relative";
    let cases: [(String, &str, &[&str]); 7] = [
        (
            // Negative contexts, in-flow blocks, inline content, then
            // positioned boxes of `auto` and `0` in tree order, then
            // positive contexts by `z-index`.
            format!(
                "div {{ background: red; height: 10px }} #p2 {{ {positioned}; z-index: 2 }} #p1 {{ {positioned}; z-index: 1 }} \
                 #n {{ {positioned}; z-index: -1 }} #auto {{ {positioned} }} #zero {{ {positioned}; z-index: 0 }}"
            ),
            "<div id=\"p2\"></div><div id=\"auto\"></div><div id=\"n\"></div><div id=\"b\">x</div>\
             <div id=\"zero\"></div><div id=\"p1\"></div>",
            &[
                "fill div#n",
                "fill div#b",
                "text div#b",
                "fill div#auto",
                "fill div#zero",
                "fill div#p1",
                "fill div#p2",
            ],
        ),
        (
            // All block backgrounds before any text, nested blocks in
            // tree order.
            String::from("div { background: red }"),
            "<div id=\"a\">x<div id=\"a1\">y</div></div><div id=\"b\">z</div>",
            &[
                "fill div#a",
                "fill div#a1",
                "fill div#b",
                "text div#a",
                "text div#a1",
                "text div#b",
            ],
        ),
        (
            // Flex items paint atomically in the content phase, in
            // `order`; one with a `z-index` makes a context.
            String::from(
                "div { background: red } #f { display: flex } #i2 { order: -1 } #z { z-index: 1; width: 5px } \
                 #after { height: 5px }",
            ),
            "<div id=\"f\"><div id=\"i1\"><div id=\"c1\">a</div></div><div id=\"z\"></div>\
             <div id=\"i2\">b</div></div><div id=\"after\"></div>",
            &[
                "fill div#f",
                "fill div#after",
                "fill div#i2",
                "text div#i2",
                "fill div#i1",
                "fill div#c1",
                "text div#c1",
                "fill div#z",
            ],
        ),
        (
            // Within an inline root: inline backgrounds, then the text,
            // then the atomic inlines in order.
            String::from(
                "span { background: red } .ib { display: inline-block; background: blue }",
            ),
            "<div id=\"r\">a<span class=\"ib\" id=\"ib1\">b</span><span id=\"s\">c</span>\
             <span class=\"ib\" id=\"ib2\"></span></div>",
            &[
                "fill span#s",
                "text div#r",
                "fill span#ib1",
                "text span#ib1",
            ],
        ),
        (
            // A context confines its descendants; an `auto` one does not.
            format!(
                "div {{ background: red; height: 10px; {positioned} }} #c {{ z-index: 1 }} #c1 {{ z-index: 5 }} \
                 #s {{ z-index: 2 }} #a1 {{ z-index: 3 }}"
            ),
            "<div id=\"c\"><div id=\"c1\"></div></div><div id=\"a\"><div id=\"a1\"></div></div>\
             <div id=\"s\"></div>",
            &[
                "fill div#a",
                "fill div#c",
                "fill div#c1",
                "fill div#s",
                "fill div#a1",
            ],
        ),
        (
            // A relatively positioned inline element paints its
            // background and text with the positioned boxes.
            String::from(
                "#s { position: relative; background: red } #t { background: blue } \
                 #d { background: green }",
            ),
            "<div id=\"d\">a<span id=\"s\">b<span id=\"t\">c</span></span>d</div>",
            &[
                "fill div#d",
                "text div#d",
                "fill span#s",
                "fill span#t",
                "text span#s",
            ],
        ),
        (
            // Inside a context, its negative contexts come after its own
            // background and before its blocks.
            format!(
                "div {{ background: red; min-height: 10px }} #c {{ {positioned}; z-index: 1 }} \
                 #n {{ {positioned}; z-index: -1 }}"
            ),
            "<div id=\"c\"><div id=\"b\"></div><div id=\"n\"></div></div>",
            &["fill div#c", "fill div#n", "fill div#b"],
        ),
    ];
    for (css, body, expected) in cases {
        let document = painted(&css, body);
        assert_eq!(order(&document), expected, "{body}");
    }
}

#[test]
fn a_negative_z_index_inside_an_auto_positioned_box_paints_under_the_blocks_of_the_context() {
    let document = painted(
        "div { height: 10px; background: red } #a { position: relative } \
         #n { position: relative; z-index: -1 }",
        "<div id=\"b\"></div><div id=\"a\"><div id=\"n\"></div></div>",
    );
    assert_eq!(order(&document), ["fill div#n", "fill div#b", "fill div#a"]);
}

#[test]
fn every_item_names_the_element_it_paints_for() {
    let document = painted(
        "div, span { background: red }",
        "<div id=\"a\">x<span id=\"b\">y</span></div>",
    );
    let nodes: Vec<NodeId> = document
        .display_list()
        .items
        .iter()
        .map(|item| match item {
            Item::Fill { node, .. }
            | Item::Image { node, .. }
            | Item::Border { node, .. }
            | Item::Shadow { node, .. }
            | Item::Text { node, .. }
            | Item::BeginGroup { node, .. } => node.node(),
            Item::EndGroup => unreachable!("nothing fades"),
        })
        .collect();
    let id = |name| document.dom().element_by_id(name).unwrap();
    assert_eq!(nodes, [id("a"), id("b"), id("a")]);
}
