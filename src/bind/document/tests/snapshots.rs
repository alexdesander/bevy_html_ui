//! Which loop entries keep a snapshot, how much the snapshots hold, and
//! that entries without one update too.

use super::*;

#[test]
fn snapshots_of_loop_entries_stay_within_their_byte_budget_however_loops_nest() {
    #[derive(Reflect)]
    struct Texts {
        list: Vec<String>,
    }
    let texts = |count: usize, length: usize| Texts {
        list: vec!["x".repeat(length); count],
    };
    let mut document = bound(
        "<div data-for=\"a : n.list\"><p data-for=\"b : n.list\" data-if=\"false\"></p></div>",
    );
    // 64 * 65 entries of 64 KiB: a snapshot of each would hold 270 MB.
    let mut sources = TestSources::with("n", texts(64, 1 << 16));
    assert_eq!(apply(&mut document, &sources), []);
    let bytes = document.binding_snapshot_bytes();
    assert!(
        bytes <= MAX_SNAPSHOT_BYTES && bytes > MAX_SNAPSHOT_BYTES / 2,
        "{bytes}"
    );
    // Small entries all get one again.
    sources.set("n", texts(64, 1));
    assert_eq!(apply(&mut document, &sources), []);
    let bytes = document.binding_snapshot_bytes();
    assert!(
        (64 * 65 * 64..MAX_SNAPSHOT_BYTES / 8).contains(&bytes),
        "{bytes}"
    );
}

#[test]
fn entries_past_the_snapshot_budget_update_as_fresh_builds_do() {
    #[derive(Reflect, Clone)]
    struct Big {
        text: String,
        n: u32,
    }
    #[derive(Reflect, Clone)]
    struct Bigs {
        list: Vec<Big>,
    }
    #[derive(Reflect, Clone)]
    struct Small {
        k: u32,
        list: Vec<u32>,
    }
    let body = "<ul id=l><li data-for=\"x, i : b.list\" data-if=\"x.n % 3 != 0\">{{i}} {{x.n}} {{m.k}}\
        <i data-for=\"y : m.list\">{{y + x.n}}</i></li></ul>";
    // 300 entries of 64 KiB pass the budget: the last ones keep no snapshot.
    let entries = 300;
    let big = |n: usize| Big {
        text: "x".repeat(1 << 16),
        n: n as u32,
    };
    assert!(entries * (1 << 16) > MAX_SNAPSHOT_BYTES);
    let mut random = Random::new(7);
    let mut document = bound(body);
    let mut sources = TestSources::with(
        "b",
        Bigs {
            list: (0..entries).map(big).collect(),
        },
    );
    sources.set(
        "m",
        Small {
            k: 0,
            list: vec![1, 2],
        },
    );
    apply(&mut document, &sources);
    for step in 0..30 {
        let length = entries + 5;
        match random.below(6) {
            // Mostly the entries past the budget.
            0 | 1 => sources.change::<Bigs>("b", |b| {
                let at = b.list.len().saturating_sub(1 + random.below(60));
                if let Some(entry) = b.list.get_mut(at) {
                    entry.n += 1 + random.below(2) as u32;
                }
            }),
            2 => sources.change::<Bigs>("b", |b| {
                if b.list.len() < length && random.below(2) == 0 {
                    b.list.push(big(random.below(9)));
                } else {
                    b.list.pop();
                }
            }),
            3 => sources.change::<Bigs>("b", |b| {
                let count = b.list.len();
                b.list.swap(random.below(count), random.below(count));
            }),
            4 => sources.change::<Small>("m", |m| m.k += 1),
            _ => sources.change::<Small>("m", |m| m.list.push(random.below(5) as u32)),
        }
        assert_eq!(apply(&mut document, &sources), [], "step {step}");
        assert!(document.binding_snapshot_bytes() <= MAX_SNAPSHOT_BYTES);
        let mut fresh = bound(body);
        apply(&mut fresh, &sources);
        assert!(
            dump::tree(document.dom()) == dump::tree(fresh.dom()),
            "step {step}: the update differs from a fresh build"
        );
    }
}

#[test]
fn entries_holding_types_not_known_to_copy_cleanly_keep_no_snapshot_and_update_as_fresh_builds_do()
{
    #[derive(Reflect, Clone)]
    struct Located {
        path: std::path::PathBuf,
        n: u32,
    }
    #[derive(Reflect, Clone)]
    struct Places {
        list: Vec<Located>,
        known: Vec<(u32, Cow<'static, str>)>,
    }
    #[derive(Reflect, Clone)]
    struct Small {
        k: u32,
    }
    let body = "<ul id=l><li data-for=\"x, i : p.list\" data-if=\"x.n % 3 != 0\">{{i}} {{x.n}} {{m.k}}</li></ul>";
    let located = |n: usize| Located {
        path: "x".repeat(1 << 10).into(),
        n: n as u32,
    };
    let mut document = bound(body);
    let mut sources = TestSources::with(
        "p",
        Places {
            list: (0..20).map(located).collect(),
            known: Vec::new(),
        },
    );
    sources.set("m", Small { k: 0 });
    assert_eq!(apply(&mut document, &sources), []);
    assert_eq!(document.binding_snapshot_bytes(), 0);
    let mut random = Random::new(11);
    for step in 0..30 {
        match random.below(4) {
            0 => sources.change::<Places>("p", |p| {
                let at = random.below(p.list.len().max(1));
                if let Some(entry) = p.list.get_mut(at) {
                    entry.n += 1;
                }
            }),
            1 => sources.change::<Places>("p", |p| {
                if random.below(2) == 0 {
                    p.list.push(located(random.below(9)));
                } else {
                    p.list.pop();
                }
            }),
            2 => sources.change::<Places>("p", |p| {
                let count = p.list.len();
                if count > 0 {
                    p.list.swap(random.below(count), random.below(count));
                }
            }),
            _ => sources.change::<Small>("m", |m| m.k += 1),
        }
        assert_eq!(apply(&mut document, &sources), [], "step {step}");
        assert_eq!(document.binding_snapshot_bytes(), 0, "step {step}");
        let mut fresh = bound(body);
        apply(&mut fresh, &sources);
        assert!(
            dump::tree(document.dom()) == dump::tree(fresh.dom()),
            "step {step}: the update differs from a fresh build"
        );
    }
    // Entries of known types keep one, their text counted.
    let mut document = bound("<p data-for=\"x : p.known\"></p>");
    let known = vec![(1, Cow::Owned("x".repeat(1000)))];
    sources.change::<Places>("p", |p| p.known = known);
    assert_eq!(apply(&mut document, &sources), []);
    let bytes = document.binding_snapshot_bytes();
    assert!((1000..2000).contains(&bytes), "{bytes}");
}

#[test]
fn the_snapshot_walk_of_each_entry_stops_at_its_cap_of_values() {
    #[derive(Reflect)]
    struct Lists {
        list: Vec<Vec<u32>>,
    }
    let mut document = bound("<p data-for=\"x : n.list\" data-if=\"false\"></p>");
    // The list itself and its numbers: one entry of 255 fits, longer ones do not.
    let lists = vec![
        vec![0; 100_000],
        vec![0; MAX_SNAPSHOT_VALUES - 1],
        vec![0; 1 << 12],
    ];
    let sources = TestSources::with("n", Lists { list: lists });
    SNAPSHOT_STEPS.with(|steps| steps.set(0));
    assert_eq!(apply(&mut document, &sources), []);
    let steps = SNAPSHOT_STEPS.with(|steps| steps.get());
    assert!(steps <= 3 * MAX_SNAPSHOT_VALUES, "{steps}");
    let bytes = document.binding_snapshot_bytes();
    assert!(
        (MAX_SNAPSHOT_VALUES * 4..10_000_000).contains(&bytes),
        "{bytes}"
    );
}

#[test]
fn owned_text_in_loop_entries_counts_toward_the_snapshot_byte_budget() {
    #[derive(Reflect)]
    struct Texts {
        list: Vec<Cow<'static, str>>,
    }
    let mut document = bound(
        "<div data-for=\"a : n.list\"><p data-for=\"b : n.list\" data-if=\"false\"></p></div>",
    );
    // 64 * 65 entries of 8 KiB: copies of them all would hold 34 MB.
    let list = vec![Cow::Owned("x".repeat(1 << 13)); 64];
    let sources = TestSources::with("n", Texts { list });
    assert_eq!(apply(&mut document, &sources), []);
    let bytes = document.binding_snapshot_bytes();
    assert!(
        bytes <= MAX_SNAPSHOT_BYTES && bytes > MAX_SNAPSHOT_BYTES / 2,
        "{bytes}"
    );
}

#[test]
fn random_changes_around_the_snapshot_budget_and_entry_limit_update_as_fresh_builds_do() {
    #[derive(Reflect, Clone)]
    struct Big {
        text: String,
        tag: String,
        n: u32,
        subs: Vec<u32>,
    }
    #[derive(Reflect, Clone)]
    struct Data {
        outer: Vec<Big>,
        items: Vec<Big>,
    }
    #[derive(Reflect, Clone)]
    struct Numbers {
        list: Vec<u32>,
    }
    let body = "<div data-for=\"o, j : d.outer\" data-if=\"o.n % 3 != 1\">{{j}}:{{o.n}}{{o.tag}}\
        <p data-for=\"x, i : d.items\" data-if=\"x.n % 2 == 0 || o.n > 5\">{{i}} {{x.n}} {{x.tag}} {{o.n}}\
        <b data-for=\"s : x.subs\">{{s + o.n}}</b></p></div>\
        <ul><li data-for=\"y : e.items\" data-if=\"y.n != 4\">{{y.tag}}<i data-for=\"z : y.subs\">{{z}}</i></li></ul>\
        <ol id=c><li data-for=\"z : c.list\">{{z}}</li></ol>";
    // 16 loops of filtered entries before the copies of `c`, to pass the entry limit.
    let filtered = "<em data-for=\"f : a.list\" data-if=\"f > 9999999\"></em>".repeat(16);
    let body = format!("{filtered}{body}");
    let body = body.as_str();
    let sizes = [0, 1 << 10, 1 << 18, 1 << 21];
    let big = |random: &mut Random| Big {
        text: "x".repeat(sizes[random.below(4)]),
        tag: ["", "a", "bb"][random.below(3)].into(),
        n: random.below(9) as u32,
        subs: (0..random.below(3) as u32).collect(),
    };
    let entry_limit = MAX_LOOP_ENTRIES.to_string();
    let mut changed_steps = 0;
    for seed in 0..16 {
        let mut random = Random::new(seed);
        let mut sources = TestSources::default();
        sources.set(
            "d",
            Data {
                outer: (0..3).map(|_| big(&mut random)).collect(),
                items: (0..12).map(|_| big(&mut random)).collect(),
            },
        );
        sources.set(
            "e",
            Data {
                outer: Vec::new(),
                items: (0..12).map(|_| big(&mut random)).collect(),
            },
        );
        sources.set("a", Numbers { list: Vec::new() });
        sources.set("c", Numbers { list: Vec::new() });
        let mut document = bound(body);
        let mut over = false;
        apply(&mut document, &sources);
        for step in 0..30 {
            let target = ["d", "e"][random.below(2)];
            match random.below(9) {
                0 => sources.change::<Data>("d", |d| {
                    let at = random.below(d.outer.len() + 1);
                    if at < d.outer.len() && random.below(2) == 0 {
                        d.outer.remove(at);
                    } else if d.outer.len() < 6 {
                        d.outer.insert(at, big(&mut random));
                    }
                }),
                1 | 2 => sources.change::<Data>(target, |d| {
                    let count = d.items.len();
                    if count > 0 {
                        let entry = &mut d.items[random.below(count)];
                        match random.below(4) {
                            0 => entry.n = random.below(9) as u32,
                            1 => entry.tag = ["", "a", "bb", "c"][random.below(4)].into(),
                            2 => entry.text = "x".repeat(sizes[random.below(4)]),
                            _ => entry.subs.push(random.below(5) as u32),
                        }
                    }
                }),
                3 => sources.change::<Data>(target, |d| {
                    if d.items.len() < 24 && random.below(2) == 0 {
                        let at = random.below(d.items.len() + 1);
                        d.items.insert(at, big(&mut random));
                    } else if !d.items.is_empty() {
                        d.items.remove(random.below(d.items.len()));
                    }
                }),
                4 => sources.change::<Data>(target, |d| {
                    let count = d.items.len();
                    if count > 0 {
                        d.items.swap(random.below(count), random.below(count));
                    }
                }),
                5 => sources.change::<Data>("d", |d| {
                    let count = d.outer.len();
                    if count > 0 {
                        d.outer[random.below(count)].n = random.below(9) as u32;
                    }
                }),
                6 => {
                    let length = [0, 3_000, 4_000, 4_090][random.below(4)];
                    sources.set(
                        "a",
                        Numbers {
                            list: (0..length).collect(),
                        },
                    );
                }
                7 => {
                    let length = [0, 1_000, 4_000, 4_200][random.below(4)];
                    sources.set(
                        "c",
                        Numbers {
                            list: (0..length).collect(),
                        },
                    );
                }
                _ => {}
            }
            let diagnostics = apply(&mut document, &sources);
            let mut fresh = bound(body);
            let fresh_diagnostics = apply(&mut fresh, &sources);
            let entry_messages = |list: &[Diagnostic]| {
                list.iter()
                    .filter(|diagnostic| diagnostic.message.contains(&entry_limit))
                    .count()
            };
            let now = entry_messages(&fresh_diagnostics) == 1;
            assert!(entry_messages(&fresh_diagnostics) <= 1);
            assert!(
                entry_messages(&diagnostics) <= usize::from(now),
                "seed {seed} step {step}: {diagnostics:?}"
            );
            if now && !over {
                assert_eq!(
                    entry_messages(&diagnostics),
                    1,
                    "seed {seed} step {step}: {diagnostics:?}"
                );
            }
            changed_steps += usize::from(now != over);
            over = now;
            assert!(
                diagnostics.iter().all(|d| fresh_diagnostics.contains(d)),
                "seed {seed} step {step}: {diagnostics:?} not in {fresh_diagnostics:?}"
            );
            assert!(document.binding_snapshot_bytes() <= MAX_SNAPSHOT_BYTES);
            assert!(
                dump::tree(document.dom()) == dump::tree(fresh.dom()),
                "seed {seed} step {step}: the update differs from a fresh build"
            );
        }
    }
    // The runs pass the entry limit both ways many times.
    assert!(changed_steps > 20, "{changed_steps}");
}

/// The snapshot bytes a document holds for a loop over a list of one `item`.
fn snapshot_bytes_of(item: Box<dyn PartialReflect>) -> usize {
    let mut list = bevy_reflect::list::DynamicList::default();
    list.push_box(item);
    let mut document = bound("<p data-for=\"x : n\" data-if=\"false\"></p>");
    assert_eq!(apply(&mut document, &TestSources::with("n", list)), []);
    document.binding_snapshot_bytes()
}

#[test]
fn entries_keep_a_snapshot_only_when_made_of_known_types_in_known_shapes() {
    use std::collections::{BTreeMap, BTreeSet, HashSet};
    use std::{path::PathBuf, time::Duration};

    use smol_str::SmolStr;

    #[derive(Reflect, Clone)]
    struct Fields {
        a: u32,
        b: String,
    }
    #[derive(Reflect, Clone)]
    struct Pair(i64, char);
    #[derive(Reflect, Clone)]
    enum Shape {
        Unit,
        Tuple(f32, bool),
        Named { name: Cow<'static, str> },
        Path(PathBuf),
    }
    #[derive(Reflect, Clone)]
    struct Holder {
        inner: Option<Shape>,
    }
    let kept: Vec<(&str, Box<dyn PartialReflect>)> = vec![
        ("u8", Box::new(7u8)),
        ("i128", Box::new(i128::MIN)),
        ("f64", Box::new(0.5f64)),
        ("bool", Box::new(true)),
        ("char", Box::new('x')),
        ("static str", Box::new("text")),
        ("String", Box::new(String::from("text"))),
        (
            "borrowed Cow",
            Box::new(Cow::<'static, str>::Borrowed("text")),
        ),
        (
            "owned Cow",
            Box::new(Cow::<'static, str>::Owned("text".into())),
        ),
        ("SmolStr", Box::new(SmolStr::new("text"))),
        (
            "struct",
            Box::new(Fields {
                a: 1,
                b: "b".into(),
            }),
        ),
        ("tuple struct", Box::new(Pair(1, 'c'))),
        ("tuple", Box::new((1u32, String::from("t")))),
        ("unit variant", Box::new(Shape::Unit)),
        ("tuple variant", Box::new(Shape::Tuple(1.0, false))),
        (
            "struct variant",
            Box::new(Shape::Named { name: "n".into() }),
        ),
        ("None of an opaque type", Box::new(Option::<PathBuf>::None)),
        ("Some", Box::new(Some(String::from("s")))),
        (
            "nested",
            Box::new(Holder {
                inner: Some(Shape::Unit),
            }),
        ),
        ("list", Box::new(vec![String::from("a"), String::from("b")])),
        ("array", Box::new([1u16; 4])),
        ("map", Box::new(HashMap::from([(String::from("k"), 1u32)]))),
        ("ordered map", Box::new(BTreeMap::from([(1u8, 'v')]))),
        ("empty list", Box::new(Vec::<PathBuf>::new())),
    ];
    for (name, item) in kept {
        assert!(snapshot_bytes_of(item) > 0, "{name} keeps none");
    }
    let none: Vec<(&str, Box<dyn PartialReflect>)> = vec![
        ("PathBuf", Box::new(PathBuf::from("p"))),
        ("Duration", Box::new(Duration::from_secs(1))),
        ("set", Box::new(HashSet::from([1u32]))),
        ("ordered set", Box::new(BTreeSet::from([1u32]))),
        ("Some of an opaque type", Box::new(Some(PathBuf::from("p")))),
        ("variant holding one", Box::new(Shape::Path(PathBuf::new()))),
        (
            "deep inside",
            Box::new(Holder {
                inner: Some(Shape::Path(PathBuf::new())),
            }),
        ),
        ("tuple holding one", Box::new((1u32, Duration::ZERO))),
        ("list of sets", Box::new(vec![HashSet::<u8>::new()])),
        (
            "map value",
            Box::new(HashMap::from([(1u8, PathBuf::new())])),
        ),
        ("map key", Box::new(BTreeMap::from([(PathBuf::new(), 1u8)]))),
    ];
    for (name, item) in none {
        assert_eq!(snapshot_bytes_of(item), 0, "{name} keeps one");
    }
}

#[test]
fn snapshots_count_the_bytes_of_owned_text_exactly_and_of_shared_text_not_at_all() {
    use smol_str::SmolStr;

    let long = "x".repeat(1000);
    let grows = |empty: Box<dyn PartialReflect>, full: Box<dyn PartialReflect>| {
        let (empty, full) = (snapshot_bytes_of(empty), snapshot_bytes_of(full));
        assert!(empty > 0);
        full - empty
    };
    assert_eq!(
        grows(Box::<String>::default(), Box::new(long.clone())),
        1000
    );
    let owned = |text: &str| Box::new(Cow::<'static, str>::Owned(text.into()));
    assert_eq!(grows(owned(""), owned(&long)), 1000);
    let borrowed = |text: &'static str| Box::new(Cow::<'static, str>::Borrowed(text));
    let static_long: &'static str = long.clone().leak();
    assert_eq!(grows(borrowed(""), borrowed(static_long)), 0);
    assert_eq!(grows(Box::new(""), Box::new(static_long)), 0);
    // Inline text holds no heap; heap text is counted as if not shared.
    assert_eq!(
        grows(
            Box::new(SmolStr::new("")),
            Box::new(SmolStr::new("x".repeat(20)))
        ),
        0
    );
    assert_eq!(
        grows(Box::new(SmolStr::new("")), Box::new(SmolStr::new(&long))),
        1000
    );
    // Text inside shapes counts the same.
    assert_eq!(
        grows(
            Box::new((1u8, Some(vec![String::new()]))),
            Box::new((1u8, Some(vec![long.clone()])))
        ),
        1000
    );
}

#[test]
fn deep_entries_keep_a_snapshot_up_to_the_value_cap_and_their_walk_stops_there() {
    #[derive(Reflect, Clone, Default)]
    #[reflect(no_field_bounds)]
    struct Node {
        children: Vec<Node>,
    }
    // A chain of `depth` nodes is 2 * depth values: each node and its list.
    let chain = |depth: usize| {
        let mut node = Node::default();
        for _ in 1..depth {
            node = Node {
                children: vec![node],
            };
        }
        node
    };
    let half = MAX_SNAPSHOT_VALUES / 2;
    assert!(snapshot_bytes_of(Box::new(chain(half))) > 0);
    assert_eq!(snapshot_bytes_of(Box::new(chain(half + 1))), 0);
    #[derive(Reflect)]
    struct Chains {
        list: Vec<Node>,
    }
    let mut document = bound("<p data-for=\"x : n.list\" data-if=\"false\"></p>");
    let sources = TestSources::with(
        "n",
        Chains {
            list: vec![chain(2_000); 50],
        },
    );
    SNAPSHOT_STEPS.with(|steps| steps.set(0));
    assert_eq!(apply(&mut document, &sources), []);
    let steps = SNAPSHOT_STEPS.with(|steps| steps.get());
    assert!(steps <= 50 * MAX_SNAPSHOT_VALUES, "{steps}");
    assert_eq!(document.binding_snapshot_bytes(), 0);
}

#[test]
fn random_changes_to_entries_that_gain_and_lose_their_snapshot_update_as_fresh_builds_do() {
    use std::{collections::HashSet, path::PathBuf};

    #[derive(Reflect, Clone)]
    struct Entry {
        n: u32,
        tag: String,
        path: Option<PathBuf>,
        set: Option<HashSet<u32>>,
        nums: Vec<u32>,
    }
    #[derive(Reflect, Clone)]
    struct Entries {
        list: Vec<Entry>,
    }
    #[derive(Reflect, Clone)]
    struct Small {
        k: u32,
        list: Vec<u32>,
    }
    let body = "<ul id=l><li data-for=\"x, i : e.list\" data-if=\"x.n % 3 != 0\">{{i}} {{x.n}} {{x.tag}} \
        {{m.k}} {{x.nums[0]}} {{x.nums[254]}} {{x.nums[255]}}\
        <i data-for=\"y : m.list\" data-if=\"y != x.n\">{{y + x.n}}</i></li></ul>";
    let entry = |random: &mut Random| Entry {
        n: random.below(9) as u32,
        tag: ["", "a", "bb"][random.below(3)].into(),
        path: (random.below(3) == 0).then(|| PathBuf::from("p")),
        set: (random.below(4) == 0).then(HashSet::new),
        nums: (0..[0, 1, 254, 255, 256, 400][random.below(6)]).collect(),
    };
    let mut kinds = [0usize; 2];
    for seed in 0..12 {
        let mut random = Random::new(100 + seed);
        let mut sources = TestSources::default();
        sources.set(
            "e",
            Entries {
                list: (0..10).map(|_| entry(&mut random)).collect(),
            },
        );
        sources.set(
            "m",
            Small {
                k: 0,
                list: vec![1, 2],
            },
        );
        let mut document = bound(body);
        assert_eq!(apply(&mut document, &sources), []);
        for step in 0..40 {
            match random.below(8) {
                0 => sources.change::<Entries>("e", |e| {
                    if let Some(at) = e.list.len().checked_sub(1).map(|n| random.below(n + 1)) {
                        let entry = &mut e.list[at];
                        match random.below(5) {
                            0 => entry.n = random.below(9) as u32,
                            1 => entry.tag = ["", "a", "bb", "c"][random.below(4)].into(),
                            2 => entry.path = entry.path.is_none().then(|| PathBuf::from("q")),
                            3 => entry.set = entry.set.is_none().then(|| HashSet::from([1])),
                            _ => {
                                if entry.nums.len() < 300 && random.below(2) == 0 {
                                    entry.nums.push(entry.nums.len() as u32 + 1000);
                                } else {
                                    entry.nums.pop();
                                }
                            }
                        }
                    }
                }),
                // A path's text changes inside an entry that keeps no snapshot.
                1 => sources.change::<Entries>("e", |e| {
                    for entry in &mut e.list {
                        if let Some(path) = &mut entry.path {
                            path.push("r");
                            entry.n += 1;
                            break;
                        }
                    }
                }),
                2 => sources.change::<Entries>("e", |e| {
                    if e.list.len() < 16 && random.below(2) == 0 {
                        let at = random.below(e.list.len() + 1);
                        e.list.insert(at, entry(&mut random));
                    } else if !e.list.is_empty() {
                        e.list.remove(random.below(e.list.len()));
                    }
                }),
                3 => sources.change::<Entries>("e", |e| {
                    let count = e.list.len();
                    if count > 0 {
                        e.list.swap(random.below(count), random.below(count));
                    }
                }),
                4 => sources.change::<Small>("m", |m| m.k += 1),
                5 => sources.change::<Small>("m", |m| m.list.push(random.below(9) as u32)),
                // Unchanged data, a new revision.
                6 => sources.change::<Entries>("e", |_| {}),
                _ => {}
            }
            assert_eq!(
                apply(&mut document, &sources),
                [],
                "seed {seed} step {step}"
            );
            let mut fresh = bound(body);
            apply(&mut fresh, &sources);
            assert!(
                dump::tree(document.dom()) == dump::tree(fresh.dom()),
                "seed {seed} step {step}: the update differs from a fresh build"
            );
            kinds[usize::from(document.binding_snapshot_bytes() > 0)] += 1;
        }
    }
    // Both kinds of entries were seen.
    assert!(kinds[1] > 0, "{kinds:?}");
}
