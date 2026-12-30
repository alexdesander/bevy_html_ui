//! `web-test serve <example>`: an example of the crate for a browser of one's
//! own.

use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader, Read},
    net::{TcpListener, TcpStream},
    path::Path,
    thread,
    time::Duration,
};

use crate::{
    Result,
    browser::Backend,
    http::{send_file, send_not_found},
    wasm::build_example,
};

/// The MIME type and the content of each path.
type Files = HashMap<String, (&'static str, Vec<u8>)>;

const EXAMPLES: [&str; 7] = [
    "inventory",
    "dialogue",
    "settings",
    "garage",
    "menu",
    "hud",
    "world_panel",
];

/// Builds the example `name` into `dir` and serves it until it is stopped.
pub fn serve(dir: &Path, name: &str, backend: Backend) -> Result<()> {
    if !EXAMPLES.contains(&name) {
        return Err(format!("expected one of {}", EXAMPLES.join(", ")).into());
    }
    build_example(dir, backend, name)?;
    let files = files(dir, name)?;
    let server = TcpListener::bind(("127.0.0.1", 8080))?;
    println!(
        "{name} ({}) at http://{}/",
        backend.name(),
        server.local_addr()?
    );
    // A thread for each connection, because a browser can open one before it
    // has a request to send.
    thread::scope(|scope| {
        for stream in server.incoming() {
            let stream = stream?;
            let files = &files;
            scope.spawn(move || {
                if let Err(error) = respond(&stream, files) {
                    eprintln!("request failed: {error}");
                }
            });
        }
        Ok(())
    })
}

fn files(dir: &Path, name: &str) -> Result<Files> {
    let page = format!(
        r#"<!doctype html><meta charset="utf-8"><title>{name}</title>
        <style>body{{margin:0;background:#101624}} canvas{{display:block}}</style>
        <script type="module">import init from './{name}.js'; await init();</script>"#
    );
    let mut files = Files::from([("/".to_owned(), ("text/html", page.into_bytes()))]);
    for (file, mime) in [
        (format!("{name}.js"), "text/javascript"),
        (format!("{name}_bg.wasm"), "application/wasm"),
    ] {
        files.insert(format!("/{file}"), (mime, fs::read(dir.join(file))?));
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut folders = vec!["examples/assets".to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(root.join(&folder))? {
            let entry = entry?;
            let file = format!("{folder}/{}", entry.file_name().to_string_lossy());
            if entry.file_type()?.is_dir() {
                folders.push(file);
                continue;
            }
            let mime = match Path::new(&file).extension().and_then(|ext| ext.to_str()) {
                Some("html") => "text/html",
                Some("css") => "text/css",
                Some("png") => "image/png",
                Some("ttf") => "font/ttf",
                Some("glb") => "model/gltf-binary",
                _ => continue,
            };
            files.insert(format!("/{file}"), (mime, fs::read(entry.path())?));
        }
    }
    Ok(files)
}

fn respond(stream: &TcpStream, files: &Files) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut line = String::new();
    BufReader::new(stream.take(4096)).read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    if parts.next() == Some("GET")
        && let Some((mime, bytes)) = parts.next().and_then(|path| files.get(path))
    {
        return send_file(stream, mime, bytes);
    }
    send_not_found(stream)
}
