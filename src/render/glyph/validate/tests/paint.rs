use crate::render::glyph::{
    GlyphData,
    format::{
        EXTEND_REPEAT, MAX_STOPS, PAINT_EXTEND_SHIFT, PAINT_HEADER_WORDS, PAINT_RADIAL,
        PAINT_STOP_WORDS, PAINT_STOPS_SHIFT,
    },
    tests::{BLACK, WHITE, assert_invalid, paint_blob},
};

#[test]
fn push_paint_rejects_each_kind_of_corruption() {
    let blob = paint_blob(
        PAINT_RADIAL,
        EXTEND_REPEAT,
        [0.5, 0.0, 0.1, 0.4],
        0b10,
        &[(0.0, BLACK), (0.5, [0.0, 0.0, 0.0, 1.0]), (1.0, WHITE)],
    );
    let reject = |corrupt: &dyn Fn(&mut Vec<u32>), rule: &str| {
        let mut corrupted = blob.clone();
        corrupt(&mut corrupted);
        let mut data = GlyphData::new();
        let length = data.words().len();
        assert_invalid(data.push_paint(&corrupted), rule);
        assert_eq!(data.words().len(), length);
    };
    let nan = f32::NAN.to_bits();
    reject(
        &|blob| blob.truncate(11),
        "the paint blob is shorter than its header",
    );
    reject(&|blob| blob[0] |= 1 << 16, "reserved paint bits are set");
    reject(&|blob| blob[0] &= !0xF, "the paint kind is unknown");
    reject(&|blob| blob[0] |= 4, "the paint kind is unknown");
    reject(
        &|blob| blob[0] |= 3 << PAINT_EXTEND_SHIFT,
        "the extend mode is unknown",
    );
    for count in [0, 1, MAX_STOPS as u32 + 1] {
        reject(
            &|blob| blob[0] = blob[0] & 0xFF | count << PAINT_STOPS_SHIFT,
            "the stop count is outside 2 to the limit",
        );
    }
    reject(
        &|blob| blob[3] = nan,
        "the affine or the parameters are not finite",
    );
    reject(
        &|blob| blob[10] = f32::INFINITY.to_bits(),
        "the affine or the parameters are not finite",
    );
    reject(
        &|blob| blob[11] = 0b1000,
        "the color mask names stops that do not exist",
    );
    reject(
        &|blob| blob.truncate(blob.len() - 1),
        "the paint blob is shorter than its stops",
    );
    reject(
        &|blob| blob.push(0),
        "the paint blob has words after its last stop",
    );
    let stop = |index: usize| PAINT_HEADER_WORDS + index * PAINT_STOP_WORDS;
    reject(
        &|blob| blob.swap(stop(0), stop(2)),
        "the stop offsets are not ascending in [0, 1]",
    );
    reject(
        &|blob| blob[stop(2)] = 1.5f32.to_bits(),
        "the stop offsets are not ascending in [0, 1]",
    );
    reject(
        &|blob| blob[stop(0)] = (-0.5f32).to_bits(),
        "the stop offsets are not ascending in [0, 1]",
    );
    reject(
        &|blob| blob[stop(1)] = nan,
        "the stop offsets are not ascending in [0, 1]",
    );
    reject(
        &|blob| blob[stop(1) + 2] = nan,
        "a stop color is outside [0, 1]",
    );
    reject(
        &|blob| blob[stop(2) + 4] = 1.01f32.to_bits(),
        "a stop color is outside [0, 1]",
    );
    reject(
        &|blob| blob[stop(0) + 1] = (-0.01f32).to_bits(),
        "a stop color is outside [0, 1]",
    );
}
