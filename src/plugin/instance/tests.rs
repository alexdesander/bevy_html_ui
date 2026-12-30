use super::{clock::advance, document::document_scale, screen::screen, *};
use crate::Parallel;
use bevy::window::Window;
use std::time::Duration;

#[test]
fn the_compute_pool_runs_each_item_once_and_never_shares_a_worker() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    for (threads, workers) in [(1, 1), (3, 3), (20, 16)] {
        let pool = bevy::tasks::TaskPoolBuilder::new()
            .num_threads(threads)
            .build();
        let jobs = Pool(&pool);
        assert_eq!(Parallel::workers(&jobs), workers);
        for count in [0, 1, 2, 5, 17, 64, 1000] {
            let calls: Vec<AtomicUsize> = (0..count).map(|_| AtomicUsize::new(0)).collect();
            let busy: Vec<AtomicBool> = (0..workers).map(|_| AtomicBool::new(false)).collect();
            let work = |item: usize, worker: usize| {
                assert!(
                    !busy[worker].swap(true, Ordering::SeqCst),
                    "worker {worker} twice"
                );
                calls[item].fetch_add(1, Ordering::Relaxed);
                std::thread::yield_now();
                busy[worker].store(false, Ordering::SeqCst);
            };
            Parallel::for_each(&jobs, count, &work);
            assert!(calls.iter().all(|calls| calls.load(Ordering::Relaxed) == 1));
            // Called from a job on the pool itself, as systems run.
            pool.scope(|scope| scope.spawn(async { Parallel::for_each(&jobs, count, &work) }));
            assert!(calls.iter().all(|calls| calls.load(Ordering::Relaxed) == 2));
        }
    }
}

#[test]
fn the_picture_follows_the_primary_window() {
    assert!(screen(None).target.is_none());
    let mut window = Window::default();
    window.resolution.set_physical_resolution(800, 600);
    assert_eq!(
        screen(Some((Entity::PLACEHOLDER, &window))).size,
        UVec2::new(800, 600)
    );
}

#[test]
fn a_scale_is_held_within_a_sixteenth_and_sixteen_and_one_that_is_no_number_above_zero_follows_the_window()
 {
    for (scale, expected) in [
        (1.0 / 16.0, 1.0 / 16.0),
        (f32::MIN_POSITIVE, 1.0 / 16.0),
        (1e-30, 1.0 / 16.0),
        (0.01, 1.0 / 16.0),
        (2.0, 2.0),
        (16.0, 16.0),
        (16.5, 16.0),
        (f32::MAX, 16.0),
    ] {
        assert_eq!(document_scale(Some(scale), 1.5), expected, "{scale}");
    }
    for scale in [0.0, -0.0, -1.0, f32::NEG_INFINITY, f32::INFINITY, f32::NAN] {
        assert_eq!(document_scale(Some(scale), 1.5), 1.5, "{scale}");
    }
    assert_eq!(document_scale(None, 1.5), 1.5);
}

#[test]
fn scene_time_advances_by_the_delta_times_a_speed_that_is_a_number_above_zero() {
    let second = Duration::from_secs(1);
    let ms = Duration::from_millis;
    assert_eq!(advance(second, ms(16), 1.0), ms(1016));
    assert_eq!(advance(second, ms(16), 2.0), ms(1032));
    assert_eq!(advance(second, ms(16), 0.5), ms(1008));
    for speed in [0.0, -0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(advance(second, ms(16), speed), second, "{speed}");
    }
    assert_eq!(advance(second, Duration::MAX, f32::MAX), Duration::MAX);
    assert_eq!(advance(Duration::MAX, ms(16), 1.0), Duration::MAX);
}
