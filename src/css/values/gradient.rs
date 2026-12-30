//! `linear-gradient()` and `radial-gradient()`.

use cssparser::Parser;

use super::{
    color::{Color, parse_color},
    keywords::keywords,
    length::{Accept, LengthPercentage, parse_length_percentage},
    number::{parse_angle, write_number},
    position::{Position2, PositionSyntax, parse_position},
};
use crate::{
    css::parsing::{Fail, comma, keyword, optional},
    limits::MAX_COLOR_STOPS,
};

/// A gradient: colors along a line.
#[derive(Clone, PartialEq, Debug)]
pub struct Gradient {
    /// Where the colors go.
    pub line: GradientLine,
    /// The colors, at least one. The first and the last entry are colors, and
    /// no hint follows another one.
    pub stops: Vec<ColorStop>,
}

/// Where a gradient's colors go.
#[derive(Clone, PartialEq, Debug)]
pub enum GradientLine {
    /// Along a line at an angle in degrees: 0 goes up, 90 to the right.
    Angle(f32),
    /// Toward a side or a corner, along x and along y: -1 is left or top, 1 is
    /// right or bottom. At most one of them is 0, which is neither.
    To(i8, i8),
    /// Outward from a center.
    Radial {
        /// The shape on which the end of the line, 100%, lies.
        shape: RadialShape,
        /// Its center.
        center: Position2,
    },
}

/// The ending shape of a radial gradient.
#[derive(Clone, PartialEq, Debug)]
pub enum RadialShape {
    /// A circle or ellipse that reaches as far as `extent` says.
    Extent {
        /// Whether it is a circle.
        circle: bool,
        /// How far it reaches.
        extent: RadialExtent,
    },
    /// A circle of this radius, without a percentage.
    Circle(LengthPercentage),
    /// An ellipse of these radii.
    Ellipse(LengthPercentage, LengthPercentage),
}

/// One entry of a gradient's list of colors.
#[derive(Clone, PartialEq, Debug)]
pub enum ColorStop {
    /// A color. One written with two positions is two of these.
    Color {
        /// The color.
        color: Color,
        /// Where it is on the gradient's line. Without a position, it is
        /// spread evenly between its neighbors.
        position: Option<LengthPercentage>,
    },
    /// Where the colors before and after it are mixed half and half.
    Hint(LengthPercentage),
}

keywords!(
    /// How far a radial gradient without a size reaches.
    RadialExtent {
        ClosestSide = "closest-side",
        FarthestSide = "farthest-side",
        ClosestCorner = "closest-corner",
        FarthestCorner = "farthest-corner",
    }
);

impl Gradient {
    /// The gradient with `length` applied to its lengths and percentages, and
    /// `color` to its colors. `length` also gets whether the value must not be
    /// negative.
    pub(super) fn map(
        &self,
        length: impl Fn(&LengthPercentage, bool) -> LengthPercentage,
        color: impl Fn(Color) -> Color,
    ) -> Gradient {
        let line = match &self.line {
            GradientLine::Radial { shape, center } => GradientLine::Radial {
                shape: match shape {
                    RadialShape::Circle(radius) => RadialShape::Circle(length(radius, true)),
                    RadialShape::Ellipse(x, y) => {
                        RadialShape::Ellipse(length(x, true), length(y, true))
                    }
                    shape @ RadialShape::Extent { .. } => shape.clone(),
                },
                center: Position2 {
                    x: length(&center.x, false),
                    y: length(&center.y, false),
                },
            },
            line => line.clone(),
        };
        let stops = self.stops.iter().map(|stop| match stop {
            ColorStop::Color {
                color: of,
                position,
            } => ColorStop::Color {
                color: color(*of),
                position: position.as_ref().map(|position| length(position, false)),
            },
            ColorStop::Hint(position) => ColorStop::Hint(length(position, false)),
        });
        Gradient {
            line,
            stops: stops.collect(),
        }
    }

    pub(super) fn write_css(&self, out: &mut String) {
        out.push_str(match self.line {
            GradientLine::Radial { .. } => "radial-gradient(",
            _ => "linear-gradient(",
        });
        let start = out.len();
        self.line.write_css(out);
        for stop in &self.stops {
            // Without a line, nothing is in front of the first stop.
            if out.len() > start {
                out.push_str(", ");
            }
            stop.write_css(out);
        }
        out.push(')');
    }
}

impl GradientLine {
    /// Toward the bottom, which is the default.
    const DOWN: GradientLine = GradientLine::To(0, 1);

    /// Writes the line, or nothing for the default one.
    fn write_css(&self, out: &mut String) {
        match self {
            GradientLine::To(0, 1) => {}
            GradientLine::Angle(angle) if *angle == 180.0 => {}
            GradientLine::Angle(angle) => {
                write_number(out, *angle);
                out.push_str("deg");
            }
            GradientLine::To(x, y) => {
                out.push_str("to");
                out.push_str(match x {
                    0 => "",
                    ..0 => " left",
                    _ => " right",
                });
                out.push_str(match y {
                    0 => "",
                    ..0 => " top",
                    _ => " bottom",
                });
            }
            GradientLine::Radial { shape, center } => {
                let start = out.len();
                shape.write_css(out);
                if *center != Position2::CENTER {
                    if out.len() > start {
                        out.push(' ');
                    }
                    out.push_str("at ");
                    center.write_css(out);
                }
            }
        }
    }
}

impl RadialShape {
    /// Writes the shape, or nothing for the default one.
    fn write_css(&self, out: &mut String) {
        match self {
            RadialShape::Extent { circle, extent } => {
                if *circle {
                    out.push_str("circle");
                }
                if *extent != RadialExtent::FarthestCorner {
                    if *circle {
                        out.push(' ');
                    }
                    out.push_str(extent.as_str());
                }
            }
            RadialShape::Circle(radius) => radius.write_css(out),
            RadialShape::Ellipse(x, y) => {
                x.write_css(out);
                out.push(' ');
                y.write_css(out);
            }
        }
    }
}

impl ColorStop {
    fn write_css(&self, out: &mut String) {
        match self {
            ColorStop::Color { color, position } => {
                color.write_css(out);
                if let Some(position) = position {
                    out.push(' ');
                    position.write_css(out);
                }
            }
            ColorStop::Hint(position) => position.write_css(out),
        }
    }
}

/// Parses the arguments of `linear-gradient()`.
pub(super) fn parse_linear_gradient(input: &mut Parser) -> Result<Gradient, Fail> {
    refuse_interpolation(input)?;
    let line = if keyword(input, "to") {
        Some(parse_side_or_corner(input)?)
    } else {
        optional(input, parse_angle)?.map(GradientLine::Angle)
    };
    if line.is_some() {
        refuse_interpolation(input)?;
        input.expect_comma()?;
    }
    Ok(Gradient {
        line: line.unwrap_or(GradientLine::DOWN),
        stops: parse_color_stops(input)?,
    })
}

/// Fails if a color interpolation method such as `in oklab` comes next, which
/// is not supported.
fn refuse_interpolation(input: &mut Parser) -> Result<(), Fail> {
    if keyword(input, "in") {
        return Err(Fail::Unsupported("a color interpolation method".to_owned()));
    }
    Ok(())
}

/// Parses one side, or two sides in either order, after `to`.
fn parse_side_or_corner(input: &mut Parser) -> Result<GradientLine, Fail> {
    let (x, y) = parse_side(input)?;
    let corner = input.try_parse(|input| match parse_side(input)? {
        (other, 0) if x == 0 => Ok((other, y)),
        (0, other) if y == 0 => Ok((x, other)),
        _ => Err(Fail::Invalid),
    });
    let (x, y) = corner.unwrap_or((x, y));
    Ok(GradientLine::To(x, y))
}

/// Parses a side into its direction along x and along y.
fn parse_side(input: &mut Parser) -> Result<(i8, i8), Fail> {
    cssparser::match_ignore_ascii_case! { input.expect_ident()?,
        "left" => Ok((-1, 0)),
        "right" => Ok((1, 0)),
        "top" => Ok((0, -1)),
        "bottom" => Ok((0, 1)),
        _ => Err(Fail::Invalid),
    }
}

/// Parses the arguments of `radial-gradient()`.
pub(super) fn parse_radial_gradient(input: &mut Parser) -> Result<Gradient, Fail> {
    let start = input.position();
    let shape = RadialShapeParts::parse(input)?;
    let mut center = Position2::CENTER;
    if keyword(input, "at") {
        center = parse_position(input, PositionSyntax::Position)?;
        refuse_interpolation(input)?;
    }
    if input.position() != start {
        input.expect_comma()?;
    }
    Ok(Gradient {
        line: GradientLine::Radial {
            shape: shape.shape()?,
            center,
        },
        stops: parse_color_stops(input)?,
    })
}

/// What describes the shape of a radial gradient, as written.
#[derive(Default)]
struct RadialShapeParts {
    /// Whether the keyword is `circle` or `ellipse`, if there is one.
    circle: Option<bool>,
    extent: Option<RadialExtent>,
    /// At most two, and none if there is an extent.
    radii: Vec<LengthPercentage>,
}

impl RadialShapeParts {
    /// Parses the parts, which are all optional and may be in any order.
    fn parse(input: &mut Parser) -> Result<Self, Fail> {
        let mut parts = Self::default();
        loop {
            refuse_interpolation(input)?;
            let sized = parts.extent.is_some() || !parts.radii.is_empty();
            if parts.circle.is_none()
                && let Ok(circle) = input.try_parse(parse_circle_or_ellipse)
            {
                parts.circle = Some(circle);
            } else if !sized && let Ok(extent) = input.try_parse(RadialExtent::parse) {
                parts.extent = Some(extent);
            } else if !sized && let Some(radius) = optional(input, parse_radius)? {
                parts.radii.push(radius);
                parts.radii.extend(optional(input, parse_radius)?);
            } else {
                return Ok(parts);
            }
        }
    }

    /// The shape, if the parts fit together.
    fn shape(self) -> Result<RadialShape, Fail> {
        let percentage =
            |radius: &LengthPercentage| matches!(radius, LengthPercentage::Percentage(_));
        match (&self.radii[..], self.circle) {
            ([], _) => Ok(RadialShape::Extent {
                circle: self.circle.unwrap_or(false),
                extent: self.extent.unwrap_or(RadialExtent::FarthestCorner),
            }),
            ([radius], None | Some(true)) if !percentage(radius) => {
                Ok(RadialShape::Circle(radius.clone()))
            }
            ([x, y], None | Some(false)) => Ok(RadialShape::Ellipse(x.clone(), y.clone())),
            _ => Err(Fail::Invalid),
        }
    }
}

/// Parses `circle` (true) or `ellipse` (false).
fn parse_circle_or_ellipse(input: &mut Parser) -> Result<bool, Fail> {
    cssparser::match_ignore_ascii_case! { input.expect_ident()?,
        "circle" => Ok(true),
        "ellipse" => Ok(false),
        _ => Err(Fail::Invalid),
    }
}

/// Parses a radius. Chromium takes no `calc()` that mixes lengths and
/// percentages.
fn parse_radius(input: &mut Parser) -> Result<LengthPercentage, Fail> {
    match parse_length_percentage(input, Accept::NON_NEGATIVE)? {
        LengthPercentage::Calc(calc) if calc.percentage != 0.0 => Err(Fail::Invalid),
        radius => Ok(radius),
    }
}

/// Parses the colors, positions and hints of a gradient, separated by commas.
fn parse_color_stops(input: &mut Parser) -> Result<Vec<ColorStop>, Fail> {
    let position = |input: &mut Parser| parse_length_percentage(input, Accept::ANY);
    let mut stops = Vec::new();
    loop {
        let hint_fits = matches!(stops.last(), Some(ColorStop::Color { .. }));
        match optional(input, parse_color)? {
            Some(color) => {
                let first = optional(input, position)?;
                let second = match first {
                    Some(_) => optional(input, position)?,
                    None => None,
                };
                stops.push(ColorStop::Color {
                    color,
                    position: first,
                });
                if second.is_some() {
                    stops.push(ColorStop::Color {
                        color,
                        position: second,
                    });
                }
            }
            None if hint_fits => stops.push(ColorStop::Hint(position(input)?)),
            None => return Err(Fail::Invalid),
        }
        if stops.len() > MAX_COLOR_STOPS {
            return Err(Fail::too_many(MAX_COLOR_STOPS, "color stops"));
        }
        if !comma(input) {
            break;
        }
    }
    match stops.last() {
        Some(ColorStop::Color { .. }) => Ok(stops),
        _ => Err(Fail::Invalid),
    }
}
