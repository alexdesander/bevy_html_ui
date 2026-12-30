//! Tests of the styling pass and of the styles it computes.

use super::*;
use crate::{
    Document, StyleDiagnostic,
    css::{PropertyId, PseudoElement, Stylesheet},
    html,
    test_support::{Random, new_document, sheet},
};

#[test]
fn filtering_ancestors_saves_steps_without_changing_styles() {
    let viewport = Viewport {
        width: 800.0,
        height: 600.0,
        scale: 1.0,
    };
    let sources = SourceLocations::new();
    let mut random = Random::new(73);
    for _ in 0..24 {
        let mut dom = Dom::new();
        let root = dom.create_element("main").unwrap();
        dom.append_child(dom.root(), root).unwrap();
        let mut parents = vec![root];
        for _ in 0..64 {
            let node = dom
                .create_element(random.pick(&["div", "p", "span"]))
                .unwrap();
            dom.set_attribute(node, "class", random.pick(&["a b", "b", "c"]))
                .unwrap();
            dom.set_attribute(node, "id", random.pick(&["x", "y"]))
                .unwrap();
            dom.append_child(parents[random.below(parents.len())], node)
                .unwrap();
            parents.push(node);
        }
        let mut css = String::from(".absent * { color: red }");
        for i in 0..48 {
            for _ in 0..1 + random.below(3) {
                css.push_str(random.pick(&[
                    "div",
                    "p.a",
                    "#x",
                    ".b",
                    ".c",
                    ":is(p, .c)",
                    ":not(#y)",
                ]));
                css.push_str(random.pick(&[" ", " > ", " + ", " ~ "]));
            }
            css.push_str(random.pick(&["*", "p", "span", ".b", "#y"]));
            css.push_str(&format!(" {{ margin-left: {i}px }}"));
        }
        let mut index = RuleIndex::new(&[sheet(&css)]);
        index.activate(&viewport);
        let mut styles = Styles::default();
        let mut filtered = Styler::new(&dom, &index, &|_| None, &viewport, &sources, &styles);
        let mut direct = Styler::new(&dom, &index, &|_| None, &viewport, &sources, &styles);
        direct.ancestors.disabled = true;
        for node in dom.descendants(dom.root()) {
            let style = filtered.style(&styles, node, &mut |_, _, _| {});
            assert_eq!(
                style,
                direct.style(&styles, node, &mut |_, _, _| {}),
                "{css}"
            );
            assert_eq!(filtered.matched, direct.matched);
            styles.insert(node, dom.parent(node), style);
        }
        assert!(!direct.exhausted());
        assert!(filtered.budget.remaining > direct.budget.remaining);
    }
}

#[test]
fn filtered_styles_equal_direct_ones_in_any_order_with_pseudo_and_starting_styles() {
    let viewport = Viewport {
        width: 800.0,
        height: 600.0,
        scale: 1.0,
    };
    let sources = SourceLocations::new();
    let mut random = Random::new(29);
    for _ in 0..16 {
        let mut dom = Dom::new();
        let root = dom.create_element("main").unwrap();
        dom.append_child(dom.root(), root).unwrap();
        let mut nodes = vec![root];
        for _ in 0..48 {
            let tag = random.pick(&["div", "p", "span", "section"]);
            let node = dom.create_element(tag).unwrap();
            let class = random.pick(&["a", "A", "a b", "c", "b c"]);
            dom.set_attribute(node, "class", class).unwrap();
            if random.below(2) == 0 {
                let id = random.pick(&["x", "X", "y"]);
                dom.set_attribute(node, "id", id).unwrap();
            }
            dom.append_child(nodes[random.below(nodes.len())], node)
                .unwrap();
            nodes.push(node);
        }
        let mut css = String::new();
        for i in 0..40 {
            let mut rule = String::new();
            for _ in 0..1 + random.below(3) {
                rule.push_str(random.pick(&[
                    "DIV",
                    "section.c",
                    ".a",
                    ".A",
                    "#x",
                    "#X",
                    ":is(.b .c, #y)",
                    ":not(.a > .b)",
                    "*",
                ]));
                rule.push_str(random.pick(&[" ", " > ", " + ", " ~ "]));
            }
            rule.push_str(random.pick(&["*", "span", ".b", "#y", "p::before", ".a::after"]));
            rule.push_str(&format!(" {{ margin-left: {i}px; content: 'x' }}"));
            if random.below(4) == 0 {
                rule = format!("@starting-style {{ {rule} }}");
            }
            css.push_str(&rule);
        }
        let mut index = RuleIndex::new(&[sheet(&css)]);
        index.activate(&viewport);
        let mut styles = Styles::default();
        let mut first = Styler::new(&dom, &index, &|_| None, &viewport, &sources, &styles);
        first.ancestors.disabled = true;
        for node in dom.descendants(dom.root()) {
            let style = first.style(&styles, node, &mut |_, _, _| {});
            styles.insert(node, dom.parent(node), style);
        }
        // Out of tree order, the filter's path jumps across subtrees and levels.
        for i in (1..nodes.len()).rev() {
            nodes.swap(i, random.below(i + 1));
        }
        let mut filtered = Styler::new(&dom, &index, &|_| None, &viewport, &sources, &styles);
        let mut direct = Styler::new(&dom, &index, &|_| None, &viewport, &sources, &styles);
        direct.ancestors.disabled = true;
        for &node in &nodes {
            let report = &mut |_, _, _| {};
            assert_eq!(
                filtered.style(&styles, node, report),
                direct.style(&styles, node, report),
                "{css}"
            );
            for pseudo in [PseudoElement::Before, PseudoElement::After] {
                assert_eq!(
                    filtered.pseudo_style(&styles, node, pseudo, report),
                    direct.pseudo_style(&styles, node, pseudo, report),
                    "{css}"
                );
            }
            assert_eq!(
                filtered.starting_style(&styles, node.into(), report),
                direct.starting_style(&styles, node.into(), report),
                "{css}"
            );
        }
        assert!(!direct.exhausted());
        assert!(filtered.budget.remaining > direct.budget.remaining);
    }
}

#[test]
fn important_declarations_reverse_the_origins() {
    let user_agent = Stylesheet::parse(
        "p { color: rgb(1, 0, 0) !important; padding-left: 1px; margin-left: 1px !important }",
        Location::START,
    )
    .0;
    let entries = [sheet(
        "#a { color: rgb(2, 0, 0) !important; padding-left: 2px } p { margin-left: 2px }",
    )];
    let mut index = RuleIndex::with_user_agent(&user_agent, &entries);
    let viewport = Viewport {
        width: 100.0,
        height: 100.0,
        scale: 1.0,
    };
    index.activate(&viewport);
    let dom = html::parse("<!DOCTYPE html><html><head></head><body><p id=\"a\"></p></body></html>")
        .unwrap()
        .dom;
    let mut styles = Styles::default();
    let sources = SourceLocations::new();
    let mut styler = Styler::new(&dom, &index, &|_| None, &viewport, &sources, &styles);
    for node in dom.descendants(dom.root()) {
        if dom.tag(node).is_some() {
            let style = styler.style(&styles, node, &mut |_, _, _| {});
            styles.insert(node, dom.parent(node), style);
        }
    }
    assert_eq!(styler.styled, 4);
    let p = dom.element_by_id("a").unwrap();
    let style = styles.get(p, None).unwrap();
    let get = |name| style.get(&PropertyId::from_name(name).unwrap()).to_css();
    assert_eq!(get("color"), "rgb(1, 0, 0)");
    assert_eq!(get("padding-left"), "2px");
    assert_eq!(get("margin-left"), "1px");
}

#[test]
fn lists_of_background_layers_take_steps_by_their_size_until_there_are_none_left() {
    let stops = vec!["red 1em"; 256].join(", ");
    let layers = vec![format!("linear-gradient({stops})"); 64].join(", ");
    let css = format!("p {{ background-image: {layers}; color: rgb(1, 2, 3) }}");
    let (document, diagnostics) = styled(&css, &"<p></p>".repeat(100));
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    let body = document.dom().body().unwrap();
    let styled = document
        .dom()
        .children(body)
        .filter(|&p| document.style(p).unwrap().rare.background_image.len() == 64)
        .count();
    // Every one of them holds a list of its own, as `em` is resolved.
    let bytes = styled * 64 * 256 * size_of::<crate::css::values::ColorStop>();
    assert!(styled > 10 && bytes <= MAX_STYLE_STEPS, "{styled}");
    let last = document.dom().children(body).last().unwrap();
    let style = document.style(last).unwrap();
    assert_eq!(style.get(&PropertyId::BackgroundImage).to_css(), "none");
}

#[test]
fn a_list_of_more_shadows_than_the_limit_is_left_out_with_one_diagnostic() {
    use crate::{css::parse_declarations, limits::MAX_SHADOWS};
    let of = |count: usize| format!("box-shadow: {}", vec!["1px 1px"; count].join(", "));
    let (block, diagnostics) = parse_declarations(&of(MAX_SHADOWS), Location::START);
    assert_eq!((block.declarations.len(), diagnostics), (1, Vec::new()));
    let (block, diagnostics) = parse_declarations(&of(MAX_SHADOWS + 1), Location::START);
    assert_eq!((block.declarations.len(), diagnostics.len()), (0, 1));
}

/// A styled document whose body holds `body`, with the sheet `css`, and
/// the diagnostics of styling it.
fn styled(css: &str, body: &str) -> (Document, Vec<StyleDiagnostic>) {
    let viewport = Viewport {
        width: 0.0,
        height: 0.0,
        scale: 1.0,
    };
    let mut document = new_document(css, body, viewport);
    let diagnostics = document.update_styles();
    (document, diagnostics)
}

#[test]
fn elements_without_rare_properties_share_one_set_and_others_have_their_own() {
    let (document, _) = styled(
        "#restated { background: rgb(1, 2, 3) none; background-size: initial; \
         background-repeat: repeat; background-clip: unset } \
         #unresolved { background-image: var(--none) } \
         #set, #same { background: linear-gradient(red 1em, blue) 1em 2px / 3em } \
         #inner { background: inherit } #other { background: inherit; background-size: 1px }",
        "<p id=\"plain\"></p><p id=\"restated\"></p><p id=\"unresolved\"></p>\
         <div id=\"set\"><b id=\"below\"></b><b id=\"inner\"></b><b id=\"other\"></b></div>\
         <p id=\"same\"></p>",
    );
    let style = |id: &str| {
        let node = document.dom().element_by_id(id).unwrap();
        document.style(node).unwrap()
    };
    let shared = |a: &str, b: &str| std::ptr::eq(&*style(a).rare, &*style(b).rare);
    for initial in ["restated", "unresolved", "below"] {
        assert!(shared("plain", initial), "{initial}");
    }
    for other in ["inner", "same"] {
        assert_eq!(style("set").rare, style(other).rare, "{other}");
    }
    for (a, b) in [("set", "plain"), ("set", "other"), ("inner", "other")] {
        assert_ne!(style(a).rare, style(b).rare, "{a} {b}");
    }
    // Setting one on `#other` left the ones it inherited as they were.
    let size = |id: &str| style(id).get(&PropertyId::BackgroundSize).to_css();
    assert_eq!(size("other"), "1px auto");
    assert_eq!(size("inner"), "48px auto");
    assert_eq!(size("set"), "48px auto");
}

#[test]
fn transitions_and_animations_are_computed_from_their_lists_repeated() {
    use crate::css::motion::{Easing, Iterations, TransitionProperty};
    let (document, diagnostics) = styled(
        "#t { transition: opacity 1s, color 2s linear, width; transition-delay: 1s, 2s } \
         #a { animation: spin 3s infinite, none, fade 1s; animation-duration: 4s } \
         #inherits { transition-property: inherit; transition-duration: 5s } \
         #none { transition-property: none; animation: --v 1s }",
        "<p id=\"plain\"></p><div id=\"t\"><p id=\"inherits\"></p></div><p id=\"a\"></p>\
         <p id=\"none\"></p>",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let style = |id: &str| {
        let node = document.dom().element_by_id(id).unwrap();
        document.style(node).unwrap()
    };
    let plain = &style("plain").rare;
    assert_eq!(plain.transitions.len(), 1);
    assert_eq!(plain.transitions[0].property, TransitionProperty::All);
    assert_eq!(plain.transitions[0].duration, 0.0);
    assert_eq!(plain.animations.len(), 1);
    assert_eq!(plain.animations[0].name, None);
    let t = &style("t").rare;
    let durations: Vec<f32> = t.transitions.iter().map(|spec| spec.duration).collect();
    let delays: Vec<f32> = t.transitions.iter().map(|spec| spec.delay).collect();
    assert_eq!(durations, [1.0, 2.0, 0.0]);
    assert_eq!(delays, [1.0, 2.0, 1.0]);
    assert_eq!(t.transitions[1].easing, Easing::Linear);
    assert_eq!(
        t.transitions[2].property,
        TransitionProperty::Longhand(PropertyId::Width)
    );
    let a = &style("a").rare;
    let names: Vec<Option<&str>> = a
        .animations
        .iter()
        .map(|spec| spec.name.as_deref())
        .collect();
    assert_eq!(names, [Some("spin"), None, Some("fade")]);
    assert!(a.animations.iter().all(|spec| spec.duration == 4.0));
    assert_eq!(a.animations[0].iterations, Iterations::Infinite);
    assert_eq!(a.animations[2].iterations, Iterations::Count(1.0));
    let inherits = &style("inherits").rare;
    assert_eq!(inherits.transitions.len(), 3);
    assert!(inherits.transitions.iter().all(|spec| spec.duration == 5.0));
    let none = &style("none").rare;
    assert!(none.transitions.is_empty());
    assert_eq!(none.animations[0].name.as_deref(), Some("--v"));
    assert_eq!(
        style("plain").rare.scroll_behavior,
        crate::css::motion::ScrollBehavior::Auto
    );
}

#[test]
fn keyframes_rules_past_the_document_limit_are_reported_once() {
    use crate::limits::MAX_KEYFRAMES_RULES;
    let css: String = (0..MAX_KEYFRAMES_RULES + 5)
        .map(|number| format!("@keyframes k{number} {{ }}\n"))
        .collect();
    let (mut document, diagnostics) = styled(&css, "<p></p>");
    let messages: Vec<&str> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.diagnostic.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [format!(
            "a document takes at most {MAX_KEYFRAMES_RULES} `@keyframes` rules: the rest is left out"
        )]
    );
    assert_eq!(
        diagnostics[0].diagnostic.location.line,
        MAX_KEYFRAMES_RULES as u32 + 1
    );
    let p = document
        .dom()
        .children(document.dom().body().unwrap())
        .next()
        .unwrap();
    document.dom_mut().set_attribute(p, "class", "x").unwrap();
    assert!(document.update_styles().is_empty());
}

#[test]
fn lists_of_layers_or_colors_past_their_limit_in_a_variable_are_unset_with_one_diagnostic() {
    use crate::limits::{MAX_BACKGROUND_LAYERS, MAX_COLOR_STOPS};
    let layers = |count: usize| vec!["none"; count].join(", ");
    let stops = |count: usize| format!("linear-gradient({})", vec!["red"; count].join(", "));
    for (value, fits) in [
        (layers(MAX_BACKGROUND_LAYERS), true),
        (layers(MAX_BACKGROUND_LAYERS + 1), false),
        (stops(MAX_COLOR_STOPS), true),
        (stops(MAX_COLOR_STOPS + 1), false),
    ] {
        for name in ["background-image", "background"] {
            let css = format!("body {{ --v: {value} }} p {{ {name}: var(--v) }}");
            let (mut document, diagnostics) = styled(&css, &"<p></p>".repeat(50));
            assert_eq!(
                diagnostics.len(),
                usize::from(!fits),
                "{name}: {diagnostics:?}"
            );
            for diagnostic in &diagnostics {
                let message = &diagnostic.diagnostic.message;
                assert!(message.contains("invalid after `var()`"), "{message}");
            }
            let dom = document.dom();
            let p = dom.children(dom.body().unwrap()).last().unwrap();
            let image = document.style(p).unwrap().get(&PropertyId::BackgroundImage);
            assert_eq!(image.to_css() != "none", fits, "{name}");
            // Once, not with every element styled later.
            document.dom_mut().set_attribute(p, "class", "x").unwrap();
            document
                .dom_mut()
                .set_style_property(p, "color", "red")
                .unwrap();
            assert!(document.update_styles().is_empty());
        }
    }
}
