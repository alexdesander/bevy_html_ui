//! Random changes of classes, styles, sizes and texts. Most of them must paint
//! only what changed.

use super::{random_dom::*, random_run::RandomRun, *};

/// Classes that change how boxes look, how big they are and where they are. A
/// few also stack, clip or fade.
const STYLE_CHANGES: &str = "
.p1 { color: rgb(0, 90, 200) } .p2 { background-color: rgb(40, 40, 40) }
.p3 { border: 2px solid rgb(9, 99, 9) } .p4 { box-shadow: 1px 1px 2px red, inset 0 0 1px blue }
.p5 { border-radius: 4px; background: linear-gradient(red, blue) } .p6 { width: 30px }
.p7 { padding: 3px 1px } .p8 { margin: 2px 4px } .p9 { height: 12px } .p10 { opacity: 0.5 }
.p11 { position: relative; z-index: 1 } .p12 { overflow: hidden } .p13 { border-color: lime }
";
const STYLE_CLASSES: &[&str] = &[
    "p1", "p2", "p3", "p4", "p5", "p6", "p7", "p8", "p9", "p1", "p2", "p3", "p13", "p10", "p11",
    "p12",
];

/// Inline styles that change how boxes look and where they are. The last ones
/// also stack, clip, fade, hide or transform.
const STYLE_PROPERTIES: &[(&str, &[&str])] = &[
    ("color", &["red", "rgb(1, 2, 3)", "inherit"]),
    ("background-color", &["rgb(1, 1, 1)", "transparent", "lime"]),
    ("border-color", &["blue", "currentcolor"]),
    ("border", &["1px solid red", "3px solid", "none"]),
    ("border-radius", &["3px", "50%", "0"]),
    ("box-shadow", &["1px 2px 3px", "none"]),
    ("margin", &["2px", "0", "1px 5px"]),
    ("padding", &["1px", "0", "4px 2px"]),
    ("width", &["10px", "50%", "auto"]),
    ("height", &["5px", "auto", "20px"]),
    ("opacity", &["0.5", "1"]),
    ("z-index", &["1", "auto"]),
    ("position", &["relative", "static"]),
    ("overflow", &["hidden", "visible"]),
    ("visibility", &["hidden", "visible"]),
    ("transform", &["translate(2px, 1px)", "none"]),
];

/// What changes between two updates of [`style_updates`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ChangeKind {
    Class,
    Style,
    Size,
    Text,
}

/// Runs `steps` updates on the random document `seed`, and calls `check` after
/// each of them.
///
/// Each update follows one to three changes of one kind, and is checked as
/// [`checked_update`] does. Returns how many updates of each kind painted only
/// what changed, in the order of [`ChangeKind`].
pub(crate) fn style_updates(
    seed: u64,
    steps: usize,
    mut check: impl FnMut(&Document, ChangeKind) -> Result<(), String>,
) -> Result<[usize; 4], String> {
    let mut run = RandomRun::new(seed, Random::new(seed), Some(sheet(STYLE_CHANGES)));
    let kinds = [
        ChangeKind::Class,
        ChangeKind::Style,
        ChangeKind::Size,
        ChangeKind::Text,
    ];
    let mut patched = [0; 4];
    for _ in 0..steps {
        let kind = kinds[run.random.below(kinds.len())];
        for _ in 0..1 + run.random.below(3) {
            let dom = run.document.dom_mut();
            let Some(change) = change_of_kind(kind, &mut run.random, dom) else {
                break;
            };
            run.log.add(change);
        }
        let revision = run.document.display_list().revision;
        run.checked_update()?;
        check(&run.document, kind).map_err(|error| run.log.failure(error))?;
        let change = run.document.display_list().change.as_ref();
        if change.is_some_and(|change| change.from == revision) {
            patched[kind as usize] += 1;
        }
    }
    Ok(patched)
}

/// Makes one random change of `kind` to an element or text of the page, and
/// returns what it did. `None` if there is nothing to change.
fn change_of_kind(kind: ChangeKind, random: &mut Random, dom: &mut Dom) -> Option<String> {
    let wants_text = kind == ChangeKind::Text;
    let page = dom.document_element().into_iter().chain(dom.body());
    let nodes: Vec<NodeId> = page
        .chain(body_nodes(dom))
        .filter(|&node| {
            if wants_text {
                dom.text(node).is_some()
            } else {
                dom.tag(node).is_some()
            }
        })
        .collect();
    let &node = nodes.get(random.below(nodes.len()))?;
    Some(match kind {
        ChangeKind::Class => toggle_class(dom, node, random.pick(STYLE_CLASSES)),
        ChangeKind::Style if random.below(5) == 0 => {
            let (property, _) = STYLE_PROPERTIES[random.below(STYLE_PROPERTIES.len())];
            dom.remove_style_property(node, property).unwrap();
            format!("remove style {property} of {node:?}")
        }
        ChangeKind::Style => {
            let (property, values) = STYLE_PROPERTIES[random.below(STYLE_PROPERTIES.len())];
            let value = random.pick(values);
            dom.set_style_property(node, property, value).unwrap();
            format!("set style {property}: {value} of {node:?}")
        }
        ChangeKind::Size => {
            let property = random.pick(&["width", "height"]);
            let value = format!("{}px", random.below(60));
            dom.set_style_property(node, property, &value).unwrap();
            format!("set style {property}: {value} of {node:?}")
        }
        ChangeKind::Text => {
            let content = random.pick(TEXTS);
            dom.set_text(node, content).unwrap();
            format!("set text of {node:?} to {content:?}")
        }
    })
}

#[test]
fn every_update_of_random_class_style_size_and_text_changes_paints_what_a_whole_build_paints() {
    let mut patched = [0; 4];
    for seed in 0..400 {
        let counts =
            style_updates(seed, 10, |_, _| Ok(())).unwrap_or_else(|error| panic!("{error}"));
        for (total, count) in patched.iter_mut().zip(counts) {
            *total += count;
        }
    }
    println!("updates painted by patching, by kind: {patched:?}");
    let least = [("class", 300), ("style", 250), ("size", 450), ("text", 200)];
    for ((kind, least), count) in least.into_iter().zip(patched) {
        assert!(
            count >= least,
            "only {count} {kind} updates were painted by patching"
        );
    }
}
