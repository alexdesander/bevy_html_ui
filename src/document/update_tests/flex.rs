//! Flex containers, whose items can be laid out alone.

use super::{
    random_dom::{body_nodes, toggle_class},
    random_run::Log,
    *,
};

/// What the incremental layout of flex items depends on: rows and columns,
/// wrapping, nesting, percentages, minimum and maximum sizes, absolute children
/// and scroll containers.
const FLEX: &str = "
body { margin: 0; font: 10px/1.2 Ahem }
.row { display: flex } .col { display: flex; flex-direction: column }
.wrap { flex-wrap: wrap } .gap { gap: 3px 2px }
.base { align-items: baseline } .mid { align-items: center; justify-content: space-between }
.end { align-items: flex-end; justify-content: flex-end }
.grow { flex: 1 } .fix { flex: 0 1 40px } .part { flex-basis: 30% } .rigid { flex: none }
.half { width: 50% } .tall { height: 24px } .third { height: 33% }
.minw { min-width: 25px } .maxw { max-width: 60px } .minh { min-height: 15px } .maxh { max-height: 14px }
.abs { position: absolute; right: 2px; top: 3px } .rel { position: relative; left: 5% }
.scr { overflow: auto; height: 30px; max-width: 120px } .clip { overflow: hidden }
.pad { padding: 2px 3px; border: 1px solid rgb(200, 0, 0); margin: 1px 2px }
.right { text-align: right } .center { text-align: center }
.o1 { order: 1 } .o2 { order: -1 } .ib { display: inline-block }
.nw { white-space: nowrap } .pre { white-space: pre } .bg { background: rgb(1, 2, 3) }
.big { font-size: 15px } .self { align-self: flex-start } .ml { margin-left: auto }
";

const FLEX_CONTAINERS: &[&str] = &["row", "row", "col", "wrap", "gap", "base", "mid", "end"];
const FLEX_ITEMS: &[&str] = &[
    "grow", "grow", "fix", "part", "rigid", "half", "tall", "third", "minw", "maxw", "minh",
    "maxh", "abs", "rel", "scr", "clip", "pad", "right", "center", "o1", "o2", "ib", "nw", "pre",
    "bg", "big", "self", "ml",
];

/// Labels and counters. Some have the same length, so their size on one line in
/// Ahem stays. Others change it or wrap.
const FLEX_TEXTS: &[&str] = &[
    "12",
    "34",
    "99",
    "12",
    "1",
    "7",
    "12345",
    "12 34 56 78",
    "a longer label that wraps",
    "",
    " ",
];

const FLEX_STYLES: &[(&str, &[&str])] = &[
    ("width", &["10px", "37px", "50%", "130%", "auto", "0"]),
    ("height", &["8px", "20px", "50%", "auto"]),
    ("min-width", &["0", "30px", "40%"]),
    ("max-width", &["none", "20px", "80%"]),
    ("min-height", &["0", "12px"]),
    ("max-height", &["none", "6px"]),
    ("flex-basis", &["auto", "25px", "10%"]),
    ("flex-grow", &["0", "1", "2"]),
    ("margin-left", &["0", "3px", "auto"]),
    ("padding-top", &["0", "2px", "5%"]),
    ("font-size", &["10px", "12px"]),
    ("background-color", &["red", "rgb(0, 9, 0)"]),
];

/// Appends one to four random children to `out`.
///
/// They are leaves: empty blocks, and elements with a text. Up to a `depth` of
/// 3, they are also flex containers and blocks with children of their own.
fn flex_children(random: &mut Random, depth: usize, out: &mut String) {
    for _ in 0..1 + random.below(4) {
        let mut classes: Vec<&str> = (0..random.below(3))
            .map(|_| random.pick(FLEX_ITEMS))
            .collect();
        let kind = random.below(if depth >= 3 { 3 } else { 5 });
        if kind == 3 {
            classes.push(random.pick(&["row", "col"]));
            classes.extend((0..random.below(3)).map(|_| random.pick(FLEX_CONTAINERS)));
        }
        let mut style = String::new();
        if random.below(3) == 0 {
            let (property, values) = FLEX_STYLES[random.below(FLEX_STYLES.len())];
            style = format!(" style='{property}: {}'", random.pick(values));
        }
        let class = classes.join(" ");
        match kind {
            0 => out.push_str(&format!("<div class='{class}'{style}></div>")),
            1 | 2 => {
                let tag = random.pick(&["span", "div", "i", "p"]);
                let text = random.pick(FLEX_TEXTS);
                out.push_str(&format!("<{tag} class='{class}'{style}>{text}</{tag}>"));
            }
            _ => {
                out.push_str(&format!("<div class='{class}'{style}>"));
                flex_children(random, depth + 1, out);
                out.push_str("</div>");
            }
        }
    }
}

/// Runs `steps` updates on the random flex document `seed`, after one to three
/// changes each, and compares the document with a new one after each update.
///
/// Most changes are to the texts, inline sizes and classes of its leaves. Some
/// are to the viewport or a scroll offset, or add or remove a leaf.
fn flex_sequence(seed: u64, steps: usize) -> Result<(), String> {
    let mut random = Random::new(seed);
    let mut fonts = TestFonts::ahem();
    let sheets = vec![sheet(FLEX)];
    let mut body = String::new();
    for _ in 0..1 + random.below(3) {
        let classes = ["row", random.pick(FLEX_CONTAINERS), random.pick(FLEX_ITEMS)];
        body.push_str(&format!("<div class='{}'>", classes.join(" ")));
        flex_children(&mut random, 1, &mut body);
        body.push_str("</div>");
    }
    let source = format!("<!DOCTYPE html><html><head></head><body>{body}</body></html>");
    let mut document = Document::new(html::parse(&source).unwrap().dom);
    document.set_sheets(sheets.clone());
    document.set_viewport(VIEWPORTS[random.below(VIEWPORTS.len())]);
    document.update(&mut fonts.env());
    let mut log = Log::new(seed);
    log.add(body);
    for _ in 0..steps {
        for _ in 0..1 + random.below(3) {
            let change = change_flex(&mut random, &mut document, &mut fonts);
            log.add(change.unwrap_or_else(|| String::from("nothing to change")));
        }
        checked_update(&mut document, &mut fonts)
            .and_then(|()| compare(&document, &sheets, &mut fonts))
            .map_err(|error| log.failure(error))?;
    }
    Ok(())
}

/// Makes one random change to a flex document, or runs a part of an update.
/// Returns what it did, or `None` if there was nothing to change.
fn change_flex(
    random: &mut Random,
    document: &mut Document,
    fonts: &mut TestFonts,
) -> Option<String> {
    let nodes = body_nodes(document.dom());
    let pick = |random: &mut Random, dom: &Dom, text: bool| {
        let found: Vec<NodeId> = nodes
            .iter()
            .copied()
            .filter(|&node| dom.text(node).is_some() == text)
            .collect();
        found.get(random.below(found.len())).copied()
    };
    match random.below(20) {
        0..=7 => {
            let node = pick(random, document.dom(), true)?;
            let content = random.pick(FLEX_TEXTS);
            document.dom_mut().set_text(node, content).unwrap();
            Some(format!("set text of {node:?} to {content:?}"))
        }
        8..=12 => {
            let node = pick(random, document.dom(), false)?;
            let (property, values) = FLEX_STYLES[random.below(FLEX_STYLES.len())];
            let value = random.pick(values);
            let dom = document.dom_mut();
            if random.below(5) == 0 {
                dom.remove_style_property(node, property).unwrap();
                return Some(format!("remove style {property} of {node:?}"));
            }
            dom.set_style_property(node, property, value).unwrap();
            Some(format!("set style {property}: {value} of {node:?}"))
        }
        13 | 14 => {
            let node = pick(random, document.dom(), false)?;
            let set = if random.below(3) == 0 {
                FLEX_CONTAINERS
            } else {
                FLEX_ITEMS
            };
            let class = random.pick(set);
            Some(toggle_class(document.dom_mut(), node, class))
        }
        15 => {
            let viewport = VIEWPORTS[random.below(VIEWPORTS.len())];
            document.set_viewport(viewport);
            Some(format!("viewport {viewport:?}"))
        }
        16 => {
            let scrollers: Vec<NodeId> = nodes
                .iter()
                .copied()
                .filter(|&node| document.scroll_range(node).is_some())
                .collect();
            let &node = scrollers.get(random.below(scrollers.len()))?;
            let y = [0.0, 4.0, 50.0][random.below(3)];
            document.scroll_to(node, 0.0, y);
            Some(format!("scroll {node:?} to {y}"))
        }
        17 => {
            let node = pick(random, document.dom(), false)?;
            let dom = document.dom_mut();
            if random.below(2) == 0 {
                dom.remove(node);
                return Some(format!("remove {node:?}"));
            }
            let leaf = dom.create_element("div").unwrap();
            dom.add_class(leaf, random.pick(FLEX_ITEMS)).unwrap();
            let result = dom.insert_before(node, leaf, None);
            Some(format!("append {leaf:?} to {node:?}: {result:?}"))
        }
        18 => {
            document.update_styles();
            Some(String::from("update styles"))
        }
        _ => {
            document.update_layout(&mut fonts.env());
            Some(String::from("update layout"))
        }
    }
}

#[test]
fn every_update_of_random_flex_documents_equals_a_fresh_build() {
    let threads = std::thread::available_parallelism().map_or(1, |count| count.get().min(8)) as u64;
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|thread| {
                scope.spawn(move || {
                    (0..400)
                        .filter(|seed| seed % threads == thread)
                        .try_for_each(|seed| flex_sequence(seed, 10))
                })
            })
            .collect();
        for worker in workers {
            if let Err(error) = worker.join().unwrap() {
                panic!("{error}");
            }
        }
    });
}

#[test]
fn short_labels_cycling_through_values_in_roots_of_other_widths_and_white_space_equal_fresh_builds()
{
    // A label can take over the shaped text and lines that another one had for
    // the same text and style.
    let css = "body { margin: 0; font: 10px Ahem } .row { display: flex } \
               #a { width: 100px; text-align: right } #b { width: 35px; text-align: center } \
               #c { width: 20px } #d { white-space: nowrap; width: 20px } #e { flex: 1; letter-spacing: 2px } \
               #f { position: absolute; left: 0; top: 40px; width: 25px } #g { font-size: 15px; width: 50px } \
               #h { width: 50px; text-decoration: underline; color: red } #i { display: inline-block; width: 30px } #j { white-space: pre; width: 60px } \
               #k { white-space: pre-wrap; width: 25px } #l { white-space: pre-line; text-align: center; width: 70px }";
    let ids = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"];
    let body: String = ids
        .iter()
        .map(|id| format!("<div class=row><span id={id}>12</span><b>x</b></div>"))
        .collect();
    let (mut document, mut fonts, sheets) = updated(css, &body);
    let texts: Vec<NodeId> = ids
        .iter()
        .map(|id| {
            let node = document.dom().element_by_id(id).unwrap();
            document.dom().first_child(node).unwrap()
        })
        .collect();
    let values = [
        "12", "34", "12 34", "1", "12345 6", "", "12", "ab cd ef", "a\tb", "x\n y", "  12  ",
        "a  b", "\t1",
    ];
    let mut random = Random::new(7);
    for step in 0..400 {
        for _ in 0..1 + random.below(3) {
            let text = texts[random.below(texts.len())];
            document
                .dom_mut()
                .set_text(text, random.pick(&values))
                .unwrap();
        }
        checked_update(&mut document, &mut fonts).unwrap();
        compare(&document, &sheets, &mut fonts)
            .unwrap_or_else(|error| panic!("step {step}: {error}"));
    }
}

#[test]
fn a_leaf_that_changes_its_flex_items_measure_but_not_its_layout_lays_out_the_row_again() {
    // Given the same space as in its last layout, the item keeps its size. But
    // the row had sized it from its content, which changed.
    let css = "body { margin: 0; font: 10px Ahem } .row { display: flex; height: 20px } \
               .item { min-width: 0 } #leaf { height: 5px; width: 30px; background: red } \
               b { background: blue }";
    let body = "<div class=row><div class=item><div id=leaf></div></div><b>x</b></div>";
    let (mut document, mut fonts, sheets) = updated(css, body);
    let leaf = document.dom().element_by_id("leaf").unwrap();
    for width in ["10px", "30px", "50%", "3px", "40px"] {
        document
            .dom_mut()
            .set_style_property(leaf, "width", width)
            .unwrap();
        checked_update(&mut document, &mut fonts)
            .and_then(|()| compare(&document, &sheets, &mut fonts))
            .unwrap_or_else(|error| panic!("at {width}: {error}"));
    }
}
