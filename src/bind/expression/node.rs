//! The nodes that a parsed expression is made of.

/// The place of a node in [`Expression::nodes`](super::Expression).
pub(in crate::bind) type NodeIndex = u32;

/// A part of an expression. Its operands are other nodes, which come before
/// it in the list of nodes.
#[derive(Clone, Debug)]
pub(super) enum Node {
    Null,
    Bool(bool),
    Number(f64),
    String(Box<str>),
    /// A name that the scope resolves.
    Name(Box<str>),
    /// `value.field`, also `value.0`.
    Field(NodeIndex, Box<str>),
    /// `value[index]`.
    Index(NodeIndex, NodeIndex),
    Unary(Unary, NodeIndex),
    Binary(Binary, NodeIndex, NodeIndex),
    /// `condition ? then : otherwise`.
    Conditional {
        condition: NodeIndex,
        then: NodeIndex,
        otherwise: NodeIndex,
    },
    /// `value | formatter(arguments)`.
    Format {
        value: NodeIndex,
        formatter: Box<str>,
        arguments: Box<[NodeIndex]>,
    },
    /// `t(id, name: value)`.
    Translate {
        id: NodeIndex,
        arguments: Box<[TranslateArgument]>,
    },
}

/// A named argument of `t()`.
#[derive(Clone, Debug)]
pub(super) struct TranslateArgument {
    pub(super) name: Box<str>,
    pub(super) value: NodeIndex,
    /// The byte offset of the name in the source, for messages.
    pub(super) offset: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Unary {
    Negate,
    Not,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Binary {
    Multiply,
    Divide,
    Remainder,
    Add,
    Subtract,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    Equal,
    NotEqual,
    And,
    Or,
}

impl Binary {
    /// The operator as an expression writes it.
    pub(super) fn symbol(self) -> &'static str {
        match self {
            Binary::Multiply => "*",
            Binary::Divide => "/",
            Binary::Remainder => "%",
            Binary::Add => "+",
            Binary::Subtract => "-",
            Binary::Less => "<",
            Binary::LessOrEqual => "<=",
            Binary::Greater => ">",
            Binary::GreaterOrEqual => ">=",
            Binary::Equal => "==",
            Binary::NotEqual => "!=",
            Binary::And => "&&",
            Binary::Or => "||",
        }
    }
}
