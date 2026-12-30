//! Random sequences of changes to the tree, the sheets, the viewport and the
//! fonts. After each update, the document must equal a new one.
//!
//! The normal run checks 500 sequences. 2,000 and 50,000 more are behind
//! `#[ignore]`:
//! `cargo test --release --no-default-features --lib -- --ignored random_change_sequences`.

use std::time::Instant;

use super::{
    random_looks::{change_image, change_visuals},
    random_run::RandomRun,
    *,
};
use crate::ImageState;

/// Runs the random sequence `seed`: `steps` updates of one to three random
/// changes each. Compares the document with a new one after each update.
fn sequence(seed: u64, steps: usize) -> Result<(), String> {
    let mut run = RandomRun::new(seed, Random::new(seed), None);
    // From another generator, so that the changes of `run` depend on the seed
    // alone.
    let mut looks = Random::new(!seed);
    for _ in 0..steps {
        run.change_image_states(&mut looks);
        for _ in 0..1 + run.random.below(3) {
            run.mutate();
            run.update_partly();
        }
        // Only half of the seeds change images and other looks.
        if seed % 4 >= 2 {
            for _ in 0..looks.below(4) {
                let change = change_image(&mut looks, run.document.dom_mut(), run.holder);
                run.log.add(change);
            }
            for _ in 0..looks.below(6) {
                let change = change_visuals(&mut looks, run.document.dom_mut(), run.holder);
                run.log.add(change);
            }
            run.checked_update()?;
            settle(&mut run.document);
        }
        run.compared_update()?;
    }
    Ok(())
}

/// Runs `steps` updates on the random document `seed`, and calls `check` after
/// each of them.
///
/// Most updates follow one to three text changes. The others follow any change,
/// and give each image a random size.
pub(crate) fn random_updates(
    seed: u64,
    steps: usize,
    mut check: impl FnMut(&Document) -> Result<(), String>,
) -> Result<(), String> {
    let mut run = RandomRun::new(seed, Random::new(seed), None);
    for _ in 0..steps {
        if run.random.below(4) == 0 {
            run.mutate();
            let used: Vec<_> = run.document.images().map(|image| image.id).collect();
            for id in used {
                let width = 1 + run.random.below(30) as u32;
                let height = 1 + run.random.below(30) as u32;
                run.document
                    .set_image(id, ImageState::Loaded { width, height });
            }
        } else {
            run.change_texts();
        }
        run.document.update(&mut run.fonts.env());
        check(&run.document).map_err(|error| run.log.failure(error))?;
    }
    Ok(())
}

/// Runs `steps` updates of one to three text changes each on the random
/// document `seed`. Compares the document with a new one after each update.
fn text_sequence(seed: u64, steps: usize) -> Result<(), String> {
    let mut run = RandomRun::new(seed, Random::new(seed), None);
    for _ in 0..steps {
        run.change_texts();
        run.compared_update()?;
    }
    Ok(())
}

/// Runs the sequences of `seeds` on all cores, `steps` updates each. Returns
/// the first failure.
fn sequences(seeds: std::ops::Range<u64>, steps: usize) -> Result<(), String> {
    let threads = std::thread::available_parallelism().map_or(1, |count| count.get()) as u64;
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|thread| {
                let seeds = seeds.clone();
                scope.spawn(move || {
                    seeds
                        .filter(|seed| seed % threads == thread)
                        .try_for_each(|seed| sequence(seed, steps))
                })
            })
            .collect();
        workers.into_iter().try_for_each(|worker| {
            worker
                .join()
                .unwrap_or_else(|_| Err(String::from("panicked")))
        })
    })
}

#[test]
fn mixed_updates_paint_the_same_display_list_as_a_whole_build() {
    random_updates(42, 16, |document| {
        if document
            .display_list()
            .same_content(&document.whole_display_list())
        {
            Ok(())
        } else {
            Err("display list differs from a whole build".into())
        }
    })
    .unwrap();
}

#[test]
fn every_update_of_five_hundred_random_text_change_sequences_equals_a_whole_build() {
    for seed in 0..500 {
        if let Err(error) = text_sequence(seed, 8) {
            panic!("{error}");
        }
    }
}

/// Seeds of the longer run whose sequences reach what the first 2,000 do
/// not: a decorated ancestor that starts or stops being a barrier, an
/// atomic inline sized for another line width behind a cached root, an
/// adopted shaped text with other line breaks, and tabs after other breaks.
const DEEP_SEEDS: [u64; 4] = [4_294_986_404, 4_294_995_936, 4_294_994_093, 4_295_011_329];

#[test]
fn every_update_of_five_hundred_random_change_sequences_equals_a_fresh_build() {
    let deep = DEEP_SEEDS.iter().try_for_each(|&seed| sequence(seed, 8));
    if let Err(error) = sequences(0..500, 8).and(deep) {
        panic!("{error}");
    }
}

/// [`every_update_of_five_hundred_random_change_sequences_equals_a_fresh_build`]
/// with 2,000 sequences of 8 updates; run with
/// `cargo test --no-default-features --lib -- --ignored two_thousand_random_change_sequences`.
#[test]
#[ignore]
fn two_thousand_random_change_sequences_equal_fresh_builds() {
    if let Err(error) = sequences(0..2000, 8) {
        panic!("{error}");
    }
}

/// [`every_update_of_five_hundred_random_change_sequences_equals_a_fresh_build`]
/// at length: 50,000 sequences of 8 updates; run with
/// `cargo test --release --no-default-features --lib -- --ignored --nocapture longer_random_change_sequences`.
#[test]
#[ignore]
fn longer_random_change_sequences_equal_fresh_builds() {
    let start = Instant::now();
    if let Err(error) = sequences(1 << 32..(1 << 32) + 50_000, 8) {
        panic!("{error}");
    }
    println!("50,000 sequences of 8 updates: {:?}", start.elapsed());
}

#[test]
fn the_area_around_the_blocks_in_an_inline_element_does_not_depend_on_their_order() {
    // The blocks are met in a hash map's order, which once changed the last
    // bit of this sequence's area one time in two.
    for _ in 0..16 {
        sequence(8_590_646_285, 12).unwrap();
    }
}
