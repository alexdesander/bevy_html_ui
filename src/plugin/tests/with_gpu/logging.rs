//! What is logged when a file cannot be used.

use super::support::*;
use crate::{
    UiDocument,
    test_support::log::Log,
    translation::{LanguageSpec, Languages, Translations},
};
use std::sync::OnceLock;
use tracing::Level;

/// The warnings and errors that any thread logs from the first call on.
fn log() -> &'static Log {
    static LOG: OnceLock<Log> = OnceLock::new();
    LOG.get_or_init(|| {
        let log = Log::new(|metadata| *metadata.level() <= Level::WARN);
        log.collect_everywhere();
        log
    })
}

#[test]
fn a_page_that_does_not_parse_an_import_cycle_and_a_bad_message_are_logged_with_their_places() {
    let logged = |text: &str| {
        let messages = log().messages();
        messages.iter().filter(|line| line.contains(text)).count()
    };
    assert_eq!(logged("logged-"), 0);
    let folder = Folder::new("log");
    folder.write("logged-page.html", page_with(&["logged-a.css"], "<p>A</p>"));
    folder.write("logged-a.css", "p { margin: 0 }\n@import \"none.css\";");
    folder.write("logged-b.css", "@import \"logged-a.css\";");
    folder.create_dir("locales/en");
    folder.write("locales/en/logged-main.ftl", "score = Score");
    let languages = Languages::new(LanguageSpec::new("en", "English")).file("logged-main.ftl");
    let mut app = AppBuilder::new(&folder, 8, 8)
        .watch()
        .translations(in_english(languages), true)
        .build();
    let source = load(&mut app, "logged-page.html");
    show(&mut app, UiDocument::new(source));
    run_until(&mut app, |world| world.resource::<Translations>().ready());
    let mut until = |text: &str, times: usize| {
        run_until(&mut app, |_| logged(text) > 0);
        for _ in 0..5 {
            run(&mut app);
        }
        assert_eq!(logged(text), times, "{text}");
    };
    folder.write("logged-a.css", "@import \"logged-b.css\";");
    until("logged-b.css:1:1: \"logged-a.css\" is not imported", 1);
    folder.write(
        "logged-page.html",
        "<!DOCTYPE html>\n<html><head></head><body>\n<p></body></html>",
    );
    // Bevy logs it twice: for the load and for the asset.
    until("logged-page.html:3:", 2);
    folder.write(
        "locales/en/logged-main.ftl",
        "score = Points\n\n= nothing\n",
    );
    until("logged-main.ftl:3:1: ", 1);
    assert_eq!(
        app.world()
            .resource::<Translations>()
            .format("score", &Default::default()),
        "Points"
    );
}
