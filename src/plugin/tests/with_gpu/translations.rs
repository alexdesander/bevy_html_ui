//! Translated texts.

use super::support::*;
use crate::{
    Font, Fonts, HtmlUiSystems, OwnedValue, UiAction, UiInject, UiInput,
    translation::{LanguageSpec, Languages, Translations},
};
use bevy::{
    app::{App, PreUpdate},
    asset::Assets,
    input::mouse::MouseButton,
};
use bevy_ecs::prelude::*;
use glam::Vec2;

#[test]
fn translation_publication_reaches_actions_and_bindings_in_the_same_frame_in_either_plugin_order() {
    let folder = Folder::new("translations");
    folder.write(
        "page.html",
        page(r#"<div id="hud" data-on-click="pick(t('score'))">{{ t("score") }}</div>"#),
    );
    folder.write("page.css", BASE);
    for before in [false, true] {
        for (language, message) in [("en", "Score"), ("de", "Punkte")] {
            folder.create_dir(&format!("locales/{language}"));
            folder.write(
                &format!("locales/{language}/main.ftl"),
                format!("score = {message}"),
            );
        }
        let languages = Languages::new(LanguageSpec::new("en", "English"))
            .language(LanguageSpec::new("de", "German"))
            .file("main.ftl");
        let mut app = AppBuilder::new(&folder, 96, 32)
            .watch()
            .translations(in_english(languages), before)
            .build();
        let entity = show_page(&mut app);
        let text = |app: &App| {
            let hud = element(app, entity, "hud");
            instance(app, entity).dom().text_content(hud)
        };
        run_until(&mut app, |world| world.resource::<Translations>().ready());
        assert_eq!(text(&app), "Score");
        run_until_shown(&mut app, entity);
        app.add_systems(
            PreUpdate,
            (move |mut inject: MessageWriter<UiInject>| {
                let position = Vec2::splat(4.);
                let button = MouseButton::Left;
                for input in [
                    UiInput::PointerDown { position, button },
                    UiInput::PointerUp { position, button },
                ] {
                    inject.write(UiInject {
                        document: entity,
                        input,
                    });
                }
            })
            .in_set(HtmlUiSystems::Inject),
        );
        app.world_mut()
            .resource_mut::<Translations>()
            .set_language("de")
            .unwrap();
        run_until(&mut app, |world| {
            world.resource::<Translations>().language().as_str() == "de"
        });
        assert_eq!(text(&app), "Punkte");
        let actions = app.world().resource::<Messages<UiAction>>();
        assert_eq!(
            actions
                .get_cursor()
                .read(actions)
                .last()
                .unwrap()
                .action
                .args,
            [OwnedValue::String("Punkte".into())]
        );
        let revision = app.world().resource::<Translations>().revision();
        folder.write("locales/de/main.ftl", "score = Stand");
        run_until(&mut app, |world| {
            world.resource::<Translations>().revision() != revision
        });
        assert_eq!(text(&app), "Stand");
        let generation = app.world().resource::<Fonts>().generation();
        folder.write("ahem.ttf", font_test_data::TINOS_SUBSET);
        run_until(&mut app, |world| {
            world.resource::<Fonts>().generation() != generation
        });
        assert!(
            app.world()
                .resource::<Assets<Font>>()
                .iter()
                .any(|(_, font)| font.family() != "Ahem")
        );
        folder.write("ahem.ttf", font_test_data::AHEM);
    }
}
