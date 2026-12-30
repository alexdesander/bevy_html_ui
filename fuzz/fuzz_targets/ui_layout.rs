//! Any document that parses can be styled, laid out, painted and scrolled.
//!
//! An input is an HTML document, as UTF-8 with invalid sequences replaced. Its
//! `<style>` elements have its CSS. It is laid out with the Ahem font in two
//! viewports, with images whose sizes follow from their URLs. Then every
//! element is scrolled from Rust as the bytes pick, and the document updated
//! again.
//!
//! Nothing may panic. Every box and painted rectangle is finite, scroll
//! offsets are within their range, the diagnostics keep their limit, and the
//! elements, the topmost element and the scrollbar part at a few points agree.
//! No input may take longer than [`TIME_LIMIT`]. Inputs have at most
//! [`MAX_INPUT`] bytes, so that honest work stays well below it.
//!
//! To seed the corpus, from the repository root:
//!
//! ```sh
//! mkdir -p fuzz/corpus/ui_layout
//! printf '<!DOCTYPE html>\n<html><head><style>body { font: 20px/1.5 Ahem } span { padding: 0 4px; border: 1px solid } i { display: inline-block; width: 30%%; vertical-align: middle } p { white-space: pre-wrap; text-align: justify; width: 120px }</style></head>\n<body><p>one <span>two <b>three</b></span><i>x y</i><br>four  five\nsix</p><div style="display: flex">seven<em style="position: absolute">e</em><p>eight</p></div></body>\n</html>\n' > fuzz/corpus/ui_layout/document.html
//! printf '<!DOCTYPE html>\n<html><head><style>body { font: 20px Ahem; background: linear-gradient(45deg, red, 10%%, transparent) 1px 50%% / 3px 5%% round } span { background: radial-gradient(circle 1em at 1e30px, red 1e38px, blue), linear-gradient(red) 0 0 / 1e-30px space content-box; padding: 2px } p { width: 60px; background-clip: padding-box, content-box }</style></head>\n<body><p>one <span>two three<p>block</p> four</span></p></body>\n</html>\n' > fuzz/corpus/ui_layout/backgrounds.html
//! printf '<!DOCTYPE html>\n<html><head><style>body { font: 20px Ahem } img { object-fit: cover; object-position: right 1e30px top; border-radius: 5px; padding: 1%%; max-width: 50%% } div { display: flex; height: 50px } .b { display: block; overflow: visible; min-height: 1e30px; object-fit: none } i { position: absolute; width: 30px }</style></head>\n<body><p>one <img src="a.png" width="20" height="10"> two<img src="b.png" style="height: 50%%; vertical-align: top"></p><div><img src="c.png" style="flex: 1"><img src="a.png" width="10%%"></div><i><img src="d.png" class="b" width="1e9" height="99999999999"></i></body>\n</html>\n' > fuzz/corpus/ui_layout/img.html
//! printf '<!DOCTYPE html>\n<html><head><style>body { font: 20px Ahem; background: url(a.png) 5px 50%% / contain round } span { background: url(b.png) 1px 2px / 1e-30px space content-box, url(a.png) 0 0 / auto 1e30px; padding: 2px; image-rendering: pixelated } p { width: 60px; background: url(c.png) -1e30px center / cover no-repeat }</style></head>\n<body><p>one <span>two three<p>block</p> four</span></p></body>\n</html>\n' > fuzz/corpus/ui_layout/images.html
//! printf '<!DOCTYPE html>\n<html><head><style>p::before { content: "a b"; display: block; width: 30%%; position: relative } b:after { content: " c\\a d"; white-space: pre; padding: 2px } div { display: flex } div::before { content: ""; flex: 1; order: 2 } div::after { content: "x"; position: absolute; right: 1e30px } html::before { content: "h"; display: inline-flex }</style></head>\n<body><p>one <b>two</b></p><div>t<b></b></div></body>\n</html>\n' > fuzz/corpus/ui_layout/pseudo.html
//! printf '<!DOCTYPE html>\n<html><head><style>body { font: 20px Ahem } span { box-shadow: 1px 2px 3px 4px red, inset 0 0 1em -1e30px; border: 3px solid; border-image: url(a.png) 30%% fill / 1e30px auto / 5 round space; border-radius: 5px } p { width: 60px; box-shadow: 0 0 1e30px 1e30px; border-image: radial-gradient(red, blue) 1e30 1e-30 / 5px / 1e30px repeat }</style></head>\n<body><p>one <span>two three<p>block</p> four</span></p></body>\n</html>\n' > fuzz/corpus/ui_layout/frames.html
//! printf '<!DOCTYPE html>\n<html><head><style>html { transform: scale(1) } body { font: 20px Ahem } p { transform: rotate(30deg) skew(89.999deg); transform-origin: 1e30px 10%%; overflow: hidden } i { position: fixed; right: 0 } .a { display: inline-block; transform: translate(1e30px, -50%%) scale(1e20) } .b { transform: scale(1e-20) matrix(1e38, 1e38, 1e38, 1, 1e38, 1) } .c { transform: scale(0) }</style></head>\n<body><p>one <b class="a">two<i>three</i></b><span class="b">four<i>five</i></span></p><div class="b"><p>six</p></div><div class="c">seven</div></body>\n</html>\n' > fuzz/corpus/ui_layout/transforms.html
//! printf '<!DOCTYPE html>\n<html><head><style>html { overflow: auto; scrollbar-width: thin } body { font: 20px Ahem; height: 1e30px } div { overflow: auto; height: 40px; border: 3px solid } .a { overflow: scroll hidden; transform: rotate(5deg); scrollbar-width: none } i { position: fixed; bottom: 0 } b { position: absolute; top: 90px }</style></head>\n<body><div><p>one two three four five six</p><div class="a"><b>x</b><i>y</i><p style="width: 1e9px">wide</p></div></div></body>\n</html>\n' > fuzz/corpus/ui_layout/scroll.html
//! printf '<!DOCTYPE html>\n<html><head><style>body { font: 20px Ahem } div { overflow: scroll; width: 1e9px; height: 50px } ::-webkit-scrollbar { width: 1e30px; height: 33.3%%; background: linear-gradient(red, blue) } .a::-webkit-scrollbar { display: none } ::-webkit-scrollbar-thumb { min-height: 1e30px; border: 1e30px solid; border-radius: 50%% } ::-webkit-scrollbar-thumb:hover:active { box-shadow: 0 0 9px } ::-webkit-scrollbar-corner { background: url(a.png) } .b { scrollbar-width: thin; transform: rotate(9deg) }</style></head>\n<body><div><p style="width: 1e9px">one</p><div class="a">x<div class="b"><p style="height: 1e30px">two</p></div></div></div></body>\n</html>\n' > fuzz/corpus/ui_layout/scrollbars.html
//! printf '<!DOCTYPE html>\n<html><head><style>html { overflow: scroll } body { font: 20px Ahem; width: 1e9px; height: 1e30px } body::-webkit-scrollbar { width: 1e30px; height: 50%%; background: red } html::-webkit-scrollbar { width: 9px } html::-webkit-scrollbar-thumb:hover, body::-webkit-scrollbar-thumb:active { border: 1e30px solid; min-width: 1e30px } body.a { scrollbar-width: thin } i { position: fixed; right: -1e30px; z-index: 9 }</style></head>\n<body class="a"><p>one</p><i>two</i></body>\n</html>\n' > fuzz/corpus/ui_layout/viewport-bars.html
//! printf '<!DOCTYPE html>\n<html><head><style>body { font: 20px Ahem } div { overflow: hidden; border-radius: 1e30px 50%% 3px / 10%% 1e-30px; border: 2px solid; padding: 3px } .a { overflow: visible clip; transform: rotate(20deg) } p { overflow: clip; border-radius: 9px; transform: scale(1e20, 1e-5) } i { position: absolute; box-shadow: 0 0 5px red }</style></head>\n<body><div><div class="a"><div>one <i>two</i><p>three</p></div></div><div>four</div></div></body>\n</html>\n' > fuzz/corpus/ui_layout/clips.html
//! printf '<!DOCTYPE html>\n<html><head><style>html { opacity: .9 } body { font: 20px Ahem } p, span, i { opacity: .5 } i { background: red; z-index: -1; position: relative } .a { opacity: 0 } .b { opacity: 1e-39; transform: rotate(9deg) }</style></head>\n<body><p>one <span>two<i>three</i><b class="a">four</b></span></p><span>five<div>six<p>seven</p></div>eight</span><div class="b"><p>nine</p></div></body>\n</html>\n' > fuzz/corpus/ui_layout/groups.html
//! ```

#![no_main]

mod shared {
    pub mod fonts;
}

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use bevy_html_ui::{
    Document, ImageState, NodeId, Rect, UsedImage, Viewport,
    css::{Stylesheet, expand_sheets},
    dump, html,
    limits::{MAX_DIAGNOSTICS, MAX_GROUP_DEPTH},
    paint::{DisplayList, GradientLine, Item, Paint},
};
use libfuzzer_sys::fuzz_target;
use shared::fonts::{FONTS, Fonts};

/// The largest input that is laid out, in bytes.
const MAX_INPUT: usize = 16 << 10;

/// The longest that one input may take, sanitizers included.
const TIME_LIMIT: Duration = Duration::from_secs(5);

fuzz_target!(|bytes: &[u8]| {
    if bytes.len() > MAX_INPUT {
        return;
    }
    let start = Instant::now();
    let source = String::from_utf8_lossy(bytes);
    let Ok(parsed) = html::parse(&source) else {
        return;
    };
    let mut load = |_: &str, _: Option<&str>| None;
    let mut inline = |css: &str, location| Arc::new(Stylesheet::parse(css, location).0);
    let (sheets, _) = expand_sheets(&parsed.styles, &mut load, &mut inline);
    let mut document = Document::with_style_locations(parsed.dom, parsed.style_attributes);
    document.set_sheets(sheets);
    FONTS.with_borrow_mut(|fonts| {
        for (width, height, scale) in [(800.0, 600.0, 1.0), (320.0, 200.0, 2.0)] {
            document.set_viewport(Viewport {
                width,
                height,
                scale,
            });
            check_in_viewport(&mut document, bytes, fonts);
        }
    });
    assert!(start.elapsed() < TIME_LIMIT, "{:?}", start.elapsed());
});

fn check_in_viewport(document: &mut Document, bytes: &[u8], fonts: &mut Fonts) {
    let mut env = fonts.env(0);
    assert!(document.update_styles().len() <= MAX_DIAGNOSTICS);
    load_images(document);
    assert!(document.update(&mut env).len() <= MAX_DIAGNOSTICS);
    check_boxes(document);
    check_items(document.display_list());
    check_clips(document.display_list());
    check_groups(document.display_list());
    check_transforms(document.display_list());
    let painted = dump::display_list(document);
    assert!(painted.lines().count() >= document.display_list().items.len());

    let Viewport { width, height, .. } = document.viewport();
    let points = [
        (5.0, 5.0),
        (width / 2.0, height / 2.0),
        (-1.0, 1e9),
        (f32::NAN, 1.0),
    ];
    for (x, y) in points {
        check_point(document, x, y);
        document.cursor_at(x, y);
    }

    let nodes: Vec<_> = document.dom().descendants(document.dom().root()).collect();
    scroll(document, &nodes, bytes);
    document.update(&mut env);
    check_scroll_offsets(document, &nodes);
    check_finite_transforms(document.display_list());
    for (x, y) in points {
        check_point(document, x, y);
    }
}

/// Gives each image a size from its URL. There are small, empty and immense
/// ones.
fn load_images(document: &mut Document) {
    let images: Vec<UsedImage> = document.images().cloned().collect();
    for image in images {
        let mut sides = image.source.url.bytes().map(|byte| match byte % 8 {
            0 => u32::MAX,
            1 => 0,
            side => u32::from(side) * u32::from(byte),
        });
        let width = sides.next().unwrap_or(1);
        let height = sides.next().unwrap_or(1);
        document.set_image(image.id, ImageState::Loaded { width, height });
    }
}

fn numbers(rect: &Rect) -> [f32; 4] {
    [rect.x, rect.y, rect.width, rect.height]
}

fn finite(numbers: &[f32]) -> bool {
    numbers.iter().all(|n| n.is_finite())
}

/// Checks the border boxes and the boxes of texts, and that the dump has a line
/// for each node.
fn check_boxes(document: &Document) {
    let dom = document.dom();
    for node in dom.descendants(dom.root()) {
        let rects = document
            .border_box(node)
            .into_iter()
            .chain(document.text_fragments(node));
        for rect in rects {
            assert!(finite(&numbers(&rect)), "{rect:?}");
        }
    }
    let boxes = dump::boxes(document);
    assert_eq!(boxes.lines().count(), dom.descendants(dom.root()).count());
}

/// Checks that the painted rectangles, shadows and gradients are finite.
fn check_items(list: &DisplayList) {
    for item in &list.items {
        let mut all = Vec::new();
        match item {
            Item::Fill { rect, .. } | Item::Border { rect, .. } => all.extend(numbers(rect)),
            Item::Shadow {
                rect, shape, blur, ..
            } => {
                all.extend(numbers(rect));
                all.extend(numbers(&shape.rect));
                let radii = shape.radii;
                all.extend([radii.top_left, radii.top_right].concat());
                all.extend([radii.bottom_left, radii.bottom_right].concat());
                all.push(*blur);
            }
            Item::Image {
                rect,
                paint,
                tiling,
                source,
                ..
            } => {
                for rect in [rect, &tiling.tile].into_iter().chain(source) {
                    assert!(rect.width > 0.0 && rect.height > 0.0, "{item:?}");
                    all.extend(numbers(rect));
                }
                all.extend([tiling.spacing.0, tiling.spacing.1]);
                if let Paint::Gradient(gradient) = paint {
                    let (GradientLine::Linear { start: a, end: b }
                    | GradientLine::Radial {
                        center: a,
                        radii: b,
                    }) = gradient.line;
                    all.extend([a, b].concat());
                    let offsets = gradient.stops.iter().map(|stop| stop.offset);
                    assert!(offsets.clone().is_sorted(), "{item:?}");
                    all.extend(offsets);
                }
            }
            _ => {}
        }
        assert!(finite(&all), "{item:?}");
    }
}

fn check_clips(list: &DisplayList) {
    for clip in &list.clips {
        let radii = clip.radii;
        let corners = [
            radii.top_left,
            radii.top_right,
            radii.bottom_right,
            radii.bottom_left,
        ];
        assert!(
            finite(&numbers(&clip.rect)) && finite(corners.as_flattened()),
            "{clip:?}"
        );
    }
}

/// Checks that every group ends, that its opacity needs one, and that the
/// groups that need a picture are not nested too deep.
fn check_groups(list: &DisplayList) {
    let mut open = Vec::new();
    for item in &list.items {
        match item {
            Item::BeginGroup {
                opacity, picture, ..
            } => {
                let opacity = list.opacities[*opacity as usize];
                assert!(opacity > 0.0 && opacity < 1.0, "{item:?}");
                open.push(*picture);
                assert!(open.iter().filter(|picture| **picture).count() <= MAX_GROUP_DEPTH);
            }
            Item::EndGroup => assert!(open.pop().is_some()),
            _ => {}
        }
    }
    assert!(open.is_empty());
}

/// Checks that the transforms are finite, and that those of items are not too
/// large to draw with.
fn check_transforms(list: &DisplayList) {
    check_finite_transforms(list);
    for item in &list.items {
        let transform = item
            .transform()
            .map(|index| list.transforms[index as usize]);
        assert!(transform.is_none_or(|map| map.0.iter().all(|n| n.abs() <= 1e12)));
    }
}

fn check_finite_transforms(list: &DisplayList) {
    for transform in &list.transforms {
        assert!(finite(&transform.0), "{transform:?}");
    }
}

/// Checks that the topmost element at `(x, y)` is the first of the elements
/// there, and that a scrollbar part there belongs to it. Over the scrollbars of
/// the viewport there is no element, and the root element is topmost.
fn check_point(document: &Document, x: f32, y: f32) {
    let found = document.elements_at(x, y);
    match document.scrollbar_at(x, y) {
        Some((node, _)) if Some(node) == document.scroller() => {
            assert!(found.is_empty(), "{found:?}");
            assert_eq!(document.hit_test(x, y), Some(node));
        }
        part => {
            assert_eq!(document.hit_test(x, y), found.first().copied());
            if let Some((node, _)) = part {
                assert_eq!(found.first(), Some(&node));
            }
        }
    }
}

/// Scrolls every node from Rust as the input's bytes pick, whether it is a
/// scroll container or not.
fn scroll(document: &mut Document, nodes: &[NodeId], bytes: &[u8]) {
    let offsets = [0.0, 7.5, 1e30, f32::INFINITY, -1.0, f32::NAN];
    for (index, &node) in nodes.iter().enumerate() {
        let byte = usize::from(bytes.get(index).copied().unwrap_or(0));
        let (x, y) = (offsets[byte / 4 % 6], offsets[byte / 24 % 6]);
        match byte % 4 {
            0 => document.scroll_to(node, x, y),
            1 => document.scroll_by(node, x, y),
            2 => document.scroll_into_view(node),
            _ => {}
        }
    }
}

fn check_scroll_offsets(document: &Document, nodes: &[NodeId]) {
    for &node in nodes {
        if let Some((width, height)) = document.scroll_range(node) {
            let (x, y) = document.scroll_offset(node).unwrap();
            assert!(width.is_finite() && height.is_finite(), "{width} {height}");
            assert!(
                (0.0..=width).contains(&x) && (0.0..=height).contains(&y),
                "{x} {y}"
            );
        }
    }
}
