//! The server that gives the browser its cases and checks what it draws.

use std::{
    collections::HashMap,
    fs, io,
    net::{TcpListener, TcpStream},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

use bevy_html_ui::testing::{
    Rgba, check_glyphs, check_patched, compare, recorded, ui_common::*, write_pictures,
};

use crate::{
    Result, browser_app,
    cases::Case,
    http::{Request, send_file, send_not_found},
};

/// The longest that the HUD may take from its layout to the encoded commands,
/// in µs.
const HUD_LIMIT: f64 = 500.;

pub struct Server<'a> {
    /// The directory with the built library. Pictures that differ go below it.
    dir: &'a Path,
    cases: &'a [Case],
    /// The image files of the cases by name, as JSON.
    images: Vec<u8>,
    /// How far each picture so far is from Chromium's.
    pub pictures: Vec<PictureDifference>,
    /// How many cases have a result. The browser draws them in order.
    pub done: usize,
}

impl<'a> Server<'a> {
    pub fn new(dir: &'a Path, cases: &'a [Case]) -> Result<Server<'a>> {
        let mut images = HashMap::new();
        for entry in fs::read_dir(images_dir())? {
            let path = entry?.path();
            if path.extension().is_some_and(|ext| ext == "png") {
                images.insert(
                    path.file_name().unwrap().to_str().unwrap().to_owned(),
                    fs::read(path)?,
                );
            }
        }
        Ok(Server {
            dir,
            cases,
            images: serde_json::to_vec(&images)?,
            pictures: Vec::new(),
            done: 0,
        })
    }

    /// Answers requests until `stop`, or until a result is wrong. `listener`
    /// must not block.
    pub fn run(&mut self, listener: &TcpListener, stop: &AtomicBool) -> Result<()> {
        while !stop.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((stream, _)) => self.respond(&stream)?,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(1))
                }
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }

    fn respond(&mut self, stream: &TcpStream) -> Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        let Some(mut request) = Request::read(stream)? else {
            return Ok(());
        };
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/") => send_file(
                stream,
                "text/html",
                b"<!doctype html><title>UI</title><body style='margin:0'><canvas id='game'></canvas>",
            ),
            ("GET", "/assets/form.html") => {
                send_file(stream, "text/html", browser_app::form().as_bytes())
            }
            ("GET", path @ "/web_test.js") => {
                send_file(stream, "text/javascript", &fs::read(self.dir.join(&path[1..]))?)
            }
            ("GET", path @ "/web_test_bg.wasm") => {
                send_file(stream, "application/wasm", &fs::read(self.dir.join(&path[1..]))?)
            }
            ("GET", "/images") => send_file(stream, "application/json", &self.images),
            ("GET", path) if path.starts_with("/case/") => {
                if self.done.is_multiple_of(50) {
                    println!("case {}", self.done + 1);
                }
                let case = self
                    .cases
                    .get(path[6..].parse::<usize>()?)
                    .ok_or("unknown case")?;
                send_file(stream, "application/json", &case.source)
            }
            ("POST", path) if path == format!("/pixels/{}", self.done) => {
                self.check_result(&mut request)?;
                self.done += 1;
                send_file(stream, "text/plain", b"")
            }
            _ => send_not_found(stream),
        }
    }

    /// Checks what the browser sends for the next case: the times of the HUD,
    /// or the pixels of any other case.
    fn check_result(&mut self, request: &mut Request) -> Result<()> {
        let case = self.cases.get(self.done).ok_or("extra result")?;
        if case.name == "hud" {
            if request.length > 128 {
                return Err("invalid timing data".into());
            }
            return check_hud_times(&request.body()?);
        }
        let (width, height) = case.size();
        if request.length != (width * height * 4) as usize {
            return Err(format!("wrong size for {}", case.name).into());
        }
        let rgba = request.body()?;
        if let Some((path, view)) = &case.picture {
            let actual = Rgba {
                width,
                height,
                rgba: on_white(rgba),
            };
            let expected = recorded(path, view)?;
            let picture = compare(&case.name, &expected, &actual);
            if !picture.is_small() {
                write_pictures(&self.dir.join("pictures"), &case.name, &expected, &actual);
            }
            self.pictures.push(picture);
            return Ok(());
        }
        match case.name.as_str() {
            "panel" => check_panel(&rgba),
            "atlas" => check_atlas(&rgba),
            // SwiftShader's angles are coarser, which moves the hard stops of
            // sweeps.
            "glyphs" => check_glyphs(rgba, 0.1)?,
            "patched" => check_patched(&rgba)?,
            _ => assert_eq!(&rgba[..4], &[255, 0, 0, 255], "deep document"),
        }
        Ok(())
    }
}

fn check_hud_times(json: &[u8]) -> Result<()> {
    let [cpu, upload, draw]: [f64; 3] = serde_json::from_slice(json)?;
    println!("800×600 HUD: CPU {cpu:.1} µs, upload {upload:.1} µs, draw and submit {draw:.1} µs");
    if cpu > HUD_LIMIT {
        return Err("HUD exceeded 0.5 ms through encoding".into());
    }
    Ok(())
}

/// Premultiplied pixels in front of the white that Chromium's pictures have
/// behind the page.
fn on_white(mut rgba: Vec<u8>) -> Vec<u8> {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let white = 255 - pixel[3];
        *pixel = pixel.map(|c| c.saturating_add(white));
    }
    rgba
}

fn check_panel(rgba: &[u8]) {
    for row in rgba.as_chunks::<64>().0 {
        assert_eq!(&row[..4], &[255, 0, 0, 255]);
        assert!(
            row[60..]
                .iter()
                .zip([0, 0, 188, 128])
                .all(|(a, b)| a.abs_diff(b) <= 2),
            "{row:?}"
        );
        assert!(row[28] > 200 && row[30] > 30, "{row:?}");
    }
}

fn check_atlas(rgba: &[u8]) {
    assert!(
        rgba.as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] > 128 && p[0] != p[2])
            .count()
            > 100,
        "missing bitmap glyph"
    );
}
