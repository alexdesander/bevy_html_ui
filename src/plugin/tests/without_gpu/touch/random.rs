//! Random fingers, compared with a model.

use super::{super::support::*, LIST, ROW, SCROLL, finger, kinds, list_offset};
use crate::{ElementState, EventKind, UiPointer, test_support::Random};
use bevy::input::touch::TouchPhase::{Canceled, Ended, Moved, Started};
use glam::Vec2;

#[test]
fn random_taps_pans_and_cancels_match_a_single_finger_model() {
    let mut app = app(true);
    let doc = spawn(
        &mut app,
        0,
        SCROLL,
        "<button id=ok style='height:1000px'>go</button>",
    );
    let mut random = Random::new(390);
    let mut offset = 0.;
    let mut clicks = 0;
    for id in 0..96 {
        finger(&mut app, id, Started, 40., 140.);
        let mut last = 140.;
        let mut moved = false;
        for _ in 0..random.below(5) {
            let next = 140. + random.below(51) as f32 - 25.;
            finger(&mut app, id, Moved, 40., next);
            moved |= (next - 140.).abs() > 8.;
            if moved {
                offset = (offset + last - next).clamp(0., 700.);
                last = next;
            }
        }
        let cancel = random.below(4) == 0;
        finger(
            &mut app,
            id,
            if cancel { Canceled } else { Ended },
            40.,
            last,
        );
        frames(&mut app, 2);
        clicks += usize::from(!moved && !cancel);
        assert_eq!(scrolled(&app, doc), offset, "{id}");
        assert!(!capture(&app).pointer);
    }
    assert_eq!(
        kinds(&mut app)
            .iter()
            .filter(|&&kind| kind == EventKind::Click)
            .count(),
        clicks
    );
}

/// The first finger of the model: where it pressed, and how far it went.
#[derive(Clone, Copy)]
struct Primary {
    id: u64,
    zone: usize,
    start: Vec2,
    last: Vec2,
    panning: bool,
}

#[test]
fn random_fingers_across_documents_and_frames_match_a_model_of_the_first_finger() {
    let mut app = app(true);
    let top = spawn(&mut app, 1, LIST, OK);
    let bottom = spawn(&mut app, 0, LIST, ROW);
    frame(&mut app);
    let targets = [(top, "ok"), (bottom, "row")];
    // The button, which is pressed at once. The list, which waits for the lift.
    // And a place without a document.
    let zones = [(20., 20.), (20., 160.), (260., 20.)];
    let mut random = Random::new(77);
    let mut fingers: [Option<Vec2>; 3] = [None; 3];
    let mut primary: Option<Primary> = None;
    let mut key = None;
    let mut offset = 0_f32;
    let mut expected = Vec::new();
    let mut clicks = Vec::new();
    for round in 0..600 {
        let mut lifted = None;
        for _ in 0..1 + random.below(4) {
            let index = random.below(3);
            let id = index as u64;
            let Some(at) = fingers[index] else {
                let (x, y) = zones[random.below(3)];
                let point = Vec2::new(x + random.below(70) as f32, y + random.below(70) as f32);
                finger(&mut app, id, Started, point.x, point.y);
                fingers[index] = Some(point);
                if primary.is_none() {
                    let zone = zones.iter().position(|zone| *zone == (x, y)).unwrap();
                    key = match zone {
                        0 => Some(top),
                        1 => key,
                        _ => None,
                    };
                    primary = Some(Primary {
                        id,
                        zone,
                        start: point,
                        last: point,
                        panning: false,
                    });
                }
                continue;
            };
            let point = Vec2::new(at.x, (at.y + random.below(41) as f32 - 20.).clamp(1., 299.));
            let phase = [Moved, Moved, Ended, Canceled][random.below(4)];
            // A canceled finger does not move.
            let point = if phase == Canceled { at } else { point };
            finger(&mut app, id, phase, point.x, point.y);
            fingers[index] = (phase == Moved).then_some(point);
            let Some(finger) = primary.as_mut().filter(|finger| finger.id == id) else {
                continue;
            };
            if finger.zone == 1 && phase != Canceled {
                finger.panning |= (point.y - finger.start.y).abs() > 8.;
                if finger.panning {
                    offset = (offset + finger.last.y - point.y).clamp(0., 850.);
                }
            }
            if finger.zone != 1 || finger.panning {
                finger.last = point;
            }
            if phase == Moved {
                continue;
            }
            if phase == Ended {
                if finger.zone == 0 && point.y < 100. {
                    expected.push((top, "ok"));
                } else if finger.zone == 1 && !finger.panning {
                    expected.push((bottom, "row"));
                    key = Some(bottom);
                }
            }
            lifted = Some((id, point, finger.zone));
            primary = None;
        }
        frame(&mut app);
        for (entity, kind, node) in seen(&mut app).events {
            if kind == EventKind::Click {
                clicks.extend(targets.into_iter().filter(|&(document, id)| {
                    (document, element(&app, document, id)) == (entity, node)
                }));
            }
        }
        // Clicks of one frame come by document, so compare them as sets.
        clicks.sort();
        expected.sort();
        assert_eq!(clicks, expected, "round {round}");
        clicks.clear();
        expected.clear();
        assert_eq!(list_offset(&app, bottom), offset, "round {round}");
        assert_eq!(key_focus(&app), key, "round {round}");
        let zone = primary.map(|finger| finger.zone).or(lifted.map(|l| l.2));
        assert_eq!(
            capture(&app).pointer,
            zone.is_some_and(|zone| zone != 2),
            "round {round}"
        );
        assert_eq!(
            has(&app, top, "ok", ElementState::ACTIVE),
            primary.is_some_and(|finger| finger.zone == 0),
            "round {round}"
        );
        assert!(!has(&app, bottom, "row", ElementState::HOVER));
        let pointer = *app.world().resource::<UiPointer>();
        let touch = primary.map(|finger| finger.id).or(lifted.map(|l| l.0));
        assert_eq!(pointer.touch, touch, "round {round}");
        let position = primary
            .and_then(|finger| fingers[finger.id as usize])
            .or(lifted.map(|l| l.1));
        assert_eq!(pointer.position, position, "round {round}");
    }
}
