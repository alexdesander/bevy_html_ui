//! How reflected data reads as values, and how values show as text.

use super::*;

#[test]
fn every_string_type_reads_as_a_string() {
    shows("p.name + p.tag + p.title + p.motto", "AnnaceCaptainOnward");
    shows("p.title == 'Captain'", "true");
}

#[test]
fn every_integer_type_shows_exactly() {
    shows("p.integers.i8", "-128");
    shows("p.integers.i16", "-32768");
    shows("p.integers.i32", "-2147483648");
    shows("p.integers.i64", "9223372036854775807");
    shows("p.integers.i128", &i128::MIN.to_string());
    shows("p.integers.isize", &isize::MIN.to_string());
    shows("p.integers.u8", "255");
    shows("p.integers.u16", "65535");
    shows("p.integers.u32", "4294967295");
    shows("p.integers.u64", "18446744073709551615");
    shows("p.integers.u128", &u128::MAX.to_string());
    shows("p.integers.usize", &usize::MAX.to_string());
}

#[test]
fn floats_show_as_the_shortest_text_of_their_type() {
    shows("p.speed", "0.1");
    shows("p.ratio", "0.1");
    shows("p.speed * 1", &f64::from(0.1f32).to_string());
    shows("0.1 + 0.2", &(0.1f64 + 0.2).to_string());
    shows("0.1 + 0.2", "0.30000000000000004");
    shows("6 / 2", "3");
    shows("-0", "0");
    shows("0 * -1", "0");
    shows("1 / 0", "Infinity");
    shows("-1 / 0", "-Infinity");
    shows("0 / 0", "NaN");
    shows("1e3", "1000");
    shows("2.5e-1", "0.25");
}

#[test]
fn null_booleans_and_options_show_as_specified() {
    shows("null", "");
    shows("true", "true");
    shows("p.alive && false", "false");
    shows("p.nothing", "");
    shows("p.nothing == null", "true");
    shows("p.nested", "8");
    shows("p.target.name", "Wolf");
}

#[test]
fn enums_read_as_variant_names_or_by_the_fields_of_their_variant() {
    shows("p.state", "Dead");
    shows("p.state == 'Dead'", "true");
    shows("p.state == 'Alive'", "false");
    shows("p.clear", "Clear");
    shows("p.burning.damage * p.burning.turns", "7.5");
    shows("p.frozen.0", "4");
    shows("p.frozen.damage == null", "true");
    shows("p.burning.0 == null", "true");
    fails("p.burning.heat", EvalErrorKind::UnknownField);
}

#[test]
fn truthiness_follows_the_specified_rules() {
    for (source, truthy) in [
        ("false", false),
        ("null", false),
        ("0", false),
        ("0 / 0", false),
        ("''", false),
        ("p.empty", false),
        ("p.items", true),
        ("p.position", true),
        ("'0'", true),
        ("-1", true),
        ("p.state", true),
    ] {
        shows(&format!("!!({source})"), &truthy.to_string());
    }
}

#[test]
fn values_give_lists_and_their_lengths() {
    let player = player();
    let items = Value::from_reflect(&player.items);
    assert_eq!(items.len(), Some(2));
    let names: Vec<String> = items
        .list()
        .unwrap()
        .map(|item| {
            let mut out = String::new();
            item.field("name").unwrap().to_text(&mut out).unwrap();
            out
        })
        .collect();
    assert_eq!(names, ["Sword", "Potion"]);
    let slots = Value::from_reflect(&player.slots);
    assert_eq!(slots.len(), Some(3));
    assert_eq!(slots.list().unwrap().count(), 3);
    let stats = Value::from_reflect(&player.stats);
    assert!(stats.list().is_none());
    assert_eq!(stats.len(), None);
    assert!(Value::String("abc".into()).list().is_none());
    assert!(!Value::from_reflect(&player.empty).truthy());
}

#[test]
fn from_reflect_unwraps_leaves_options_and_unit_variants() {
    let player = player();
    let check = |value: &dyn PartialReflect, expected: &str| {
        let mut out = String::new();
        Value::from_reflect(value).to_text(&mut out).unwrap();
        assert_eq!(out, expected);
    };
    check(&player.hp, "15");
    check(&player.speed, "0.1");
    check(&player.alive, "true");
    check(&player.tag, "ace");
    check(&player.state, "Dead");
    check(&player.nothing, "");
    check(&player.nested, "8");
    assert!(matches!(
        Value::from_reflect(&player.burning),
        Value::Data(_)
    ));
    assert!(matches!(
        Value::from_reflect(&player.target),
        Value::Data(_)
    ));
    assert!(matches!(
        Value::from_reflect(&player.integers.u64),
        Value::Number(number) if number == Number::from_u128(u64::MAX.into())
    ));
}
