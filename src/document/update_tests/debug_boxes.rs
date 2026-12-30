//! The box models that the inspector shows.

use super::{
    random_dom::{body_nodes, elements},
    random_run::RandomRun,
    *,
};
use crate::{BoxModel, Rect};

#[test]
fn debug_box_model_uses_the_layout_edges_and_slices_wrapped_inlines() {
    let (document, _, _) = updated(
        "body { margin: 0; font: 10px Ahem } .x { width: 40px; height: 20px; margin: 1px 2px 3px 4px; padding: 5px 6px; border: 2px solid } \
         section { display: flex } #a { position: absolute } #i { display: inline-block } \
         #wrap { width: 40px } #s { padding: 1px 3px; border: 1px solid; margin: 0 2px } \
         #s::before { content: 'a'; display: inline-block; width: 10px; height: 5px }",
        "<div class=x id=b></div><section><div class=x id=f></div></section><div class=x id=a></div>\
         <span class=x id=i></span><img class=x id=m><div id=wrap><span id=s>a bb</span></div>",
    );
    for id in ["b", "f", "a", "i", "m"] {
        let node = document.dom().element_by_id(id).unwrap();
        let model = document.box_model(node, None).unwrap();
        let [fragment] = model.fragments.as_slice() else {
            panic!("{id}")
        };
        assert_eq!(Some(fragment.border), document.border_box(node));
        let relative = |r: crate::Rect| {
            [
                r.x - fragment.border.x,
                r.y - fragment.border.y,
                r.width,
                r.height,
            ]
        };
        assert_eq!(relative(fragment.content), [8., 7., 40., 20.], "{id}");
        assert_eq!(relative(fragment.padding), [2., 2., 52., 30.], "{id}");
        assert_eq!(relative(fragment.margin), [-4., -1., 62., 38.], "{id}");
    }
    let node = document.dom().element_by_id("s").unwrap();
    let model = document.box_model(node, None).unwrap();
    assert_eq!(model.fragments.len(), 2);
    let [first, last] = [model.fragments[0], model.fragments[1]];
    assert_eq!(
        first.border.union(last.border),
        document.border_box(node).unwrap()
    );
    assert_eq!(first.content.x - first.margin.x, 6.);
    assert_eq!(last.content.x, last.margin.x);
    assert_eq!(last.margin.width - last.content.width, 6.);
    let before = document
        .box_model(node, Some(PseudoElement::Before))
        .unwrap();
    assert_eq!(before.fragments[0].content.width, 10.);
    assert!(
        document
            .box_model(node, Some(PseudoElement::After))
            .is_none()
    );
}

#[test]
fn debug_boxes_follow_paint_through_transforms_and_both_scroll_offsets() {
    let (mut document, mut fonts, _) = updated(
        "html { overflow: auto } body { margin: 0; height: 1400px } \
         section { width: 150px; height: 120px; overflow: auto; transform: translate(60px, 100px) } \
         #a { width: 20px; height: 20px; transform: scale(2); transform-origin: 0 0; background: red } \
         #b { position: fixed; top: 12px; left: 10px; width: 15px; height: 15px }",
        "<section id=s><div style='height: 50px'></div><div id=a></div><div style='height: 400px'></div></section><div id=b></div>",
    );
    document.set_viewport(VIEWPORTS[1]);
    document.update(&mut fonts.env());
    let [s, a, b] = ["s", "a", "b"].map(|id| document.dom().element_by_id(id).unwrap());
    document.set_debug_highlight(Some((a, None)));
    document.update(&mut fonts.env());
    document.scroll_to(s, 0., 20.);
    document.scroll_to(document.scroller().unwrap(), 0., 40.);
    document.update(&mut fonts.env());
    for (node, point) in [(a, (80., 110.)), (b, (17.5, 19.5))] {
        let model = document.box_model(node, None).unwrap();
        let r = model.fragments[0].border;
        assert_eq!(
            model
                .to_viewport
                .apply((r.x + r.width / 2., r.y + r.height / 2.)),
            point
        );
        assert!(document.elements_at(point.0, point.1).contains(&node));
    }
    let list = document.display_list();
    let Some(Item::Fill {
        rect,
        transform: Some(index),
        ..
    }) = list.items.last()
    else {
        panic!()
    };
    assert_eq!(
        list.transforms[*index as usize].apply((rect.x, rect.y)),
        (90., 135.)
    );
}

#[test]
fn debug_box_model_resolves_auto_and_percentage_margins_where_layout_places_the_box() {
    let (document, _, _) = updated(
        "body { margin: 0; font: 10px Ahem } #c { width: 200px; padding-left: 10px } \
         #auto { width: 40px; height: 5px; margin: 0 auto } \
         #pct { display: inline-block; width: 30px; height: 5px; margin-left: 10% } \
         #row { display: flex; width: 200px } #push { width: 20px; height: 5px; margin-left: auto }",
        "<div id=c><div id=auto></div><span id=pct></span></div><div id=row><div id=push></div></div>",
    );
    let fragment = |id| {
        let node = document.dom().element_by_id(id).unwrap();
        let [fragment] = document.box_model(node, None).unwrap().fragments[..] else {
            panic!("{id}")
        };
        assert_eq!(Some(fragment.border), document.border_box(node), "{id}");
        fragment
    };
    // Auto margins show their used size, as DevTools does.
    let auto = fragment("auto");
    assert_eq!(
        (auto.border.x, auto.margin.x, auto.margin.width),
        (90., 10., 200.)
    );
    // A percentage resolves against the containing block's width.
    let pct = fragment("pct");
    assert_eq!((pct.border.x, pct.margin.x), (30., 10.));
    let push = fragment("push");
    assert_eq!(
        (push.border.x, push.margin.x, push.margin.width),
        (180., 0., 200.)
    );
}

#[test]
fn debug_box_model_and_rules_are_empty_without_an_element_and_a_box_model_needs_a_box() {
    let (mut document, mut fonts, _) = updated(
        "#n { display: none } span { color: red }",
        "<p id=t>text</p><p id=n><span id=d>x</span></p><p id=r style='color: red'></p>",
    );
    let id = |document: &Document, id| document.dom().element_by_id(id).unwrap();
    let text = document.dom().first_child(id(&document, "t")).unwrap();
    assert_eq!(document.box_model(text, None), None);
    assert!(document.matched_rules(text, None).is_empty());
    for name in ["n", "d"] {
        assert_eq!(
            document.box_model(id(&document, name), None),
            None,
            "{name}"
        );
    }
    // Rules still apply to an element without a box, as in DevTools.
    let rules = document.matched_rules(id(&document, "d"), None);
    assert_eq!(rules[0].selector, "span");
    let r = id(&document, "r");
    document.dom_mut().remove(r);
    document.update(&mut fonts.env());
    assert_eq!(document.box_model(r, None), None);
    assert!(document.matched_rules(r, None).is_empty());
    document.set_debug_highlight(Some((r, None)));
    assert_eq!(document.debug_highlight(), None);
    assert_eq!(update(&mut document, &mut fonts).0, Work::default());
}

#[test]
fn debug_box_model_maps_wrapped_inline_fragments_and_the_highlight_where_they_paint() {
    for viewport in [VIEWPORTS[0], VIEWPORTS[3], VIEWPORTS[4]] {
        let (mut document, mut fonts, _) = updated(
            "body { margin: 0; font: 10px Ahem } \
             section { width: 40px; height: 50px; overflow: auto; margin: 7px; transform: translate(13px, 21px) } \
             #s { padding: 0 2px }",
            "<section id=box><div style='height: 25px'></div><span id=s>aa bb cc</span><div style='height: 100px'></div></section>",
        );
        document.set_viewport(viewport);
        document.update(&mut fonts.env());
        let [scroller, s] = ["box", "s"].map(|id| document.dom().element_by_id(id).unwrap());
        document.scroll_to(scroller, 0., 10.);
        document.set_debug_highlight(Some((s, None)));
        document.update(&mut fonts.env());
        let model = document.box_model(s, None).unwrap();
        assert_eq!(model.fragments.len(), 3, "{viewport:?}");
        for fragment in &model.fragments {
            let r = fragment.content;
            let (x, y) = model
                .to_viewport
                .apply((r.x + r.width / 2., r.y + r.height / 2.));
            assert!(
                document.elements_at(x, y).contains(&s),
                "{viewport:?} {x} {y}"
            );
        }
        // The fills of the content, one per fragment, are painted where
        // `to_viewport` says.
        let list = document.display_list();
        let contents: Vec<_> = list
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Fill {
                    rect,
                    color: [111, 168, 220, 168],
                    transform,
                    ..
                } => {
                    let map = transform.map_or(crate::paint::Transform::IDENTITY, |t| {
                        list.transforms[t as usize]
                    });
                    let (x, y) = map.apply((rect.x, rect.y));
                    Some((x / viewport.scale, y / viewport.scale))
                }
                _ => None,
            })
            .collect();
        assert_eq!(contents.len(), 3);
        for (fragment, (x, y)) in model.fragments.iter().zip(contents) {
            let (ex, ey) = model
                .to_viewport
                .apply((fragment.content.x, fragment.content.y));
            assert!(
                (x - ex).abs() < 0.01 && (y - ey).abs() < 0.01,
                "{viewport:?}: painted at {x} {y}, expected {ex} {ey}"
            );
        }
    }
}

#[test]
fn debug_box_model_of_a_relatively_positioned_inline_maps_where_it_paints() {
    let (document, _, _) = updated(
        "body { margin: 0; font: 10px Ahem } div { margin: 9px 0 0 11px } \
         #s { position: relative; left: 30px; top: 20px; background: red }",
        "<div>aa <span id=s>bb</span> cc</div>",
    );
    let s = document.dom().element_by_id("s").unwrap();
    let model = document.box_model(s, None).unwrap();
    let [fragment] = model.fragments[..] else {
        panic!("{model:?}")
    };
    let r = fragment.border;
    let (x, y) = model
        .to_viewport
        .apply((r.x + r.width / 2., r.y + r.height / 2.));
    assert_eq!((x, y), (81., 34.));
    assert_eq!(document.hit_test(x, y), Some(s));
}

#[test]
fn debug_box_model_of_a_box_transformed_at_a_fractional_place_maps_where_it_paints() {
    let (mut document, mut fonts, _) = updated(
        "body { margin: 0; font: 10px Ahem } \
         #t { margin: 10.3px 0 0 20.4px; width: 40px; height: 30px; transform: rotate(90deg) } \
         #i { margin-left: 5.2px; width: 10px; height: 10px }",
        "<div id=t><div id=i></div>abc <span id=s>de</span></div>",
    );
    document.set_viewport(VIEWPORTS[4]);
    document.update(&mut fonts.env());
    // Paint moves the rotated box to whole pixels, and `to_viewport` follows
    // it.
    let blocks = ["t", "i"].map(|id| document.dom().element_by_id(id).unwrap());
    let painted = document.transformed_boxes(&blocks);
    for (node, painted) in blocks.into_iter().zip(painted) {
        let model = document.box_model(node, None).unwrap();
        let r = model.fragments[0].border;
        let (x, y) = model
            .to_viewport
            .apply((r.x + r.width / 2., r.y + r.height / 2.));
        let p = painted.unwrap();
        let center = (p.x + p.width / 2., p.y + p.height / 2.);
        assert!(
            (x - center.0).abs() < 0.01 && (y - center.1).abs() < 0.01,
            "{node:?}: mapped to {x} {y}, painted around {center:?}"
        );
    }
    // The highlight of the inline element is placed in the same way.
    let s = document.dom().element_by_id("s").unwrap();
    document.set_debug_highlight(Some((s, None)));
    document.update(&mut fonts.env());
    let model = document.box_model(s, None).unwrap();
    let list = document.display_list();
    let Some(Item::Fill {
        rect,
        transform: Some(index),
        color: [111, 168, 220, 168],
        ..
    }) = list.items.iter().rev().find(|item| {
        matches!(
            item,
            Item::Fill {
                color: [111, 168, 220, 168],
                ..
            }
        )
    })
    else {
        panic!("no content highlight")
    };
    let scale = VIEWPORTS[4].scale;
    let (x, y) = list.transforms[*index as usize].apply((rect.x, rect.y));
    let content = model.fragments[0].content;
    let (ex, ey) = model.to_viewport.apply((content.x, content.y));
    assert!(
        (x / scale - ex).abs() < 0.01 && (y / scale - ey).abs() < 0.01,
        "painted at {} {}, mapped to {ex} {ey}",
        x / scale,
        y / scale
    );
}

/// Random changes with a random debug highlight before each update. The changed
/// list must equal one built whole, and the box model of every element must
/// agree with `border_box` and with where its box paints.
#[test]
fn random_change_sequences_under_a_moving_debug_highlight_keep_box_models_and_patches_consistent() {
    for seed in 0..150 {
        let mut run = RandomRun::new(seed, Random::new(seed ^ 0xD3B6), None);
        for _ in 0..12 {
            if run.random.below(3) != 0 {
                run.mutate();
            }
            let elements = elements(run.document.dom(), run.holder);
            let pseudo = [
                None,
                None,
                Some(PseudoElement::Before),
                Some(PseudoElement::After),
            ][run.random.below(4)];
            let target = elements
                .get(run.random.below(elements.len() + 1))
                .map(|&node| (node, pseudo));
            run.document.set_debug_highlight(target);
            run.log.add(format!("highlight {target:?}"));
            run.checked_update().unwrap();
            check_box_models(&run.document)
                .map_err(|error| run.log.failure(error))
                .unwrap();
        }
    }
}

/// Checks the box models of all elements in the body.
fn check_box_models(document: &Document) -> Result<(), String> {
    let dom = document.dom();
    let nodes: Vec<_> = body_nodes(dom)
        .into_iter()
        .filter(|&node| dom.tag(node).is_some())
        .collect();
    let painted = document.transformed_boxes(&nodes);
    for (&node, painted) in nodes.iter().zip(painted) {
        let border = document.border_box(node);
        let Some(model) = document.box_model(node, None) else {
            if border.is_some() && painted.is_some() {
                return Err(format!("{node:?} has no box model but {border:?}"));
            }
            continue;
        };
        let union = model
            .fragments
            .iter()
            .map(|fragment| fragment.border)
            .reduce(Rect::union);
        if !union.zip(border).is_some_and(|(a, b)| is_close(a, b)) {
            return Err(format!(
                "{node:?}: fragments {union:?}, border box {border:?}"
            ));
        }
        if document.boxes.box_of(node).is_none() {
            continue;
        }
        let (Some(border), Some(painted)) = (border, painted) else {
            continue;
        };
        let mapped = bounds_in_viewport(&model, border);
        if !is_close(mapped, painted) {
            return Err(format!(
                "{node:?}: to_viewport gives {mapped:?}, paint {painted:?}"
            ));
        }
    }
    Ok(())
}

fn is_close(a: Rect, b: Rect) -> bool {
    [a.x - b.x, a.y - b.y, a.width - b.width, a.height - b.height]
        .iter()
        .all(|difference| difference.abs() < 0.01)
}

/// The rectangle around `rect` after the transform of `model`.
fn bounds_in_viewport(model: &BoxModel, rect: Rect) -> Rect {
    let corners = [
        (rect.x, rect.y),
        (rect.x + rect.width, rect.y),
        (rect.x, rect.y + rect.height),
        (rect.x + rect.width, rect.y + rect.height),
    ]
    .map(|corner| model.to_viewport.apply(corner));
    let (xs, ys) = (
        corners.map(|corner| corner.0),
        corners.map(|corner| corner.1),
    );
    let min = |values: [f32; 4]| values.into_iter().fold(f32::INFINITY, f32::min);
    let max = |values: [f32; 4]| values.into_iter().fold(f32::NEG_INFINITY, f32::max);
    Rect {
        x: min(xs),
        y: min(ys),
        width: max(xs) - min(xs),
        height: max(ys) - min(ys),
    }
}
