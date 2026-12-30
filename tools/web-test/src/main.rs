//! Tests the crate in a real browser, headless Chromium.
//!
//! `web-test` builds `lib.rs` for WebAssembly, once for each of WebGL 2 and
//! WebGPU, and serves it to Chromium. There it draws the cases of the picture
//! groups and a few scenes. The server compares each result with the picture
//! that Chromium itself made of the case. Then a game with a form runs in the
//! page, and this program drives it as a user does.
//!
//! - `--only <name>` runs a part, and an unknown name lists the parts.
//! - `--backend webgl2|webgpu` runs one of the two.
//! - `web-test serve <example>` serves an example instead.
//!
//! | Module | What it holds |
//! | --- | --- |
//! | `wasm` | building for the browser |
//! | `cases` | what the browser draws |
//! | `server` | the server, and the checks of what the browser drew |
//! | `bounds` | how far a picture may be from Chromium's |
//! | `browser` | starting Chromium |
//! | `browser_app` | driving the game |
//! | `serve` | the server for an example |
//! | `http` | requests and responses |
//!
//! `lib.rs` and `app.rs` are the other side, in the browser.

mod bounds;
mod browser;
mod browser_app;
mod cases;
#[path = "../../cdp.rs"]
mod cdp;
mod http;
mod serve;
mod server;
mod wasm;

use std::{
    env, fs,
    net::TcpListener,
    path::Path,
    process,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

use browser::Backend;
use cases::Case;
use server::Server;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

struct Options {
    /// The example to serve instead of testing.
    serve: Option<String>,
    /// The backend that `--backend` names.
    backend: Option<Backend>,
    only: Option<String>,
}

impl Options {
    /// Reads the arguments after the name of the program.
    fn read(args: impl Iterator<Item = String>) -> Result<Options> {
        let mut args = args.peekable();
        let mut options = Options {
            serve: None,
            backend: None,
            only: None,
        };
        if args.next_if(|s| s == "serve").is_some() {
            options.serve = Some(args.next().ok_or("missing example")?);
        }
        while let Some(flag) = args.next() {
            let value = args.next().ok_or("missing value")?;
            match flag.as_str() {
                "--backend" => {
                    let named = Backend::ALL.into_iter().find(|b| b.name() == value);
                    options.backend = Some(named.ok_or("expected webgl2 or webgpu")?);
                }
                "--only" if options.serve.is_none() => options.only = Some(value),
                _ => return Err(format!("unknown argument {flag}").into()),
            }
        }
        Ok(options)
    }

    /// The backends to test. `--only app-<backend>` names one too.
    fn backends(&self) -> Result<Vec<Backend>> {
        let mut backends = match self.backend {
            Some(backend) => vec![backend],
            None => Backend::ALL.to_vec(),
        };
        if let Some(app) = self.only.as_deref().and_then(|s| s.strip_prefix("app-")) {
            backends.retain(|b| b.name() == app);
            if backends.is_empty() {
                return Err("app and backend differ".into());
            }
        }
        Ok(backends)
    }
}

fn main() -> Result<()> {
    let options = Options::read(env::args().skip(1))?;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .join("target/web-test");
    fs::create_dir_all(&dir)?;
    if let Some(name) = &options.serve {
        return serve::serve(&dir, name, options.backend.unwrap_or(Backend::WebGl2));
    }
    let only = options.only.as_deref();
    let cases = cases::cases_to_draw(only)?;
    for backend in options.backends()? {
        wasm::build_tests(&dir, backend)?;
        run(&dir, backend, &cases, only)?;
    }
    Ok(())
}

/// Tests the library that is built in `dir`.
fn run(dir: &Path, backend: Backend, cases: &[Case], only: Option<&str>) -> Result<()> {
    let mut server = Server::new(dir, cases)?;
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    listener.set_nonblocking(true)?;
    let url = format!("http://{}/", listener.local_addr()?);
    let backend_name = backend.name();
    println!("{backend_name} running {} cases", cases.len());
    // A short path, because Chromium puts a Unix socket below it, and the path
    // of a socket has a limit.
    let temp = dir.parent().unwrap().join(format!("w{}", process::id()));
    fs::create_dir(&temp)?;
    let stop = AtomicBool::new(false);
    thread::scope(|scope| -> Result<()> {
        let worker = scope.spawn(|| server.run(&listener, &stop));
        let visited = browser::visit(&url, &temp, backend, cases.len(), only);
        stop.store(true, Ordering::Release);
        let served = worker.join().unwrap();
        remove_browser_files(&temp);
        // An error of the server is the cause of the browser's.
        served?;
        visited.map_err(|error| {
            format!("{error} (see {})", temp.with_extension("log").display()).into()
        })
    })?;
    let Server { pictures, done, .. } = server;
    if done != cases.len() {
        return Err(format!("missing result for {}", cases[done].name).into());
    }
    if !pictures.is_empty() {
        bounds::check(&pictures)?;
    }
    println!(
        "{backend_name} passed {} pictures, {} other cases",
        pictures.len(),
        done - pictures.len()
    );
    Ok(())
}

/// Removes `dir`. Tries for 2 seconds, because helper processes of the browser
/// can outlive it for a moment and still write there.
fn remove_browser_files(dir: &Path) {
    for _ in 0..100 {
        if fs::remove_dir_all(dir).is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
}
