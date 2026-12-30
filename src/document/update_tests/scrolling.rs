//! Scrolling, which moves the content and paints nothing.

use super::{random_dom::toggle_class, random_run::Log, *};

/// Scroll containers in each other and in a scrolling viewport, with content
/// that is transformed, positioned, fixed, clipped or inline.
const SCROLLERS: &str = "
html { overflow: auto } body { margin: 0; font: 10px/1.2 Ahem }
.s { overflow: auto; width: 90px; height: 60px; border: 3px solid; padding: 2px }
.x { overflow-x: scroll; overflow-y: hidden } .thin { scrollbar-width: thin }
.none { scrollbar-width: none } .rel { position: relative }
.abs { position: absolute; left: 30px; top: 70px; width: 20px; height: 20px; background: red }
.fix { position: fixed; right: 0; bottom: 0; width: 10px; height: 10px; background: blue }
.t { transform: rotate(10deg) translate(3px) } .wide { width: 200px } .tall { height: 150px }
.r { border-radius: 9px } .c { background: rgb(0, 90, 0); padding: 3px }
.ib { display: inline-block; width: 30px; height: 12px; background: rgb(9, 9, 90) }
.flex { display: flex } .flex > * { flex: 0 0 50px; height: 40px }
.hid { overflow: hidden } .o { opacity: 0.5 }
.k::-webkit-scrollbar { width: 7px; height: 9px; background: rgb(50, 50, 50) }
.k::-webkit-scrollbar-track { background: rgb(0, 0, 90); border: 1px solid }
.k::-webkit-scrollbar-thumb { background: rgb(90, 0, 0); border-radius: 3px; min-height: 20px }
.k::-webkit-scrollbar-thumb:hover { background: rgb(200, 0, 0) }
.k::-webkit-scrollbar-track:active { background: rgb(0, 200, 0) }
.k::-webkit-scrollbar-corner { background: rgb(9, 90, 9) } .kh::-webkit-scrollbar { display: none }
";

/// The body of the documents of [`random_scrolls_and_changes_equal_fresh_builds`].
const SCROLLER_BODY: &str = "
<div id=a class='s rel'><p class=c>aa bb cc dd ee ff gg hh ii jj kk ll mm</p>
  <div id=b class='s t k'><div class='wide tall c'>x <span class=ib></span> y</div>
    <div id=c class='s thin r'><div class='tall c'><i id=i class=ib></i></div></div></div>
  <div class=abs id=d></div><div class=fix></div>
  <div id=e class='s flex none'><div class=c></div><div class=c></div><div class=c></div></div>
</div>
<div id=f class='s x'><div class='wide c'>wide</div><div class='abs o'></div></div>
<div class='tall c'>past the window</div><div class='wide tall'></div>
";

/// The ids in [`SCROLLER_BODY`] that change.
const SCROLLER_IDS: [&str; 7] = ["a", "b", "c", "e", "f", "i", "d"];
/// The classes of [`SCROLLERS`] that change.
const SCROLLER_CLASSES: [&str; 13] = [
    "wide", "tall", "t", "thin", "none", "hid", "rel", "r", "o", "x", "flex", "k", "kh",
];
/// The parts of a scrollbar that the pointer hovers or presses.
const PARTS: [Option<ScrollbarHit>; 5] = [
    None,
    Some(ScrollbarHit::Thumb {
        axis: Axis::Vertical,
    }),
    Some(ScrollbarHit::Thumb {
        axis: Axis::Horizontal,
    }),
    Some(ScrollbarHit::Track {
        axis: Axis::Vertical,
        before: true,
    }),
    Some(ScrollbarHit::Corner),
];
const OFFSETS: [f32; 8] = [0.0, 1.0, 4.5, 13.25, 60.0, 1e9, -3.0, f32::NAN];
/// Where hits are compared, in CSS px.
const HIT_POINTS: [(f32, f32); 8] = [
    (5.0, 5.0),
    (20.0, 20.0),
    (40.0, 50.0),
    (60.0, 30.0),
    (50.0, 90.0),
    (10.0, 140.0),
    // On the viewport's scrollbars, if they show.
    (112.0, 40.0),
    (40.0, 95.0),
];

/// Runs the random sequence `seed` of scrolls from Rust and other changes on a
/// document of [`SCROLLERS`], and calls `check` after each update with the work
/// that it did.
///
/// Each update is compared with a whole build and with a new document that has
/// the same offsets. Hits from the kept grid are compared with those of a whole
/// walk. Returns how many updates only scrolled.
pub(crate) fn scroll_sequence(
    seed: u64,
    mut check: impl FnMut(&Document, Work) -> Result<(), String>,
) -> Result<usize, String> {
    let mut random = Random::new(seed);
    let (mut document, mut fonts, sheets) = updated(SCROLLERS, SCROLLER_BODY);
    document.set_viewport(Viewport {
        width: 120.0,
        height: 100.0,
        scale: [1.0, 1.5, 2.0][random.below(3)],
    });
    document.update(&mut fonts.env());
    let mut log = Log::new(seed);
    let mut only_scrolled = 0;
    // Whether anything but scrolls changed since the last update.
    let mut has_changed = false;
    for _ in 0..12 {
        has_changed |= scroll_or_change(&mut random, &mut document, &mut log);
        if random.below(3) == 0 {
            continue;
        }
        let before = *document.work();
        checked_update(&mut document, &mut fonts)
            .and_then(|()| compare(&document, &sheets, &mut fonts))
            .map_err(|error| log.failure(error))?;
        let work = *document.work() - before;
        if work.scrolled > 0 && !std::mem::take(&mut has_changed) {
            only_scrolled += 1;
            if (work.styled, work.laid_out, work.painted) != (0, 0, 0) {
                return Err(log.failure(format!("a scroll alone did {work:?}")));
            }
        }
        check_grid(&document, HIT_POINTS)
            .and_then(|()| check(&document, work))
            .map_err(|error| log.failure(error))?;
    }
    Ok(only_scrolled)
}

/// Scrolls a random element or, more rarely, changes one. Returns whether it
/// changed one.
fn scroll_or_change(random: &mut Random, document: &mut Document, log: &mut Log) -> bool {
    let id = SCROLLER_IDS[random.below(SCROLLER_IDS.len())];
    let body = document.dom().body().unwrap();
    let node = document.dom().element_by_id(id).unwrap_or(body);
    let node = match random.below(6) {
        0 => document.scroller().unwrap_or(node),
        _ => node,
    };
    let mut offset = || OFFSETS[random.below(OFFSETS.len())];
    let (x, y) = (offset(), offset());
    match random.below(8) {
        0 => {
            document.scroll_into_view(node);
            log.add(format!("scroll {node:?} into view"));
            false
        }
        1 => {
            document.scroll_by(node, x, y);
            log.add(format!("scroll {node:?} by {x} {y}"));
            false
        }
        2 => {
            // The scrollbar styles of the body may be those of the viewport.
            let node = if random.below(5) == 0 { body } else { node };
            let class = SCROLLER_CLASSES[random.below(SCROLLER_CLASSES.len())];
            log.add(toggle_class(document.dom_mut(), node, class));
            true
        }
        4 if random.below(2) == 0 => {
            let part = ScrollbarPart {
                hover: PARTS[random.below(PARTS.len())],
                active: PARTS[random.below(PARTS.len())],
            };
            document.set_scrollbar_part(node, part);
            log.add(format!("set the scrollbar part of {node:?} to {part:?}"));
            true
        }
        3 if Some(node) != document.scroller() => {
            let text = ["a", "bb cc dd ee ff gg hh ii jj kk", ""][random.below(3)];
            let result = document.dom_mut().set_text_content(node, text);
            log.add(format!("set text of {node:?} to {text:?}: {result:?}"));
            true
        }
        _ => {
            document.scroll_to(node, x, y);
            log.add(format!("scroll {node:?} to {x} {y}"));
            false
        }
    }
}

#[test]
fn random_scrolls_and_changes_equal_fresh_builds() {
    let mut cheap = 0;
    for seed in 0..60 {
        cheap += scroll_sequence(seed, |_, _| Ok(())).unwrap();
    }
    assert!(cheap > 100, "only {cheap} updates scrolled alone");
}

#[test]
fn overflow_auto_and_scroll_reserve_scrollbars_and_scroll_within_their_range() {
    let (mut document, mut fonts, sheets) = updated(
        "body { margin: 0 } #s { overflow: scroll; width: 100px; height: 50px; border: 2px solid } \
         #a { overflow: auto; width: 100px; height: 50px } #n { overflow: auto; width: 100px; height: 50px } \
         #t { overflow: scroll; scrollbar-width: thin; width: 100px; height: 50px } \
         .c { width: 300px; height: 200px }",
        "<div id=s><div class=c></div></div><div id=a><div class=c></div></div>\
         <div id=n></div><div id=t></div>",
    );
    let content = |document: &Document, id: &str| {
        let node = by_id(document, id);
        let child = document.dom().children(node).next();
        (
            document.scroll_range(node),
            child.and_then(|child| document.border_box(child)),
        )
    };
    assert_eq!(
        content(&document, "s").0,
        Some((300.0 - 85.0, 200.0 - 35.0))
    );
    assert_eq!(
        content(&document, "a").0,
        Some((300.0 - 85.0, 200.0 - 35.0))
    );
    assert_eq!(content(&document, "n").0, Some((0.0, 0.0)));
    assert_eq!(content(&document, "t").0, Some((0.0, 0.0)));
    let body = document.dom().body().unwrap();
    assert_eq!(document.scroll_range(body), None);
    assert_eq!(document.scroller(), None);
    let s = by_id(&document, "s");
    document.scroll_to(s, 1000.0, 20.0);
    assert_eq!(document.scroll_offset(s), Some((215.0, 20.0)));
    document.scroll_by(s, f32::NAN, -30.0);
    assert_eq!(document.scroll_offset(s), Some((215.0, 0.0)));
    assert_eq!(document.take_scrolled(), vec![s]);
    document.scroll_to(s, 10.0, 20.0);
    let before = *document.work();
    document.update(&mut fonts.env());
    let work = *document.work() - before;
    assert_eq!(
        (work.styled, work.laid_out, work.painted, work.scrolled),
        (0, 0, 0, 1)
    );
    compare(&document, &sheets, &mut fonts).unwrap();
}

#[test]
fn the_viewport_scrolls_only_with_overflow_auto_or_scroll_on_html_or_body_and_fixed_boxes_stay() {
    let css = "body { margin: 0 } #t { height: 1000px } \
               #f { position: fixed; top: 0; left: 0; width: 10px; height: 10px } \
               #a { position: absolute; top: 20px; left: 20px; width: 10px; height: 10px }";
    let body = "<div id=t></div><div id=f></div><div id=a></div>";
    let (document, ..) = updated(css, body);
    assert_eq!(document.scroller(), None);
    for overflow in ["html { overflow: auto }", "body { overflow-y: scroll }"] {
        let (mut document, mut fonts, _) = updated(&format!("{css} {overflow}"), body);
        let html = document.dom().document_element().unwrap();
        assert_eq!(document.scroller(), Some(html), "{overflow}");
        // 785 px are left beside the scrollbar.
        assert_eq!(
            document.border_box(by_id(&document, "t")).unwrap().width,
            785.0
        );
        assert_eq!(document.scroll_range(html), Some((0.0, 400.0)));
        document.scroll_to(html, 0.0, 15.0);
        document.update(&mut fonts.env());
        let (f, a) = (by_id(&document, "f"), by_id(&document, "a"));
        assert_eq!(document.hit_test(5.0, 5.0), Some(f));
        assert_eq!(document.hit_test(25.0, 6.0), Some(a));
        assert_eq!(document.hit_test(25.0, 3.0), Some(by_id(&document, "t")));
    }
}

#[test]
fn absolute_boxes_scroll_with_a_scroller_only_inside_their_containing_block() {
    let (mut document, mut fonts, _) = updated(
        "body { margin: 0 } #s { overflow: auto; width: 100px; height: 100px } \
         #in, #out { position: absolute; top: 10px; width: 10px; height: 10px } #in { left: 0 } \
         #out { left: 20px } #r { position: relative; height: 300px }",
        "<div id=s><div id=r><div id=in></div></div><div id=out></div></div>",
    );
    let s = by_id(&document, "s");
    document.scroll_to(s, 0.0, 5.0);
    document.update(&mut fonts.env());
    let (inside, outside) = (by_id(&document, "in"), by_id(&document, "out"));
    // The containing block of `#out` is that of the viewport, so it stays.
    assert_eq!(document.hit_test(25.0, 10.0), Some(outside));
    assert_eq!(document.hit_test(5.0, 5.0), Some(inside));
    assert_eq!(document.hit_test(5.0, 15.0), Some(by_id(&document, "r")));
}

#[test]
fn scroll_into_view_moves_nested_scrollers_as_little_as_shows_the_element() {
    let (mut document, mut fonts, _) = updated(
        "body { margin: 0 } .s { overflow: auto; width: 100px; height: 100px } \
         #inner { margin-top: 150px; height: 100px } #t { margin-top: 200px; height: 20px; width: 20px } \
         #big { height: 500px }",
        "<div class=s id=outer><div class=s id=inner><div id=t></div><div id=big></div></div></div>",
    );
    let (outer, inner, t) = (
        by_id(&document, "outer"),
        by_id(&document, "inner"),
        by_id(&document, "t"),
    );
    document.scroll_into_view(t);
    // `#t` is at 200 px in `#inner`, which shows 100 px. So the bottoms are
    // aligned. Then `#t` is at 150 + 200 - 120 = 230 px in `#outer`, which
    // shows 85 px beside the scrollbar that the width of `#inner` causes. The
    // bottoms are aligned there too.
    assert_eq!(document.scroll_offset(inner), Some((0.0, 120.0)));
    assert_eq!(document.scroll_offset(outer), Some((0.0, 165.0)));
    // It is in view already, so nothing moves.
    document.scroll_into_view(t);
    assert_eq!(document.scroll_offset(inner), Some((0.0, 120.0)));
    assert_eq!(document.scroll_offset(outer), Some((0.0, 165.0)));
    document.update(&mut fonts.env());
    assert_eq!(document.hit_test(5.0, 70.0), Some(t));
    // It is above the visible part, so the tops are aligned.
    document.scroll_to(inner, 0.0, 0.0);
    document.scroll_to(outer, 0.0, 0.0);
    document
        .dom_mut()
        .set_style_property(t, "height", "10px")
        .unwrap();
    document.update(&mut fonts.env());
    document.scroll_to(inner, 0.0, 300.0);
    document.scroll_into_view(t);
    assert_eq!(document.scroll_offset(inner), Some((0.0, 200.0)));
}
