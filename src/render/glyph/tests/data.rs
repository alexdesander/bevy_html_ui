//! The buffer of blobs.

use super::bitmap_blob;
use crate::render::glyph::{BITMAP, GlyphData, reference, validate::validate};

#[test]
fn the_reserved_blobs_are_there_from_the_start() {
    let data = GlyphData::new();
    assert_eq!(data.words()[0], 0);
    assert_eq!(data.unit_square(), 1);
    assert!(data.tofu() > data.unit_square());
    for offset in [data.unit_square(), data.tofu()] {
        validate(data.blob(offset)).unwrap();
    }
}

#[test]
fn a_partial_glyph_is_left_out_of_the_texture() {
    let data = GlyphData::new();
    let end = data.tofu() as usize;
    assert_eq!(data.fitting_words(end - 1), &[0]);
    assert_eq!(data.fitting_words(end), &data.words()[..end]);
    assert_eq!(
        data.fitting_words(data.words().len() - 1),
        &data.words()[..end]
    );
    assert_eq!(data.fitting_words(data.words().len()), data.words());
}

#[test]
fn the_tofu_box_is_hollow() {
    let data = GlyphData::new();
    let tofu = data.blob(data.tofu());
    let pixel = [1.0 / 64.0; 2];
    assert_eq!(reference::coverage(tofu, [0.12, 0.35], pixel), 1.0);
    assert_eq!(reference::coverage(tofu, [0.35, 0.35], pixel), 0.0);
    assert_eq!(reference::coverage(tofu, [0.35, 0.68], pixel), 1.0);
    assert_eq!(reference::coverage(tofu, [0.7, 0.35], pixel), 0.0);
}

#[test]
fn push_appends_a_valid_blob_and_returns_its_offset() {
    let mut data = GlyphData::new();
    let square = data.words()[data.unit_square() as usize..data.tofu() as usize].to_vec();
    let length = data.words().len();
    assert_eq!(data.push(&square).unwrap() as usize, length);
    assert_eq!(&data.words()[length..], &square[..]);
}

#[test]
fn push_refuses_an_invalid_blob_or_trailing_words() {
    let mut data = GlyphData::new();
    let mut square = data.words()[data.unit_square() as usize..data.tofu() as usize].to_vec();
    let length = data.words().len();
    square.push(0);
    assert!(data.push(&square).is_err());
    square.pop();
    square[0] |= BITMAP;
    assert!(data.push(&square).is_err());
    assert_eq!(data.words().len(), length);
}

#[test]
fn push_bitmap_appends_a_valid_bitmap_blob() {
    let mut data = GlyphData::new();
    let blob = bitmap_blob();
    let length = data.words().len();
    assert_eq!(data.push_bitmap(&blob).unwrap() as usize, length);
    assert_eq!(&data.words()[length..], &blob[..]);
    validate(&blob).unwrap();
    // Neither kind of blob passes for the other.
    assert!(data.push(&blob).is_err());
    let square = data.words()[data.unit_square() as usize..data.tofu() as usize].to_vec();
    assert!(data.push_bitmap(&square).is_err());
}
