use super::{paths::*, read::read_text};
use crate::{Diagnostic, Location};
use std::path::{Component, Path, PathBuf};

#[test]
fn a_text_file_that_is_not_utf8_is_an_error_with_its_place() {
    use bevy::{asset::io::VecReader, tasks::block_on};
    let read = |bytes: &[u8]| {
        let mut reader = VecReader::new(bytes.to_vec());
        block_on(read_text(&mut reader, Path::new("ui/a.css")))
    };
    assert_eq!(
        read("p { content: \"é\" }".as_bytes()).unwrap(),
        "p { content: \"é\" }"
    );
    assert_eq!(read(b"").unwrap(), "");
    let error = read(b"p {}\xff").unwrap_err();
    assert!(error.starts_with("ui/a.css:1:1: invalid utf-8"), "{error}");
}

#[test]
fn a_url_resolves_against_the_folder_of_the_file_that_names_it() {
    let html = Path::new("menus/main/page.html");
    for (url, expected) in [
        ("style.css", "menus/main/style.css"),
        ("  ./style.css\n", "menus/main/style.css"),
        ("../common/base.css", "menus/common/base.css"),
        ("../../top.css", "top.css"),
        ("/fonts/ahem.ttf", "fonts/ahem.ttf"),
        ("a/../b.css", "menus/main/b.css"),
    ] {
        assert_eq!(resolve_url(html, url), Ok(PathBuf::from(expected)), "{url}");
    }
    assert_eq!(
        resolve_url(Path::new("page.html"), "style.css"),
        Ok(PathBuf::from("style.css"))
    );
}

#[test]
fn a_url_with_a_scheme_or_one_that_leaves_the_asset_root_loads_nothing() {
    let html = Path::new("menus/page.html");
    for url in [
        "../../secret.css",
        "/../secret.css",
        "a/../../../secret.css",
        "http://example.com/a.css",
        "file:///etc/passwd",
        "data:text/css,p{}",
        "C:x.css",
        "//example.com/a.css",
        "",
        "   ",
        "/",
    ] {
        assert!(resolve_url(html, url).is_err(), "{url:?}");
    }
    // A colon after a slash is part of a path, not a scheme, but not
    // one Windows can have.
    let colon = resolve_url(html, "a/b:c.css");
    if cfg!(windows) {
        assert!(colon.is_err());
    } else {
        assert_eq!(colon, Ok(PathBuf::from("menus/a/b:c.css")));
    }
}

#[test]
fn a_query_or_fragment_is_no_part_of_the_file_and_percent_escapes_are_decoded() {
    let html = Path::new("menus/page.html");
    for (url, expected) in [
        ("a.css?v=2", "menus/a.css"),
        ("a.css#top", "menus/a.css"),
        ("font.ttf?v=1#x", "menus/font.ttf"),
        ("my%20font.ttf", "menus/my font.ttf"),
        ("a%2Ecss", "menus/a.css"),
    ] {
        assert_eq!(resolve_url(html, url), Ok(PathBuf::from(expected)), "{url}");
    }
}

#[test]
fn an_invalid_percent_escape_or_a_url_of_only_a_query_or_fragment_loads_nothing() {
    let html = Path::new("menus/page.html");
    for url in [
        "a%2.css", "a%zz.css", "a%+1.css", "a.css%", "%ff.css", "#top", "?v=2",
    ] {
        assert!(resolve_url(html, url).is_err(), "{url:?}");
    }
    assert_eq!(
        resolve_url(html, "%C3%A9.css"),
        Ok(PathBuf::from("menus/\u{e9}.css"))
    );
}

#[test]
fn a_query_fragment_or_escape_is_handled_before_the_climb_and_root_checks() {
    let nested = Path::new("menus/page.html");
    let top = Path::new("page.html");
    for (file, url, expected) in [
        (nested, "../x.css?y", "x.css"),
        (nested, "%2e%2e/x.css", "x.css"),
        (nested, "%2E%2e/x.css", "x.css"),
        (nested, "a%20b.css", "menus/a b.css"),
        (nested, "a.css#", "menus/a.css"),
        (nested, "a.css?", "menus/a.css"),
        (nested, "a.css?x#y?z", "menus/a.css"),
        (nested, "%c3%A9.css", "menus/\u{e9}.css"),
        // Escaped `?` and `#` are part of the file's name.
        (nested, "a%3Fb%23c.css", "menus/a?b#c.css"),
        (nested, "/a.css?/../../x", "a.css"),
    ] {
        assert_eq!(resolve_url(file, url), Ok(PathBuf::from(expected)), "{url}");
    }
    for (file, url) in [
        (top, "../x.css?y"),
        (top, "%2e%2e/x.css"),
        (nested, "%2e%2e/%2E%2E/x.css"),
        (nested, "%"),
        (nested, "%zz"),
        (nested, "%Z1.css"),
        (nested, "?"),
        (nested, "#"),
        (nested, "?#"),
        (nested, " ?v "),
    ] {
        assert!(resolve_url(file, url).is_err(), "{url:?} from {file:?}");
    }
}

#[test]
fn a_percent_escaped_climb_never_leaves_the_asset_root() {
    let html = Path::new("menus/page.html");
    for url in [
        "%2e%2e/%2e%2e/secret.css",
        "%2E%2E%2F%2E%2E%2Fsecret.css",
        ".%2e/.%2e/secret.css",
        "/%2e%2e/secret.css",
        // An escaped slash after the leading one, or two of them.
        "/%2Fetc/secret.css",
        "%2F%2Fetc/secret.css",
        "%2f/etc/secret.css",
    ] {
        // Decoded or not, the path may only name folders and a file.
        if let Ok(path) = resolve_url(html, url) {
            let inside = path
                .components()
                .all(|component| matches!(component, Component::Normal(_)));
            assert!(inside, "{url:?} gave {path:?}");
        }
    }
}

#[test]
fn a_located_message_starts_with_the_path() {
    let diagnostic = Diagnostic {
        location: Location { line: 3, column: 7 },
        message: "unknown property".into(),
    };
    assert_eq!(
        located(Path::new("ui/menu.css"), &diagnostic),
        "ui/menu.css:3:7: unknown property"
    );
}
