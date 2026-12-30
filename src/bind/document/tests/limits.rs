//! The limits on copies, nodes and loop entries.

use super::*;

#[test]
fn copies_past_the_loop_limit_are_left_out_with_one_diagnostic() {
    let mut document = bound("<ul id=l><li data-for=\"x : p.items\">{{x}}</li></ul>");
    let mut sources = TestSources::with(
        "p",
        Player {
            items: vec!["x".into(); MAX_LOOP_COPIES + 3],
            ..player()
        },
    );
    let diagnostics = apply(&mut document, &sources);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(
        diagnostics[0]
            .message
            .contains(&MAX_LOOP_COPIES.to_string())
    );
    let count = |document: &Document| document.dom().children(by_id(document, "l")).count();
    assert_eq!(count(&document), MAX_LOOP_COPIES);
    sources.change::<Player>("p", |p| p.hp = 1);
    assert_eq!(apply(&mut document, &sources), []);
    sources.change::<Player>("p", |p| p.items.truncate(2));
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(count(&document), 2);
}

#[test]
fn copies_past_the_node_limit_are_left_out_with_one_diagnostic() {
    let mut document = bound(
        "<div id=d><p data-for=\"bag : p.bags\"><b data-for=\"it : bag.items\">{{it}}</b></p></div>",
    );
    let bag = Bag {
        name: String::new(),
        open: true,
        items: vec!["i".into(); MAX_LOOP_COPIES],
    };
    let mut sources = TestSources::with(
        "p",
        Player {
            bags: vec![bag; 20],
            ..player()
        },
    );
    let diagnostics = apply(&mut document, &sources);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    let dom = document.dom();
    let generated = dom.descendants(by_id(&document, "d")).count();
    assert!(
        generated > MAX_NODES / 2 && generated < MAX_NODES,
        "{generated}"
    );
    sources.change::<Player>("p", |p| p.hp = 1);
    assert_eq!(apply(&mut document, &sources), []);
    sources.change::<Player>("p", |p| p.bags.truncate(1));
    assert_eq!(apply(&mut document, &sources), []);
    let count = document.dom().descendants(by_id(&document, "d")).count();
    assert_eq!(count, 1 + 2 * MAX_LOOP_COPIES);
}

#[test]
fn nested_loops_whose_copies_data_if_filters_out_stay_within_the_node_limit_of_entries() {
    #[derive(Reflect)]
    struct Numbers {
        list: Vec<u32>,
    }
    // 512 * 512 entries make no node, yet each is kept and evaluated: with
    // 4,096 entries per loop, two levels hold 16.7 million and three 6.9e10.
    let mut document = bound(
        "<div data-for=\"a : n.list\"><p data-for=\"b : n.list\" data-if=\"false\"></p></div>",
    );
    let sources = TestSources::with(
        "n",
        Numbers {
            list: (0..512).collect(),
        },
    );
    let diagnostics = apply(&mut document, &sources);
    let evaluated = document.work().evaluated;
    assert!(
        evaluated <= MAX_NODES as u64,
        "{evaluated} loop entries evaluated, {diagnostics:?}"
    );
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
}

#[test]
fn loops_get_their_entries_back_as_earlier_loops_shrink_as_fresh_builds_do() {
    #[derive(Reflect)]
    struct Numbers {
        list: Vec<u32>,
    }
    let numbers = |length: u32| Numbers {
        list: (0..length).collect(),
    };
    let body = "<div data-for=\"x : a.list\"><p data-for=\"y : b.list\" data-if=\"y == 0\">{{x}}</p></div>\
        <ul id=c><li data-for=\"z : c.list\">{{z}}</li></ul>";
    let mut document = bound(body);
    let mut sources = TestSources::default();
    let mut last = [u32::MAX; 3];
    // The lengths of `a`, `b` and `c`: the entries are a + a * b + c.
    for (step, lengths) in [
        [100, 650, 4_000],
        [100, 300, 4_000],
        [220, 300, 4_000],
        [0, 300, 4_000],
        [300, 300, 1_000],
        [10, 10, 1_000],
    ]
    .into_iter()
    .enumerate()
    {
        for ((name, length), last) in ["a", "b", "c"].into_iter().zip(lengths).zip(&mut last) {
            if length != *last {
                sources.set(name, numbers(length));
                *last = length;
            }
        }
        let diagnostics = apply(&mut document, &sources);
        let [a, b, c] = lengths.map(|length| length as usize);
        let over = a + a * b + c > MAX_LOOP_ENTRIES;
        assert!(
            diagnostics.len() <= 1
                && diagnostics
                    .iter()
                    .all(|diagnostic| diagnostic.message.contains(&MAX_LOOP_ENTRIES.to_string())),
            "step {step}: {diagnostics:?}"
        );
        let mut fresh = bound(body);
        let fresh_diagnostics = apply(&mut fresh, &sources);
        assert_eq!(fresh_diagnostics.len(), usize::from(over), "step {step}");
        assert!(
            dump::tree(document.dom()) == dump::tree(fresh.dom()),
            "step {step}: the update differs from a fresh build"
        );
        let copies = document.dom().children(by_id(&document, "c")).count();
        let room = MAX_LOOP_ENTRIES.saturating_sub(a + a * b);
        assert_eq!(copies, c.min(room), "step {step}");
    }
}

#[test]
fn entries_the_document_limit_newly_leaves_out_are_reported_after_a_loop_passed_its_own_limit() {
    #[derive(Reflect)]
    struct Numbers {
        list: Vec<u32>,
    }
    let numbers = |length: u32| Numbers {
        list: (0..length).collect(),
    };
    let filtered = "<i data-for=\"x : a.list\" data-if=\"false\"></i>".repeat(16);
    let body = format!("{filtered}<ul id=c><li data-for=\"z : c.list\">{{{{z}}}}</li></ul>");
    let mut document = bound(&body);
    let mut sources = TestSources::with("a", numbers(0));
    let length = MAX_LOOP_COPIES as u32 + 10;
    sources.set("c", numbers(length));
    let diagnostics = apply(&mut document, &sources);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(
        diagnostics[0]
            .message
            .contains(&MAX_LOOP_COPIES.to_string())
    );
    // 16 * 4,000 filtered entries leave room for 1,536 of the 4,096 copies.
    sources.set("a", numbers(4_000));
    let diagnostics = apply(&mut document, &sources);
    assert_eq!(
        diagnostics.len(),
        1,
        "entries newly left out, {diagnostics:?}"
    );
    assert!(
        diagnostics[0]
            .message
            .contains(&MAX_LOOP_ENTRIES.to_string())
    );
    let copies = document.dom().children(by_id(&document, "c")).count();
    assert_eq!(copies, MAX_LOOP_ENTRIES - 16 * 4_000);
}

#[test]
fn entries_left_out_at_the_document_limit_are_reported_once_while_they_stay_left_out() {
    #[derive(Reflect)]
    struct Numbers {
        list: Vec<u32>,
    }
    let numbers = |length: u32| Numbers {
        list: (0..length).collect(),
    };
    let entry_limit = MAX_LOOP_ENTRIES.to_string();
    let body = "<div data-for=\"o : b.list\"><i data-for=\"x : a.list\" data-if=\"false\"></i></div><p id=t>{{t.n}}</p>";
    let mut document = bound(body);
    let mut sources = TestSources::with("a", numbers(4_000));
    sources.set("t", Quest { n: 1 });
    // 20 + 20 * 4,000 entries: the inner loop of the 17th copy is cut.
    sources.set("b", numbers(20));
    let diagnostics = apply(&mut document, &sources);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(diagnostics[0].message.contains(&entry_limit));
    // Still cut at the same place: nothing new to report.
    sources.set("t", Quest { n: 2 });
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(apply(&mut document, &sources), []);
    sources.set("b", numbers(10));
    assert_eq!(apply(&mut document, &sources), []);
    sources.set("b", numbers(20));
    let diagnostics = apply(&mut document, &sources);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(diagnostics[0].message.contains(&entry_limit));
}
