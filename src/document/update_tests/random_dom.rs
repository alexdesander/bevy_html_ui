//! Random trees, and the classes, texts and styles that they are made of.

use super::*;

pub(super) const TAGS: &[&str] = &[
    "div", "div", "p", "span", "span", "b", "i", "section", "ul", "li", "li", "em", "br",
];
pub(super) const CLASSES: &[&str] = &[
    "flex", "o1", "o2", "ib", "if", "blk", "rel", "abs", "fix", "clip", "z1", "zn", "none", "pad",
    "var", "usevar", "c1", "c2", "ul", "vw", "ws", "big", "lh", "ta", "hid", "m", "rem", "grad",
    "inh", "pen", "pea", "scr", "scrs",
];
pub(super) const TEXTS: &[&str] = &[
    "a",
    "bb cc",
    " ",
    "\n  ",
    "ddd eee fff",
    "",
    "x\ty",
    "some longer text here",
    "q",
];
pub(super) const STYLES: &[(&str, &[&str])] = &[
    ("color", &["red", "rgb(1, 2, 3)"]),
    (
        "display",
        &["none", "block", "inline", "inline-block", "flex"],
    ),
    ("width", &["10px", "50%", "auto", "2vw"]),
    ("padding", &["1px", "0"]),
    ("--w", &["7px", "1em"]),
    ("--t", &["\"x y\"", "\"\"", "none", "\" \"", "1px"]),
    ("content", &["\"c\"", "none"]),
    ("position", &["relative", "absolute", "static", "fixed"]),
    ("z-index", &["2", "auto", "-3"]),
    (
        "overflow",
        &["auto", "scroll hidden", "visible", "clip auto"],
    ),
    ("scrollbar-width", &["thin", "none"]),
    ("background-color", &["rgb(1, 1, 1)", "transparent"]),
    (
        "background-image",
        &[
            "linear-gradient(red, currentcolor 2em)",
            "none, radial-gradient(red, blue)",
            "none",
            "inherit",
            "var(--g, linear-gradient(lime 1em, blue))",
            "url(a.png)",
            "url(b.png), var(--g, url(c.png))",
        ],
    ),
    (
        "background",
        &[
            "linear-gradient(45deg, red, 10%, blue) 1px 50% / 3px 1em space content-box",
            "radial-gradient(red, currentcolor) no-repeat, linear-gradient(red 2em, blue) lime",
            "none",
            "inherit",
            "url(a.png) 10% 2px / contain no-repeat content-box, url(b.png) round",
        ],
    ),
    (
        "--g",
        &[
            "linear-gradient(blue, currentcolor 1em)",
            "none",
            "1px",
            "url(d.png)",
        ],
    ),
    ("image-rendering", &["pixelated", "auto", "inherit"]),
    ("background-position", &["right 1px top 2px", "0 0, 5px"]),
    ("background-position-y", &["bottom 1em", "inherit"]),
    ("background-size", &["cover, 3px 1em", "inherit", "initial"]),
    ("background-repeat", &["round space, no-repeat", "repeat-x"]),
    ("background-origin", &["content-box", "border-box"]),
    (
        "background-clip",
        &["content-box", "padding-box, border-box"],
    ),
    (
        "border-image",
        &[
            "url(a.png) 2 fill / 3px / 1px round",
            "linear-gradient(red, currentcolor) 5",
            "none",
            "inherit",
        ],
    ),
    (
        "box-shadow",
        &[
            "1px 2px 3px 1em, inset 0 0 2px blue",
            "0 0 5px",
            "none",
            "inherit",
        ],
    ),
    ("font-size", &["12px", "1.5em"]),
    ("text-decoration", &["underline", "none"]),
    ("visibility", &["hidden", "visible"]),
    ("pointer-events", &["none", "auto", "inherit"]),
    ("cursor", &["pointer", "auto", "inherit", "move"]),
    ("order", &["3", "-2"]),
    ("overflow", &["hidden", "visible"]),
    ("white-space", &["pre-wrap", "normal"]),
    ("margin", &["2px", "auto"]),
    ("vertical-align", &["middle", "top"]),
    ("height", &["5px", "auto", "10vh"]),
    (
        "transform",
        &[
            "rotate(30deg)",
            "translate(50%, 2px)",
            "scale(0)",
            "none",
            "inherit",
            "scale(1)",
        ],
    ),
    ("transform-origin", &["left 2px", "inherit"]),
    ("opacity", &["0.5", "0", "1", "inherit", "30%"]),
];

/// The largest number of nodes in a generated body.
pub(super) const MAX_BODY_NODES: usize = 60;

/// All nodes inside the body.
pub(super) fn body_nodes(dom: &Dom) -> Vec<NodeId> {
    dom.body()
        .map(|body| dom.descendants(body).collect())
        .unwrap_or_default()
}

/// The elements that may get children: the body and the elements in it, except
/// `<br>`.
pub(super) fn containers(dom: &Dom) -> Vec<NodeId> {
    let body = dom.body().into_iter();
    body.chain(body_nodes(dom))
        .filter(|&node| dom.tag(node).is_some_and(|tag| tag != "br"))
        .collect()
}

/// The elements that a change may be made to: the root element, the body, the
/// elements in it, and those that wait in `holder`.
pub(super) fn elements(dom: &Dom, holder: NodeId) -> Vec<NodeId> {
    body_nodes(dom)
        .into_iter()
        .chain(dom.document_element())
        .chain(dom.body())
        .chain(dom.descendants(holder))
        .filter(|&node| dom.tag(node).is_some())
        .collect()
}

/// A random place: a container, and the child to insert before, if any.
pub(super) fn place(random: &mut Random, dom: &Dom) -> (NodeId, Option<NodeId>) {
    let parents = containers(dom);
    let parent = parents[random.below(parents.len())];
    let children: Vec<NodeId> = dom.children(parent).collect();
    let before = (!children.is_empty() && random.below(2) == 0)
        .then(|| children[random.below(children.len())]);
    (parent, before)
}

/// A new element with random classes, attributes and inline style.
pub(super) fn new_element(random: &mut Random, dom: &mut Dom) -> NodeId {
    let element = dom.create_element(random.pick(TAGS)).unwrap();
    for _ in 0..random.below(3) {
        dom.add_class(element, random.pick(CLASSES)).unwrap();
    }
    if random.below(5) == 0 {
        let value = random.pick(&["1", "2"]);
        dom.set_attribute(element, "data-x", value).unwrap();
    }
    if random.below(4) == 0 {
        let (property, values) = STYLES[random.below(STYLES.len())];
        let _ = dom.set_style_property(element, property, random.pick(values));
    }
    element
}

/// A tree with a random body of up to [`MAX_BODY_NODES`] nodes.
pub(super) fn random_dom(random: &mut Random) -> Dom {
    let mut dom = Dom::new();
    let root = dom.root();
    let html = dom.create_element("html").unwrap();
    dom.append_child(root, html).unwrap();
    for tag in ["head", "body"] {
        let element = dom.create_element(tag).unwrap();
        dom.append_child(html, element).unwrap();
    }
    for _ in 0..4 + random.below(24) {
        insert(random, &mut dom);
    }
    dom
}

/// Inserts a new element or text at a random place of the body.
pub(super) fn insert(random: &mut Random, dom: &mut Dom) -> String {
    if body_nodes(dom).len() >= MAX_BODY_NODES {
        return String::from("nothing inserted");
    }
    let (parent, before) = place(random, dom);
    let node = if random.below(3) == 0 {
        dom.create_text(random.pick(TEXTS)).unwrap()
    } else {
        new_element(random, dom)
    };
    let result = dom.insert_before(parent, node, before);
    format!("insert {node:?} into {parent:?}: {result:?}")
}

/// Toggles `class` on `node` and returns what it did.
pub(super) fn toggle_class(dom: &mut Dom, node: NodeId, class: &str) -> String {
    let on = !dom.has_class(node, class);
    dom.toggle_class(node, class, on).unwrap();
    format!("toggle class {class} of {node:?} to {on}")
}

/// Sets an inline style of `node`, which may be invalid, and returns what it
/// did.
pub(super) fn set_style(dom: &mut Dom, node: NodeId, property: &str, value: &str) -> String {
    let result = dom.set_style_property(node, property, value);
    format!("set style {property}: {value} of {node:?}: {result:?}")
}
