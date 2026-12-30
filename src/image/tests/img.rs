//! `<img>` elements: their size, and what they show while an image loads.

use super::*;
use crate::html;

/// The `<img>` number `index`, from 0.
fn img(document: &Document, index: usize) -> NodeId {
    let dom = document.dom();
    let mut images = dom
        .descendants(dom.root())
        .filter(|&node| dom.tag(node) == Some("img"));
    images.nth(index).unwrap()
}

/// The width and height of the border box of each `<img>`.
fn sizes(document: &Document) -> Vec<(f32, f32)> {
    let dom = document.dom();
    dom.descendants(dom.root())
        .filter(|&node| dom.tag(node) == Some("img"))
        .filter_map(|node| document.border_box(node))
        .map(|rect| (rect.width, rect.height))
        .collect()
}

fn set(document: &mut Document, node: NodeId, name: &str, value: &str) {
    document.dom_mut().set_attribute(node, name, value).unwrap();
}

#[test]
fn an_img_uses_the_file_its_src_names_while_it_is_in_the_tree_also_where_it_has_no_box() {
    let body = "<img src=\" a.png \"><img src=\"\"><img><p hidden><img src=\"b.png\"></p>\
                <p src=\"c.png\" style=\"background: url(a.png)\"></p>";
    let mut document = painted("", body);
    assert_eq!(names(&document), ["a.png", "b.png"]);
    let (first, hidden) = (img(&document, 0), img(&document, 3));
    // Nothing but the images changes.
    let work = work(&mut document, |document| {
        set(document, hidden, "src", "d.png");
    });
    let expected = Work {
        styled: 1,
        painted: 1,
        ..Work::default()
    };
    assert_eq!(work, expected);
    assert_eq!(names(&document), ["a.png", "d.png"]);
    set(&mut document, hidden, "src", " ");
    document.dom_mut().remove_attribute(first, "src").unwrap();
    document.paint();
    assert_eq!(names(&document), ["a.png"]);
    let holder = document.dom_mut().create_element("div").unwrap();
    set(&mut document, hidden, "src", "e.png");
    document.paint();
    assert_eq!(names(&document), ["a.png", "e.png"]);
    document.dom_mut().append_child(holder, hidden).unwrap();
    document.paint();
    assert_eq!(names(&document), ["a.png"]);
    let body = document.dom().body().unwrap();
    document.dom_mut().append_child(body, hidden).unwrap();
    document.paint();
    assert_eq!(names(&document), ["a.png", "e.png"]);
    document.dom_mut().remove(hidden);
    document.paint();
    assert_eq!(names(&document), ["a.png"]);
    let new = document.dom_mut().create_element("img").unwrap();
    set(&mut document, new, "src", "f.png");
    document.dom_mut().append_child(body, new).unwrap();
    document.paint();
    assert_eq!(names(&document), ["a.png", "f.png"]);
}

#[test]
fn an_image_is_where_the_parsed_src_is_and_at_the_start_once_that_was_set() {
    let source = "<!DOCTYPE html>\n<html><head></head><body>\n<img src=\"a.png\">\
                  <img alt=\"\" src=' b.png'></body></html>";
    let parsed = html::parse(source).unwrap();
    let mut document = Document::with_style_locations(parsed.dom, parsed.style_attributes)
        .with_image_locations(parsed.image_sources);
    document.set_viewport(VIEWPORT);
    document.paint();
    let places = |document: &Document| -> Vec<(u32, u32)> {
        let images = document.images();
        images
            .map(|image| (image.location.line, image.location.column))
            .collect()
    };
    assert_eq!(places(&document), [(3, 11), (3, 35)]);
    let (a, b) = (img(&document, 0), img(&document, 1));
    set(&mut document, a, "src", "c.png");
    set(&mut document, b, "class", "x");
    document.paint();
    assert_eq!(names(&document), ["b.png", "c.png"]);
    assert_eq!(places(&document), [(3, 35), (1, 1)]);
    let at = Location { line: 7, column: 8 };
    let mut fork = Document::of_fork(document.dom(), &[], &[(b, at)], &[]);
    fork.paint();
    assert_eq!(places(&fork), [(1, 1), (7, 8)]);
}

#[test]
fn an_img_has_the_size_of_its_attributes_before_its_image_is_there_and_its_ratio_after() {
    let css = "img { display: block } .w { width: 50px; height: auto } \
               .h { width: auto; height: 30px } .a { width: auto; height: auto }";
    let imgs = ["", "class=w", "class=h", "class=a"]
        .map(|class| format!("<img src=a.png width=40 height=10 {class}>"))
        .concat();
    let mut document = painted(css, &imgs);
    let before = [(40.0, 10.0), (50.0, 12.5), (120.0, 30.0), (0.0, 0.0)];
    assert_eq!(sizes(&document), before);
    fail(&mut document, "a.png");
    document.paint();
    assert_eq!(sizes(&document), before);
    assert_eq!(files(&document), [""; 0]);
    load(&mut document, "a.png", 20, 40);
    document.paint();
    let after = [(40.0, 10.0), (50.0, 100.0), (15.0, 30.0), (20.0, 40.0)];
    assert_eq!(sizes(&document), after);
    assert_eq!(files(&document).len(), 4);
    // The image has no ratio of its own, so that of the attributes counts
    // again.
    load(&mut document, "a.png", 0, 40);
    document.paint();
    assert_eq!(sizes(&document), before);
    load(&mut document, "a.png", u32::MAX, u32::MAX);
    document.paint();
    // `limits::MAX_LENGTH`, written out because it is Chromium's value.
    assert_eq!(sizes(&document)[3], (33_554_432.0, 33_554_432.0));
}

#[test]
fn an_image_lays_out_only_the_imgs_whose_size_may_depend_on_it() {
    let css = "body { margin: 0 } div { width: 60px } .fixed { width: 9px; height: 8px }";
    let body = "<p><img src=a.png></p><div><img src=a.png class=fixed></div>\
                <div><img src=b.png class=fixed><img src=c.png width=5 height=6 hidden></div>";
    let mut document = painted(css, body);
    let came = work(&mut document, |document| load(document, "a.png", 4, 4));
    let expected = Work {
        laid_out: came.laid_out,
        broken: came.broken,
        painted: 1,
        ..Work::default()
    };
    assert_eq!(came, expected);
    assert!(came.laid_out > 0 && came.broken > 0);
    let all = document.work().laid_out;
    let unchanged = work(&mut document, |document| load(document, "a.png", 4, 4));
    assert_eq!(unchanged, Work::default());
    let only_painted = Work {
        painted: 1,
        ..Work::default()
    };
    let fixed = work(&mut document, |document| load(document, "b.png", 7, 70));
    assert_eq!(fixed, only_painted);
    let hidden = work(&mut document, |document| load(document, "c.png", 7, 70));
    assert_eq!(hidden, only_painted);
    assert_eq!(document.work().laid_out, all);
    assert_eq!(sizes(&document), [(4.0, 4.0), (9.0, 8.0), (9.0, 8.0)]);
    // A flex item may not shrink below what it shows.
    let dom = document.dom_mut();
    let last = dom.body().and_then(|body| dom.last_child(body)).unwrap();
    dom.set_style_property(last, "display", "flex").unwrap();
    document.paint();
    let item = work(&mut document, |document| load(document, "b.png", 8, 80));
    assert!(item.laid_out > 0 && item.styled == 0, "{item:?}");
}

#[test]
fn a_changed_img_redoes_only_what_it_must() {
    let css = "body { margin: 0 } div { display: flex } img { width: 10px; height: 10px }";
    let body = "<p>x<img src=a.png alt=x>y</p><div><p>one</p></div>";
    let mut document = painted(css, body);
    load(&mut document, "a.png", 4, 4);
    document.paint();
    let node = img(&document, 0);
    let one = Work {
        styled: 1,
        painted: 1,
        ..Work::default()
    };
    let mut change = |change: &dyn Fn(&mut Document)| work(&mut document, change);
    assert_eq!(
        change(&|document| set(document, node, "alt", "y")),
        Work::default()
    );
    // Its sizes come from the sheet.
    assert_eq!(change(&|document| set(document, node, "src", "b.png")), one);
    let gone = change(&|document| fail(document, "b.png"));
    assert_eq!(
        gone,
        Work {
            painted: 1,
            ..Work::default()
        }
    );
    let attribute = change(&|document| set(document, node, "width", "50"));
    assert_eq!(
        attribute,
        Work {
            styled: 1,
            ..Work::default()
        }
    );
    for (property, value) in [
        ("object-fit", "cover"),
        ("object-position", "0 1em"),
        ("border-radius", "3px"),
        ("image-rendering", "pixelated"),
        ("background", "red"),
    ] {
        let paint = change(&|document| {
            let dom = document.dom_mut();
            dom.set_style_property(node, property, value).unwrap();
        });
        assert_eq!(paint, one, "{property}");
    }
    let width = change(&|document| {
        let dom = document.dom_mut();
        dom.set_style_property(node, "width", "20px").unwrap();
    });
    assert_eq!((width.styled, width.boxed, width.painted), (1, 0, 1));
    assert!(width.laid_out > 0 && width.shaped == 0, "{width:?}");
    // The ratio of the attributes counts where a side is `auto`.
    let ratio = change(&|document| {
        let dom = document.dom_mut();
        dom.set_style_property(node, "height", "auto").unwrap();
        dom.set_attribute(node, "height", "25").unwrap();
    });
    assert!(ratio.laid_out > 0 && ratio.boxed == 0, "{ratio:?}");
    assert_eq!(sizes(&document), [(20.0, 10.0)]);
}

#[test]
fn an_img_shows_its_earlier_image_until_the_one_its_new_src_names_is_there_or_failed() {
    let css = "body { margin: 0 } img { display: block }";
    let mut document = painted(css, "<img src=a.png><img src=z.png>");
    let node = img(&document, 0);
    // There is no earlier image before the first one.
    set(&mut document, node, "src", "b.png");
    document.paint();
    assert_eq!(names(&document), ["z.png", "b.png"]);
    load(&mut document, "b.png", 4, 4);
    document.paint();
    let shows = |document: &Document, url: &str| {
        let shown = files(document);
        assert_eq!(shown.len(), usize::from(!url.is_empty()), "{shown:?}");
        assert!(
            url.is_empty() || shown[0].contains(&format!("file \"{url}\"")),
            "{shown:?}"
        );
    };
    shows(&document, "b.png");
    let kept = work(&mut document, |document| {
        set(document, node, "src", "c.png")
    });
    assert_eq!((kept.styled, kept.laid_out, kept.boxed), (1, 0, 0));
    shows(&document, "b.png");
    assert_eq!(names(&document), ["z.png", "b.png", "c.png"]);
    assert_eq!(sizes(&document)[0], (4.0, 4.0));
    // Another `src` before the image came. The first image still shows.
    set(&mut document, node, "src", "d.png");
    document.paint();
    assert_eq!(names(&document), ["z.png", "b.png", "d.png"]);
    shows(&document, "b.png");
    // The state of the shown image may change too.
    load(&mut document, "b.png", 5, 5);
    document.paint();
    assert_eq!(sizes(&document)[0], (5.0, 5.0));
    load(&mut document, "d.png", 6, 2);
    document.paint();
    shows(&document, "d.png");
    assert_eq!(sizes(&document)[0], (6.0, 2.0));
    assert_eq!(names(&document), ["z.png", "d.png"]);
    // A failed image shows nothing, and then no earlier image is kept.
    set(&mut document, node, "src", "e.png");
    document.paint();
    shows(&document, "d.png");
    fail(&mut document, "e.png");
    document.paint();
    shows(&document, "");
    assert_eq!(sizes(&document)[0], (0.0, 0.0));
    assert_eq!(names(&document), ["z.png", "e.png"]);
    set(&mut document, node, "src", "f.png");
    document.paint();
    assert_eq!(names(&document), ["z.png", "f.png"]);
    load(&mut document, "f.png", 1, 1);
    document.paint();
    // An image that is loaded already shows at once. So does the earlier one
    // when `src` goes back.
    load(&mut document, "z.png", 2, 2);
    set(&mut document, node, "src", "g.png");
    document.paint();
    assert_eq!(names(&document), ["z.png", "f.png", "g.png"]);
    set(&mut document, node, "src", "f.png");
    document.paint();
    assert_eq!(names(&document), ["z.png", "f.png"]);
    set(&mut document, node, "src", "z.png");
    document.paint();
    assert_eq!(names(&document), ["z.png"]);
    assert_eq!(sizes(&document), [(2.0, 2.0), (2.0, 2.0)]);
}

#[test]
fn an_img_without_a_src_or_out_of_the_tree_keeps_no_image() {
    let mut document = painted("", "<img src=a.png><img src=b.png><img src=c.png>");
    for url in ["a.png", "b.png", "c.png"] {
        load(&mut document, url, 4, 4);
    }
    document.paint();
    let nodes = [0, 1, 2].map(|index| img(&document, index));
    for node in nodes {
        set(&mut document, node, "src", "new.png");
    }
    document.paint();
    assert_eq!(names(&document), ["a.png", "b.png", "c.png", "new.png"]);
    let holder = document.dom_mut().create_element("div").unwrap();
    let dom = document.dom_mut();
    dom.remove_attribute(nodes[0], "src").unwrap();
    dom.append_child(holder, nodes[1]).unwrap();
    dom.remove(nodes[2]);
    document.paint();
    assert_eq!(names(&document), [""; 0]);
    assert_eq!(files(&document), [""; 0]);
    // It comes back as a new image.
    let body = document.dom().body().unwrap();
    document.dom_mut().append_child(body, nodes[1]).unwrap();
    document.paint();
    assert_eq!(names(&document), ["new.png"]);
    assert_eq!(sizes(&document), [(0.0, 0.0), (0.0, 0.0)]);
}

#[test]
fn the_children_of_an_img_have_no_boxes() {
    let mut document = painted("img { width: 10px; height: 10px }", "<img src=a.png>");
    let node = img(&document, 0);
    let dom = document.dom_mut();
    let text = dom.create_text("some text").unwrap();
    let child = dom.create_element("div").unwrap();
    dom.append_child(node, text).unwrap();
    dom.append_child(node, child).unwrap();
    document.paint();
    assert_eq!(document.border_box(child), None);
    assert_eq!(document.text_fragments(text), []);
    assert_eq!(sizes(&document), [(10.0, 10.0)]);
}
