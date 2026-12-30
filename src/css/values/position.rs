//! Positions in an area: `background-position`, `object-position`,
//! `transform-origin` and the centers of radial gradients.

use cssparser::Parser;

use super::{
    calc,
    length::{Accept, LengthPercentage, parse_length_percentage},
};
use crate::css::parsing::{Fail, optional};

/// A position in an area. Percentages are of the room that is left in the
/// area, as `background-position` says.
#[derive(Clone, PartialEq, Debug)]
pub struct Position2 {
    /// From the left.
    pub x: LengthPercentage,
    /// From the top.
    pub y: LengthPercentage,
}

impl Position2 {
    /// `center`.
    pub const CENTER: Position2 = Position2 {
        x: LengthPercentage::Percentage(0.5),
        y: LengthPercentage::Percentage(0.5),
    };

    pub(crate) fn write_css(&self, out: &mut String) {
        self.x.write_css(out);
        out.push(' ');
        self.y.write_css(out);
    }
}

/// Which positions a property accepts. They differ in how many components, the
/// keywords and offsets, a position may have.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PositionSyntax {
    /// One, two or four, as `<position>` says.
    Position,
    /// One to four, as `<bg-position>` says.
    Background,
    /// One or two, as `transform-origin` takes them.
    TwoParts,
}

/// The side, or the center, that a keyword of a position names.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
    Center,
}

impl Side {
    fn parse(input: &mut Parser) -> Result<Side, Fail> {
        cssparser::match_ignore_ascii_case! { input.expect_ident()?,
            "left" => Ok(Side::Left),
            "right" => Ok(Side::Right),
            "top" => Ok(Side::Top),
            "bottom" => Ok(Side::Bottom),
            "center" => Ok(Side::Center),
            _ => Err(Fail::Invalid),
        }
    }

    /// Whether it is a position along x, as `center` is too.
    fn horizontal(self) -> bool {
        matches!(self, Side::Left | Side::Right | Side::Center)
    }

    /// Whether it is a position along y, as `center` is too.
    fn vertical(self) -> bool {
        matches!(self, Side::Top | Side::Bottom | Side::Center)
    }

    /// The position `offset` inward from the side.
    fn position(self, offset: Option<LengthPercentage>) -> LengthPercentage {
        match (self, offset) {
            (Side::Center, _) => LengthPercentage::Percentage(0.5),
            (Side::Left | Side::Top, offset) => offset.unwrap_or(LengthPercentage::ZERO_PERCENT),
            (Side::Right | Side::Bottom, None) => LengthPercentage::Percentage(1.0),
            (Side::Right | Side::Bottom, Some(offset)) => calc::from_end(&offset),
        }
    }
}

/// A side and the distance from it.
type SideOffset = (Side, Option<LengthPercentage>);

/// A component of a position.
enum Part {
    Side(Side),
    Offset(LengthPercentage),
}

/// Parses a position along both axes.
pub(crate) fn parse_position(
    input: &mut Parser,
    syntax: PositionSyntax,
) -> Result<Position2, Fail> {
    let most = match syntax {
        PositionSyntax::Position | PositionSyntax::Background => 4,
        PositionSyntax::TwoParts => 2,
    };
    let mut parts = Vec::new();
    while parts.len() < most {
        if let Ok(side) = input.try_parse(Side::parse) {
            parts.push(Part::Side(side));
        } else if let Some(offset) =
            optional(input, |input| parse_length_percentage(input, Accept::ANY))?
        {
            parts.push(Part::Offset(offset));
        } else {
            break;
        }
    }
    position_of(&parts, syntax == PositionSyntax::Background)
}

/// The position that `parts` stand for. Three parts are valid only with
/// `three`.
fn position_of(parts: &[Part], three: bool) -> Result<Position2, Fail> {
    let center = LengthPercentage::Percentage(0.5);
    let (x, y) = match parts {
        [Part::Offset(x)] => (x.clone(), center),
        [Part::Side(side)] if side.horizontal() => (side.position(None), center),
        [Part::Side(side)] => (center, side.position(None)),
        [Part::Offset(x), Part::Offset(y)] => (x.clone(), y.clone()),
        [Part::Side(x), Part::Offset(y)] if x.horizontal() => (x.position(None), y.clone()),
        [Part::Offset(x), Part::Side(y)] if y.vertical() => (x.clone(), y.position(None)),
        [Part::Side(a), Part::Side(b)] => return two_sides((*a, None), (*b, None)),
        [Part::Side(a), Part::Offset(offset), Part::Side(b)] if three && *a != Side::Center => {
            return two_sides((*a, Some(offset.clone())), (*b, None));
        }
        [Part::Side(a), Part::Side(b), Part::Offset(offset)] if three && *b != Side::Center => {
            return two_sides((*a, None), (*b, Some(offset.clone())));
        }
        [
            Part::Side(a),
            Part::Offset(from_a),
            Part::Side(b),
            Part::Offset(from_b),
        ] if *a != Side::Center && *b != Side::Center => {
            return two_sides((*a, Some(from_a.clone())), (*b, Some(from_b.clone())));
        }
        _ => return Err(Fail::Invalid),
    };
    Ok(Position2 { x, y })
}

/// The position of two sides, one per axis, in either order.
fn two_sides((a, from_a): SideOffset, (b, from_b): SideOffset) -> Result<Position2, Fail> {
    if a.horizontal() && b.vertical() {
        Ok(Position2 {
            x: a.position(from_a),
            y: b.position(from_b),
        })
    } else if a.vertical() && b.horizontal() {
        Ok(Position2 {
            x: b.position(from_b),
            y: a.position(from_a),
        })
    } else {
        Err(Fail::Invalid)
    }
}

/// Parses a position along x.
pub(crate) fn parse_position_x(input: &mut Parser) -> Result<LengthPercentage, Fail> {
    parse_axis_position(input, Side::horizontal)
}

/// Parses a position along y.
pub(crate) fn parse_position_y(input: &mut Parser) -> Result<LengthPercentage, Fail> {
    parse_axis_position(input, Side::vertical)
}

/// Parses a position along one axis, which `on_axis` tells the sides of.
fn parse_axis_position(
    input: &mut Parser,
    on_axis: fn(Side) -> bool,
) -> Result<LengthPercentage, Fail> {
    let offset = |input: &mut Parser| parse_length_percentage(input, Accept::ANY);
    let Ok(side) = input.try_parse(Side::parse) else {
        return offset(input);
    };
    if !on_axis(side) {
        return Err(Fail::Invalid);
    }
    let offset = match side {
        Side::Center => None,
        _ => optional(input, offset)?,
    };
    Ok(side.position(offset))
}
