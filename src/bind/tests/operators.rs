//! Operators and `t()`.

use super::*;

#[test]
fn operators_follow_javascript_precedence() {
    shows("1 + 2 * 3", "7");
    shows("(1 + 2) * 3", "9");
    shows("10 - 4 - 3", "3");
    shows("12 / 3 / 2", "2");
    shows("7 % 4", "3");
    shows("-2 * -3", "6");
    shows("!false && 1 < 2", "true");
    shows("1 < 2 == 2 < 3", "true");
    shows("false || true && false", "false");
    shows("true ? 1 : 0 ? 2 : 3", "1");
    shows("false ? 1 : false ? 2 : 3", "3");
    shows("p.hp < 20 ? 'low' : 'ok'", "low");
    shows("1 + 2 | format(1)", "3.0");
    shows("p.hp / p.max * 100 | round", "38");
    shows("'a' < 'b'", "true");
    shows("'b' >= 'b'", "true");
}

#[test]
fn and_and_or_short_circuit_and_give_booleans() {
    shows("1 && 'x'", "true");
    shows("0 || ''", "false");
    shows("false && missing", "false");
    shows("true || missing", "true");
    shows("true ? 1 : missing", "1");
}

#[test]
fn plus_joins_text_when_either_side_is_a_string() {
    shows("p.hp + '/' + p.max", "15/40");
    shows("'v' + 1.5", "v1.5");
    shows("'v' + p.speed", "v0.1");
    shows("'v' + true + null", "vtrue");
    shows("1 + 2 + 'x'", "3x");
}

#[test]
fn equality_needs_the_same_type_and_value() {
    shows("1 == 1", "true");
    shows("1 == '1'", "false");
    shows("null == 0", "false");
    shows("null == null", "true");
    shows("null != false", "true");
    shows("p.items == null", "false");
    shows("p.hp == 15", "true");
    fails("p.items == p.items", EvalErrorKind::Type);
}

#[test]
fn type_errors_are_reported_with_their_kind() {
    fails("p.position", EvalErrorKind::Type);
    fails("p.items", EvalErrorKind::Type);
    fails("'a' - 1", EvalErrorKind::Type);
    fails("'a' * 'b'", EvalErrorKind::Type);
    fails("-'a'", EvalErrorKind::Type);
    fails("null + 1", EvalErrorKind::Type);
    fails("true + 1", EvalErrorKind::Type);
    fails("1 < 'a'", EvalErrorKind::Type);
    fails("null < 1", EvalErrorKind::Type);
    fails("p.items[0.5]", EvalErrorKind::Type);
    fails("p.items['a']", EvalErrorKind::Type);
    fails("p.stats[true]", EvalErrorKind::Type);
    fails("p.hp.x", EvalErrorKind::Type);
    fails("p.hp[0]", EvalErrorKind::Type);
    fails("p.items.name", EvalErrorKind::Type);
    fails("p.position + 1", EvalErrorKind::Type);
    fails("'a' + p.position", EvalErrorKind::Type);
    fails("missing", EvalErrorKind::UnknownName);
    fails("p.mana", EvalErrorKind::UnknownField);
    fails("p.position.2", EvalErrorKind::UnknownField);
}

#[test]
fn translation_calls_accept_expression_ids_and_named_arguments_and_leave_t_as_a_name() {
    let plain = Expression::parse("t.items[t.index]").unwrap();
    assert!(!plain.translates());
    assert!(plain.writable_path().is_some());
    let call =
        Expression::parse(r#"t (t ? id : "other", name: p.name | upper, "item-count": n + 1)"#)
            .unwrap();
    assert!(call.translates());
    assert_eq!(call.names().collect::<Vec<_>>(), ["t", "id", "p", "n"]);
    assert!(
        Expression::parse("rows[t('key') + 'x']")
            .unwrap()
            .writable_path()
            .is_none()
    );
    for (source, token) in [
        ("t('id', a: 1, 'a': 2)", "'a'"),
        ("t('id', 42: 1)", "42"),
        ("t('id', a 1)", "1"),
        ("t('id', a: )", ")"),
        ("t()", ")"),
        ("other('id')", "("),
    ] {
        parse_error_at(source, source.find(token).unwrap());
    }
}
