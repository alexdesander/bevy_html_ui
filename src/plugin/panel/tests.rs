use super::*;
use bevy::{
    camera::{Camera, RenderTargetInfo},
    prelude::Transform,
};
use glam::{
    Quat,
    camera::rh::proj::directx::{orthographic, perspective_infinite_reverse},
};

fn camera(projection: Mat4) -> Camera {
    let mut camera = Camera::default();
    camera.computed.target_info = Some(RenderTargetInfo {
        physical_size: VIEW.as_uvec2(),
        scale_factor: 1.0,
    });
    camera.computed.clip_from_view = projection;
    camera
}

const SIZE: Vec2 = Vec2::new(4.0, 2.0);
const VIEW: Vec2 = Vec2::new(400.0, 200.0);

#[test]
fn center_corners_and_a_drag_past_the_edge() {
    for (x, y, expected, inside) in [
        (0., 0., VIEW * 0.5, true),
        (-2., 1., Vec2::ZERO, true),
        (2., -1., VIEW, true),
        (3., 1.5, Vec2::new(500., -50.), false),
    ] {
        let hit = panel_hit(
            Vec3::new(x, y, 3.),
            -Vec3::Z * 7.,
            &GlobalTransform::IDENTITY,
            SIZE,
            VIEW,
        )
        .unwrap();
        assert_eq!(hit.position, expected);
        assert_eq!(hit.inside, inside);
        assert!(hit.front);
        assert_eq!(hit.distance, 3.);
    }
}

#[test]
fn the_local_axes_define_the_front_and_the_position_even_when_mirrored() {
    let panel = GlobalTransform::from(Transform {
        translation: Vec3::new(5., 2., 3.),
        rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        scale: Vec3::new(-2., 3., -4.),
    });
    for side in [-1., 1.] {
        let origin = Vec3::new(5. + side * 6., 3.5, 5.);
        let hit = panel_hit(origin, -side * Vec3::X, &panel, SIZE, VIEW).unwrap();
        assert_eq!(hit.front, side < 0.);
        assert!(hit.position.abs_diff_eq(Vec2::new(300., 50.), 0.001));
        assert!((hit.distance - 6.).abs() < 0.001);
        assert!(hit.inside);
    }
}

#[test]
fn parallel_backward_and_singular_give_no_hit() {
    for direction in [Vec3::X, Vec3::Z, Vec3::ZERO] {
        assert_eq!(
            panel_hit(Vec3::Z, direction, &GlobalTransform::IDENTITY, SIZE, VIEW),
            None
        );
    }
    let singular = GlobalTransform::from(Transform::from_scale(Vec3::new(1., 0., 1.)));
    assert_eq!(panel_hit(Vec3::Z, -Vec3::Z, &singular, SIZE, VIEW), None);
}

#[test]
fn a_panel_hit_projects_back_to_the_pixel_center() {
    let panel = GlobalTransform::from(Transform {
        translation: Vec3::new(0.3, -0.1, -3.0),
        rotation: Quat::from_rotation_y(0.4),
        scale: Vec3::new(-1.5, 0.8, 1.0),
    });
    let clip = perspective_infinite_reverse(1.2, 2., 0.5);
    let pixel = Vec2::new(239.5, 81.5);
    let ray = camera(clip)
        .viewport_to_world(&GlobalTransform::IDENTITY, pixel)
        .unwrap();
    let hit = panel_hit(ray.origin, *ray.direction, &panel, SIZE, VIEW).unwrap();
    let matrix = panel_projection(clip, &panel, SIZE, VIEW);
    let ndc = matrix.0.project_point3(hit.position.extend(0.0));
    assert!(((ndc.truncate() * Vec2::new(1., -1.) + 1.) * 0.5 * VIEW).abs_diff_eq(pixel, 0.001));
}

#[test]
fn screen_rays_pass_through_the_projected_points() {
    let transform =
        GlobalTransform::from(Transform::from_xyz(3., 1., 5.).looking_at(Vec3::ZERO, Vec3::Y));
    for projection in [
        perspective_infinite_reverse(1.2, 2., 0.5),
        orthographic(-4., 4., -2., 2., 80., 0.5),
    ] {
        let camera = camera(projection);
        let matrix = projection * transform.to_matrix().inverse();
        for point in [Vec3::ZERO, Vec3::new(1., -1., 2.)] {
            let pixel = camera.world_to_viewport(&transform, point).unwrap();
            let ray = camera.viewport_to_world(&transform, pixel).unwrap();
            assert!((matrix.project_point3(ray.origin).z - 1.).abs() < 0.00001);
            assert!(ray.direction.is_normalized());
            assert!(
                ray.get_point(ray.origin.distance(point))
                    .abs_diff_eq(point, 0.0001)
            );
        }
    }
}

#[test]
fn a_ray_from_the_plane_hits_at_no_distance_and_no_size_or_number_gives_no_hit() {
    let hit =
        |origin, size, view| panel_hit(origin, -Vec3::Z, &GlobalTransform::IDENTITY, size, view);
    let on_plane = hit(Vec3::ZERO, SIZE, VIEW).unwrap();
    assert_eq!((on_plane.distance, on_plane.position), (0., VIEW * 0.5));
    for (origin, size, view) in [
        (Vec3::Z, Vec2::new(0., 2.), VIEW),
        (Vec3::Z, Vec2::new(4., -2.), VIEW),
        (Vec3::Z, SIZE, Vec2::new(f32::NAN, 200.)),
        (Vec3::new(0., 0., f32::INFINITY), SIZE, VIEW),
        (Vec3::new(f32::NAN, 0., 1.), SIZE, VIEW),
    ] {
        assert_eq!(hit(origin, size, view), None, "{origin} {size} {view}");
    }
}
