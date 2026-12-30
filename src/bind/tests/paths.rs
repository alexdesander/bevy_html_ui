//! Fields and indices.

use super::*;

#[test]
fn paths_reach_fields_tuple_fields_list_items_and_map_values() {
    shows("p.hp", "15");
    shows("p.position.0", "1.5");
    shows("p.position.1", "-2");
    shows("p.pair.1", "seven");
    shows("p.items[1].name", "Potion");
    shows("p.items[0].count + p.items[1].count", "4");
    shows("p.slots[2]", "6");
    shows("p.slots[1 + 1]", "6");
    shows("p.stats['str']", "12");
    shows("p.stats[\"dex\"]", "9");
    shows("p.names[20]", "twenty");
    shows("p.names[p.slots[0] * 5]", "twenty");
    shows("p.words['a']", "1");
}

#[test]
fn maps_keyed_by_smol_str_or_cow_find_string_keys() {
    #[derive(Reflect)]
    struct Keyed {
        smol: HashMap<SmolStr, u8>,
        cow: HashMap<Cow<'static, str>, u8>,
    }
    let keyed = Keyed {
        smol: HashMap::from([(SmolStr::new("a"), 1)]),
        cow: HashMap::from([(Cow::Borrowed("b"), 2)]),
    };
    let scope = Names(vec![("k", Value::from_reflect(&keyed))]);
    let text = |source: &str| {
        let mut out = String::new();
        Expression::parse(source)
            .unwrap()
            .evaluate(&scope, &Formatters::new(), None)
            .unwrap()
            .to_text(&mut out)
            .unwrap();
        out
    };
    assert_eq!(text("k.smol['a'] + k.cow['b']"), "3");
    assert_eq!(text("k.smol['b'] == null && k.cow['a'] == null"), "true");
}

#[test]
fn out_of_range_indices_and_missing_keys_are_null() {
    shows("p.items[2]", "");
    shows("p.items[-1] == null", "true");
    shows("p.slots[3] == null", "true");
    shows("p.stats['luck'] == null", "true");
    shows("p.names[2] == null", "true");
    shows("p.words['b'] == null", "true");
}

#[test]
fn integer_indices_past_any_list_length_are_null_as_other_out_of_range_ones() {
    shows("p.items[1e20] == null", "true");
    shows("p.items[-1e20] == null", "true");
    shows("p.slots[1e300] == null", "true");
    fails("p.items[0.5]", EvalErrorKind::Type);
}

#[test]
fn fields_and_indices_of_null_are_null() {
    shows("p.nothing.x", "");
    shows("p.nothing[0].y == null", "true");
    shows("null.a.b['c']", "");
    shows("p.items[5].name", "");
    shows("p.stats['luck'].x == null", "true");
    // The index is still evaluated: its errors are reported.
    fails("null[missing]", EvalErrorKind::UnknownName);
}
