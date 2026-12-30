//! The scrollbars: their styles, their size and the thumbs that a scroll moves.

use super::*;

/// A scroll container with styled scrollbars. It is 100 by 100 px with bars of
/// 10 px, and its content is 400 by 300 px.
const STYLED_BARS: &str = "body { margin: 0 } \
    #s { overflow: scroll; width: 100px; height: 100px; position: absolute; left: 10px; top: 10px } \
    #s::-webkit-scrollbar { width: 10px; height: 10px } \
    #s::-webkit-scrollbar-track { background: rgb(0, 0, 90) } \
    #s::-webkit-scrollbar-thumb { background: rgb(90, 0, 0) } \
    #s::-webkit-scrollbar-thumb:hover { background: rgb(200, 0, 0) } \
    #s::-webkit-scrollbar-corner { background: rgb(0, 90, 0) } \
    #c { width: 400px; height: 300px }";

#[test]
fn a_scroll_moves_only_the_thumbs_transforms_without_styling_layout_or_painting() {
    let (mut document, mut fonts, _) = updated(STYLED_BARS, "<div id=s><div id=c></div></div>");
    let s = by_id(&document, "s");
    let items = document.display_list().items.clone();
    let thumbs: Vec<&Item> = items
        .iter()
        .filter(|item| matches!(item, Item::Fill { color, .. } if *color == [90, 0, 0, 255]))
        .collect();
    assert_eq!(thumbs.len(), 2, "a thumb on each bar");
    let before = *document.work();
    let transforms = document.display_list().transforms.clone();
    document.scroll_to(s, 150.0, 100.0);
    document.update(&mut fonts.env());
    let work = *document.work() - before;
    assert_eq!(
        (work.scrolled, work.styled, work.laid_out, work.painted),
        (1, 0, 0, 0)
    );
    let list = document.display_list();
    assert_eq!(list.items, items, "no item changes");
    assert!(list.change.as_ref().is_some_and(|change| change.transforms));
    // 90 of 400 px and of 300 px are visible, and the tracks are 90 px long. So
    // the thumbs are 20 and 27 px long, and move by 150 * 70 / 310 and 100 * 63
    // / 210.
    let moved: Vec<(f32, f32)> = list
        .transforms
        .iter()
        .zip(&transforms)
        .filter(|(new, old)| new != old)
        .map(|(new, old)| (new.0[4] - old.0[4], new.0[5] - old.0[5]))
        .collect();
    assert!(moved.contains(&(33.0, 0.0)), "{moved:?}");
    assert!(moved.contains(&(0.0, 30.0)), "{moved:?}");
    let vertical = Axis::Vertical;
    assert_eq!(
        document.scrollbar_at(105.0, 10.0 + 30.0 + 5.0),
        Some((s, ScrollbarHit::Thumb { axis: vertical }))
    );
    assert_eq!(
        document.scrollbar_at(105.0, 15.0),
        Some((
            s,
            ScrollbarHit::Track {
                axis: vertical,
                before: true
            }
        ))
    );
    assert_eq!(
        document.scrollbar_at(105.0, 95.0),
        Some((
            s,
            ScrollbarHit::Track {
                axis: vertical,
                before: false
            }
        ))
    );
    assert_eq!(
        document.scrollbar_at(10.0 + 33.0 + 5.0, 105.0),
        Some((
            s,
            ScrollbarHit::Thumb {
                axis: Axis::Horizontal
            }
        ))
    );
    assert_eq!(
        document.scrollbar_at(105.0, 105.0),
        Some((s, ScrollbarHit::Corner))
    );
    assert_eq!(document.scrollbar_at(50.0, 50.0), None);
    // A hit on a scrollbar is on the container, not on its content.
    assert_eq!(document.hit_test(105.0, 50.0), Some(s));
}

#[test]
fn a_hovered_thumb_takes_its_hover_style_on_its_own_scrollbar_only() {
    let (mut document, mut fonts, _) = updated(STYLED_BARS, "<div id=s><div id=c></div></div>");
    let s = by_id(&document, "s");
    let thumb = PseudoElement::ScrollbarThumb;
    let fills = |document: &Document, color: [u8; 4]| {
        let items = &document.display_list().items;
        let fill = |item: &&Item| matches!(item, Item::Fill { color: own, .. } if *own == color);
        items.iter().filter(fill).count()
    };
    let rest = document.pseudo_style(s, thumb).unwrap().background_color;
    assert_eq!(fills(&document, [90, 0, 0, 255]), 2);
    let hover = ScrollbarPart {
        hover: Some(ScrollbarHit::Thumb {
            axis: Axis::Vertical,
        }),
        active: None,
    };
    document.set_scrollbar_part(s, hover);
    let before = *document.work();
    document.update(&mut fonts.env());
    assert_ne!(
        document.pseudo_style(s, thumb).unwrap().background_color,
        rest
    );
    assert_eq!((*document.work() - before).laid_out, 0);
    assert_eq!(fills(&document, [200, 0, 0, 255]), 1);
    assert_eq!(fills(&document, [90, 0, 0, 255]), 1);
    document.set_scrollbar_part(s, ScrollbarPart::default());
    document.update(&mut fonts.env());
    assert_eq!(
        document.pseudo_style(s, thumb).unwrap().background_color,
        rest
    );
}

#[test]
fn webkit_scrollbar_styles_apply_only_with_a_scrollbar_rule_and_scrollbar_width_auto() {
    let body = "<div id=s><div id=c></div></div>";
    let thumb_only = "#s { overflow: scroll; width: 100px; height: 100px } \
                      #s::-webkit-scrollbar-thumb { background: rgb(9, 9, 9) }";
    let (document, ..) = updated(thumb_only, body);
    let s = by_id(&document, "s");
    assert!(document.pseudo_style(s, PseudoElement::Scrollbar).is_none());
    assert_eq!(
        document.border_box(by_id(&document, "c")).unwrap().width,
        85.0
    );
    let (document, ..) = updated(STYLED_BARS, body);
    assert!(
        document
            .pseudo_style(by_id(&document, "s"), PseudoElement::Scrollbar)
            .is_some()
    );
    let thin = format!("{STYLED_BARS} #s {{ scrollbar-width: thin }}");
    let (document, ..) = updated(&thin, body);
    assert!(
        document
            .pseudo_style(by_id(&document, "s"), PseudoElement::Scrollbar)
            .is_none()
    );
    let hidden = format!("{STYLED_BARS} #s::-webkit-scrollbar {{ display: none }}");
    let (document, ..) = updated(&hidden, body);
    let s = by_id(&document, "s");
    assert_eq!(document.scroll_range(s), Some((300.0, 200.0)));
    assert_eq!(document.scrollbar_at(105.0, 50.0), None);
    let not_scrolling = "#s::-webkit-scrollbar { width: 10px }";
    let (document, ..) = updated(not_scrolling, body);
    assert!(
        document
            .pseudo_style(by_id(&document, "s"), PseudoElement::Scrollbar)
            .is_none()
    );
}

#[test]
fn a_new_scrollbar_thickness_lays_the_container_out_again() {
    let body = "<div id=s><div id=c></div></div>";
    let (mut document, mut fonts, _) = updated(
        &format!("{STYLED_BARS} #s.wide::-webkit-scrollbar {{ width: 30px }}"),
        body,
    );
    let (s, c) = (by_id(&document, "s"), by_id(&document, "c"));
    let port = |document: &Document| document.scroll_range(s).unwrap().0;
    assert_eq!(port(&document), 310.0);
    document.dom_mut().toggle_class(s, "wide", true).unwrap();
    document.update(&mut fonts.env());
    assert_eq!(port(&document), 330.0);
    assert_eq!(document.border_box(c).unwrap().width, 400.0);
}

/// A scrolling viewport with styled scrollbars of 10 and 12 px, content of 2000
/// by 3000 px, and a fixed box in the bottom right corner.
const VIEWPORT_BARS: &str = "html { overflow: auto } body { margin: 0 } \
    #t { width: 2000px; height: 3000px } \
    #f { position: fixed; right: 0; bottom: 0; width: 50px; height: 50px; background: rgb(0, 0, 200) } \
    html::-webkit-scrollbar { width: 10px; height: 12px } \
    html::-webkit-scrollbar-track { background: rgb(0, 0, 90) } \
    html::-webkit-scrollbar-thumb { background: rgb(90, 0, 0) } \
    html::-webkit-scrollbar-corner { background: rgb(0, 90, 0) }";

#[test]
fn the_viewports_scrollbars_paint_above_fixed_boxes_and_a_scroll_moves_only_their_thumbs() {
    let (mut document, mut fonts, _) = updated(VIEWPORT_BARS, "<div id=t></div><div id=f></div>");
    let html = document.scroller().unwrap();
    let position = |document: &Document, color: [u8; 4]| {
        let fill = |item: &Item| matches!(item, Item::Fill { color: own, .. } if *own == color);
        document.display_list().items.iter().rposition(fill)
    };
    let fixed = position(&document, [0, 0, 200, 255]).unwrap();
    let track = position(&document, [0, 0, 90, 255]).unwrap();
    assert!(fixed < track, "the bars paint above the fixed box");
    assert_eq!(
        position(&document, [0, 90, 0, 255]),
        Some(document.display_list().items.len() - 1),
        "the corner last"
    );
    let items = document.display_list().items.clone();
    let transforms = document.display_list().transforms.clone();
    let before = *document.work();
    document.scroll_to(html, 605.0, 1206.0);
    document.update(&mut fonts.env());
    let work = *document.work() - before;
    assert_eq!(
        (work.scrolled, work.styled, work.laid_out, work.painted),
        (1, 0, 0, 0)
    );
    let list = document.display_list();
    assert_eq!(list.items, items, "no item changes");
    // 790 by 588 px are visible. So the thumbs are 312 and 115 px long, and
    // move by 605 * 478 / 1210 and 1206 * 473 / 2412 px. The content moves by
    // the offset.
    let moved: Vec<(f32, f32)> = list
        .transforms
        .iter()
        .zip(&transforms)
        .filter(|(new, old)| new != old)
        .map(|(new, old)| (new.0[4] - old.0[4], new.0[5] - old.0[5]))
        .collect();
    assert!(moved.contains(&(239.0, 0.0)), "{moved:?}");
    assert!(moved.contains(&(0.0, 236.0)), "{moved:?}");
    assert!(moved.contains(&(-605.0, -1206.0)), "{moved:?}");
    assert_eq!(moved.len(), 3, "{moved:?}");
    let vertical = Axis::Vertical;
    assert_eq!(
        document.scrollbar_at(795.0, 240.0),
        Some((html, ScrollbarHit::Thumb { axis: vertical }))
    );
    assert_eq!(
        document.scrollbar_at(795.0, 10.0),
        Some((
            html,
            ScrollbarHit::Track {
                axis: vertical,
                before: true
            }
        ))
    );
    assert_eq!(
        document.scrollbar_at(250.0, 595.0),
        Some((
            html,
            ScrollbarHit::Thumb {
                axis: Axis::Horizontal
            }
        ))
    );
    assert_eq!(
        document.scrollbar_at(795.0, 595.0),
        Some((html, ScrollbarHit::Corner))
    );
    assert_eq!(document.scrollbar_at(780.0, 580.0), None);
    // On the bars, `elementsFromPoint` finds nothing. Pointer events go to the
    // root element.
    assert!(document.elements_at(795.0, 300.0).is_empty());
    assert!(document.whole_elements_at(795.0, 300.0).is_empty());
    assert_eq!(document.hit_test(795.0, 300.0), Some(html));
    assert_eq!(
        document.elements_at(780.0, 580.0).first(),
        Some(&by_id(&document, "f"))
    );
}

#[test]
fn the_viewports_scrollbars_are_styled_as_the_bodys_else_as_the_roots_and_hover_restyles_them() {
    let css = "html { overflow: scroll } body { margin: 0 } \
               html::-webkit-scrollbar { width: 20px } \
               body::-webkit-scrollbar { width: 30px } \
               body::-webkit-scrollbar-thumb { background: rgb(90, 0, 0) } \
               body::-webkit-scrollbar-thumb:hover { background: rgb(200, 0, 0) } \
               body.thin { scrollbar-width: thin } #t { height: 2000px }";
    let (mut document, mut fonts, sheets) = updated(css, "<div id=t></div>");
    let (html, body) = (document.scroller().unwrap(), document.dom().body().unwrap());
    let width = |document: &Document| document.border_box(body).unwrap().width;
    assert_eq!(width(&document), 770.0);
    let fills = |document: &Document, color: [u8; 4]| {
        let fill = |item: &&Item| matches!(item, Item::Fill { color: own, .. } if *own == color);
        document.display_list().items.iter().filter(fill).count()
    };
    assert_eq!(fills(&document, [90, 0, 0, 255]), 1);
    let thumb = ScrollbarHit::Thumb {
        axis: Axis::Vertical,
    };
    assert_eq!(document.scrollbar_at(785.0, 5.0), Some((html, thumb)));
    document.set_scrollbar_part(
        html,
        ScrollbarPart {
            hover: Some(thumb),
            active: None,
        },
    );
    let before = *document.work();
    document.update(&mut fonts.env());
    assert_eq!((*document.work() - before).laid_out, 0);
    assert_eq!(fills(&document, [200, 0, 0, 255]), 1);
    assert_eq!(fills(&document, [90, 0, 0, 255]), 0);
    compare(&document, &sheets, &mut fonts).unwrap();
    // If the `scrollbar-width` of the body is not `auto`, the styles of the
    // root element count.
    document.dom_mut().toggle_class(body, "thin", true).unwrap();
    document.update(&mut fonts.env());
    assert_eq!(width(&document), 780.0);
    assert_eq!(fills(&document, [200, 0, 0, 255]), 0);
    compare(&document, &sheets, &mut fonts).unwrap();
}
