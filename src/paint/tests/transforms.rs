//! Transformed boxes and the maps of their transforms.

use super::*;

#[test]
fn right_angles_and_their_sums_are_exact() {
    for (value, expected) in [
        ("rotate(90deg)", [0.0, 1.0, -1.0, 0.0]),
        ("rotate(-0.25turn)", [0.0, -1.0, 1.0, 0.0]),
        ("rotate(200grad)", [-1.0, 0.0, 0.0, -1.0]),
        (
            "rotate(45deg) rotate(315deg) rotate(0.5turn)",
            [-1.0, 0.0, 0.0, -1.0],
        ),
        ("rotate(720deg) scale(2, 3)", [2.0, 0.0, 0.0, 3.0]),
    ] {
        let document = painted(&format!("div {{ transform: {value} }}"), "<div>x</div>");
        let body = document.dom().body().unwrap();
        let div = document.dom().first_child(body).unwrap();
        let map = Transform::of(document.style(div).unwrap(), (10.0, 10.0), 1.0);
        for (found, expected) in map.0.iter().zip(expected) {
            assert!((found - expected).abs() < 1e-6, "{value}: {map:?}");
        }
    }
}

#[test]
fn the_way_back_undoes_a_transform_and_one_without_an_area_has_none() {
    let map = Transform([2.0, 0.5, -1.0, 3.0, 7.0, -4.0]);
    let (x, y) = map.inverse().unwrap().apply(map.apply((5.0, 9.0)));
    assert!((x - 5.0).abs() < 1e-5 && (y - 9.0).abs() < 1e-5);
    for singular in [
        [0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        [1.0, 1.0, 1.0, 1.0, 0.0, 0.0],
        [1e20, 0.0, 0.0, 1e20, 0.0, 0.0],
        [1e-20, 0.0, 0.0, 1.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 1.0, 1e30, 0.0],
    ] {
        assert_eq!(Transform(singular).inverse(), None, "{singular:?}");
    }
}

#[test]
fn extreme_functions_give_finite_maps_whose_way_back_is_one_too() {
    let functions = [
        "scale(1e38)",
        "scale(1e-38)",
        "scale(1e12, -1e-12)",
        "scale(1e4)",
        "rotate(1e15deg)",
        "skew(90deg, 89.9999deg)",
        "translate(1e30px, -1e30%)",
        "matrix(1e38, 1e38, -1e38, 1e38, 1e38, -1e38)",
        "matrix(0, 1e6, -1e-6, 0, 1e11, 0)",
        "scaleX(0)",
    ];
    for outer in functions {
        for inner in functions {
            let repeated = format!("{inner} ").repeat(9);
            for own in [inner, &repeated] {
                let css = format!(
                    "div {{ transform: {outer}; overflow: hidden; height: 50px; background: red }} \
                     p {{ transform: {own}; transform-origin: 1e30px 1e30%; overflow: clip visible; \
                     border: 1px solid; border-radius: 3px }}"
                );
                let document = painted(&css, "<div><p>x<u>y</u></p></div>");
                let list = document.display_list();
                for item in &list.items {
                    let map = item
                        .transform()
                        .map(|index| list.transforms[index as usize]);
                    assert!(
                        map.is_none_or(|map| map.inverse().is_some()),
                        "{css}: {map:?}"
                    );
                }
                let mut numbers = list.transforms.iter().flat_map(|map| map.0);
                assert!(numbers.all(f32::is_finite), "{css}");
                document.elements_at(5.0, 5.0);
            }
        }
    }
}

#[test]
fn a_box_without_an_area_paints_nothing_and_is_not_hit_with_all_in_it() {
    for transform in [
        "scale(0)",
        "scale(1, 0)",
        "skewX(90deg)",
        "scale(1e38) scale(1e38)",
    ] {
        let css = format!(
            "div {{ transform: {transform}; height: 50px; background: red }} \
             i {{ position: fixed; left: 0; top: 0; width: 9px; height: 9px; background: lime; transform: scale(2) }}"
        );
        let document = painted(&css, "<div>x<i></i></div>");
        assert_eq!(document.display_list().items, [], "{transform}");
        assert!(document.elements_at(4.0, 4.0).len() <= 2, "{transform}");
        assert!(document.elements_at(400.0, 25.0).len() <= 2, "{transform}");
    }
}

#[test]
fn items_and_clips_name_their_transforms_and_the_clips_around_them() {
    let document = painted(
        "#o { overflow: hidden; width: 50px; height: 50px } \
         #m { transform: translate(5px, 6px) } \
         #i { overflow: hidden; width: 40px; height: 60px; transform: translate(1px) } \
         #n { overflow: hidden; width: 30px; background: red; height: 10px }",
        "<div id=\"o\"><div id=\"m\"><div id=\"i\"><div id=\"n\">x</div></div></div></div>",
    );
    let dump = dump::display_list(&document);
    let lines: Vec<&str> = dump.lines().collect();
    assert_eq!(
        lines[..6],
        [
            "clip 0 0 0 50 50",
            "clip 1 0 0 40 60 transform 1 in 0",
            "clip 2 0 0 30 10 transform 1 in 0",
            "transform 0 1 0 0 1 5 6",
            "transform 1 1 0 0 1 6 6",
            "fill div#n 0 0 30 10 #ff0000ff clip 1 transform 1",
        ]
    );
    assert!(lines[6].starts_with("text div#n 0 0 scale 1 clip 2 transform 1:"));
}

#[test]
fn the_clip_of_a_shadow_that_a_line_cuts_is_in_the_space_of_its_box() {
    let clips = |outer: &str, inner: &str| {
        let document = painted(
            &format!(
                "section {{ overflow: hidden; {outer} }} p {{ margin: 0; {inner} }} \
                 span {{ box-shadow: 1px 1px red }}"
            ),
            "<section><p>one <span>two<br>three</span></p></section>",
        );
        let list = document.display_list();
        let shadows = list
            .items
            .iter()
            .filter(|item| matches!(item, crate::paint::Item::Shadow { .. }));
        let transforms: Vec<_> = shadows.map(|item| item.transform()).collect();
        let clips = list.clips[1..].iter();
        let places: Vec<_> = clips.map(|clip| (clip.transform, clip.parent)).collect();
        assert_eq!(list.clips[0].parent, None);
        (transforms, places)
    };
    let turned = "transform: rotate(5deg)";
    // The clip is merged with the one around it in the same space. It stays
    // inside the one in another space.
    assert_eq!(clips("", ""), (vec![None; 2], vec![(None, None); 2]));
    assert_eq!(
        clips(turned, ""),
        (vec![Some(0); 2], vec![(Some(0), None); 2])
    );
    assert_eq!(
        clips("", turned),
        (vec![Some(0); 2], vec![(Some(0), Some(0)); 2])
    );
}

#[test]
fn square_shadows_are_on_whole_pixels_of_the_document_where_it_keeps_rectangles() {
    let shadow = |transform: &str| {
        let css = format!(
            "div {{ position: absolute; left: 30px; top: 30px; width: 24px; height: 20px; \
             transform: {transform}; box-shadow: 3px 3px 4px red }}"
        );
        let document = painted(&css, "<div></div>");
        let list = document.display_list();
        let map = list.transforms.first().copied();
        list.items
            .iter()
            .find_map(|item| match item {
                crate::paint::Item::Shadow { shape, .. } => Some(shape.rect),
                _ => None,
            })
            .map(|rect| map.map_or(rect, |map| map.bounds(rect)))
            .map(|rect| [rect.x, rect.y, rect.width, rect.height])
            .map(|numbers| numbers.map(|number| (number * 1000.0).round() / 1000.0))
            .unwrap()
    };
    assert_eq!(shadow("none"), [33.0, 33.0, 24.0, 20.0]);
    assert_eq!(shadow("scale(1.5)"), [29.0, 30.0, 36.0, 30.0]);
    assert_eq!(shadow("translate(0.5px, 0.75px)"), [34.0, 34.0, 24.0, 20.0]);
}

#[test]
fn a_blur_is_as_far_along_both_axes_in_the_document() {
    let factors = |map| super::Transform(map).blur_factors();
    assert_eq!(factors([1.5, 0.0, 0.0, 1.5, 3.0, 4.0]), [1.0, 1.0]);
    assert_eq!(factors([4.0, 0.0, 0.0, 1.0, 0.0, 0.0]), [0.5, 2.0]);
    assert_eq!(factors([0.0, 1.0, -4.0, 0.0, 0.0, 0.0]), [2.0, 0.5]);
    assert_eq!(factors([1.0, 0.0, 1.0, 1.0, 0.0, 0.0]), [1.0, 1.0]);
}

#[test]
fn only_a_translation_keeps_the_fraction_of_a_pixel_a_box_is_at() {
    let fill = |transform: &str| {
        let css = format!(
            "div {{ position: absolute; left: 10.4px; top: 3.6px; transform: {transform} }} \
             i {{ position: absolute; left: 0.2px; top: 0; width: 5.2px; height: 5px; background: red }}"
        );
        let document = painted(&css, "<div><i></i></div>");
        let dump = dump::display_list(&document);
        let fill = dump.lines().find(|line| line.starts_with("fill")).unwrap();
        fill.to_owned()
    };
    assert_eq!(fill("none"), "fill i 11 4 5 5 #ff0000ff");
    assert_eq!(
        fill("translate(0.5px)"),
        "fill i 11 4 5 5 #ff0000ff transform 0"
    );
    assert_eq!(fill("scale(2)"), "fill i 10 4 5 5 #ff0000ff transform 0");
}

#[test]
fn a_transform_holds_as_many_functions_as_the_limit_and_no_more() {
    use crate::{Location, css::parse_declarations, limits::MAX_TRANSFORM_FUNCTIONS};
    let parse = |count: usize| {
        let start = Location::START;
        parse_declarations(&format!("transform: {}", "scale(1) ".repeat(count)), start)
    };
    let (block, diagnostics) = parse(MAX_TRANSFORM_FUNCTIONS);
    assert_eq!((block.declarations.len(), diagnostics.len()), (1, 0));
    let (block, diagnostics) = parse(MAX_TRANSFORM_FUNCTIONS + 1);
    assert_eq!((block.declarations.len(), diagnostics.len()), (0, 1));
}
