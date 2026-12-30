//! Measures frames of the HUD benchmark.

use std::time::Duration;

use bevy::platform::time::Instant;

use super::Renderer;
use crate::{
    Document, Formatters,
    benchmarks::{HudSources, hud_document},
    render::{encode::Encoded, gpu::DocumentGpu},
};

/// The HUD, whose data changes with every frame.
struct Hud {
    document: Document,
    sources: HudSources,
    formatters: Formatters,
}

impl Hud {
    /// Changes the data, and brings `encoded` up to date with it.
    fn frame(&mut self, renderer: &mut Renderer, encoded: &mut Encoded) {
        encoded.clear_changes();
        self.sources.advance();
        self.document
            .update_bindings(&self.sources, &self.formatters);
        self.document.update(&mut renderer.env());
        assert!(renderer.patch(encoded, &self.document));
    }
}

impl Renderer {
    /// How long a frame of the HUD takes, in microseconds: from the change of
    /// the data to the end of encoding, then the upload, then recording and
    /// submitting the draw calls. The first is a median, the others are means.
    pub fn hud_timings(&mut self) -> [f64; 3] {
        let mut hud = Hud {
            document: hud_document(),
            sources: HudSources::new(),
            formatters: Formatters::new(),
        };
        let problems = hud.document.update_bindings(&hud.sources, &hud.formatters);
        assert!(problems.is_empty());
        assert!(hud.document.update(&mut self.env()).is_empty());
        let mut encoded = self.encode(&hud.document);
        let mut gpu = DocumentGpu::new(&self.device, encoded.size.into());
        self.draw_into(&mut gpu, &mut encoded);

        // The clock of a browser is coarse. A batch spans many of its ticks.
        let mut batches = [Duration::ZERO; 21];
        for batch in &mut batches {
            let start = Instant::now();
            for _ in 0..50 {
                hud.frame(self, &mut encoded);
            }
            *batch = start.elapsed() / 50;
        }
        batches.sort_unstable();

        encoded.mark_all();
        self.draw_into(&mut gpu, &mut encoded);
        let (mut upload, mut draw) = (Duration::ZERO, Duration::ZERO);
        for _ in 0..100 {
            hud.frame(self, &mut encoded);
            let start = Instant::now();
            self.upload(&mut gpu, &mut encoded);
            let uploaded = Instant::now();
            self.submit(&mut gpu);
            upload += uploaded - start;
            draw += uploaded.elapsed();
        }
        [batches[10], upload / 100, draw / 100].map(|time| time.as_secs_f64() * 1e6)
    }
}
