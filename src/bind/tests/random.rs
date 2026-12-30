//! Random expressions, compared with a simple reference model of the
//! language.

use super::*;

/// The reference model of the differential test: values, and trees of
/// expressions over them.
#[derive(Clone, Debug, PartialEq)]
enum Model {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
}

#[derive(Clone, Debug)]
enum Tree {
    Literal(Model),
    Name(usize),
    Unknown,
    Negate(Box<Tree>),
    Not(Box<Tree>),
    Binary(&'static str, Box<Tree>, Box<Tree>),
    Conditional(Box<Tree>, Box<Tree>, Box<Tree>),
    Format(Box<Tree>, &'static str, Vec<Tree>),
}

/// The binary operators and their precedence levels: the pipe is at 0 and
/// the conditional operator at 1.
const BINARY: [(&str, u8); 13] = [
    ("||", 2),
    ("&&", 3),
    ("==", 4),
    ("!=", 4),
    ("<", 5),
    ("<=", 5),
    (">", 5),
    (">=", 5),
    ("+", 6),
    ("-", 6),
    ("*", 7),
    ("/", 7),
    ("%", 7),
];

/// Formatters and the number of arguments they take in parentheses.
const FORMATTERS: [(&str, usize); 8] = [
    ("round", 0),
    ("abs", 0),
    ("format", 1),
    ("min", 1),
    ("clamp", 2),
    ("upper", 0),
    ("len", 0),
    ("nope", 0),
];

/// The names the random expressions read, with their models and values.
fn model_names() -> Vec<(&'static str, Model, Value<'static>)> {
    vec![
        ("n", Model::Number(3.0), Value::Number(Number::from_i128(3))),
        (
            "f",
            Model::Number(0.5),
            Value::Number(Number::from_f64(0.5)),
        ),
        ("s", Model::String("ab".into()), Value::String("ab".into())),
        ("e", Model::String(String::new()), Value::String("".into())),
        ("t", Model::Bool(true), Value::Bool(true)),
        ("z", Model::Null, Value::Null),
    ]
}

fn random_tree(random: &mut Random, depth: usize) -> Tree {
    if depth == 0 || random.below(3) == 0 {
        return match random.below(10) {
            0 => Tree::Literal(Model::Null),
            1 => Tree::Literal(Model::Bool(random.below(2) == 0)),
            2 | 3 => Tree::Literal(Model::Number(
                [0.0, 1.0, 2.0, 7.0, 0.5, 0.1, 1.25, 100.0][random.below(8)],
            )),
            4 => Tree::Literal(Model::String(
                ["", "a", "B", "it's", "1"][random.below(5)].into(),
            )),
            5 if random.below(8) == 0 => Tree::Unknown,
            _ => Tree::Name(random.below(model_names().len())),
        };
    }
    let child = |random: &mut Random| Box::new(random_tree(random, depth - 1));
    match random.below(12) {
        0 => Tree::Negate(child(random)),
        1 => Tree::Not(child(random)),
        2 => Tree::Conditional(child(random), child(random), child(random)),
        3 => {
            let (name, arity) = FORMATTERS[random.below(FORMATTERS.len())];
            let value = child(random);
            let arguments = (0..arity).map(|_| *child(random)).collect();
            Tree::Format(value, name, arguments)
        }
        _ => {
            let (symbol, _) = BINARY[random.below(BINARY.len())];
            Tree::Binary(symbol, child(random), child(random))
        }
    }
}

fn level(tree: &Tree) -> u8 {
    match tree {
        Tree::Format(..) => 0,
        Tree::Conditional(..) => 1,
        Tree::Binary(symbol, ..) => BINARY.iter().find(|(s, _)| s == symbol).unwrap().1,
        Tree::Negate(_) | Tree::Not(_) => 8,
        _ => 9,
    }
}

/// Writes `tree`, a child in parentheses where its level is below `below`
/// and at random elsewhere.
fn write_child(tree: &Tree, below: u8, random: &mut Random, out: &mut String) {
    let parenthesized = level(tree) < below || random.below(10) == 0;
    if parenthesized {
        out.push('(');
    }
    write_tree(tree, random, out);
    if parenthesized {
        out.push(')');
    }
}

/// Writes `tree` with the parentheses that precedence needs, and some more
/// at random.
fn write_tree(tree: &Tree, random: &mut Random, out: &mut String) {
    match tree {
        Tree::Literal(Model::Null) => out.push_str("null"),
        Tree::Literal(Model::Bool(value)) => out.push_str(&value.to_string()),
        Tree::Literal(Model::Number(value)) => out.push_str(&value.to_string()),
        Tree::Literal(Model::String(value)) if value.contains('\'') => {
            out.push_str(&format!("\"{value}\""))
        }
        Tree::Literal(Model::String(value)) => out.push_str(&format!("'{value}'")),
        Tree::Name(index) => out.push_str(model_names()[*index].0),
        Tree::Unknown => out.push_str("unknown"),
        Tree::Negate(operand) => {
            out.push('-');
            write_child(operand, 8, random, out);
        }
        Tree::Not(operand) => {
            out.push('!');
            write_child(operand, 8, random, out);
        }
        Tree::Binary(symbol, left, right) => {
            let own = level(tree);
            write_child(left, own, random, out);
            out.push_str(&format!(" {symbol} "));
            write_child(right, own + 1, random, out);
        }
        Tree::Conditional(condition, then, otherwise) => {
            write_child(condition, 2, random, out);
            out.push_str(" ? ");
            write_child(then, 1, random, out);
            out.push_str(" : ");
            write_child(otherwise, 1, random, out);
        }
        Tree::Format(value, name, arguments) => {
            write_child(value, 0, random, out);
            out.push_str(" | ");
            out.push_str(name);
            if !arguments.is_empty() {
                out.push('(');
                for (index, argument) in arguments.iter().enumerate() {
                    if index > 0 {
                        out.push_str(", ");
                    }
                    write_child(argument, 0, random, out);
                }
                out.push(')');
            }
        }
    }
}

fn model_text(value: &Model) -> String {
    match value {
        Model::Null => String::new(),
        Model::Bool(value) => value.to_string(),
        Model::Number(value) if value.is_nan() => "NaN".into(),
        Model::Number(value) if value.is_infinite() => if *value > 0.0 {
            "Infinity"
        } else {
            "-Infinity"
        }
        .into(),
        Model::Number(value) if *value == 0.0 => "0".into(),
        Model::Number(value) => value.to_string(),
        Model::String(value) => value.clone(),
    }
}

fn model_truthy(value: &Model) -> bool {
    match value {
        Model::Null => false,
        Model::Bool(value) => *value,
        Model::Number(value) => *value != 0.0 && !value.is_nan(),
        Model::String(value) => !value.is_empty(),
    }
}

fn model_number(value: &Model) -> Result<f64, EvalErrorKind> {
    match value {
        Model::Number(value) => Ok(*value),
        _ => Err(EvalErrorKind::Type),
    }
}

fn evaluate_model(tree: &Tree) -> Result<Model, EvalErrorKind> {
    use EvalErrorKind::{Formatter, Type, UnknownName};
    let number = model_number;
    Ok(match tree {
        Tree::Literal(value) => value.clone(),
        Tree::Name(index) => model_names()[*index].1.clone(),
        Tree::Unknown => return Err(UnknownName),
        Tree::Negate(operand) => Model::Number(-number(&evaluate_model(operand)?)?),
        Tree::Not(operand) => Model::Bool(!model_truthy(&evaluate_model(operand)?)),
        Tree::Binary("&&", left, right) => Model::Bool(
            model_truthy(&evaluate_model(left)?) && model_truthy(&evaluate_model(right)?),
        ),
        Tree::Binary("||", left, right) => Model::Bool(
            model_truthy(&evaluate_model(left)?) || model_truthy(&evaluate_model(right)?),
        ),
        Tree::Binary(symbol, left, right) => {
            let (a, b) = (evaluate_model(left)?, evaluate_model(right)?);
            match *symbol {
                "==" => Model::Bool(a == b),
                "!=" => Model::Bool(a != b),
                "+" if matches!(a, Model::String(_)) || matches!(b, Model::String(_)) => {
                    Model::String(model_text(&a) + &model_text(&b))
                }
                "<" | "<=" | ">" | ">=" => {
                    let ordering = match (&a, &b) {
                        (Model::Number(a), Model::Number(b)) => a.partial_cmp(b),
                        (Model::String(a), Model::String(b)) => Some(a.cmp(b)),
                        _ => return Err(Type),
                    };
                    Model::Bool(ordering.is_some_and(|ordering| match *symbol {
                        "<" => ordering.is_lt(),
                        "<=" => ordering.is_le(),
                        ">" => ordering.is_gt(),
                        _ => ordering.is_ge(),
                    }))
                }
                _ => {
                    let (a, b) = (number(&a)?, number(&b)?);
                    Model::Number(match *symbol {
                        "+" => a + b,
                        "-" => a - b,
                        "*" => a * b,
                        "/" => a / b,
                        _ => a % b,
                    })
                }
            }
        }
        Tree::Conditional(condition, then, otherwise) => {
            if model_truthy(&evaluate_model(condition)?) {
                evaluate_model(then)?
            } else {
                evaluate_model(otherwise)?
            }
        }
        Tree::Format(value, name, arguments) => {
            let value = evaluate_model(value)?;
            let arguments = arguments
                .iter()
                .map(evaluate_model)
                .collect::<Result<Vec<_>, _>>()?;
            match *name {
                "round" => Model::Number(number(&value)?.round()),
                "abs" => Model::Number(number(&value)?.abs()),
                "min" => Model::Number(number(&value)?.min(number(&arguments[0])?)),
                "clamp" => Model::Number(
                    number(&value)?
                        .max(number(&arguments[0])?)
                        .min(number(&arguments[1])?),
                ),
                "format" => {
                    let value = number(&value)?;
                    let decimals = number(&arguments[0])?.clamp(0.0, 20.0) as usize;
                    Model::String(if value.is_finite() {
                        format!("{value:.decimals$}")
                    } else {
                        model_text(&Model::Number(value))
                    })
                }
                "upper" => match value {
                    Model::String(value) => Model::String(value.to_uppercase()),
                    _ => return Err(Type),
                },
                "len" => match value {
                    Model::String(value) => Model::Number(value.chars().count() as f64),
                    _ => return Err(Type),
                },
                _ => return Err(Formatter),
            }
        }
    })
}

/// The model of a value that an expression computed.
fn model_of(value: &Value<'_>) -> Model {
    match value {
        Value::Null => Model::Null,
        Value::Bool(value) => Model::Bool(*value),
        Value::Number(number) => Model::Number(number.value()),
        Value::String(value) => Model::String(value.to_string()),
        Value::Data(_) => panic!("no data in the random expressions"),
    }
}

#[test]
fn random_expressions_evaluate_as_the_reference_model() {
    let names = model_names();
    let scope = Names(
        names
            .iter()
            .map(|(name, _, value)| (*name, value.clone()))
            .collect(),
    );
    let formatters = Formatters::new();
    let mut random = Random::new(1);
    let mut succeeded = 0;
    for _ in 0..20_000 {
        let tree = random_tree(&mut random, 5);
        let mut source = String::new();
        write_tree(&tree, &mut random, &mut source);
        let expression =
            Expression::parse(&source).unwrap_or_else(|error| panic!("{source}: {error}"));
        let expected = evaluate_model(&tree);
        let actual = expression.evaluate(&scope, &formatters, None);
        match (&expected, &actual) {
            (Ok(expected), Ok(actual)) => {
                let same = match (expected, model_of(actual)) {
                    (Model::Number(a), Model::Number(b)) => {
                        a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
                    }
                    (expected, actual) => *expected == actual,
                };
                assert!(same, "{source}: {expected:?} != {actual:?}");
                let mut text = String::new();
                actual.to_text(&mut text).unwrap();
                assert_eq!(text, model_text(expected), "{source}");
                succeeded += 1;
            }
            (Err(expected), Err(actual)) => assert_eq!(*expected, actual.kind, "{source}"),
            _ => panic!("{source}: {expected:?} != {actual:?}"),
        }
    }
    // Both outcomes are common, so that neither goes untested.
    assert!((5_000..15_000).contains(&succeeded), "{succeeded}");
}
