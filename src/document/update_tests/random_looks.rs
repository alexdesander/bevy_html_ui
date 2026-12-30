//! Random changes of images, and of shadows, borders, transforms and other
//! looks.

use super::{random_dom::*, random_sheets::VISUAL_CLASSES, *};

/// Styles that the size of an `<img>` follows from, or how it shows.
const IMAGE_STYLES: &[(&str, &[&str])] = &[
    ("width", &["20px", "50%", "100%", "auto", "calc(10% + 3px)"]),
    ("height", &["10px", "50%", "auto"]),
    ("max-width", &["100%", "15px", "none"]),
    ("max-height", &["50%", "12px", "none"]),
    ("min-width", &["0", "40px", "20%"]),
    ("min-height", &["auto", "30px", "50%"]),
    ("flex", &["1", "0 0 auto", "2 1 10px"]),
    ("align-self", &["flex-start", "center", "stretch"]),
    ("box-sizing", &["border-box", "content-box"]),
    ("padding", &["2px", "10%", "0"]),
    (
        "display",
        &["block", "inline", "flex", "inline-block", "none"],
    ),
    ("position", &["absolute", "static", "relative"]),
    ("inset", &["0", "auto", "1px 2px"]),
    ("object-fit", &["contain", "cover", "none", "scale-down"]),
    ("object-position", &["left 2px top 1px", "100% 1em"]),
    ("overflow", &["visible", "clip"]),
    ("border-radius", &["3px", "50%", "9px 1px / 4px"]),
    ("vertical-align", &["top", "middle", "bottom"]),
    ("background", &["url(e.png)", "red"]),
];

/// Styles of how boxes show, with those that [`STYLES`] leaves out.
const VISUAL_STYLES: &[(&str, &[&str])] = &[
    ("border-radius", &["5px", "50% 0", "3px 1em / 2px", "0"]),
    ("border", &["3px solid red", "1px solid", "none"]),
    ("overflow", &["hidden", "clip", "visible", "visible clip"]),
    (
        "border-image-source",
        &[
            "url(e.png)",
            "url(texture:t)",
            "radial-gradient(red, currentcolor)",
            "none",
            "var(--g)",
        ],
    ),
    ("border-image-slice", &["2", "30% 1 fill", "inherit"]),
    ("border-image-width", &["2px", "1 auto", "1em 20%"]),
    ("border-image-outset", &["2px", "0", "1.5"]),
    ("border-image-repeat", &["round", "space repeat", "inherit"]),
    (
        "box-shadow",
        &[
            "2px 1px",
            "inset 1px 1px 2px 1em red",
            "0 0 4px -1px currentcolor, 1em 0 lime",
            "none",
            "inherit",
        ],
    ),
    (
        "transform",
        &[
            "scale(1.5, -1)",
            "skewX(20deg) translateX(1em)",
            "matrix(1, 0, 0, 1, 5, 2.5)",
            "none",
            "inherit",
            "scale(0, 1)",
        ],
    ),
    ("transform-origin", &["0 0", "right 1em", "initial"]),
    ("opacity", &["0.5", "0.9", "1", "0", "inherit"]),
    ("--o", &["0.7", "1", "x"]),
    (
        "background",
        &[
            "url(texture:t) 1px 50% / 2em no-repeat, url(e.png) content-box",
            "radial-gradient(circle at 1em 2px, red, 30%, transparent) round, blue",
            "none",
        ],
    ),
    ("z-index", &["1", "-1", "auto"]),
    ("position", &["relative", "absolute", "static"]),
];

/// A random change to an `<img>` of the document or of what waits in `holder`,
/// or a new one; returns what it was.
pub(super) fn change_image(random: &mut Random, dom: &mut Dom, holder: NodeId) -> String {
    let images: Vec<NodeId> = body_nodes(dom)
        .into_iter()
        .chain(dom.descendants(holder))
        .filter(|&node| dom.tag(node) == Some("img"))
        .collect();
    let chosen = images.get(random.below(images.len())).copied();
    let room = body_nodes(dom).len() < MAX_BODY_NODES;
    let image = match chosen {
        Some(image) if !room || random.below(4) > 0 => image,
        _ => {
            let image = dom.create_element("img").unwrap();
            let parents = containers(dom);
            let parent = parents[random.below(parents.len())];
            let before = dom.first_child(parent).filter(|_| random.below(2) == 0);
            dom.insert_before(parent, image, before).unwrap();
            dom.set_attribute(image, "src", random.pick(&["a.png", "e.png"]))
                .unwrap();
            image
        }
    };
    match random.below(3) {
        0 => {
            let source = random.pick(&[
                "a.png",
                "b.png",
                "e.png",
                " f.png",
                "g.png",
                "",
                "texture:t",
            ]);
            match random.below(6) {
                0 => dom.remove_attribute(image, "src").unwrap(),
                _ => dom.set_attribute(image, "src", source).unwrap(),
            }
            format!("src of {image:?}: {:?}", dom.attribute(image, "src"))
        }
        1 => {
            let name = random.pick(&["width", "height"]);
            match random.below(3) {
                0 => dom.remove_attribute(image, name).unwrap(),
                _ => {
                    let value = random.pick(&["0", "8", "20px", "40%", "x"]);
                    dom.set_attribute(image, name, value).unwrap();
                }
            }
            format!("{name} of {image:?}: {:?}", dom.attribute(image, name))
        }
        _ => {
            let (property, values) = IMAGE_STYLES[random.below(IMAGE_STYLES.len())];
            let value = random.pick(values);
            let result = dom.set_style_property(image, property, value);
            format!("set style {property}: {value} of {image:?}: {result:?}")
        }
    }
}

/// A random change of how an element of the document or of what waits in
/// `holder` shows; returns what it was.
pub(super) fn change_visuals(random: &mut Random, dom: &mut Dom, holder: NodeId) -> String {
    let elements = elements(dom, holder);
    let Some(&node) = elements.get(random.below(elements.len())) else {
        return String::from("no element to show otherwise");
    };
    match random.below(2) {
        0 => {
            let class = random.pick(VISUAL_CLASSES);
            let on = !dom.has_class(node, class);
            dom.toggle_class(node, class, on).unwrap();
            format!("toggle class {class} of {node:?} to {on}")
        }
        _ => {
            let (property, values) = VISUAL_STYLES[random.below(VISUAL_STYLES.len())];
            if random.below(5) == 0 {
                dom.remove_style_property(node, property).unwrap();
                return format!("remove style {property} of {node:?}");
            }
            let value = random.pick(values);
            let result = dom.set_style_property(node, property, value);
            format!("set style {property}: {value} of {node:?}: {result:?}")
        }
    }
}
