//! Text templates, and the limit on the length of a text.

use super::*;
use crate::translation::{ArgValue, Args, TranslateError, Translator};

#[test]
fn templates_join_literal_text_and_expression_values() {
    let player = player();
    let scope = Names(vec![("p", Value::from_reflect(&player))]);
    let formatters = Formatters::new();
    let render = |source: &str| {
        let template = Template::parse(source).unwrap().unwrap();
        let mut out = String::new();
        template
            .render(&scope, &formatters, &mut out, None)
            .map(|()| out)
    };
    assert_eq!(render("{{p.hp}}/{{p.max}}").unwrap(), "15/40");
    assert_eq!(render("HP: {{ p.hp }} left").unwrap(), "HP: 15 left");
    assert_eq!(render("{{ '}}' + p.name }}!").unwrap(), "}}Ann!");
    assert_eq!(render("{{p.hp / p.max * 100}}%").unwrap(), "37.5%");
    assert_eq!(
        render("a {{p.position}} b").unwrap_err().kind,
        EvalErrorKind::Type
    );
    assert!(Template::parse("no parts }} here").unwrap().is_none());

    let template = Template::parse("x{{a + b}} {{ c[a] }}").unwrap().unwrap();
    assert_eq!(template.names().collect::<Vec<_>>(), ["a", "b", "c"]);
    let offsets: Vec<usize> = template.expressions().map(|(offset, _)| offset).collect();
    assert_eq!(offsets, [3, 13]);
}

#[test]
fn template_errors_give_offsets_into_the_template() {
    let error = Template::parse("ab {{1 +}} c").unwrap_err();
    assert_eq!(error.offset, 8);
    let error = Template::parse("ab {{ 1 ").unwrap_err();
    assert_eq!(error.offset, 3);
    let error = Template::parse("{{}}").unwrap_err();
    assert_eq!(error.offset, 2);
}

#[test]
fn a_text_over_the_limit_is_a_limit_error() {
    let long = "x".repeat(MAX_BOUND_TEXT_BYTES + 1);
    let scope = Names(vec![
        ("long", Value::String(Cow::Borrowed(&long))),
        (
            "half",
            Value::String(Cow::Borrowed(&long[..MAX_BOUND_TEXT_BYTES / 2 + 1])),
        ),
    ]);
    let formatters = Formatters::new();
    let kind = |source: &str| {
        let mut out = String::from("kept");
        let result = Expression::parse(source)
            .unwrap()
            .evaluate(&scope, &formatters, None)
            .and_then(|value| value.to_text(&mut out));
        assert_eq!(out, "kept");
        result.map_err(|error| error.kind)
    };
    assert_eq!(kind("long"), Err(EvalErrorKind::Limit));
    assert_eq!(kind("half + half"), Err(EvalErrorKind::Limit));
    assert_eq!(kind("long | upper"), Err(EvalErrorKind::Limit));

    let template = Template::parse("{{half}}{{half}}").unwrap().unwrap();
    let mut out = String::from("kept");
    let error = template
        .render(&scope, &formatters, &mut out, None)
        .unwrap_err();
    assert_eq!(error.kind, EvalErrorKind::Limit);
    assert_eq!(out, "kept");

    struct Twice;
    impl Translator for Twice {
        fn revision(&self) -> u64 {
            0
        }

        fn translate(&self, _: &str, args: &Args) -> Result<String, TranslateError> {
            let Some((_, ArgValue::String(text))) = args.iter().next() else {
                panic!("no text");
            };
            Ok(text.repeat(2))
        }
    }
    let translate = |source: &str| {
        Expression::parse(source)
            .unwrap()
            .evaluate(&scope, &formatters, Some(&Twice))
            .map(|value| match value {
                Value::String(text) => text.into_owned(),
                other => panic!("{source}: {}", other.describe()),
            })
            .map_err(|error| error.kind)
    };
    assert_eq!(translate("t('twice', s: half)"), Err(EvalErrorKind::Limit));
    assert_eq!(translate("t('twice', s: 'ab')"), Ok("abab".to_owned()));
}
