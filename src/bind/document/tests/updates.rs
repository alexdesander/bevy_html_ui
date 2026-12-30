//! What an update evaluates, reports and leaves alone.

use super::*;

#[test]
fn an_unchanged_source_costs_one_revision_call_per_name_and_no_evaluation() {
    let mut document = bound(
        "<p id=a>{{p.hp}} {{p.name}}</p><p id=b class=\"{{q.n}}\" data-show=\"q.n\">{{p.hp + q.n}}</p><p>{{1 + 1}}</p>",
    );
    let mut sources = TestSources::with("p", player());
    sources.set("q", Quest { n: 1 });
    apply(&mut document, &sources);
    assert_eq!(document.work().evaluated, 5);
    document.update_styles();
    let work = *document.work();
    sources.revisions.set(0);
    sources.values.set(0);
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(sources.revisions.get(), 2);
    assert_eq!(sources.values.get(), 0);
    assert_eq!(*document.work(), work);
    // A change of `q` evaluates the three bindings that read it alone.
    sources.change::<Quest>("q", |q| q.n = 2);
    apply(&mut document, &sources);
    assert_eq!(document.work().evaluated - work.evaluated, 3);
    assert_eq!(text(&document, "b"), "7");
    // A change that leaves every value as it was writes nothing.
    document.update_styles();
    sources.change::<Player>("p", |p| p.speed = 3.0);
    apply(&mut document, &sources);
    assert!(!document.dom().is_dirty());
}

#[test]
fn a_bound_text_change_restyles_nothing_as_a_rust_text_change() {
    let mut document = bound("<p id=a class=c>HP {{p.hp}}</p><p id=b>x</p>");
    document.set_sheets(vec![sheet("p { color: red } .c + p { color: blue }")]);
    document.set_viewport(Viewport {
        width: 100.0,
        height: 100.0,
        scale: 1.0,
    });
    let mut fonts = TestFonts::ahem();
    let mut sources = TestSources::with("p", player());
    apply(&mut document, &sources);
    document.update(&mut fonts.env());
    let work = *document.work();
    sources.change::<Player>("p", |p| p.hp = 12);
    apply(&mut document, &sources);
    document.update(&mut fonts.env());
    let bound = *document.work() - work;
    assert_eq!(text(&document, "a"), "HP 12");
    let text_node = document.dom().first_child(by_id(&document, "b")).unwrap();
    document.dom_mut().set_text(text_node, "y").unwrap();
    let work = *document.work();
    document.update(&mut fonts.env());
    let rust = *document.work() - work;
    assert_eq!((bound.styled, rust.styled), (0, 0));
    assert_eq!((bound.shaped, rust.shaped), (1, 1));
}

#[test]
fn diagnostics_are_located_and_reported_once_per_binding_and_kind() {
    let body = "<p>x {{ p.hp +\n}}</p><p>{{p.hp}} {{p.hp + * 2}}</p>\n<div data-show=\"p.alive &&\" data-attr-a=\"p.nope\" title=\"{{p.items}}\"></div>\n<i>{{q.n}}</i>";
    let source = source(body);
    let mut document = bound_source(&source);
    let mut sources = TestSources::with("p", player());
    let mut diagnostics = apply(&mut document, &sources);
    diagnostics.sort_by_key(|diagnostic| (diagnostic.location.line, diagnostic.location.column));
    let located = |needle: &str, nth: usize, plus: u32| {
        let Location { line, column } = find(&source, needle, nth);
        Location {
            line,
            column: column + plus,
        }
    };
    let locations: Vec<Location> = diagnostics.iter().map(|d| d.location).collect();
    assert_eq!(
        locations,
        [
            // The second part has a line break before its fault: its `{{`.
            located("{{ p.hp +", 0, 0),
            // `*` is 9 characters after the `{{`.
            located("{{p.hp + *", 0, 9),
            // The end of the expression, 10 characters into the value.
            located("p.alive &&", 0, 10),
            located("p.nope", 0, 0),
            located("{{p.items}}", 0, 0),
            located("{{q.n}}", 0, 0),
        ],
        "{diagnostics:#?}"
    );
    assert!(diagnostics[5].message.contains("`q`"), "{diagnostics:?}");
    // Failures again are not reported again, nor a source still missing.
    sources.change::<Player>("p", |p| p.hp = 6);
    sources.set("z", 0u8);
    assert_eq!(apply(&mut document, &sources), []);
    // After a success, a failure is reported again.
    sources.change::<Player>("p", |p| p.items.clear());
    assert_eq!(apply(&mut document, &sources), []);
    let mut document = bound("<p>{{p.items[0] + p.name}}</p>");
    let mut sources = TestSources::with("p", player());
    assert_eq!(apply(&mut document, &sources), []);
    sources.change::<Player>("p", |p| p.name = "a".repeat(70_000));
    assert_eq!(apply(&mut document, &sources).len(), 1);
    sources.change::<Player>("p", |p| p.name.push('b'));
    assert_eq!(apply(&mut document, &sources), []);
    sources.change::<Player>("p", |p| p.name = "b".into());
    assert_eq!(apply(&mut document, &sources), []);
    sources.change::<Player>("p", |p| p.name = "a".repeat(70_000));
    assert_eq!(apply(&mut document, &sources).len(), 1);
    // A source that comes back and goes again is reported again.
    let mut document = bound("<p>{{q.n}}</p>");
    let mut sources = TestSources::default();
    assert_eq!(apply(&mut document, &sources).len(), 1);
    sources.set("q", Quest { n: 1 });
    assert_eq!(apply(&mut document, &sources), []);
    sources.map.remove("q");
    assert_eq!(apply(&mut document, &sources).len(), 1);
}

#[test]
fn rust_changes_hold_until_the_value_changes_and_moving_or_removing_ends_bindings() {
    let mut document = bound(
        "<p id=a title=\"{{p.hp}}\" data-class-on=\"p.alive\">{{p.hp}}</p><p id=b>{{p.hp}}</p><div id=c><i id=i>{{p.hp}}</i></div>",
    );
    let mut sources = TestSources::with("p", player());
    apply(&mut document, &sources);
    let a = by_id(&document, "a");
    let dom = document.dom_mut();
    dom.set_attribute(a, "title", "rust").unwrap();
    dom.add_class(a, "mine").unwrap();
    let text_node = dom.first_child(a).unwrap();
    dom.set_text(text_node, "{{p.name}}").unwrap();
    // Unchanged values leave the Rust changes.
    sources.change::<Player>("p", |p| p.speed = 9.0);
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(attribute(&document, "a", "title"), Some("rust"));
    assert_eq!(text(&document, "a"), "{{p.name}}");
    sources.change::<Player>("p", |p| {
        p.hp = 7;
        p.alive = false;
    });
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(attribute(&document, "a", "title"), Some("7"));
    // The class attribute is composed again, without the Rust class.
    assert_eq!(attribute(&document, "a", "class"), None);
    assert_eq!(text(&document, "a"), "7");
    // Removing and moving end the bindings, without errors.
    let (b, i) = (by_id(&document, "b"), by_id(&document, "i"));
    let dom = document.dom_mut();
    dom.remove(b);
    let body = dom.body().unwrap();
    let moved = dom.first_child(i).unwrap();
    dom.append_child(body, moved).unwrap();
    sources.change::<Player>("p", |p| p.hp = 8);
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(document.dom().text(moved), Some("7"));
    assert_eq!(text(&document, "a"), "8");
    // A node created in the freed slot is not bound.
    let dom = document.dom_mut();
    let new = dom.create_text("new").unwrap();
    dom.append_child(body, new).unwrap();
    sources.change::<Player>("p", |p| p.hp = 9);
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(document.dom().text(new), Some("new"));
    assert_eq!(text(&document, "a"), "9");
}

#[test]
fn bindings_past_the_limit_are_left_out_with_one_diagnostic() {
    let attributes: String = (0..60)
        .map(|index| format!(" data-class-c{index}=\"p\""))
        .collect();
    let element = format!("<i{attributes}></i>");
    let count = MAX_BINDINGS / 60 + 1;
    let mut document = bound(&element.repeat(count));
    let diagnostics = apply(&mut document, &TestSources::with("p", true));
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(diagnostics[0].message.contains("left out"));
    let dom = document.dom();
    let classes = dom
        .descendants(dom.root())
        .map(|node| dom.classes(node).len())
        .sum::<usize>();
    assert_eq!(classes, MAX_BINDINGS);
    // The translator is not one of the sources.
    let texts: String = (0..MAX_SOURCES)
        .map(|index| format!("<i>{{{{s{index}}}}}</i>"))
        .collect();
    let mut document = bound(&format!("{texts}<p id=p>{{{{t('id')}}}}</p>"));
    document.set_translator(Some(crate::test_support::OneText::new("Kept")));
    assert_eq!(
        apply(&mut document, &TestSources::default()).len(),
        MAX_SOURCES
    );
    assert_eq!(text(&document, "p"), "Kept");
    // Past the source limit, a binding reading a known source is left out too.
    let texts: String = (0..=MAX_SOURCES)
        .map(|index| format!("<i>{{{{s{index}}}}}</i>"))
        .collect();
    let mut document = bound(&format!("{texts}<p id=p>{{{{s0}}}}</p>"));
    let diagnostics = apply(&mut document, &TestSources::default());
    let left_out: Vec<_> = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.message.contains("left out"))
        .collect();
    assert_eq!(left_out.len(), 1, "{diagnostics:?}");
    assert_eq!(text(&document, "p"), "{{s0}}");
}
