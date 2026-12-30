//! Expressions and templates that do not parse, and the names that
//! expressions read.

use super::*;

#[test]
fn parse_errors_give_the_offset_of_the_offending_token() {
    parse_error_at("1 + * 2", 4);
    parse_error_at("1 2", 2);
    parse_error_at("a.", 2);
    parse_error_at("a.'b'", 2);
    parse_error_at("a ? b", 5);
    parse_error_at("a ? b c", 6);
    parse_error_at("x + 'abc", 4);
    parse_error_at("(1 + 2", 6);
    parse_error_at("a[1", 3);
    parse_error_at("a | 1", 4);
    parse_error_at("a | f(1 2)", 8);
    parse_error_at("a | f(1,)", 8);
    parse_error_at("1 # 2", 2);
    parse_error_at("a = b", 2);
    parse_error_at("", 0);
    parse_error_at("  ", 2);
    parse_error_at("é", 0);
    parse_error_at("'é' é", 5);
}

#[test]
fn names_lists_each_free_root_name_once() {
    let expression =
        Expression::parse("hp / max * 100 + hp | clamp(lo, items[i].x + i.y)").unwrap();
    assert_eq!(
        expression.names().collect::<Vec<_>>(),
        ["hp", "max", "lo", "items", "i"]
    );
    let expression = Expression::parse("'a' + true + null").unwrap();
    assert_eq!(expression.names().count(), 0);
}

#[test]
fn over_long_and_over_deep_expressions_do_not_parse() {
    let long = format!("1{}", " ".repeat(MAX_EXPRESSION_BYTES));
    assert!(Expression::parse(&long).is_err());
    let fits = format!("1{}", " ".repeat(MAX_EXPRESSION_BYTES - 1));
    assert!(Expression::parse(&fits).is_ok());

    let nested = |open: &str, inner: &str, close: &str, depth: usize| {
        format!("{}{inner}{}", open.repeat(depth), close.repeat(depth))
    };
    let deep = MAX_EXPRESSION_DEPTH * 4;
    for source in [
        nested("(", "1", ")", deep),
        nested("-", "1", "", deep),
        nested("!", "1", "", MAX_EXPRESSION_BYTES - 1),
        nested("(", "1", ")", MAX_EXPRESSION_BYTES / 2),
        nested("a[", "1", "]", deep),
        nested("t('id', n: ", "1", ")", deep),
        nested("1 | f(", "1", ")", deep),
        format!("1{}", " + 1".repeat(deep)),
        format!("a{}", ".b".repeat(deep)),
        format!("1{}", " | round".repeat(deep)),
        format!("1{}", " ? 1 : 1".repeat(deep)),
        format!("{}1", "1 ? 1 : ".repeat(deep)),
    ] {
        assert!(Expression::parse(&source).is_err(), "{source}");
    }
    // Within the depth, the same shapes parse and evaluate.
    let shallow = MAX_EXPRESSION_DEPTH / 2;
    for source in [
        nested("(", "1", ")", shallow),
        nested("-", "1", "", shallow - 1),
        format!("1{}", " + 1".repeat(shallow)),
    ] {
        let expression = Expression::parse(&source).unwrap();
        expression
            .evaluate(&Names(Vec::new()), &Formatters::new(), None)
            .unwrap();
    }
}

/// Random token soup parses or fails cleanly, and what parses evaluates
/// without panicking.
#[test]
fn random_token_sequences_never_panic() {
    const TOKENS: [&str; 34] = [
        "a", "b", "p", ".", "0", "1.5", "'s'", "\"t\"", "(", ")", "[", "]", "+", "-", "*", "/",
        "%", "<", "<=", "==", "!=", "!", "&&", "||", "?", ":", "|", "round", "format", ",", "null",
        "true", "items", "{{",
    ];
    let mut random = Random::new(7);
    let player = player();
    let scope = Names(vec![
        ("p", Value::from_reflect(&player)),
        ("a", Value::Number(Number::from_f64(2.0))),
        ("b", Value::String("x".into())),
    ]);
    let formatters = Formatters::new();
    for _ in 0..20_000 {
        let length = 1 + random.below(12);
        let source: Vec<&str> = (0..length).map(|_| random.pick(&TOKENS)).collect();
        let source = source.join(if random.below(2) == 0 { " " } else { "" });
        match Expression::parse(&source) {
            Ok(expression) => {
                if let Ok(value) = expression.evaluate(&scope, &formatters, None) {
                    let _ = value.to_text(&mut String::new());
                }
            }
            Err(error) => assert!(error.offset <= source.len(), "{source}: {error:?}"),
        }
        let _ = Template::parse(&format!("x{{{{{source}}}}}y"));
    }
}
