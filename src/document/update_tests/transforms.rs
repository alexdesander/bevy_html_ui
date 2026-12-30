//! Changes of transforms and opacities, which lay nothing out.

use super::*;

#[test]
fn one_transform_for_another_styles_the_element_alone_and_lays_out_and_shapes_nothing() {
    let (mut document, mut fonts, sheets) = thousand_elements();
    let section = section(&document);
    let set = |document: &mut Document, value: &str| {
        let dom = document.dom_mut();
        dom.set_style_property(section, "transform", value).unwrap();
    };
    set(&mut document, "rotate(10deg)");
    let (work, _) = update(&mut document, &mut fonts);
    assert_eq!((work.styled, work.shaped, work.painted), (1, 0, 1));
    let mut revision = document.display_list().revision;
    for value in ["rotate(20deg)", "translate(50%, 1px) scale(2)"] {
        set(&mut document, value);
        let (work, computed) = update(&mut document, &mut fonts);
        // Only the table of transforms changes.
        let expected = Work {
            styled: 1,
            ..Work::default()
        };
        assert_eq!(work, expected, "{value}");
        assert!(computed.is_empty());
        assert_ne!(document.display_list().revision, revision);
        revision = document.display_list().revision;
        compare(&document, &sheets, &mut fonts).unwrap();
    }
    // A child that inherits the transform follows.
    let child = child_at(document.dom(), section, &[3]);
    let dom = document.dom_mut();
    dom.set_style_property(child, "transform", "inherit")
        .unwrap();
    update(&mut document, &mut fonts);
    set(&mut document, "skewX(10deg)");
    let (work, _) = update(&mut document, &mut fonts);
    assert_eq!((work.styled, work.laid_out), (2, 0));
    compare(&document, &sheets, &mut fonts).unwrap();
}

#[test]
fn a_change_of_opacity_lays_out_and_shapes_nothing() {
    let (mut document, mut fonts, sheets) = updated(
        "body { margin: 0; font: 10px Ahem; width: 50px } b { background: red }",
        "<p>one <span>two <b>three</b><i> four</i><u></u></span> five</p><div>six</div>\
         <section>a<em>b<div>c</div>d</em></section>",
    );
    let dom = document.dom();
    let elements: Vec<NodeId> = dom
        .descendants(dom.root())
        .filter(|&node| dom.tag(node).is_some())
        .collect();
    for &node in elements.iter().rev() {
        for value in ["0.5", "0.6", "0", "0.4", "1", "20%", "inherit", "0.9"] {
            let dom = document.dom_mut();
            dom.set_style_property(node, "opacity", value).unwrap();
            let (work, computed) = update(&mut document, &mut fonts);
            assert_eq!((work.laid_out, work.shaped), (0, 0), "{value}");
            assert!(computed.is_empty());
            compare(&document, &sheets, &mut fonts).unwrap_or_else(|e| panic!("{value}: {e}"));
        }
        if node.index() % 2 == 0 {
            let dom = document.dom_mut();
            dom.remove_style_property(node, "opacity").unwrap();
            update(&mut document, &mut fonts);
            compare(&document, &sheets, &mut fonts).unwrap();
        }
    }
}

#[test]
fn a_transform_of_a_pseudo_element_follows_its_element_and_lays_out_nothing() {
    let css = "body { margin: 0; font: 10px Ahem } p { --t: rotate(10deg) } \
               p::before { content: \"a\"; display: block; transform: var(--t) } \
               p::after { content: \"b\"; position: absolute; transform: inherit }";
    let (mut document, mut fonts, sheets) = updated(css, "<p>text<b>bold</b></p>");
    let body = document.dom().body().unwrap();
    let p = document.dom().first_child(body).unwrap();
    for (style, lays_out) in [
        ("--t: rotate(20deg)", false),
        ("--t: none", true),
        ("--t: scale(2)", true),
        ("transform: skewX(5deg)", true),
        ("transform: skewX(6deg)", false),
        ("", true),
    ] {
        document.dom_mut().set_attribute(p, "style", style).unwrap();
        let (work, _) = update(&mut document, &mut fonts);
        assert_eq!(work.laid_out > 0, lays_out, "{style}");
        // If nothing is laid out, only the table of transforms changes.
        let painted = u64::from(lays_out);
        assert_eq!((work.shaped, work.painted), (0, painted), "{style}");
        compare(&document, &sheets, &mut fonts).unwrap();
    }
}

#[test]
fn transforms_set_and_removed_around_positioned_boxes_equal_fresh_builds() {
    let boxes = "<i class=\"abs\">a</i><i class=\"fix\">f</i><i class=\"auto\">s</i>";
    let (mut document, mut fonts, sheets) = updated(
        "html { margin: 0 auto; width: 70px } body { margin: 2px; font: 10px Ahem } \
         .abs { position: absolute; right: 1px; top: 25%; width: 50%; height: 5px } \
         .fix { position: fixed; left: 25%; bottom: 2px; width: 8px; height: 50% } \
         .auto { position: fixed } .rel { position: relative; left: 3px } \
         .flex { display: flex } .ib { display: inline-block; width: 30px; overflow: hidden }",
        &format!(
            "<div class=\"rel\">x <b class=\"rel\">y <u class=\"ib\">z{boxes}</u>{boxes}</b></div>\
             <div class=\"flex\"><p>one</p><p class=\"ib\"><b>two</b><em>{boxes}</em></p>{boxes}</div>\
             <div><div class=\"fix\"><p>deep{boxes}</p></div></div>"
        ),
    );
    let dom = document.dom();
    let elements: Vec<NodeId> = dom
        .descendants(dom.root())
        .filter(|&node| dom.tag(node).is_some())
        .collect();
    let mut check = |document: &mut Document, what: &str| {
        document.update(&mut fonts.env());
        compare(document, &sheets, &mut fonts).unwrap_or_else(|error| panic!("{what}: {error}"));
    };
    // The inner elements come first, so that some have children that inherit.
    for &node in elements.iter().rev() {
        for value in [
            "rotate(30deg)",
            "none",
            "scale(0)",
            "scale(1)",
            "translate(50%, 1px)",
            "inherit",
        ] {
            let dom = document.dom_mut();
            dom.set_style_property(node, "transform", value).unwrap();
            check(&mut document, value);
        }
        // Half of the transforms stay, so that spaces are inside and beside
        // each other.
        if node.index() % 2 == 0 {
            let dom = document.dom_mut();
            dom.remove_style_property(node, "transform").unwrap();
            check(&mut document, "removed");
        }
    }
}
