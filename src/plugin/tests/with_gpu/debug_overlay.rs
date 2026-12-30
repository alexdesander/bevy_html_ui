//! The debug overlay as it is drawn.

use super::support::*;
use crate::{UiDebug, UiDocument, UiPanelCursor, plugin::debug::Overlay};
use bevy::app::App;
use bevy_ecs::prelude::*;
use glam::{UVec2, Vec2};

/// Turns the debug overlay on, moves the mouse and runs a frame. Returns the
/// document of the overlay.
fn inspect_at(app: &mut App, position: Vec2) -> Entity {
    app.world_mut().resource_mut::<UiDebug>().enabled = true;
    point(app, position);
    run(app);
    let world = app.world_mut();
    world
        .query_filtered::<Entity, With<Overlay>>()
        .single(world)
        .unwrap()
}

#[test]
fn debug_overlay_places_panel_info_by_the_main_target_without_a_window() {
    let folder = Folder::new("debug-panel");
    folder.write("page.css", BASE);
    folder.write("page.html", page("<button>OK</button>"));
    let mut app = ui_app(&folder, 1000, 800);
    let source = load(&mut app, "page.html");
    let panel = show(&mut app, UiDocument::panel(source, UVec2::new(200, 100)));
    app.world_mut().resource_mut::<UiPanelCursor>().0 = Some((panel, Vec2::splat(5.)));
    run_until_shown(&mut app, panel);
    let overlay = inspect_at(&mut app, Vec2::splat(250.));
    let info = instance(&app, overlay);
    let card = info
        .border_box(info.dom().element_by_id("panel").unwrap())
        .unwrap();
    assert_eq!((card.x + card.width, card.y + card.height), (988., 788.));
}

#[test]
fn debug_overlay_fits_complete_button_rules_and_the_remaining_count_after_resize() {
    let folder = Folder::new("debug-rules");
    folder.write(
        "page.css",
        format!("{BASE}\n{}", "button { color: red }\n".repeat(9)),
    );
    folder.write("page.html", page("<button id=ok>OK</button>"));
    let mut app = ui_app(&folder, 1000, 500);
    let screen = show_page(&mut app);
    run_until_shown(&mut app, screen);
    let document = instance(&app, screen);
    let total = document
        .matched_rules(document.dom().element_by_id("ok").unwrap(), None)
        .len();
    let mut previous = 0;
    for height in [500, 610, 1200] {
        resize(&mut app, 1000, height);
        let overlay = inspect_at(&mut app, Vec2::splat(5.));
        assert!(app.world().get::<UiDocument>(overlay).unwrap().visible);
        let info = instance(&app, overlay);
        let dom = info.dom();
        let id = |name| dom.element_by_id(name).unwrap();
        let card = info.box_model(id("panel"), None).unwrap().fragments[0].content;
        let rules = info.border_box(id("rules")).unwrap();
        assert!(
            rules.y + rules.height <= card.y + card.height + 0.01,
            "{rules:?} {card:?}"
        );
        assert_eq!(dom.text_content(id("name")), "button#ok");
        assert!(dom.text_content(id("boxes")).contains("Margin"));
        let text = dom.text_content(id("rules"));
        let shown = text.matches("button (0,0,1)").count();
        assert!(
            shown > previous,
            "{height} {previous} {card:?} {rules:?} {text}"
        );
        previous = shown;
        if height < 1200 {
            assert!(shown < total);
            assert!(
                text.ends_with(&format!("and {} more\n", total - shown)),
                "{text}"
            );
        } else {
            assert_eq!(shown, total);
            assert!(!text.contains(" more"));
            assert!(text.contains("default sheet") && text.contains('…'));
        }
    }
}

#[test]
fn debug_overlay_draws_over_every_game_order_names_imported_sheets_and_is_never_announced() {
    let folder = Folder::new("debug-top");
    folder.write(
        "page.css",
        format!(
            "@import \"more.css\";\n{BASE}\n\
             div {{ position: absolute; left: 0; top: 0; right: 0; bottom: 0; \
             background: rgb(255, 0, 0) }}"
        ),
    );
    folder.write("more.css", "body { color: black }\n#box { color: white }\n");
    folder.write("page.html", page("<div id=box></div>"));
    let mut app = ui_app(&folder, 1000, 500);
    let first = show_page(&mut app);
    run_until_shown(&mut app, first);
    let overlay = inspect_at(&mut app, Vec2::splat(5.));
    // A game document spawned after the overlay, at the highest order.
    let source = load(&mut app, "page.html");
    let top = show(
        &mut app,
        UiDocument {
            order: i32::MAX,
            ..UiDocument::new(source)
        },
    );
    for _ in 0..3 {
        run(&mut app);
    }
    let document = instance(&app, top);
    let node = document.dom().element_by_id("box").unwrap();
    assert_eq!(document.debug_highlight(), Some((node, None)));
    let info = instance(&app, overlay);
    let rules = info
        .dom()
        .text_content(info.dom().element_by_id("rules").unwrap());
    assert!(rules.starts_with("#box (1,0,0) more.css:2:1\n"), "{rules}");
    let image = picture(&app);
    // The card in the far corner covers the game's top document.
    let card = image.at(980, 480);
    assert!(card[0] < 60, "{card:?}");
    // The highlight tints the inspected box where no card is.
    assert_ne!(image.at(500, 250), RED);
    assert!(!app.world().resource::<Ready>().0.contains(&overlay));
    assert!(app.world().resource::<Ready>().0.contains(&top));
}
