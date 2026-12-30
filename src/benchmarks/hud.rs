//! The HUD of a game, in which ten values change in every frame.

use std::time::{Duration, Instant};

use super::{HudSources, VIEWPORT, hud_document, limits::*, measure::*};
use crate::{Document, Formatters, Viewport, dump, test_support::TestFonts};

/// Measures whole frames of the HUD, from the bindings to the encoding.
///
/// - A frame in which the ten live values change. It paints and encodes only
///   what changed.
/// - A frame without a change. It does no work.
#[test]
#[ignore]
fn the_hud_benchmark_meets_the_performance_targets() {
    let mut fonts = TestFonts::ahem();
    let mut sources = HudSources::new();
    let formatters = Formatters::new();
    let mut document = hud_document();
    document.set_parallel(compute_pool());
    assert_eq!(document.update_bindings(&sources, &formatters), Vec::new());
    assert_eq!(document.update(&mut fonts.env()), Vec::new());
    let elements = element_count(&document);
    let items = document.display_list().items.len();

    let mut encoding = Encoding::new(&document);
    let changing = measure_changes(&mut document, &mut sources, &mut encoding, &mut fonts);
    check_against_new_document(&document, &sources, &mut fonts);
    encoding.check(&document);

    let work = *document.work();
    let unchanged = median_of(1000, |_| {
        document.update_bindings(&sources, &formatters);
        document.update(&mut fonts.env());
        assert!(encoding.is_current(&document));
    });
    assert_eq!(*document.work(), work, "a frame without a change did work");

    println!("HUD benchmark: {elements} elements, 30 bindings, {items} display items, Ahem");
    changing.print();
    println!("frame without a change: {unchanged:.1?} (median of 1,000, no work)");
    let Changing {
        frame,
        repainted,
        patched,
        ..
    } = changing;
    assert!(
        repainted == 1000,
        "only {repainted} of 1,000 HUD frames were painted by patching"
    );
    assert!(
        patched == 1000,
        "only {patched} of 1,000 HUD frames were encoded by patching"
    );
    assert!(
        frame <= HUD_FRAME,
        "a HUD frame took {frame:?}, more than {HUD_FRAME:?}"
    );
    assert!(
        unchanged < UNCHANGED,
        "a HUD frame without a change took {unchanged:?}, not under {UNCHANGED:?}"
    );
}

/// The median times of 1,000 frames in which the live values change.
struct Changing {
    frame: Duration,
    bindings: Duration,
    update: Timed,
    encode: Duration,
    /// How many frames painted only what changed.
    repainted: usize,
    /// How many frames encoded only what changed.
    patched: usize,
}

impl Changing {
    fn print(&self) {
        let Changing {
            frame,
            bindings,
            update,
            encode,
            repainted,
            patched,
        } = self;
        let start = format!(
            "frame with 10 changed values: {frame:.1?} (median of 1,000; bindings {bindings:.1?}, \
             update {:.1?} ({})",
            update.total,
            update.phases()
        );
        if cfg!(feature = "plugin") {
            println!(
                "{start}, encode {encode:.1?}; {repainted} of 1,000 painted and \
                 {patched} encoded by patching)"
            );
        } else {
            println!("{start}; {repainted} of 1,000 painted by patching)");
        }
    }
}

fn measure_changes(
    document: &mut Document,
    sources: &mut HudSources,
    encoding: &mut Encoding,
    fonts: &mut TestFonts,
) -> Changing {
    let formatters = Formatters::new();
    let (mut frames, mut bindings, mut updates, mut encodes) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut repainted, mut patched) = (0, 0);
    for _ in 0..1000 {
        sources.advance();
        let evaluated = document.work().evaluated;
        let revision = document.display_list().revision;
        mark_phases();
        let begin = Instant::now();
        document.update_bindings(sources, &formatters);
        let bound = Instant::now();
        document.update(&mut fonts.env());
        let updated = Instant::now();
        let change = document.display_list().change.as_ref();
        repainted += usize::from(change.is_some_and(|change| change.from == revision));
        patched += usize::from(encoding.update(document));
        let end = Instant::now();
        frames.push(end - begin);
        bindings.push(bound - begin);
        updates.push(take_phases(bound, updated - bound));
        encodes.push(end - updated);
        assert_eq!(
            document.work().evaluated - evaluated,
            10,
            "a frame evaluated other bindings than the live ones"
        );
    }
    Changing {
        frame: median(&mut frames),
        bindings: median(&mut bindings),
        update: Timed::median(&updates),
        encode: median(&mut encodes),
        repainted,
        patched,
    }
}

/// Checks that a new document with the same data shows the same.
fn check_against_new_document(document: &Document, sources: &HudSources, fonts: &mut TestFonts) {
    let mut fresh = hud_document();
    fresh.update_bindings(sources, &Formatters::new());
    fresh.update(&mut fonts.env());
    assert_eq!(dump::tree(document.dom()), dump::tree(fresh.dom()));
    assert_eq!(dump::display_list(document), dump::display_list(&fresh));
}

#[test]
fn every_hud_frame_lays_out_and_paints_what_a_fresh_build_does() {
    let mut fonts = TestFonts::ahem();
    let (mut sources, formatters) = (HudSources::new(), Formatters::new());
    let mut document = hud_document();
    document.update_bindings(&sources, &formatters);
    document.update(&mut fonts.env());
    let narrow = Viewport {
        width: 640.0,
        height: 480.0,
        scale: 1.5,
    };
    for frame in 0..240 {
        sources.advance();
        // Two resizes on the way, so that the frames after them start from what
        // a resize kept.
        match frame {
            80 => document.set_viewport(narrow),
            160 => document.set_viewport(VIEWPORT),
            _ => {}
        }
        document.update_bindings(&sources, &formatters);
        document.update(&mut fonts.env());
        let mut fresh = hud_document();
        fresh.set_viewport(document.viewport());
        fresh.update_bindings(&sources, &formatters);
        fresh.update(&mut fonts.env());
        assert_eq!(dump::boxes(&document), dump::boxes(&fresh), "frame {frame}");
        assert_eq!(
            dump::display_list(&document),
            dump::display_list(&fresh),
            "frame {frame}"
        );
    }
}
