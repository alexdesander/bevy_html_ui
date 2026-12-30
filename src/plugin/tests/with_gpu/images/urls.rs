//! Which file a URL names, and what is reported when there is none.

use super::{super::support::*, file_slots};
use crate::{ElementState, ImageState, UiDocument};
use bevy::app::App;
use bevy_render::renderer::RenderDevice;
use std::collections::HashMap;

#[test]
fn a_file_is_found_next_to_the_sheet_the_imported_sheet_or_the_html_file_that_names_it() {
    let folder = Folder::new("image-bases");
    let [html, css, deep] = [RED, GREEN, WHITE];
    for (dir, color) in [("menus", html), ("css", css), ("css/deep", deep)] {
        folder.create_dir(dir);
        folder.write(&format!("{dir}/a.png"), png_file(1, 1, color));
    }
    folder.write(
        "css/page.css",
        format!(
            "@import \"deep/more.css\"; {BASE} p {{ margin: 0; height: 1px }} \
             :root {{ --image: url(a.png) }} #b0 {{ background: url(a.png) }} \
             #b1 {{ background: url('../menus/a.png') }} #b2 {{ background: var(--image) }} \
             #b3 {{ background: url(/css/deep/./a.png) }}"
        ),
    );
    folder.write(
        "css/deep/more.css",
        "#b4 { background: url(a.png) } #b5 { background: var(--image) } \
         #b6 { background: url(../a.png) }",
    );
    folder.write(
        "menus/page.html",
        "<!DOCTYPE html>\n<html><head><link rel=\"stylesheet\" href=\"../css/page.css\">\
         <style>#b7 { background: url(a.png) } #b8 { background: var(--image) }</style></head>\
         <body><p id=\"b0\"></p><p id=\"b1\"></p><p id=\"b2\"></p><p id=\"b3\"></p><p id=\"b4\"></p>\
         <p id=\"b5\"></p><p id=\"b6\"></p><p id=\"b7\"></p><p id=\"b8\"></p>\
         <p style=\"background: url(a.png)\"></p><p style=\"background: var(--image)\"></p>\
         <p id=\"set\"></p></body></html>",
    );
    let mut app = ui_app(&folder, 2, 12);
    let source = load(&mut app, "menus/page.html");
    let entity = show(&mut app, UiDocument::new(source));
    let mut live = instance_mut(&mut app, entity);
    let set = live.dom().element_by_id("set").unwrap();
    live.dom_mut()
        .set_style_property(set, "background", "url(../css/a.png)")
        .unwrap();
    run(&mut app);
    run_until_images(&mut app, entity);
    let expected = [
        css, html, css, deep, deep, deep, css, html, html, html, html, css,
    ];
    let image = picture(&app);
    let found: Vec<[u8; 4]> = (0..12).map(|y| image.at(0, y)).collect();
    assert_eq!(found, expected);
    assert!(instance(&app, entity).logged.is_empty());
}

#[test]
fn a_file_name_with_spaces_and_letters_is_found_by_its_css_and_its_percent_escapes() {
    let folder = Folder::new("image-names");
    folder.write("a \u{e9}(b).png", png_file(1, 1, GREEN));
    folder.write("page.css", BASE);
    let urls = [
        "'a \u{e9}(b).png'",
        "a\\ \\e9\\(b\\).png",
        "a%20%c3%A9%28b%29.png#frag",
        "'./a\\20 \\0000e9(b).png?x y'",
    ];
    let body: String = urls
        .iter()
        .map(|url| format!("<div style=\"height: 1px; background: url({url})\"></div>"))
        .collect();
    folder.write("page.html", page(&body));
    let mut app = ui_app(&folder, 2, 4);
    let entity = show_page(&mut app);
    run_until_images(&mut app, entity);
    assert_eq!(instance(&app, entity).logged, [""; 0]);
    picture(&app).assert_all(|_, _| GREEN);
    let slots = file_slots(&app, entity);
    assert_eq!(slots, [slots[0]; 4], "one texture");
}

#[test]
fn an_image_that_fails_is_reported_once_with_the_file_and_line_that_name_it() {
    let folder = Folder::new("image-fail");
    folder.create_dir("sub");
    folder.write("broken.png", b"not a png");
    folder.write("sub/fine.png", png_file(4, 4, RED));
    folder.write(
        "page.css",
        format!(
            "@import \"sub/more.css\";\n{BASE}\n div {{ height: 8px; background: url(missing.png) }}\n\
             p {{ background: url(http://example.com/a.png), url(../a.png), url(data:image/png;a) }}\n\
             #h:hover {{ background: url(broken.png) }}"
        ),
    );
    folder.write(
        "sub/more.css",
        "b { background: url('fine.png'), url(broken.png) }",
    );
    folder.write(
        "page.html",
        page("<div></div>\n<p></p><b></b><i id=\"h\"></i><u style=\"background: url(x.png)\"></u>"),
    );
    let mut app = ui_app(&folder, 8, 8);
    let entity = show_page(&mut app);
    run_until_images(&mut app, entity);
    assert_eq!(passes(&app).0, 1);
    let states: HashMap<String, ImageState> = images(&app, entity).into_iter().collect();
    for (url, state) in &states {
        let expected = match url.as_str() {
            "fine.png" => loaded(4, 4),
            _ => ImageState::Failed,
        };
        assert_eq!(*state, expected, "{url}");
    }
    assert_eq!(states.len(), 7);
    let starts = |app: &App| {
        let logged = instance(app, entity).logged.iter();
        let mut starts: Vec<String> = logged
            .map(|line| line.split(" is not shown").next().unwrap().to_owned())
            .collect();
        starts.sort();
        starts
    };
    let expected = [
        "page.css:3:21: the image \"missing.png\"",
        "page.css:4:5: the image \"../a.png\"",
        "page.css:4:5: the image \"data:image/png;a\"",
        "page.css:4:5: the image \"http://example.com/a.png\"",
        "page.html:3:39: the image \"x.png\"",
        "sub/more.css:1:5: the image \"broken.png\"",
    ];
    assert_eq!(starts(&app), expected);
    // Each time the pointer is over it, the image comes into use again.
    for on in [true, false, true, false, true] {
        let mut live = instance_mut(&mut app, entity);
        let h = live.dom().element_by_id("h").unwrap();
        live.dom_mut()
            .set_state(h, ElementState::HOVER, on)
            .unwrap();
        run(&mut app);
        run_until_images(&mut app, entity);
    }
    let mut expected = expected.to_vec();
    expected.insert(3, "page.css:5:12: the image \"broken.png\"");
    let mut found = starts(&app);
    expected.sort();
    found.sort();
    assert_eq!(found, expected);
}

#[test]
fn a_url_that_names_no_file_and_an_image_too_large_for_the_gpu_fail_and_are_reported() {
    let folder = Folder::new("image-bad");
    let mut app = ui_app(&folder, 8, 8);
    let side = app
        .world()
        .resource::<RenderDevice>()
        .limits()
        .max_texture_dimension_2d
        + 1;
    folder.write("large.png", png_file(side, 1, RED));
    let mut cut = png_file(64, 64, RED);
    cut.truncate(cut.len() / 2);
    folder.write("cut.png", &cut);
    folder.write("empty.png", b"");
    folder.create_dir("folder.png");
    folder.write("page.css", BASE);
    let urls = [
        "",
        "#frag",
        "?x",
        ".",
        "a%zz.png",
        "a%00.png",
        "//host/a.png",
        "%2e%2e/a.png",
        "large.png",
        "cut.png",
        "empty.png",
        "folder.png",
    ];
    let body: String = urls
        .iter()
        .map(|url| format!("<p style=\"background: url('{url}')\"></p>"))
        .collect();
    let green = "<div style=\"height: 8px; background: rgb(0, 255, 0)\"></div>";
    folder.write("page.html", page(&format!("{green}{body}")));
    let entity = show_page(&mut app);
    run_until_images(&mut app, entity);
    let expected: Vec<(String, ImageState)> = urls
        .iter()
        .map(|url| (url.to_string(), ImageState::Failed))
        .collect();
    assert_eq!(images(&app, entity), expected);
    let logged = &instance(&app, entity).logged;
    for url in urls {
        let name = format!("the image \"{url}\" is not shown: ");
        let of_url: Vec<_> = logged.iter().filter(|line| line.contains(&name)).collect();
        assert_eq!(of_url.len(), 1, "{url}: {logged:?}");
        assert!(of_url[0].starts_with("page.html:2:"), "{of_url:?}");
        assert!(!of_url[0].ends_with(&name), "without a cause: {of_url:?}");
    }
    assert_eq!(logged.len(), urls.len());
    assert_eq!(picture(&app).at(1, 1), GREEN);
}
