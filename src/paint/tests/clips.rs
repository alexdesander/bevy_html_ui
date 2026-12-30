//! What `overflow` clips, and which clips are merged.

use super::*;
use crate::limits::MAX_BOX_DEPTH;

#[test]
fn overflow_clips_descendants_to_the_padding_box_and_nested_clips_intersect() {
    let document = painted(
        "#o { width: 100px; height: 50px; border: 5px solid; padding: 2px; overflow: hidden } \
         #i { margin-left: 50px; height: 100px; overflow: clip } \
         #x { overflow-x: clip; width: 20px } \
         #k { width: 300px; height: 300px; background: red }",
        "<div id=\"o\"><div id=\"i\"><div id=\"k\"></div></div></div><div id=\"x\"><p>t</p></div>",
    );
    let dump = dump::display_list(&document);
    let clips: Vec<&str> = dump
        .lines()
        .filter(|line| line.starts_with("clip"))
        .collect();
    // `o`'s padding box, `i`'s inside it, and `x` along x alone.
    assert_eq!(
        clips,
        [
            "clip 0 5 5 104 54",
            "clip 1 57 7 50 52",
            "clip 2 0 -16777216 20 33554432"
        ]
    );
    assert!(
        dump.contains("fill div#k 57 7 300 300 #ff0000ff clip 1\n"),
        "{dump}"
    );
    assert!(
        dump.contains("border div#o 0 0 114 64 widths 5 5 5 5"),
        "{dump}"
    );
    assert!(!dump.contains("border div#o 0 0 114 64 widths 5 5 5 5 colors #000000ff #000000ff #000000ff #000000ff clip"), "{dump}");
    assert!(dump.contains("text p 0 74 scale 1 clip 2:"), "{dump}");
}

#[test]
fn an_absolutely_positioned_box_escapes_a_clip_that_is_not_its_containing_blocks() {
    let document = painted(
        "#p { position: relative } #c { width: 10px; height: 10px; overflow: hidden } \
         div div div { position: absolute; width: 50px; height: 50px; background: red } \
         #fixed { position: fixed; top: 0 } #r { position: relative }",
        "<div id=\"p\"><div id=\"c\"><div id=\"a\"></div><div id=\"r\"><div id=\"b\"></div></div>\
         <div id=\"fixed\"></div></div></div>",
    );
    let fills = lines(&document, "fill");
    assert_eq!(
        fills,
        [
            "fill div#a 0 0 50 50 #ff0000ff",
            "fill div#r 0 0 50 50 #ff0000ff clip 0",
            "fill div#b 0 0 50 50 #ff0000ff clip 0",
            "fill div#fixed 0 0 50 50 #ff0000ff",
        ]
    );
    let body = document.dom().body().unwrap();
    let path = |id: &str| document.dom().element_by_id(id).unwrap();
    // Inside `c`'s clip `b` is on top; outside it only `a` and `fixed`.
    assert_eq!(
        document.elements_at(5.0, 5.0),
        [
            path("fixed"),
            path("b"),
            path("r"),
            path("a"),
            path("c"),
            path("p"),
            body,
            document.dom().document_element().unwrap()
        ]
    );
    assert_eq!(
        document.elements_at(30.0, 30.0),
        [
            path("fixed"),
            path("a"),
            document.dom().document_element().unwrap()
        ]
    );
}

#[test]
fn clip_rectangles_snap_their_edges_as_boxes_do() {
    let document = painted_at(
        "body { margin: 0 } #o { margin-left: 10.4px; width: 20.3px; height: 20px; overflow: hidden } \
         #k { width: 50px; height: 50px; background: red }",
        "<div id=\"o\"><div id=\"k\"></div></div>",
        2.0,
    );
    // The edges are at 20.8 and 61.4 pixels, like those of the box there.
    assert_eq!(
        dump::display_list(&document),
        "clip 0 21 0 40 40\nfill div#k 21 0 100 100 #ff0000ff clip 0\n"
    );
}

#[test]
fn the_body_clips_its_own_overflow_when_that_of_html_goes_to_the_viewport() {
    let fill = |css: &str| {
        let document = painted(
            &format!("#k {{ height: 50px; background: red }} {css}"),
            "<div id=\"k\"></div>",
        );
        dump::display_list(&document)
    };
    // `html`'s overflow is the viewport's, and then `body`'s is its own.
    assert_eq!(
        fill("html { overflow: hidden } body { height: 10px }"),
        "fill div#k 0 0 800 50 #ff0000ff\n"
    );
    assert_eq!(
        fill("html { overflow: hidden } body { overflow: hidden; height: 10px }"),
        "clip 0 0 0 800 10\nfill div#k 0 0 800 50 #ff0000ff clip 0\n"
    );
}

fn clips(document: &Document) -> Vec<String> {
    lines(document, "clip ")
}

#[test]
fn content_is_clipped_to_the_corners_of_the_inner_border_edge() {
    let css = "div { width: 100px; height: 50px; overflow: hidden }";
    let clip = |style: &str| {
        let document = painted(&format!("{css} div {{ {style} }}"), "<div>x</div>");
        let [clip] = &clips(&document)[..] else {
            panic!("{style}")
        };
        clip.strip_prefix("clip 0 ").unwrap_or(clip).to_owned()
    };
    assert_eq!(
        clip("border-radius: 10px / 20%"),
        "0 0 100 50 radii 10 10 10 10 10 10 10 10"
    );
    assert_eq!(
        clip("border: solid; border-width: 1px 2px 3px 4px; border-radius: 10px"),
        "4 1 100 50 radii 6 9 8 9 8 7 6 7"
    );
    // A border as wide as the radius along one axis leaves no round corner.
    assert_eq!(
        clip("border-left: 10px solid; border-radius: 10px 0 0 0"),
        "10 0 100 50"
    );
    // Radii that do not fit the padding box are reduced to it.
    assert_eq!(
        clip("border-left: 100px solid; border-radius: 0 200px 0 0 / 0 50px 0 0"),
        "100 0 100 50 radii 0 0 100 25 0 0 0 0"
    );
    // A clip along one axis alone has no round corners.
    assert_eq!(
        clip("overflow: visible clip; border-radius: 10px"),
        "-16777216 0 33554432 50"
    );
}

#[test]
fn clips_that_are_one_rounded_rectangle_together_are_one_clip() {
    let chain = |outer: &str, inner: &str| {
        let css = format!(
            "div {{ overflow: hidden }} #o {{ width: 100px; height: 100px; {outer} }} \
             #i {{ width: 100px; height: 100px; {inner} }} p {{ background: red; height: 9px }}"
        );
        let document = painted(&css, "<div id=\"o\"><div id=\"i\"><p>x</p></div></div>");
        clips(&document)[1].clone()
    };
    let round = "border-radius: 20px";
    // A round clip within a square one, and the other way around.
    assert_eq!(
        chain("", round),
        "clip 1 0 0 100 100 radii 20 20 20 20 20 20 20 20"
    );
    assert_eq!(
        chain(round, "height: 200px"),
        "clip 1 0 0 100 100 radii 20 20 20 20 20 20 20 20"
    );
    assert_eq!(
        chain(round, "margin: 10px; width: 80px; height: 80px"),
        "clip 1 10 10 80 80"
    );
    assert_eq!(
        chain(round, "margin: 0 -5px; width: 110px; height: 100px"),
        "clip 1 0 0 100 100 radii 20 20 20 20 20 20 20 20"
    );
    // Neither clip is inside the other.
    assert_eq!(
        chain(round, "margin: 50px 0 0 50px"),
        "clip 1 50 50 100 100 in 0"
    );
    assert_eq!(
        chain("", &format!("{round}; margin: 50px")),
        "clip 1 50 50 100 100 radii 20 20 20 20 20 20 20 20 in 0"
    );
    // In another space nothing is merged.
    assert_eq!(
        chain("", "transform: translate(1px)"),
        "clip 1 0 0 100 100 transform 0 in 0"
    );
    // A clip is also merged with the one around the clip it was merged with.
    let css = "div { overflow: hidden } #o { width: 100px; height: 100px; border-radius: 20px } \
               #i { width: 80px; height: 200px; margin-left: 10px } \
               p { margin: 30px 0; width: 90px; height: 20px; overflow: hidden }";
    let document = painted(css, "<div id=\"o\"><div id=\"i\"><p>x</p></div></div>");
    assert_eq!(
        clips(&document)[1..],
        ["clip 1 10 0 80 200 in 0", "clip 2 10 30 80 20"]
    );
}

/// Whether the point is in the shape of the clip itself.
fn within(clip: &Clip, x: f64, y: f64) -> bool {
    let [left, top, width, height] =
        [clip.rect.x, clip.rect.y, clip.rect.width, clip.rect.height].map(f64::from);
    let (right, bottom) = (left + width, top + height);
    let corners = [
        (clip.radii.top_left, x - left, y - top),
        (clip.radii.top_right, right - x, y - top),
        (clip.radii.bottom_right, right - x, bottom - y),
        (clip.radii.bottom_left, x - left, bottom - y),
    ];
    (left..right).contains(&x)
        && (top..bottom).contains(&y)
        && corners.into_iter().all(|(radii, dx, dy)| {
            let [rx, ry] = radii.map(f64::from);
            dx >= rx || dy >= ry || (1.0 - dx / rx).hypot(1.0 - dy / ry) <= 1.0
        })
}

/// Whether the point is in the clip and in all around it.
fn within_all<'a>(clips: &'a [Clip], mut clip: &'a Clip, x: f64, y: f64) -> bool {
    loop {
        if !within(clip, x, y) {
            return false;
        }
        match clip.parent {
            Some(parent) => clip = &clips[parent as usize],
            None => return true,
        }
    }
}

/// Points between those where edges lie.
fn points() -> impl Iterator<Item = (f64, f64)> {
    let at = |step: u32| f64::from(step) * 0.5 + 0.237;
    (0..100).flat_map(move |y| (0..100).map(move |x| (at(x), at(y))))
}

#[test]
fn merged_clips_leave_the_points_that_are_in_every_one_of_them() {
    let mut random = Random::new(7);
    let (mut merged, mut kept) = (0, 0);
    for _ in 0..400 {
        let (mut all, mut clips): (Vec<Clip>, Vec<Clip>) = (Vec::new(), Vec::new());
        let mut edges = [8.0, 8.0, 40.0, 36.0];
        for index in 0..3 {
            // Near the edges of the one before, in or out.
            let [x, y, right, bottom] = edges;
            let mut step = || random.below(8) as f32 * 0.5 - 1.0;
            edges = [x + step(), y + step(), right - step(), bottom - step()];
            let rect = Rect {
                x: edges[0],
                y: edges[1],
                width: edges[2] - edges[0],
                height: edges[3] - edges[1],
            };
            let mut corner = || match random.below(2) {
                0 => [0.0; 2],
                _ => [1 + random.below(12), 1 + random.below(12)].map(|side| side as f32),
            };
            let radii = Radii {
                top_left: corner(),
                top_right: corner(),
                bottom_right: corner(),
                bottom_left: corner(),
            };
            let radii = match random.below(2) {
                0 => Radii::default(),
                _ => radii.fitted(rect),
            };
            let clip = Clip {
                rect,
                radii,
                transform: None,
                parent: (index as u32).checked_sub(1),
            };
            all.push(clip);
            clips.push(clip.merged(&clips));
        }
        let parents = |clips: &[Clip]| clips.iter().filter(|clip| clip.parent.is_some()).count();
        merged += parents(&all) - parents(&clips);
        kept += parents(&clips);
        for (x, y) in points() {
            let expected = all.iter().all(|clip| within(clip, x, y));
            assert_eq!(
                within_all(&clips, &clips[2], x, y),
                expected,
                "{x} {y}: {all:#?} {clips:#?}"
            );
        }
    }
    assert!(merged > 200 && kept > 200, "{merged} {kept}");
}

#[test]
fn nested_boxes_clip_to_the_points_that_each_of_them_alone_clips_to() {
    let mut random = Random::new(3);
    let (mut merged, mut kept) = (0, 0);
    for round in 0..120 {
        let scale = [1.0, 1.5, 2.0][round % 3];
        let size = if round % 2 == 0 { 1.0 } else { 0.3 };
        let boxes: Vec<String> = (0..3)
            .map(|index| {
                let mut length =
                    |least: usize, most: usize| (least + random.below(most)) as f32 * size;
                let (x, y) = (length(0, 6), length(0, 6));
                let least = 28 - 10 * index;
                let (width, height) = (length(least, 16), length(least, 16));
                let radius = [length(0, 16), length(0, 16)];
                let radius = match random.below(3) {
                    0 => "0".to_owned(),
                    1 => format!("{}px {}px", radius[0], radius[1]),
                    _ => format!("{}% 0 / 50%", random.below(60)),
                };
                format!(
                    "#b{index} {{ position: absolute; left: {x}px; top: {y}px; width: {width}px; \
                     height: {height}px; border: {}px solid; border-radius: {radius} }}",
                    random.below(3)
                )
            })
            .collect();
        let list = |clipping: &str| {
            let css = format!("{} {clipping} {{ overflow: hidden }}", boxes.concat());
            let body = "<div id=\"b0\"><div id=\"b1\"><div id=\"b2\"></div></div></div>";
            let css = format!("body {{ margin: 0; font: 10px Ahem }} {css}");
            painted_at(&css, body, scale).display_list().clone()
        };
        let alone: Vec<Clip> = ["#b0", "#b1", "#b2"]
            .iter()
            .map(|clipping| list(clipping).clips[0])
            .collect();
        let nested = list("div").clips;
        let links = nested.iter().filter(|clip| clip.parent.is_some()).count();
        merged += 2 - links;
        kept += links;
        for (x, y) in points() {
            let expected = alone.iter().all(|clip| within(clip, x, y));
            assert_eq!(
                within_all(&nested, &nested[2], x, y),
                expected,
                "{x} {y} at {scale}: {boxes:#?} {nested:#?}"
            );
        }
    }
    assert!(merged > 20 && kept > 20, "{merged} {kept}");
}

#[test]
fn no_item_is_in_more_clips_than_boxes_nest() {
    let deep = 200;
    let body = format!("{}x{}", "<div>".repeat(deep), "</div>".repeat(deep));
    // Each in a space of its own, so that none are merged.
    let css = "div, div::before { overflow: hidden; border-radius: 5px; transform: rotate(1deg) } \
               div::before { content: 'x'; display: block; box-shadow: 1px 1px 2px red }";
    let document = painted(css, &body);
    let list = document.display_list();
    let length = |clip: &Clip| {
        std::iter::successors(Some(clip), |clip| {
            clip.parent
                .and_then(|parent| list.clips.get(parent as usize))
        })
        .count()
    };
    let longest = list.clips.iter().map(length).max().unwrap_or(0);
    assert!(
        (MAX_BOX_DEPTH - 4..=MAX_BOX_DEPTH).contains(&longest),
        "{longest}"
    );
}
