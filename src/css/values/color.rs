//! Colors: names, hex, `rgb()`, `hsl()`, `transparent` and `currentcolor`.

use std::fmt::Write;

use cssparser::{
    Parser, Token,
    color::{
        clamp_floor_256_f32, clamp_unit_f32, parse_hash_color, parse_named_color,
        serialize_color_alpha,
    },
};

use super::number::{finite, parse_angle_unit, refuse_math, refuse_math_but_percentages};
use crate::css::parsing::{Fail, comma, nested, one_of, slash};

/// A color in sRGB with straight alpha, or the element's `color`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Color {
    /// Channels and alpha as bytes. Chromium keeps the colors of these
    /// syntaxes in bytes too: an alpha of 0.123 reads back as 0.12, and one of
    /// 0.999 as opaque.
    Rgba {
        /// Red.
        r: u8,
        /// Green.
        g: u8,
        /// Blue.
        b: u8,
        /// Alpha: 0 is transparent, 255 opaque.
        a: u8,
    },
    /// `currentcolor`: the element's `color`.
    CurrentColor,
}

impl Color {
    /// `transparent`.
    pub const TRANSPARENT: Color = Color::Rgba {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    /// Opaque black.
    pub const BLACK: Color = Color::Rgba {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };

    /// `rgb(r, g, b)`, or `rgba(r, g, b, a)` if not opaque, as Chromium
    /// serializes computed colors.
    pub(crate) fn write_css(self, out: &mut String) {
        let Color::Rgba { r, g, b, a } = self else {
            out.push_str("currentcolor");
            return;
        };
        let function = if a == 255 { "rgb" } else { "rgba" };
        let _ = write!(out, "{function}({r}, {g}, {b}");
        // Nothing if opaque, else the shortest of two or three decimals that
        // gives the same byte.
        let _ = serialize_color_alpha(out, Some(f32::from(a) / 255.0), true);
        out.push(')');
    }
}

/// The color functions of CSS that are not supported.
const UNSUPPORTED_FUNCTIONS: &[&str] = &[
    "hwb",
    "lab",
    "lch",
    "oklab",
    "oklch",
    "color",
    "color-mix",
    "light-dark",
    "contrast-color",
    "device-cmyk",
];

/// The system colors, which are not supported.
const SYSTEM_COLORS: &[&str] = &[
    "accentcolor",
    "accentcolortext",
    "activetext",
    "buttonborder",
    "buttonface",
    "buttontext",
    "canvas",
    "canvastext",
    "field",
    "fieldtext",
    "graytext",
    "highlight",
    "highlighttext",
    "linktext",
    "mark",
    "marktext",
    "selecteditem",
    "selecteditemtext",
    "visitedtext",
];

/// Parses a color.
pub(crate) fn parse_color(input: &mut Parser) -> Result<Color, Fail> {
    let token = input.next()?.clone();
    match token {
        Token::Ident(ref name) => color_of_name(name),
        Token::Hash(ref value) | Token::IDHash(ref value) => {
            let (r, g, b, a) = parse_hash_color(value.as_bytes()).map_err(|()| Fail::Invalid)?;
            let a = clamp_unit_f32(a);
            Ok(Color::Rgba { r, g, b, a })
        }
        Token::Function(ref name) => {
            if one_of(name, &["rgb", "rgba"]) {
                nested(input, parse_rgb_arguments)
            } else if one_of(name, &["hsl", "hsla"]) {
                nested(input, parse_hsl_arguments)
            } else if one_of(name, UNSUPPORTED_FUNCTIONS) {
                Err(Fail::unsupported_function(name))
            } else {
                Err(Fail::Invalid)
            }
        }
        _ => Err(Fail::Invalid),
    }
}

fn color_of_name(name: &str) -> Result<Color, Fail> {
    if name.eq_ignore_ascii_case("currentcolor") {
        return Ok(Color::CurrentColor);
    }
    if name.eq_ignore_ascii_case("transparent") {
        return Ok(Color::TRANSPARENT);
    }
    if let Ok((r, g, b)) = parse_named_color(name) {
        return Ok(Color::Rgba { r, g, b, a: 255 });
    }
    if one_of(name, SYSTEM_COLORS) {
        return Err(Fail::unsupported_keyword(name));
    }
    Err(Fail::Invalid)
}

/// One argument of a color function.
#[derive(Clone, Copy, PartialEq)]
enum Component {
    Number(f32),
    /// A fraction: `50%` is `0.5`.
    Percentage(f32),
    None,
}

/// How the arguments of a color function are written.
#[derive(Clone, Copy, PartialEq)]
enum Syntax {
    /// Separated by commas, also before the alpha.
    Legacy,
    /// Separated by whitespace, with a `/` before the alpha. Only here an
    /// argument may be `none`.
    Modern,
}

impl Syntax {
    fn takes_none(self, name: &str) -> bool {
        self == Syntax::Modern && name.eq_ignore_ascii_case("none")
    }

    /// Parses the alpha. Without one the color is opaque.
    fn parse_alpha(self, input: &mut Parser) -> Result<u8, Fail> {
        let separated = match self {
            Syntax::Legacy => comma(input),
            Syntax::Modern => slash(input),
        };
        if !separated {
            return Ok(255);
        }
        Ok(match Component::parse(input, self)? {
            Component::Number(value) | Component::Percentage(value) => {
                clamp_unit_f32(value.clamp(0.0, 1.0))
            }
            Component::None => 0,
        })
    }
}

impl Component {
    fn parse(input: &mut Parser, syntax: Syntax) -> Result<Component, Fail> {
        refuse_math_but_percentages(input, "in a color")?;
        match *input.next()? {
            Token::Number { value, .. } => Ok(Component::Number(finite(value))),
            Token::Percentage { unit_value, .. } => Ok(Component::Percentage(finite(unit_value))),
            Token::Ident(ref name) if syntax.takes_none(name) => Ok(Component::None),
            _ => Err(Fail::Invalid),
        }
    }

    fn same_kind(self, other: Component) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }
}

fn parse_rgb_arguments(input: &mut Parser) -> Result<Color, Fail> {
    // Without a comma after it, the first argument has the modern syntax.
    let red = Component::parse(input, Syntax::Modern)?;
    let (green, blue, a) = if red != Component::None && comma(input) {
        let green = Component::parse(input, Syntax::Legacy)?;
        input.expect_comma()?;
        let blue = Component::parse(input, Syntax::Legacy)?;
        if !red.same_kind(green) || !red.same_kind(blue) {
            return Err(Fail::Invalid);
        }
        (green, blue, Syntax::Legacy.parse_alpha(input)?)
    } else {
        let green = Component::parse(input, Syntax::Modern)?;
        let blue = Component::parse(input, Syntax::Modern)?;
        (green, blue, Syntax::Modern.parse_alpha(input)?)
    };
    let channel = |component: Component| match component {
        Component::Number(value) => clamp_floor_256_f32(value),
        Component::Percentage(fraction) => clamp_unit_f32(fraction.clamp(0.0, 1.0)),
        Component::None => 0,
    };
    Ok(Color::Rgba {
        r: channel(red),
        g: channel(green),
        b: channel(blue),
        a,
    })
}

/// The arguments of `hsl()`.
struct Hsl {
    /// In degrees, from 0 to 360.
    hue: f32,
    saturation: Component,
    lightness: Component,
    alpha: u8,
}

fn parse_hsl_arguments(input: &mut Parser) -> Result<Color, Fail> {
    let start = input.state();
    let hsl = match Hsl::parse_legacy(input) {
        Ok(hsl) => hsl,
        Err(_) => {
            input.reset(&start);
            Hsl::parse_modern(input)?
        }
    };
    Ok(hsl.to_color())
}

impl Hsl {
    fn parse_legacy(input: &mut Parser) -> Result<Hsl, Fail> {
        let hue = parse_hue(input, Syntax::Legacy)?;
        input.expect_comma()?;
        let saturation = Component::parse(input, Syntax::Legacy)?;
        input.expect_comma()?;
        let lightness = Component::parse(input, Syntax::Legacy)?;
        if !matches!(saturation, Component::Percentage(_))
            || !matches!(lightness, Component::Percentage(_))
        {
            return Err(Fail::Invalid);
        }
        Ok(Hsl {
            hue,
            saturation,
            lightness,
            alpha: Syntax::Legacy.parse_alpha(input)?,
        })
    }

    fn parse_modern(input: &mut Parser) -> Result<Hsl, Fail> {
        Ok(Hsl {
            hue: parse_hue(input, Syntax::Modern)?,
            saturation: Component::parse(input, Syntax::Modern)?,
            lightness: Component::parse(input, Syntax::Modern)?,
            alpha: Syntax::Modern.parse_alpha(input)?,
        })
    }

    fn to_color(&self) -> Color {
        let fraction = |component: Component| match component {
            Component::Number(value) => (value / 100.0).clamp(0.0, 1.0),
            Component::Percentage(fraction) => fraction.clamp(0.0, 1.0),
            Component::None => 0.0,
        };
        let [r, g, b] = hsl_to_rgb(
            self.hue,
            fraction(self.saturation),
            fraction(self.lightness),
        );
        Color::Rgba {
            r: clamp_unit_f32(r),
            g: clamp_unit_f32(g),
            b: clamp_unit_f32(b),
            a: self.alpha,
        }
    }
}

/// Parses a hue, a number or an angle, into degrees from 0 to 360.
fn parse_hue(input: &mut Parser, syntax: Syntax) -> Result<f32, Fail> {
    refuse_math(input, "in a color")?;
    let degrees = match *input.next()? {
        Token::Number { value, .. } => value,
        Token::Dimension {
            value, ref unit, ..
        } => parse_angle_unit(value, unit).ok_or(Fail::Invalid)?,
        Token::Ident(ref name) if syntax.takes_none(name) => 0.0,
        _ => return Err(Fail::Invalid),
    };
    Ok(if degrees.is_finite() {
        degrees.rem_euclid(360.0)
    } else {
        0.0
    })
}

/// Converts as CSS Color 4 says. The hue is in degrees from 0 to 360. The
/// others and the channels are from 0 to 1.
fn hsl_to_rgb(hue: f32, saturation: f32, lightness: f32) -> [f32; 3] {
    let channel = |n: f32| {
        let k = (n + hue / 30.0).rem_euclid(12.0);
        let a = saturation * lightness.min(1.0 - lightness);
        lightness - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    [channel(0.0), channel(8.0), channel(4.0)]
}
