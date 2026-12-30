//! Box shadows.

use super::*;

#[test]
fn shadows_paint_below_the_background_and_inset_ones_between_it_and_the_border() {
    let document = painted(
        "div { width: 20px; height: 10px; background: #fff; border: 2px solid; margin: 5px; \
         border-radius: 4px; box-shadow: 1px 2px red, inset 3px 0 4px blue, 0 0 6px 1px lime }",
        "<div></div>",
    );
    // The cutout is 1 px smaller than the box, as the box is opaque. The last
    // shadow paints first.
    assert_eq!(
        dump::display_list(&document).lines().collect::<Vec<_>>(),
        [
            "shadow div 6 6 22 12 shape 4 4 26 16 corners 5 5 5 5 5 5 5 5 blur 6 #00ff00ff radii 3 3 3 3 3 3 3 3",
            "shadow div 6 6 22 12 shape 6 7 24 14 corners 4 4 4 4 4 4 4 4 blur 0 #ff0000ff radii 3 3 3 3 3 3 3 3",
            "fill div 5 5 24 14 #ffffffff radii 4 4 4 4 4 4 4 4",
            "inset-shadow div 7 7 20 10 shape 10 7 20 10 corners 2 2 2 2 2 2 2 2 blur 4 #0000ffff radii 2 2 2 2 2 2 2 2",
            "border div 5 5 24 14 widths 2 2 2 2 colors #000000ff #000000ff #000000ff #000000ff radii 4 4 4 4 4 4 4 4",
        ]
    );
    let shadows = |value: &str| {
        let css = format!("div {{ width: 20px; height: 10px; box-shadow: {value} }}");
        lines(&painted(&css, "<div></div>"), "shadow").len()
    };
    for (value, count) in [
        ("0 0", 0),
        ("1px 0 transparent", 0),
        ("0 0 0 -5px", 0),
        ("0 0 3px -4px", 1),
        ("0 0 1px, none", 0),
        ("1px 1px, inset 1px 1px, 2px 2px", 2),
    ] {
        assert_eq!(shadows(value), count, "{value}");
    }
}

#[test]
fn a_shadow_that_a_line_cuts_has_a_clip_of_its_own_only_if_it_paints() {
    let clips = |shadow: &str| {
        let css = format!("body {{ font: 10px Ahem }} span {{ box-shadow: {shadow} }}");
        let document = painted(&css, "<p>one <span>two<br>three</span></p>");
        let count = document.display_list().clips.len();
        (count, lines(&document, "shadow").len())
    };
    assert_eq!(clips("1px 1px 2px red, 0 0 3px"), (2, 4));
    assert_eq!(clips("1px 1px transparent"), (0, 0));
    assert_eq!(clips("inset 1px 1px red"), (0, 0));
}

#[test]
fn the_box_of_the_canvas_background_is_cut_out_of_its_shadow_whole() {
    let document = painted(
        "body { margin: 5px; height: 20px; background: #fff; box-shadow: 0 0 0 2px red }",
        "",
    );
    let shadows = lines(&document, "shadow");
    assert!(shadows[0].starts_with("shadow body 5 5 "), "{shadows:?}");
}
