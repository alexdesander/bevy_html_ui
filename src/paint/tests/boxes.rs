//! The edges, corners and colors of boxes, and which of them paint.

use super::*;

#[test]
fn visibility_hidden_paints_nothing_of_the_box_but_its_visible_descendants_paint() {
    let document = painted(
        "#h { visibility: hidden; background: red; border: 1px solid; height: 30px } \
         #v { visibility: visible; background: blue; height: 10px } span { color: rgb(0, 0, 255) }",
        "<div id=\"h\">a<span style=\"visibility: visible\">b</span>c<div id=\"v\"></div></div>",
    );
    let dump = dump::display_list(&document);
    assert!(!dump.contains("fill div#h"), "{dump}");
    assert!(!dump.contains("border div#h"), "{dump}");
    assert!(dump.contains("fill div#v"), "{dump}");
    // Only the visible run of the hidden block's text.
    assert!(
        dump.contains("text div#h 1 1 scale 1: \"b\" 11 9 10 10 #0000ffff\n"),
        "{dump}"
    );
    let h = document.dom().element_by_id("h").unwrap();
    assert!(!document.elements_at(25.0, 5.0).contains(&h));
}

#[test]
fn display_none_transparent_fills_and_zero_width_borders_paint_nothing() {
    let document = painted(
        "div { height: 10px } #n { display: none; background: red } \
         #t { background: rgba(255, 0, 0, 0); border: 0 solid red } \
         #s { border: 2px none red } #c { border: 3px solid transparent } \
         #e { width: 0; background: red; border-left: 0 solid red }",
        "<div id=\"n\"><div style=\"background: red\"></div></div><div id=\"t\"></div>\
         <div id=\"s\"></div><div id=\"c\"></div><div id=\"e\"></div>",
    );
    assert_eq!(dump::display_list(&document), "");
}

#[test]
fn colors_keep_the_bytes_of_the_computed_color() {
    let document = painted(
        "#a { height: 1px; background: rgba(10, 20, 30, 0.5); \
         border-top: 1px solid rgb(1 2 3 / 0.2); color: #fefdfc80 }",
        "<div id=\"a\">x</div>",
    );
    let dump = dump::display_list(&document);
    assert!(dump.contains("#0a141e80"), "{dump}");
    assert!(dump.contains("colors #01020333 "), "{dump}");
    assert!(dump.contains("#fefdfc80"), "{dump}");
}

#[test]
fn border_radii_resolve_px_percent_and_elliptical_forms_and_shrink_together_when_they_overlap() {
    let radii = |css: &str| {
        let document = painted(
            &format!("#a {{ width: 200px; height: 100px; background: red; {css} }}"),
            "<div id=\"a\"></div>",
        );
        let line = lines(&document, "fill").remove(0);
        line.split(" radii ").nth(1).unwrap_or("").to_owned()
    };
    assert_eq!(radii("border-radius: 10px"), "10 10 10 10 10 10 10 10");
    assert_eq!(radii("border-radius: 10%"), "20 10 20 10 20 10 20 10");
    assert_eq!(
        radii("border-radius: 10px 20px / 5px 50%"),
        "10 5 20 50 10 5 20 50"
    );
    // 150 + 150 along the top is 300 > 200: every radius times 2/3.
    assert_eq!(
        radii("border-top-left-radius: 150px; border-top-right-radius: 150px 30px"),
        "100 100 100 20 0 0 0 0"
    );
    assert_eq!(radii("border-radius: 0 10px"), "0 0 10 10 0 0 10 10");
    assert_eq!(radii("border-top-left-radius: 10px 0"), "");
}

#[test]
fn edges_snap_each_on_its_own_at_every_scale() {
    let css = "#a { margin-left: 10.4px; width: 20.3px; height: 20.3px; margin-top: 10.4px; \
               background: red }";
    let fill = |scale| {
        let document = painted_at(
            &format!("body {{ margin: 0 }} {css}"),
            "<div id=\"a\"></div>",
            scale,
        );
        lines(&document, "fill").remove(0)
    };
    // Recorded from Chromium: pixels 10 to 30, and 21 to 60 at scale 2.
    assert_eq!(fill(1.0), "fill div#a 10 10 21 21 #ff0000ff");
    assert_eq!(fill(2.0), "fill div#a 21 21 40 40 #ff0000ff");
    let document = painted_at(css, "<div id=\"a\"></div>", 2.0);
    assert_eq!(document.display_list().size, (1600, 1200));
}

#[test]
fn border_widths_are_whole_pixels_at_a_fractional_scale() {
    // 4.3px is 7 pixels at this scale, and 7 / scale * scale is not 7.
    let document = painted_at(
        "#a { border: 4.3px solid; height: 10px }",
        "<div id=\"a\"></div>",
        1.666_666_6,
    );
    let border = lines(&document, "border").remove(0);
    assert!(border.contains(" widths 7 7 7 7 "), "{border}");
}

#[test]
fn inline_elements_paint_per_line_with_their_start_edge_first_and_end_edge_last() {
    let document = painted(
        "div { width: 35px } span { background: red; border: 1px solid blue; border-radius: 3px }",
        "<div>a <span>bb cc dd</span></div>",
    );
    assert_eq!(
        lines(&document, "border"),
        [
            "border span 0 9 21 12 widths 1 0 1 1 colors #0000ffff #0000ffff #0000ffff #0000ffff radii 3 3 0 0 0 0 3 3",
            "border span 0 19 20 12 widths 1 0 1 0 colors #0000ffff #0000ffff #0000ffff #0000ffff",
            "border span 0 29 21 12 widths 1 1 1 0 colors #0000ffff #0000ffff #0000ffff #0000ffff radii 0 0 3 3 3 3 0 0",
        ]
    );
}

#[test]
fn border_radii_are_in_pixels_at_the_scale_and_shrink_for_the_vertical_sides_too() {
    let radii = |css: &str, scale| {
        let document = painted_at(
            &format!("#a {{ width: 100px; height: 40px; background: red; {css} }}"),
            "<div id=\"a\"></div>",
            scale,
        );
        let line = lines(&document, "fill").remove(0);
        line.split(" radii ").nth(1).unwrap_or("").to_owned()
    };
    assert_eq!(
        // 5% of the 200 by 80 pixels.
        radii("border-radius: 10px 5%", 2.0),
        "20 20 10 4 20 20 10 4"
    );
    // 10% of 100 by 40, plus 5px.
    assert_eq!(
        radii("border-radius: calc(10% + 5px)", 1.0),
        "15 9 15 9 15 9 15 9"
    );
    // At scale 2 the box is 200 by 80; the right side has 60 + 60 of
    // vertical radii, the tightest fit: every radius times 80 / 120.
    assert_eq!(
        radii(
            "border-radius: 10px 10px 30px 30px / 20px 30px 30px 20px",
            2.0
        ),
        "13.333334 26.666668 13.333334 40 40 40 40 26.666668"
    );
}

#[test]
fn a_corner_with_one_zero_radius_is_square_but_its_other_radius_still_shrinks_its_neighbors() {
    // Recorded from Chromium 158 with screenshots of a red 100x100 box:
    // with these radii pixel (90, 10) is red, so the top right corner
    // has a radius of 20 (100 / (200 + 50) times 50), not 50; the top
    // left corner stays square. CSS Backgrounds 3 section 5.5 sums the
    // radii as specified.
    let document = painted(
        "#a { width: 100px; height: 100px; background: red; \
         border-top-left-radius: 200px 0; border-top-right-radius: 50px }",
        "<div id=\"a\"></div>",
    );
    assert_eq!(
        lines(&document, "fill"),
        ["fill div#a 0 0 100 100 #ff0000ff radii 0 0 20 20 0 0 0 0"]
    );
}
