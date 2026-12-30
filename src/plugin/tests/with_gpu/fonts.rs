//! Fonts from `@font-face` and from the game, and hinting.

use super::support::*;
use crate::{
    Font, Fonts, HtmlUiPlugin, UiInstance,
    plugin::assets::fonts_pending,
    render::{encode::encode, text::GlyphCache},
};
use bevy::{
    app::App,
    asset::{AssetServer, Assets},
};
use bevy_ecs::prelude::*;
use bevy_ecs::system::RunSystemOnce;

#[test]
fn a_font_face_loads_its_font_as_an_asset_and_text_is_laid_out_again_when_it_arrives() {
    let folder = Folder::new("font");
    // No font at first.
    folder.remove("ahem.ttf");
    folder.write(
        "page.css",
        format!("{BASE} p {{ margin: 0; color: rgb(255, 255, 0) }}"),
    );
    folder.write("page.html", page("<p>XXX</p>"));
    let mut app = ui_app(&folder, 40, 10);
    let entity = show_page(&mut app);
    let yellow_texels = |app: &App| {
        let image = picture(app);
        image.wrong(|_, _| YELLOW).len() as u32 != image.width * image.height
    };
    assert!(!yellow_texels(&app));

    folder.write("ahem.ttf", font_test_data::AHEM);
    let font = asset::<Font>(&app, "ahem.ttf");
    let shaped = instance(&app, entity).work().shaped;
    reload(&mut app, &font);
    run(&mut app);
    assert!(instance(&app, entity).work().shaped > shaped);
    let image = picture(&app);
    // Three 10 px squares.
    image.assert_all(|x, _| if x < 30 { YELLOW } else { BLUE });
}

#[test]
fn a_font_the_game_loads_is_there_by_its_name_while_it_is_held() {
    let folder = Folder::new("game-font");
    folder.write("page.css", "body { margin: 0; font: 8px Ahem; color: red }");
    folder.write("page.html", page("X"));
    let mut app = ui_app(&folder, 16, 8);
    show_page(&mut app);
    assert_eq!(picture(&app).at(4, 4), BLUE);
    let font = asset::<Font>(&app, "ahem.ttf");
    run_until(&mut app, |world| {
        world.resource::<Assets<Font>>().contains(&font)
    });
    run(&mut app);
    assert_eq!(picture(&app).at(4, 4), RED);
    let fonts = &app.world().resource::<Assets<Font>>();
    assert_eq!(fonts.get(&font).unwrap().family(), "Ahem");

    drop(font);
    run_until(&mut app, |world| {
        world.resource::<Assets<Font>>().is_empty()
    });
    run(&mut app);
    assert_eq!(picture(&app).at(4, 4), BLUE);
}

#[test]
fn replacing_fonts_restores_loaded_fonts_and_their_css_aliases_in_that_frame() {
    let folder = Folder::new("replace-fonts");
    folder.write(
        "page.css",
        "@font-face { font-family: Boxes; src: url(ahem.ttf) } \
         body { margin: 0; font: 8px Boxes; color: red }",
    );
    folder.write("page.html", page("X"));
    let mut app = ui_app(&folder, 16, 8);
    show_page(&mut app);
    run(&mut app);
    assert_eq!(picture(&app).at(4, 4), RED);

    app.insert_resource(Fonts::default());
    run(&mut app);
    let fonts = app.world().resource::<Fonts>();
    assert!(fonts.contains("Ahem") && fonts.contains("Boxes"));
    assert_eq!(picture(&app).at(4, 4), RED);
}

#[test]
fn fonts_are_registered_again_when_replaced_and_not_looked_at_while_nothing_happens() {
    let folder = Folder::new("idle-fonts");
    folder.write("page.css", format!("{BASE} body {{ color: red }}"));
    folder.write("page.html", page("X"));
    folder.write("broken.ttf", "no font");
    let mut app = ui_app(&folder, 16, 10);
    let pending = |app: &mut App| app.world_mut().run_system_once(fonts_pending).unwrap();
    let idle = |app: &mut App, entity: Option<Entity>| {
        // The messages of the last changes are gone after two frames.
        (0..3).for_each(|_| run(app));
        let state = |app: &App| {
            let shaped = entity.map(|entity| instance(app, entity).work().shaped);
            (app.world().resource::<Fonts>().generation(), shaped)
        };
        let before = state(app);
        for _ in 0..5 {
            assert!(!pending(app));
            run(app);
        }
        assert_eq!(state(app), before);
    };
    // Also without any font, and with one that failed.
    idle(&mut app, None);
    let broken = asset::<Font>(&app, "broken.ttf");
    let server = app.world().resource::<AssetServer>().clone();
    run_until(&mut app, |_| server.load_state(&broken).is_failed());
    idle(&mut app, None);
    let entity = show_page(&mut app);
    idle(&mut app, Some(entity));

    // New `Fonts` of the game keep their own font and get those of the assets.
    let mut fonts = Fonts::default();
    fonts.load_as("Own", font_test_data::TINOS_SUBSET).unwrap();
    app.insert_resource(fonts);
    assert!(pending(&mut app));
    run(&mut app);
    let fonts = app.world().resource::<Fonts>();
    assert_eq!(fonts.families().collect::<Vec<_>>(), ["Own", "Ahem"]);
    assert_eq!(fonts.default_family(), "Own");
    assert_eq!(picture(&app).at(4, 4), RED);
    idle(&mut app, Some(entity));
}

#[test]
fn fonts_put_back_after_others_stood_in_for_them_have_what_loaded_meanwhile() {
    let folder = Folder::new("fonts-back");
    folder.write("page.css", "body { margin: 0; font: 8px Ahem; color: red }");
    folder.write("page.html", page("X"));
    let mut app = ui_app(&folder, 16, 8);
    show_page(&mut app);
    let first = app.world_mut().remove_resource::<Fonts>().unwrap();
    app.insert_resource(Fonts::default());
    let font = asset::<Font>(&app, "ahem.ttf");
    run_until(&mut app, |world| {
        world.resource::<Assets<Font>>().contains(&font)
    });
    (0..3).for_each(|_| run(&mut app));
    assert_eq!(picture(&app).at(4, 4), RED);

    app.insert_resource(first);
    run(&mut app);
    assert!(app.world().resource::<Fonts>().contains("Ahem"));
    assert_eq!(picture(&app).at(4, 4), RED);
}

#[test]
fn document_text_is_encoded_hinted_as_the_text_plugin_says() {
    let folder = Folder::new("hinting");
    // At 11px, Ahem's hinted outlines differ from its plain ones.
    folder.write("page.css", format!("{BASE} p {{ font-size: 11px }}"));
    folder.write("page.html", page("<p>XX</p>"));
    for (plugin, hinted) in [
        (HtmlUiPlugin::default(), true),
        (
            HtmlUiPlugin {
                hinting: false,
                ..HtmlUiPlugin::default()
            },
            false,
        ),
        (
            HtmlUiPlugin {
                pixel_snap: false,
                ..HtmlUiPlugin::default()
            },
            false,
        ),
    ] {
        let mut app = AppBuilder::new(&folder, 32, 16).plugin(plugin).build();
        let entity = show_page(&mut app);
        // Encodes the document again with the glyph cache of the app. With the
        // setting of the app, every glyph is where the app put it.
        let again = |app: &mut App, hinting: bool| {
            app.world_mut()
                .resource_scope(|world, mut glyphs: Mut<GlyphCache>| {
                    let live = world.get::<UiInstance>(entity).unwrap();
                    encode(live, &mut glyphs, hinting, &|_| None).glyphs
                })
        };
        let drawn = instance(&app, entity).encoded.clone().unwrap().glyphs;
        assert!(!drawn.is_empty());
        assert_eq!(again(&mut app, hinted), drawn, "hinted: {hinted}");
        assert_ne!(again(&mut app, !hinted), drawn, "hinted: {hinted}");
    }
}
