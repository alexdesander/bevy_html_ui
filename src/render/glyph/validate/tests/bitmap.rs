use crate::render::glyph::{
    BITMAP, GlyphData, MAX_ATLAS_PAGES,
    format::BITMAP_PAGE_SHIFT,
    tests::{assert_invalid, bitmap_blob},
};

#[test]
fn push_bitmap_rejects_each_kind_of_corruption() {
    let float = |value: f32| value.to_bits();
    let negated = |blob: &[u32], index: usize| float(-f32::from_bits(blob[index]));
    let scale = "the atlas scale is not finite with x positive and y negative";
    let outside = "the rectangle maps outside the atlas page";
    type Case<'a> = (&'a dyn Fn(&mut Vec<u32>), &'a str);
    let cases: [Case; 14] = [
        (&|blob| blob.truncate(9), "the bitmap blob is too short"),
        (
            &|blob| blob.push(0),
            "the bitmap blob has words after its last",
        ),
        (&|blob| blob[0] |= 2, "reserved flag bits are set"),
        (
            &|blob| blob[0] = BITMAP | MAX_ATLAS_PAGES << BITMAP_PAGE_SHIFT,
            "the atlas page is beyond the limit",
        ),
        (&|blob| blob[1] = 1, "word 1 of a bitmap blob is not zero"),
        (
            &|blob| blob[2] = float(f32::NAN),
            "the bounds are not finite and ordered",
        ),
        (
            &|blob| blob.swap(3, 5),
            "the bounds are not finite and ordered",
        ),
        (
            &|blob| blob[2] = float(-33.0),
            "the bounds are out of range",
        ),
        (&|blob| blob[6] = negated(blob, 6), scale),
        (&|blob| blob[7] = negated(blob, 7), scale),
        (&|blob| blob[7] = float(f32::NEG_INFINITY), scale),
        (
            &|blob| blob[8] = float(f32::INFINITY),
            "the atlas offset is not finite",
        ),
        (&|blob| blob[8] = float(0.99), outside),
        (&|blob| blob[9] = float(0.01), outside),
    ];
    for (corrupt, rule) in cases {
        let mut data = GlyphData::new();
        let length = data.words().len();
        let mut blob = bitmap_blob();
        corrupt(&mut blob);
        assert_invalid(data.push_bitmap(&blob), rule);
        assert_eq!(data.words().len(), length);
    }
}
