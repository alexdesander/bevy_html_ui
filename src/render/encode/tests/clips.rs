//! Clips and transforms.

use super::*;
use crate::render::text::NO_CLIP;

#[test]
fn a_document_without_transforms_encodes_no_table_of_them() {
    let css = "section { overflow: hidden; height: 30px } div { background: red; height: 9px }";
    let plain = encoded(css, "<section><div>x</div></section>");
    assert!(plain.transforms.is_empty());
    let untransformed = QuadInstance::UNTRANSFORMED;
    assert!(
        plain
            .quads
            .iter()
            .all(|quad| quad.transform == untransformed)
    );
    assert!(plain.clips.iter().all(|clip| clip.chain == 0));
    // An identity transform is left out.
    let identity = encoded(
        &format!("{css} div {{ transform: rotate(0) }}"),
        "<div>x</div>",
    );
    assert!(identity.transforms.is_empty());
    let turned = encoded(
        &format!("{css} div {{ transform: rotate(90deg); transform-origin: 0 0 }}"),
        "<section><div>x</div></section>",
    );
    assert_eq!(turned.transforms.len(), 1);
    assert_eq!(
        turned.transforms[0].forward,
        [0.0, 1.0, -1.0, 0.0, 0.0, 0.0]
    );
    assert_eq!(turned.quads[0].transform, 0);
    assert_eq!(turned.quads[0].rect, plain.quads[0].rect);
}

#[test]
fn a_clip_is_the_rectangle_of_whole_pixels_around_it_and_a_chain_of_the_others() {
    let encoded = encoded(
        "#o { overflow: hidden; width: 40px; height: 30px } \
         #i { overflow: hidden; width: 20px; height: 10px; transform: rotate(45deg) } \
         #r { overflow: hidden; width: 10px; height: 10px; border-radius: 5px }",
        "<div id=\"o\"><div id=\"i\">XXXX<div id=\"r\">X</div></div></div>",
    );
    let whole = [0.0, 0.0, 40.0, 30.0];
    let [plain, turned, round] = encoded.clips[..] else {
        panic!("{:?}", encoded.clips)
    };
    assert_eq!(plain, ClipRecord::new(whole, 0));
    // First the turned clip, then the round one, which links to the first.
    assert_eq!(turned, ClipRecord::new(whole, 1));
    assert_eq!(round, ClipRecord::new(whole, 20));
    assert_eq!(encoded.data[18], 0);
    assert_eq!(encoded.data[19 + 18], 1);
    let numbers = |start: usize| {
        encoded.data[start..start + 12]
            .iter()
            .map(|&word| f32::from_bits(word))
            .collect::<Vec<_>>()
    };
    assert_eq!(numbers(0)[..4], [0.0, 0.0, 20.0, 10.0]);
    assert_eq!(numbers(0)[4..], [0.0; 8]);
    assert_eq!(numbers(19)[..4], [0.0, 10.0, 10.0, 20.0]);
    assert_eq!(numbers(19)[4..], [5.0; 8]);
    // Text takes both clips, and has none in its own space.
    let [outer, inner] = encoded.blocks[..] else {
        panic!("{:?}", encoded.blocks)
    };
    assert_eq!((outer.clip_local, outer.clip_pixels), (NO_CLIP, whole));
    assert_eq!((inner.clip_local, inner.clip_pixels), (NO_CLIP, whole));
    let chains: Vec<u32> = encoded.glyphs.iter().map(|glyph| glyph.clip).collect();
    assert_eq!(chains, [1, 1, 1, 1, 20]);
}

#[test]
fn a_document_without_round_or_turned_clips_has_no_chains() {
    let encoded = encoded(
        "#o { overflow: hidden; width: 40px; height: 30px; transform: translate(3px, 4px) } \
         #i { overflow: hidden; width: 20px; height: 40px; background: red }",
        "<div id=\"o\"><div id=\"i\">XXXX</div></div>",
    );
    assert_eq!(
        encoded.clips,
        [
            ClipRecord::new([3.0, 4.0, 43.0, 34.0], 0),
            ClipRecord::new([3.0, 4.0, 23.0, 34.0], 0)
        ]
    );
    assert!(encoded.data.is_empty());
    assert!(encoded.glyphs.iter().all(|glyph| glyph.clip == 0));
}
