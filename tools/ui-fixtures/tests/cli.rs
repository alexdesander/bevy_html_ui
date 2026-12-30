//! Runs the tool over cases in a temporary directory, with a stand-in for
//! Chromium that prints a fixed result, so no browser is needed.

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

const VALID: &str = "<!DOCTYPE html>\n<html><head></head><body class=\"a\">x</body></html>\n";
const REJECTED: &str = "<!DOCTYPE html>\n<html><head></head><body><div>x</body></html>\n";
/// What the stand-in prints for every page, as the recording script would.
const RESULT: &str = r#"{"viewport":[800,600],"tree":[{"tag":"html","attributes":[],"rect":[0,0,800,600],"props":[],"children":[{"tag":"head","attributes":[],"rect":null,"props":[],"children":[]},{"tag":"body","attributes":[["class","a"]],"rect":[8,8,784,0.5],"props":[],"children":[{"text":"x","rects":[[8,8,10,10]]}]}]}],"selectors":[]}"#;
const FIXTURE: &str = "# chromium 9.8.7 viewport 800x600\nhtml @ 0 0 800 600\n  head\n  body.a @ 8 8 784 0.5\n    \"x\" @ 8 8 10 10\n";

/// `RESULT` with `nodes` (JSON objects, as the recording script writes them)
/// in the body after its text.
fn result_with(nodes: &str) -> String {
    let text = r#"{"text":"x","rects":[[8,8,10,10]]}"#;
    RESULT.replace(text, &format!("{text},{nodes}"))
}

/// A `<p>` with an `onclick` attribute, as the recording script writes it.
const CLICKABLE: &str =
    r#"{"tag":"p","attributes":[["onclick","x()"]],"rect":null,"props":[],"children":[]}"#;

/// A directory of its own for one test, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "ui-fixtures-cli-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).unwrap();
        fs::create_dir_all(path.join("cases/g")).unwrap();
        fs::create_dir(path.join("tmp")).unwrap();
        Scratch(path)
    }

    fn case(&self, name: &str) -> PathBuf {
        self.0.join("cases/g").join(name)
    }

    /// A stand-in for Chromium that checks it got a scripted page with the
    /// Ahem font beside it, leaves files in its profile and temporary
    /// directories as Chromium does, prints `result` in the DOM and exits
    /// with `status`. For a screenshot it checks the flags and that the page
    /// is not the scripted one, leaves a copy of the page as `shown.html`,
    /// and one of `picture.png` as the screenshot.
    fn browser(&self, result: &str, status: u8) -> PathBuf {
        let path = self.0.join("chromium");
        let script = format!(
            "#!/bin/sh\n\
             if [ \"$1\" = --version ]; then echo 'Chromium 9.8.7 stand-in'; exit 0; fi\n\
             for arg; do page=$arg; done\n\
             for arg; do case $arg in --user-data-dir=*) profile=${{arg#--user-data-dir=}};; esac; done\n\
             [ -n \"$profile\" ] || exit 7\n\
             mkdir -p \"$profile\" \"$TMPDIR/org.chromium.Chromium.stand-in\" || exit 8\n\
             page=${{page#file://}}\n\
             for arg; do case $arg in --screenshot=*) shot=${{arg#--screenshot=}};; esac; done\n\
             if [ -n \"$shot\" ]; then\n\
             case \"$*\" in *--hide-scrollbars*--window-size=3,2*--force-device-scale-factor=2*--force-color-profile=srgb*) ;; *) exit 9;; esac\n\
             if grep -q 'const REQUEST' \"$page\"; then exit 10; fi\n\
             cp \"$page\" '{}'; cp '{}' \"$shot\"; exit 0; fi\n\
             grep -q 'const REQUEST' \"$page\" || exit 5\n\
             [ -f \"$(dirname \"$page\")/ahem.ttf\" ] || exit 6\n\
             printf '%s' '<html><body><script type=\"application/json\" id=\"html-ui-fixture\">{result}</script></body></html>'\n\
             exit {status}\n",
            self.0.join("shown.html").display(),
            self.0.join("picture.png").display()
        );
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// Runs the tool over the cases with `chromium` and the arguments after
    /// the cases directory.
    fn run(&self, command: &str, chromium: &Path, args: &[&str]) -> (bool, String) {
        let Output { status, stderr, .. } = Command::new(env!("CARGO_BIN_EXE_ui-fixtures"))
            .arg(command)
            .arg(self.0.join("cases"))
            .arg("--chromium")
            .arg(chromium)
            .args(args)
            .env("TMPDIR", self.0.join("tmp"))
            .output()
            .unwrap();
        (status.success(), String::from_utf8(stderr).unwrap())
    }

    /// Makes the group of the cases a picture group of 3x2 at scale 2, and
    /// `picture.png` the screenshot the stand-in leaves: `size` pixels of
    /// one color, but the first one of `first`.
    fn picture(&self, size: [u32; 2], first: [u8; 3]) -> Vec<u8> {
        fs::write(self.case("pictures"), "3x2@2\n").unwrap();
        let mut data = [10, 20, 30].repeat((size[0] * size[1]) as usize);
        data[..3].copy_from_slice(&first);
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, size[0], size[1]);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&data).unwrap();
        writer.finish().unwrap();
        fs::write(self.0.join("picture.png"), &file).unwrap();
        file
    }

    /// What is left in the tool's temporary directory.
    fn leftovers(&self) -> Vec<PathBuf> {
        fs::read_dir(self.0.join("tmp"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_case_whose_tree_holds_a_script_is_refused() {
    let scratch = Scratch::new();
    let case = scratch.case("scripted.html");
    fs::write(
        &case,
        VALID.replace("x</body>", "x<SCRIPT>1</SCRIPT></body>"),
    )
    .unwrap();
    let script = r#"{"tag":"script","attributes":[],"rect":null,"props":[],"children":[{"text":"1","rects":[]}]}"#;
    let browser = scratch.browser(&result_with(script), 0);
    let (ok, stderr) = scratch.run("record", &browser, &[]);
    assert!(!ok);
    assert!(
        stderr.contains("scripted.html: a case holds no <script>"),
        "{stderr}"
    );
    assert!(!case.with_extension("expected").exists());
    assert_eq!(scratch.leftovers(), Vec::<PathBuf>::new());
}

#[test]
fn strict_refuses_a_case_the_crate_rejects_and_the_default_records_it() {
    let scratch = Scratch::new();
    let browser = scratch.browser(RESULT, 0);
    let case = scratch.case("rejected.html");
    fs::write(&case, REJECTED).unwrap();

    let (ok, stderr) = scratch.run("record", &browser, &["--strict"]);
    assert!(!ok);
    assert!(
        stderr.contains("rejected.html: bevy_html_ui rejects it: "),
        "{stderr}"
    );
    assert!(!case.with_extension("expected").exists());

    let (ok, stderr) = scratch.run("record", &browser, &[]);
    assert!(ok, "{stderr}");
    assert!(stderr.contains("recording it anyway"), "{stderr}");
    assert_eq!(
        fs::read_to_string(case.with_extension("expected")).unwrap(),
        FIXTURE
    );
    assert_eq!(scratch.leftovers(), Vec::<PathBuf>::new());
}

#[test]
fn a_tree_only_group_is_recorded_without_boxes() {
    let scratch = Scratch::new();
    let browser = scratch.browser(RESULT, 0);
    let case = scratch.case("valid.html");
    fs::write(&case, VALID).unwrap();
    fs::write(scratch.case("tree-only"), "").unwrap();
    let (ok, stderr) = scratch.run("record", &browser, &[]);
    assert!(ok, "{stderr}");
    assert_eq!(
        fs::read_to_string(case.with_extension("expected")).unwrap(),
        "# chromium 9.8.7 viewport 800x600\nhtml\n  head\n  body.a\n    \"x\"\n"
    );
}

#[test]
fn check_reports_a_changed_fixture_and_an_orphan_without_writing() {
    let scratch = Scratch::new();
    let browser = scratch.browser(RESULT, 0);
    let case = scratch.case("valid.html");
    fs::write(&case, VALID).unwrap();
    let fixture = case.with_extension("expected");

    let (ok, stderr) = scratch.run("check", &browser, &[]);
    assert!(!ok);
    assert!(stderr.contains("valid.html: no fixture"), "{stderr}");
    assert!(!fixture.exists());

    let changed = FIXTURE.replace("0.5", "1");
    fs::write(&fixture, &changed).unwrap();
    let (ok, stderr) = scratch.run("check", &browser, &[]);
    assert!(!ok);
    assert!(
        stderr.contains(
            "valid.html: line 4: fixture `  body.a @ 8 8 784 1`, Chromium `  body.a @ 8 8 784 0.5`"
        ),
        "{stderr}"
    );
    assert_eq!(fs::read_to_string(&fixture).unwrap(), changed);

    fs::write(&fixture, FIXTURE).unwrap();
    assert_eq!(scratch.run("check", &browser, &[]), (true, String::new()));

    fs::write(scratch.case("gone.selectors"), "p\n").unwrap();
    let (ok, stderr) = scratch.run("check", &browser, &[]);
    assert!(!ok);
    assert!(
        stderr.contains("gone.selectors: there is no .html case for it"),
        "{stderr}"
    );
}

#[test]
fn only_records_the_cases_whose_path_holds_the_substring() {
    let scratch = Scratch::new();
    let browser = scratch.browser(RESULT, 0);
    for name in ["one.html", "two.html"] {
        fs::write(scratch.case(name), VALID).unwrap();
    }
    let (ok, stderr) = scratch.run("record", &browser, &["--only", "g/tw"]);
    assert!(ok, "{stderr}");
    assert!(scratch.case("two.expected").exists());
    assert!(!scratch.case("one.expected").exists());

    let (ok, stderr) = scratch.run("record", &browser, &["--only", "three"]);
    assert!(!ok);
    assert!(stderr.contains("no cases in"), "{stderr}");
}

#[test]
fn a_failing_browser_or_a_wrong_viewport_fails_the_case_and_leaves_nothing_behind() {
    let scratch = Scratch::new();
    let case = scratch.case("valid.html");
    fs::write(&case, VALID).unwrap();

    let (ok, stderr) = scratch.run("record", &scratch.browser(RESULT, 3), &[]);
    assert!(!ok);
    assert!(
        stderr.contains("valid.html: Chromium failed: exit status: 3"),
        "{stderr}"
    );
    assert_eq!(scratch.leftovers(), Vec::<PathBuf>::new());

    let small = RESULT.replace("[800,600]", "[800,513]");
    let (ok, stderr) = scratch.run("record", &scratch.browser(&small, 0), &[]);
    assert!(!ok);
    assert!(
        stderr.contains("valid.html: the viewport is [800,513], not 800x600"),
        "{stderr}"
    );

    let (ok, stderr) = scratch.run("record", &scratch.browser("", 0), &[]);
    assert!(!ok);
    assert!(stderr.contains("bad result from the script"), "{stderr}");
    assert!(!case.with_extension("expected").exists());
    assert_eq!(scratch.leftovers(), Vec::<PathBuf>::new());
}

#[test]
fn a_group_named_as_a_browser_directory_is_recorded() {
    let scratch = Scratch::new();
    let group = scratch.0.join("cases/b0");
    fs::create_dir(&group).unwrap();
    fs::write(group.join("valid.html"), VALID).unwrap();
    let (ok, stderr) = scratch.run("record", &scratch.browser(RESULT, 0), &[]);
    assert!(ok, "{stderr}");
    assert_eq!(scratch.leftovers(), Vec::<PathBuf>::new());
}

#[test]
fn a_case_whose_tree_holds_an_event_handler_attribute_is_refused() {
    let scratch = Scratch::new();
    let case = scratch.case("handler.html");
    fs::write(&case, VALID.replace("<body ", "<body OnLoad=\"x()\" ")).unwrap();
    let handler = RESULT.replace(r#"[["class","a"]]"#, r#"[["OnLoad","x()"],["class","a"]]"#);
    let (ok, stderr) = scratch.run("check", &scratch.browser(&handler, 0), &[]);
    assert!(!ok);
    assert!(
        stderr
            .contains("handler.html: a case holds no event-handler attribute (`OnLoad` on <body>)"),
        "{stderr}"
    );
    assert!(!case.with_extension("expected").exists());
}

#[test]
fn a_case_outside_a_group_or_a_nested_directory_is_refused() {
    let scratch = Scratch::new();
    let browser = scratch.browser(RESULT, 0);
    fs::write(scratch.case("valid.html"), VALID).unwrap();
    for stray in ["cases/stray.html", "cases/g/nested/deep.html"] {
        let path = scratch.0.join(stray);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, VALID).unwrap();
        let (ok, stderr) = scratch.run("record", &browser, &[]);
        assert!(!ok);
        let named = if stray.contains("nested") {
            path.parent().unwrap()
        } else {
            &path
        };
        assert!(
            stderr.contains("may be below the cases directory")
                && stderr.contains(&named.display().to_string()),
            "{stderr}"
        );
        assert!(!scratch.case("valid.expected").exists());
        fs::remove_file(&path).unwrap();
    }
}

#[test]
fn a_case_whose_fonts_did_not_load_fails_and_gets_no_fixture() {
    let scratch = Scratch::new();
    let case = scratch.case("valid.html");
    fs::write(&case, VALID).unwrap();
    let error = r#"{"error":"a font of the case did not load: Ahem (error)"}"#;
    let (ok, stderr) = scratch.run("record", &scratch.browser(error, 0), &[]);
    assert!(!ok);
    assert!(
        stderr.contains("valid.html: a font of the case did not load: Ahem (error)"),
        "{stderr}"
    );
    assert!(!case.with_extension("expected").exists());
}

#[test]
fn a_refused_case_fails_the_run_but_the_other_cases_are_recorded() {
    let scratch = Scratch::new();
    fs::write(scratch.case("clean.html"), VALID).unwrap();
    // Sorted before the clean case, so a refusal that ended the run would show.
    fs::write(scratch.case("a-handler.html"), VALID).unwrap();
    // The stand-in builds a handler only for `a-handler.html`.
    let clean = scratch.browser(RESULT, 0);
    let browser = scratch.0.join("chromium-by-page");
    let script = fs::read_to_string(&clean).unwrap().replace(
        "printf",
        &format!(
            "case $page in *handler.html) printf '%s' '<html><body><script type=\"application/json\" id=\"html-ui-fixture\">{}</script></body></html>'; exit 0;; esac\nprintf",
            result_with(CLICKABLE)
        ),
    );
    fs::write(&browser, script).unwrap();
    fs::set_permissions(&browser, fs::Permissions::from_mode(0o755)).unwrap();

    let (ok, stderr) = scratch.run("record", &browser, &[]);
    assert!(!ok);
    assert!(
        stderr
            .contains("a-handler.html: a case holds no event-handler attribute (`onclick` on <p>)"),
        "{stderr}"
    );
    assert!(!stderr.contains("clean.html"), "{stderr}");
    assert!(!scratch.case("a-handler.expected").exists());
    assert_eq!(
        fs::read_to_string(scratch.case("clean.expected")).unwrap(),
        FIXTURE
    );
}

#[test]
fn an_attribute_name_that_starts_with_a_multibyte_character_is_recorded() {
    // Chromium keeps such names (`<p é="1" €="2">`); `€` is three bytes long.
    let scratch = Scratch::new();
    let case = scratch.case("unicode.html");
    fs::write(&case, VALID).unwrap();
    let result = RESULT.replace(
        r#"[["class","a"]]"#,
        r#"[["class","a"],["é","1"],["€","2"]]"#,
    );
    let (ok, stderr) = scratch.run("record", &scratch.browser(&result, 0), &[]);
    assert!(ok, "{stderr}");
    assert_eq!(
        fs::read_to_string(case.with_extension("expected")).unwrap(),
        FIXTURE.replace("body.a @", "body.a [é=\"1\" €=\"2\"] @")
    );
}

#[test]
fn an_event_handler_after_any_kind_of_comment_end_is_refused() {
    // `<!-->`, `<!--->` and `--!>` all end a comment for Chromium.
    for comment in ["<!-->", "<!--->", "<!-- a --!>"] {
        let scratch = Scratch::new();
        let case = scratch.case("comment.html");
        let body = format!("x{comment}<p onclick=\"x()\">y</p></body>");
        fs::write(&case, VALID.replace("x</body>", &body)).unwrap();
        // The tree Chromium builds for each of them.
        let browser = scratch.browser(&result_with(CLICKABLE), 0);
        let (ok, stderr) = scratch.run("record", &browser, &[]);
        assert!(!ok, "{comment}");
        assert!(!case.with_extension("expected").exists());
        assert!(
            stderr.contains(
                "comment.html: a case holds no event-handler attribute (`onclick` on <p>)"
            ),
            "{comment}: {stderr}"
        );
    }
}

#[test]
fn an_event_handler_after_a_quote_in_a_title_is_refused() {
    // A title's text cannot hold a tag, so Chromium's `<p>` starts after it.
    let scratch = Scratch::new();
    let case = scratch.case("title.html");
    fs::write(
        &case,
        "<!DOCTYPE html>\n<html><head><title>a<b title=\"</title></head>\
         <body><p onclick=\"go()\">x</p></body></html>\n",
    )
    .unwrap();
    // The tree Chromium builds for it: the title's text, then the `<p>`.
    let title = r#"{"tag":"title","attributes":[],"rect":null,"props":[],"children":[{"text":"a<b title=\"","rects":[]}]}"#;
    let result = result_with(CLICKABLE).replace(
        r#""tag":"head","attributes":[],"rect":null,"props":[],"children":[]"#,
        &format!(r#""tag":"head","attributes":[],"rect":null,"props":[],"children":[{title}]"#),
    );
    let (ok, stderr) = scratch.run("record", &scratch.browser(&result, 0), &[]);
    assert!(!ok);
    assert!(!case.with_extension("expected").exists());
    assert!(
        stderr.contains("title.html: a case holds no event-handler attribute (`onclick` on <p>)"),
        "{stderr}"
    );
}

#[test]
fn a_case_in_a_picture_group_gets_a_fixture_and_a_picture() {
    let scratch = Scratch::new();
    let case = scratch.case("valid.html");
    fs::write(&case, VALID).unwrap();
    let browser = scratch.browser(RESULT, 0);
    let png = scratch.picture([6, 4], [0, 0, 0]);

    let (ok, stderr) = scratch.run("check", &browser, &[]);
    assert!(!ok);
    assert!(stderr.contains("valid.html: no fixture"), "{stderr}");
    assert!(stderr.contains("valid.html: no picture"), "{stderr}");
    assert!(!case.with_extension("png").exists());

    assert_eq!(scratch.run("record", &browser, &[]), (true, String::new()));
    assert_eq!(
        fs::read_to_string(case.with_extension("expected")).unwrap(),
        FIXTURE
    );
    assert_eq!(fs::read(case.with_extension("png")).unwrap(), png);
    assert_eq!(scratch.run("check", &browser, &[]), (true, String::new()));
    assert_eq!(scratch.leftovers(), Vec::<PathBuf>::new());
}

#[test]
fn the_page_of_a_screenshot_loads_the_images_before_it_shows_the_case() {
    let scratch = Scratch::new();
    let source = VALID.replace(">x<", ">x &amp; \\ \"y\"<");
    fs::write(scratch.case("valid.html"), &source).unwrap();
    let browser = scratch.browser(RESULT, 0);
    scratch.picture([6, 4], [0, 0, 0]);
    assert_eq!(scratch.run("record", &browser, &[]), (true, String::new()));

    let page = fs::read_to_string(scratch.0.join("shown.html")).unwrap();
    let (_, rest) = page.split_once("const IMAGES = ").unwrap();
    let (images, rest) = rest.split_once(", SOURCE = ").unwrap();
    let (json, _) = rest.split_once(";\n").unwrap();
    let images: Vec<String> = serde_json::from_str(images).unwrap();
    assert!(images.contains(&"tile.png".to_owned()), "{images:?}");
    assert!(!json.contains('<'), "the case could end the script: {json}");
    assert_eq!(serde_json::from_str::<String>(json).unwrap(), source);
}

#[test]
fn check_compares_the_pixels_of_pictures_and_finds_orphans() {
    let scratch = Scratch::new();
    let case = scratch.case("valid.html");
    let picture = case.with_extension("png");
    fs::write(&case, VALID).unwrap();
    let browser = scratch.browser(RESULT, 0);
    scratch.picture([6, 4], [0, 0, 0]);
    assert!(scratch.run("record", &browser, &[]).0);

    let changed = scratch.picture([6, 4], [0, 1, 0]);
    let (ok, stderr) = scratch.run("check", &browser, &[]);
    assert!(!ok);
    assert!(
        stderr.contains("valid.html: 1 pixels of the picture differ, first at 0 0: picture [0, 0, 0, 255], Chromium [0, 1, 0, 255]"),
        "{stderr}"
    );
    assert_ne!(fs::read(&picture).unwrap(), changed);

    fs::write(&picture, scratch.picture([3, 2], [0, 0, 0])).unwrap();
    scratch.picture([6, 4], [0, 0, 0]);
    let (ok, stderr) = scratch.run("check", &browser, &[]);
    assert!(!ok);
    assert!(
        stderr.contains("valid.html: the picture is 3x2, Chromium's is 6x4"),
        "{stderr}"
    );

    assert!(scratch.run("record", &browser, &[]).0);
    fs::write(scratch.case("gone.png"), "").unwrap();
    let (ok, stderr) = scratch.run("check", &browser, &[]);
    assert!(!ok);
    assert!(
        stderr.contains("gone.png: there is no .html case for it"),
        "{stderr}"
    );
    fs::remove_file(scratch.case("gone.png")).unwrap();
    fs::remove_file(scratch.case("pictures")).unwrap();
    let (ok, stderr) = scratch.run("check", &browser, &[]);
    assert!(!ok);
    assert!(
        stderr.contains("valid.png: its group has no `pictures` file"),
        "{stderr}"
    );
}

#[test]
fn a_screenshot_of_the_wrong_size_or_a_bad_pictures_file_fails_and_leaves_no_files() {
    let scratch = Scratch::new();
    let case = scratch.case("valid.html");
    fs::write(&case, VALID).unwrap();
    let browser = scratch.browser(RESULT, 0);
    scratch.picture([3, 2], [0, 0, 0]);
    let (ok, stderr) = scratch.run("record", &browser, &[]);
    assert!(!ok);
    assert!(
        stderr.contains("valid.html: the screenshot is 3x2, not 6x4"),
        "{stderr}"
    );
    assert!(!case.with_extension("expected").exists());
    assert!(!case.with_extension("png").exists());

    for bad in ["", "3", "3x2@0", "3x2@1.5", "9999x2", "3x2 extra"] {
        fs::write(scratch.case("pictures"), bad).unwrap();
        let (ok, stderr) = scratch.run("record", &browser, &[]);
        assert!(!ok, "{bad}");
        assert!(stderr.contains("g/pictures: `"), "{bad}: {stderr}");
    }
    assert_eq!(scratch.leftovers(), Vec::<PathBuf>::new());
}

/// A PNG of the same pixels as `Scratch::picture` gives, in another layout.
fn rgba_picture(size: [u32; 2], first: [u8; 4]) -> Vec<u8> {
    let mut data = [10, 20, 30, 255].repeat((size[0] * size[1]) as usize);
    data[..4].copy_from_slice(&first);
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, size[0], size[1]);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::NoCompression);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&data).unwrap();
    writer.finish().unwrap();
    file
}

#[test]
fn check_takes_another_file_of_the_same_pixels_and_refuses_one_it_cannot_read() {
    let scratch = Scratch::new();
    let case = scratch.case("valid.html");
    let picture = case.with_extension("png");
    fs::write(&case, VALID).unwrap();
    let browser = scratch.browser(RESULT, 0);
    let recorded = scratch.picture([6, 4], [0, 0, 0]);
    assert!(scratch.run("record", &browser, &[]).0);

    let other = rgba_picture([6, 4], [0, 0, 0, 255]);
    assert_ne!(other, recorded);
    fs::write(&picture, other).unwrap();
    assert_eq!(scratch.run("check", &browser, &[]), (true, String::new()));

    // Only the alpha of one pixel differs.
    fs::write(&picture, rgba_picture([6, 4], [0, 0, 0, 254])).unwrap();
    let (ok, stderr) = scratch.run("check", &browser, &[]);
    assert!(!ok);
    assert!(
        stderr.contains("valid.html: 1 pixels of the picture differ, first at 0 0: picture [0, 0, 0, 254], Chromium [0, 0, 0, 255]"),
        "{stderr}"
    );

    for broken in [&recorded[..0], &recorded[..recorded.len() - 20], b"no PNG"] {
        fs::write(&picture, broken).unwrap();
        let (ok, stderr) = scratch.run("check", &browser, &[]);
        assert!(!ok);
        assert!(
            stderr.contains("valid.html: the picture cannot be read: "),
            "{stderr}"
        );
        assert_eq!(fs::read(&picture).unwrap(), broken);
    }
    assert!(scratch.run("record", &browser, &[]).0);
    assert_eq!(fs::read(&picture).unwrap(), recorded);
}

#[test]
fn only_records_and_checks_the_pictures_of_the_cases_it_names() {
    let scratch = Scratch::new();
    let browser = scratch.browser(RESULT, 0);
    for name in ["one.html", "two.html"] {
        fs::write(scratch.case(name), VALID).unwrap();
    }
    let old = scratch.picture([6, 4], [0, 0, 0]);
    assert!(scratch.run("record", &browser, &[]).0);

    let new = scratch.picture([6, 4], [0, 0, 9]);
    let (ok, stderr) = scratch.run("check", &browser, &["--only", "g/two"]);
    assert!(!ok);
    assert!(stderr.contains("two.html: 1 pixels"), "{stderr}");
    assert!(!stderr.contains("one.html"), "{stderr}");

    let (ok, stderr) = scratch.run("record", &browser, &["--only", "g/two"]);
    assert!(ok, "{stderr}");
    assert_eq!(fs::read(scratch.case("one.png")).unwrap(), old);
    assert_eq!(fs::read(scratch.case("two.png")).unwrap(), new);
    let (ok, stderr) = scratch.run("check", &browser, &["--only", "g/two"]);
    assert!(ok, "{stderr}");
}

#[test]
fn a_group_without_a_pictures_file_gets_no_pictures_beside_one_that_has_it() {
    let scratch = Scratch::new();
    let browser = scratch.browser(RESULT, 0);
    fs::write(scratch.case("valid.html"), VALID).unwrap();
    scratch.picture([6, 4], [0, 0, 0]);
    let plain = scratch.0.join("cases/plain");
    fs::create_dir(&plain).unwrap();
    fs::write(plain.join("valid.html"), VALID).unwrap();
    assert_eq!(scratch.run("record", &browser, &[]), (true, String::new()));
    assert!(scratch.case("valid.png").exists());
    assert!(plain.join("valid.expected").exists());
    assert!(!plain.join("valid.png").exists());
    assert_eq!(scratch.run("check", &browser, &[]), (true, String::new()));
}

#[test]
fn a_tree_only_picture_group_at_scale_1_gets_both_kinds_of_files() {
    let scratch = Scratch::new();
    let case = scratch.case("valid.html");
    fs::write(&case, VALID).unwrap();
    let png = scratch.picture([3, 2], [0, 0, 0]);
    fs::write(scratch.case("pictures"), "3x2").unwrap();
    fs::write(scratch.case("tree-only"), "").unwrap();
    let browser = scratch.browser(RESULT, 0);
    let script = fs::read_to_string(&browser).unwrap();
    let at_1 = script.replace("scale-factor=2", "scale-factor=1");
    assert_ne!(at_1, script);
    fs::write(&browser, at_1).unwrap();
    assert_eq!(scratch.run("record", &browser, &[]), (true, String::new()));
    assert_eq!(fs::read(case.with_extension("png")).unwrap(), png);
    assert_eq!(
        fs::read_to_string(case.with_extension("expected")).unwrap(),
        "# chromium 9.8.7 viewport 800x600\nhtml\n  head\n  body.a\n    \"x\"\n"
    );
}

#[test]
fn a_screenshot_that_fails_or_is_missing_or_is_no_png_keeps_the_old_files_of_its_case() {
    let scratch = Scratch::new();
    let browser = scratch.browser(RESULT, 0);
    for name in ["bad.html", "good.html"] {
        fs::write(scratch.case(name), VALID).unwrap();
    }
    let old = scratch.picture([6, 4], [0, 0, 0]);
    assert!(scratch.run("record", &browser, &[]).0);
    fs::write(scratch.case("bad.expected"), "old").unwrap();
    let new = scratch.picture([6, 4], [0, 0, 9]);

    let script = fs::read_to_string(&browser).unwrap();
    for (command, message) in [
        ("exit 4", "bad.html: Chromium failed: exit status: 4"),
        ("exit 0", "bad.html: Chromium left no screenshot: "),
        (
            "echo text > \"$shot\"; exit 0",
            "bad.html: the screenshot cannot be read: ",
        ),
    ] {
        fs::write(scratch.case("good.png"), &old).unwrap();
        let failing = script.replace(
            "if grep -q 'const REQUEST'",
            &format!("case $page in *bad.html) {command};; esac\nif grep -q 'const REQUEST'"),
        );
        assert_ne!(failing, script);
        fs::write(&browser, failing).unwrap();
        let (ok, stderr) = scratch.run("record", &browser, &[]);
        assert!(!ok);
        assert!(stderr.contains(message), "{stderr}");
        assert!(!stderr.contains("good.html"), "{stderr}");
        assert_eq!(
            fs::read_to_string(scratch.case("bad.expected")).unwrap(),
            "old"
        );
        assert_eq!(fs::read(scratch.case("bad.png")).unwrap(), old);
        assert_eq!(fs::read(scratch.case("good.png")).unwrap(), new);
        assert_eq!(scratch.leftovers(), Vec::<PathBuf>::new());
    }
}
