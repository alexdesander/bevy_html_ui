//! Parses the text of an expression into its nodes.
//!
//! The parser goes down one method per level of the grammar, which each
//! method's documentation gives.

use super::{
    Expression, ExpressionError,
    node::{Binary, Node, NodeIndex, TranslateArgument, Unary},
    token::{Token, Tokens},
};
use crate::limits::{MAX_EXPRESSION_BYTES, MAX_EXPRESSION_DEPTH, MAX_FORMATTER_ARGUMENTS};

/// The binary operators from the loosest to the tightest, as in JavaScript.
/// Those of one level associate to the left.
const LEVELS: [&[Binary]; 6] = [
    &[Binary::Or],
    &[Binary::And],
    &[Binary::Equal, Binary::NotEqual],
    &[
        Binary::LessOrEqual,
        Binary::GreaterOrEqual,
        Binary::Less,
        Binary::Greater,
    ],
    &[Binary::Add, Binary::Subtract],
    &[Binary::Multiply, Binary::Divide, Binary::Remainder],
];

/// What parsing a part of an expression gives: its node.
type Parsed = Result<NodeIndex, ExpressionError>;

/// Parses all of `source`.
pub(super) fn parse(source: &str) -> Result<Expression, ExpressionError> {
    if source.len() > MAX_EXPRESSION_BYTES {
        return Err(ExpressionError::new(
            0,
            format!("the expression is longer than {MAX_EXPRESSION_BYTES} bytes"),
        ));
    }
    let mut parser = Parser {
        tokens: Tokens::new(source)?,
        nodes: Vec::new(),
        heights: Vec::new(),
        depth: 0,
        translation_offset: None,
    };
    let root = parser.pipeline()?;
    if parser.tokens.current != Token::End {
        return Err(parser.tokens.unexpected("the end"));
    }
    Ok(Expression {
        names: names(&parser.nodes),
        nodes: parser.nodes,
        root,
        translation_offset: parser.translation_offset,
    })
}

/// The names that `nodes` read, each once.
fn names(nodes: &[Node]) -> Vec<Box<str>> {
    let mut names: Vec<Box<str>> = Vec::new();
    for node in nodes {
        if let Node::Name(name) = node
            && !names.contains(name)
        {
            names.push(name.clone());
        }
    }
    names
}

fn too_deep(offset: usize) -> ExpressionError {
    ExpressionError::new(
        offset,
        format!("the expression nests deeper than {MAX_EXPRESSION_DEPTH} levels"),
    )
}

struct Parser<'s> {
    tokens: Tokens<'s>,
    nodes: Vec<Node>,
    /// How deep the subtree of each node is. Evaluation recurses that deep.
    heights: Vec<usize>,
    /// How deep the parser itself recurses at the moment.
    depth: usize,
    translation_offset: Option<usize>,
}

impl<'s> Parser<'s> {
    /// Adds a node with the operands `children`. `offset` is where its
    /// operator or its only token starts, for the error if it nests too deep.
    fn push(&mut self, node: Node, children: &[NodeIndex], offset: usize) -> Parsed {
        let height = 1 + children
            .iter()
            .map(|&child| self.heights[child as usize])
            .max()
            .unwrap_or(0);
        if height > MAX_EXPRESSION_DEPTH {
            return Err(too_deep(offset));
        }
        self.nodes.push(node);
        self.heights.push(height);
        Ok((self.nodes.len() - 1) as NodeIndex)
    }

    /// Runs `parse` one level deeper.
    fn nested(&mut self, parse: impl FnOnce(&mut Parser<'s>) -> Parsed) -> Parsed {
        if self.depth >= MAX_EXPRESSION_DEPTH {
            return Err(too_deep(self.tokens.start));
        }
        self.depth += 1;
        let node = parse(self);
        self.depth -= 1;
        node
    }

    /// `conditional ( "|" name ( "(" pipeline ( "," pipeline )* ")" )? )*`
    fn pipeline(&mut self) -> Parsed {
        self.nested(|parser| {
            let mut value = parser.conditional()?;
            while parser.tokens.at("|") {
                value = parser.formatter(value)?;
            }
            Ok(value)
        })
    }

    /// The `|` and the formatter that `value` is piped into.
    fn formatter(&mut self, value: NodeIndex) -> Parsed {
        let offset = self.tokens.start;
        self.tokens.advance()?;
        let Token::Name(name) = self.tokens.current.clone() else {
            return Err(self.tokens.unexpected("a formatter's name"));
        };
        self.tokens.advance()?;
        let mut children = vec![value];
        if self.tokens.eat("(")? && !self.tokens.eat(")")? {
            loop {
                if children.len() > MAX_FORMATTER_ARGUMENTS {
                    return Err(ExpressionError::new(
                        self.tokens.start,
                        format!("a formatter takes at most {MAX_FORMATTER_ARGUMENTS} arguments"),
                    ));
                }
                children.push(self.pipeline()?);
                if self.tokens.eat(")")? {
                    break;
                }
                self.tokens.expect(",")?;
            }
        }
        let node = Node::Format {
            value,
            formatter: name.into(),
            arguments: children[1..].into(),
        };
        self.push(node, &children, offset)
    }

    /// `or ( "?" conditional ":" conditional )?`
    fn conditional(&mut self) -> Parsed {
        let condition = self.binary(0)?;
        if !self.tokens.at("?") {
            return Ok(condition);
        }
        let offset = self.tokens.start;
        self.tokens.advance()?;
        let then = self.nested(Parser::conditional)?;
        self.tokens.expect(":")?;
        let otherwise = self.nested(Parser::conditional)?;
        let node = Node::Conditional {
            condition,
            then,
            otherwise,
        };
        self.push(node, &[condition, then, otherwise], offset)
    }

    /// The binary operators of [`LEVELS`] from `level` on. The operands of
    /// the last level are `unary`.
    fn binary(&mut self, level: usize) -> Parsed {
        let mut left = self.operand(level)?;
        loop {
            let Some(&operator) = LEVELS[level]
                .iter()
                .find(|operator| self.tokens.at(operator.symbol()))
            else {
                return Ok(left);
            };
            let offset = self.tokens.start;
            self.tokens.advance()?;
            let right = self.operand(level)?;
            left = self.push(Node::Binary(operator, left, right), &[left, right], offset)?;
        }
    }

    /// An operand of the binary operators of `level`.
    fn operand(&mut self, level: usize) -> Parsed {
        if level + 1 < LEVELS.len() {
            self.binary(level + 1)
        } else {
            self.unary()
        }
    }

    /// `( "-" | "!" )* postfix`
    fn unary(&mut self) -> Parsed {
        let operator = match self.tokens.current {
            Token::Symbol("-") => Unary::Negate,
            Token::Symbol("!") => Unary::Not,
            _ => return self.postfix(),
        };
        let offset = self.tokens.start;
        self.tokens.advance()?;
        let operand = self.nested(Parser::unary)?;
        self.push(Node::Unary(operator, operand), &[operand], offset)
    }

    /// `primary ( "." name | "." integer | "[" pipeline "]" )*`
    fn postfix(&mut self) -> Parsed {
        let mut value = self.primary()?;
        loop {
            let offset = self.tokens.start;
            if self.tokens.eat(".")? {
                let Token::Name(name) = self.tokens.current.clone() else {
                    return Err(self.tokens.unexpected("a field's name"));
                };
                self.tokens.advance()?;
                value = self.push(Node::Field(value, name.into()), &[value], offset)?;
            } else if self.tokens.eat("[")? {
                let index = self.pipeline()?;
                self.tokens.expect("]")?;
                value = self.push(Node::Index(value, index), &[value, index], offset)?;
            } else {
                return Ok(value);
            }
        }
    }

    /// `number | string | name | translation | "(" pipeline ")"`
    fn primary(&mut self) -> Parsed {
        let offset = self.tokens.start;
        let node = match &self.tokens.current {
            Token::Number(number) => Node::Number(*number),
            Token::String(string) => Node::String(string.as_str().into()),
            Token::Name(name) => match name.as_str() {
                "true" => Node::Bool(true),
                "false" => Node::Bool(false),
                "null" => Node::Null,
                _ => Node::Name(name.as_str().into()),
            },
            Token::Symbol("(") => {
                self.tokens.advance()?;
                let inner = self.pipeline()?;
                self.tokens.expect(")")?;
                return Ok(inner);
            }
            _ => return Err(self.tokens.unexpected("a value")),
        };
        self.tokens.advance()?;
        // Without a `(`, `t` is a name like any other.
        if matches!(&node, Node::Name(name) if &**name == "t") && self.tokens.eat("(")? {
            return self.translation(offset);
        }
        self.push(node, &[], offset)
    }

    /// `pipeline ( "," ( name | string ) ":" pipeline )* ")"`, which follows
    /// the `t(` at `offset`.
    fn translation(&mut self, offset: usize) -> Parsed {
        self.translation_offset.get_or_insert(offset);
        let id = self.pipeline()?;
        let mut children = vec![id];
        let mut arguments: Vec<TranslateArgument> = Vec::new();
        while self.tokens.eat(",")? {
            let start = self.tokens.start;
            let (Token::Name(name) | Token::String(name)) = &self.tokens.current else {
                return Err(self.tokens.unexpected("an argument name"));
            };
            let name: Box<str> = name.as_str().into();
            if arguments.iter().any(|known| known.name == name) {
                return Err(ExpressionError::new(
                    start,
                    format!("duplicate argument `{name}` in `t()`"),
                ));
            }
            self.tokens.advance()?;
            self.tokens.expect(":")?;
            let value = self.pipeline()?;
            children.push(value);
            arguments.push(TranslateArgument {
                name,
                value,
                offset: start as u32,
            });
        }
        self.tokens.expect(")")?;
        let node = Node::Translate {
            id,
            arguments: arguments.into(),
        };
        self.push(node, &children, offset)
    }
}
