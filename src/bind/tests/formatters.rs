//! Built-in formatters and those of a game.

use super::*;

#[test]
fn built_in_formatters_compute_as_specified() {
    shows("1.005 | format(2)", &format!("{:.2}", 1.005f64));
    shows("2.5 | format(0)", &format!("{:.0}", 2.5f64));
    shows("p.speed | format(3)", "0.100");
    shows("1 | format(99)", &format!("{:.20}", 1f64));
    shows("1 | format(-3)", "1");
    shows("1 / 0 | format(2)", "Infinity");
    shows("2.5 | round", "3");
    shows("-2.5 | round", "-3");
    shows("2.7 | floor", "2");
    shows("2.1 | ceil", "3");
    shows("-4 | abs", "4");
    shows("5 | min(3)", "3");
    shows("5 | max(9)", "9");
    shows("15 | clamp(0, 10)", "10");
    shows("-5 | clamp(0, 10)", "0");
    shows("5 | clamp(10, 0)", "0");
    shows("p.name | upper", "ANN");
    shows("'ÄB' | lower", "äb");
    shows("p.items | len", "2");
    shows("p.slots | len", "3");
    shows("p.stats | len", "2");
    shows("'héllo' | len", "5");
    shows("1.26 | format(1) | len", "3");
    shows("p.hp / p.max * 100 | round | format(1)", "38.0");
}

#[test]
fn formatter_misuse_is_an_error() {
    fails("1 | nope", EvalErrorKind::Formatter);
    fails("1 | round(2)", EvalErrorKind::Formatter);
    fails("1 | format", EvalErrorKind::Formatter);
    fails("1 | clamp(1)", EvalErrorKind::Formatter);
    fails("'a' | round", EvalErrorKind::Type);
    fails("1 | upper", EvalErrorKind::Type);
    fails("1 | len", EvalErrorKind::Type);
    fails("1 | format('a')", EvalErrorKind::Type);
}

#[test]
fn game_formatters_get_the_piped_value_first_and_hide_built_ins() {
    let mut formatters = Formatters::new();
    formatters.insert("percent", |values| match values {
        [Value::Number(number)] => Ok(Value::String(format!("{}%", number.value() * 100.0).into())),
        _ => Err("takes one number".into()),
    });
    formatters.insert("pick", |values| match values {
        [Value::Bool(choice), a, b] => {
            owned_text(if *choice { a } else { b }).map_err(|error| error.message)
        }
        _ => Err("takes a boolean and two values".into()),
    });
    formatters.insert("round", |_| Ok(Value::String("mine".into())));
    assert_eq!(
        text_with("0.25 | percent", &formatters).as_deref(),
        Ok("25%")
    );
    assert_eq!(
        text_with("p.alive | pick(p.name, 'x')", &formatters).as_deref(),
        Ok("Ann")
    );
    assert_eq!(text_with("1.5 | round", &formatters).as_deref(), Ok("mine"));
    assert_eq!(
        text_with("'a' | percent", &formatters),
        Err(EvalErrorKind::Formatter)
    );
}
