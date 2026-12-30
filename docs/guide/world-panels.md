# World panels

A panel is a document drawn into a texture. Put it on a mesh in the scene.

```rust
use bevy::prelude::*;
use bevy_html_ui::{UiDocument, UiInstance};

/// The size of the panel in the world.
const SIZE: Vec2 = Vec2::new(2.4, 2.7);

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        UiDocument::panel(assets.load("ui/world.html"), UVec2::new(896, 1008)),
        Transform::from_xyz(0.0, 0.0, -4.5),
    ));
}

fn show(
    mut commands: Commands,
    panels: Query<(Entity, &UiInstance), Added<UiInstance>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, panel) in &panels {
        let Some(texture) = panel.panel_texture() else { continue };
        commands.entity(entity).insert((
            Mesh3d(meshes.add(Rectangle::from_size(SIZE))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color_texture: Some(texture),
                alpha_mode: AlphaMode::Premultiplied,
                unlit: true,
                ..default()
            })),
        ));
    }
}
```

- The size is in texels, at most 8,192 on a side or what the GPU allows. One CSS pixel is one texel, unless `scale` says otherwise.
- The texture handle exists as soon as the panel is spawned. The texture is transparent until the first picture. It exists only on the GPU, so `Assets<Image>` does not have it.
- **After changing a panel's size or scale, set the new handle on its material.**
- The texture has mip levels and is premultiplied in linear light.
- A hidden panel keeps its last picture.

## Pointing at a panel

Cast a ray through the pointer, find where it hits, and tell the UI. Do this in every frame, in `HtmlUiSystems::Inject`.

```rust
use bevy::prelude::*;
use bevy_html_ui::{
    HtmlUiSystems, UiInstance, UiPanelCursor, UiPointer, panel_hit, panel_projection,
};

const SIZE: Vec2 = Vec2::new(2.4, 2.7);

fn point(
    mut commands: Commands,
    pointer: Res<UiPointer>,
    camera: Single<(&Camera, &GlobalTransform)>,
    panels: Query<(Entity, &GlobalTransform, &UiInstance)>,
    mut cursor: ResMut<UiPanelCursor>,
) {
    let (camera, eye) = *camera;
    let clip_from_world = camera.clip_from_view() * eye.to_matrix().inverse();
    let ray = pointer.position.and_then(|at| camera.viewport_to_world(eye, at).ok());
    cursor.0 = None;
    for (entity, transform, panel) in &panels {
        let viewport = panel.viewport_size();
        // Places the input method's window at the caret.
        commands.entity(entity).insert(panel_projection(clip_from_world, transform, SIZE, viewport));
        if let Some(ray) = ray
            && let Some(hit) = panel_hit(ray.origin, *ray.direction, transform, SIZE, viewport)
            && hit.front
            && hit.inside
        {
            cursor.0 = Some((entity, hit.position));
        }
    }
}

fn add_pointing(app: &mut App) {
    app.add_systems(PreUpdate, point.in_set(HtmlUiSystems::Inject));
}
```

- Use `UiPointer.position`, which follows the mouse or the first finger, also in the frame the finger lifts.
- The rectangle is centered in the local XY plane and faces +Z.
- During a drag, keep giving points beyond the panel's edges, so that a slider can follow the pointer.

## Order of drawing

Panels are drawn before the cameras, so a mesh shows a change made in `Update` in the same frame. A camera's picture inside a panel arrives one frame later. Screen documents are drawn after the cameras and show their pictures in the same frame.
