//! `background` and `background-position`.

use cssparser::Parser;

use super::{fill, initial};
use crate::css::{
    parsing::{Fail, keyword_or, optional, slash},
    properties::{PropertyId, PropertyValue, paint},
    values::{
        BackgroundRepeat, BackgroundSize, BoxArea, Image, LengthPercentage, Position2,
        PositionSyntax, parse_background_repeat, parse_background_size, parse_image, parse_layers,
        parse_position,
    },
};

/// The layers, separated by commas. Only the last one may have a color.
pub(super) fn background(input: &mut Parser) -> Result<Vec<PropertyValue>, Fail> {
    let list = parse_layers(input, BackgroundLayer::parse)?;
    let mut colors = list.iter().rev().map(|layer| layer.color.clone());
    let color = colors.next().flatten();
    if colors.any(|color| color.is_some()) {
        return Err(Fail::Invalid);
    }
    Ok(vec![
        color.unwrap_or_else(|| initial(PropertyId::BackgroundColor)),
        PropertyValue::Images(list.map(|layer| layer.image.clone())),
        PropertyValue::Positions(list.map(|layer| layer.position.x.clone())),
        PropertyValue::Positions(list.map(|layer| layer.position.y.clone())),
        PropertyValue::BackgroundSizes(list.map(|layer| layer.size.clone())),
        PropertyValue::BackgroundRepeats(list.map(|layer| layer.repeat)),
        PropertyValue::BoxAreas(list.map(|layer| layer.origin)),
        PropertyValue::BoxAreas(list.map(|layer| layer.clip)),
    ])
}

/// The positions of the layers along x and along y.
pub(super) fn background_position(input: &mut Parser) -> Result<Vec<PropertyValue>, Fail> {
    let positions = parse_layers(input, layer_position)?;
    Ok(vec![
        PropertyValue::Positions(positions.map(|position| position.x.clone())),
        PropertyValue::Positions(positions.map(|position| position.y.clone())),
    ])
}

fn layer_position(input: &mut Parser) -> Result<Position2, Fail> {
    parse_position(input, PositionSyntax::Background)
}

/// One layer of `background`. Parts that the source leaves out have their
/// initial values.
struct BackgroundLayer {
    image: Image,
    position: Position2,
    size: BackgroundSize,
    repeat: BackgroundRepeat,
    origin: BoxArea,
    clip: BoxArea,
    /// Of the whole background, so only the last layer may have one.
    color: Option<PropertyValue>,
}

impl BackgroundLayer {
    /// An image, a position with a size after `/`, a repetition, one or two
    /// boxes and a color in any order. Each is optional, but one must be
    /// there. The first box is the origin and the last one the clip.
    fn parse(input: &mut Parser) -> Result<BackgroundLayer, Fail> {
        const UNSUPPORTED: &[&str] = &["scroll", "fixed", "local", "text", "border-area"];
        let (mut image, mut position, mut repeat, mut color) = (None, None, None, None);
        let mut size = BackgroundSize::AUTO;
        let mut boxes = Vec::new();
        loop {
            if fill(&mut image, input, parse_image)? {
                continue;
            }
            if fill(&mut position, input, layer_position)? {
                if slash(input) {
                    size = parse_background_size(input)?;
                }
                continue;
            }
            if fill(&mut repeat, input, parse_background_repeat)? {
                continue;
            }
            if boxes.len() < 2
                && let Some(value) = optional(input, BoxArea::parse)?
            {
                boxes.push(value);
                continue;
            }
            if !fill(&mut color, input, paint::color)? {
                break;
            }
        }
        keyword_or(input, UNSUPPORTED, |_| Ok(()))?;
        if image.is_none()
            && position.is_none()
            && repeat.is_none()
            && boxes.is_empty()
            && color.is_none()
        {
            return Err(Fail::Invalid);
        }
        Ok(BackgroundLayer {
            image: image.unwrap_or(Image::None),
            position: position.unwrap_or(Position2 {
                x: LengthPercentage::ZERO_PERCENT,
                y: LengthPercentage::ZERO_PERCENT,
            }),
            size,
            repeat: repeat.unwrap_or(BackgroundRepeat::REPEAT),
            origin: boxes.first().copied().unwrap_or(BoxArea::PaddingBox),
            clip: boxes.last().copied().unwrap_or(BoxArea::BorderBox),
            color,
        })
    }
}
