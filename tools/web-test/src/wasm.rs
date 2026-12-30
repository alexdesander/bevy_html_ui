//! Building for the browser.

use std::{path::Path, process::Command};

use crate::{Result, browser::Backend};

/// Builds the library of this package into `dir`, as `web_test.js` and
/// `web_test_bg.wasm`.
pub fn build_tests(dir: &Path, backend: Backend) -> Result<()> {
    let arguments = ["-p", "web-test", "--lib", "--features", backend.name()];
    build(dir, &arguments, "web_test.wasm")
}

/// Builds an example of the crate into `dir`, as `<name>.js` and
/// `<name>_bg.wasm`.
pub fn build_example(dir: &Path, backend: Backend, name: &str) -> Result<()> {
    let feature = format!("bevy/{}", backend.name());
    let arguments = [
        "-p",
        "bevy_html_ui",
        "--example",
        name,
        "--features",
        &feature,
    ];
    build(dir, &arguments, &format!("examples/{name}.wasm"))
}

/// Runs `cargo build` with `arguments` and generates the JavaScript for
/// `file`, which it leaves in its release directory.
fn build(dir: &Path, arguments: &[&str], file: &str) -> Result<()> {
    let built = Command::new(env!("CARGO"))
        .args(["build", "--release", "--target", "wasm32-unknown-unknown"])
        .args(arguments)
        .status()?;
    if !built.success() {
        return Err("wasm build failed".into());
    }
    let release = dir.parent().unwrap().join("wasm32-unknown-unknown/release");
    wasm_bindgen_cli_support::Bindgen::new()
        .web(true)?
        .omit_default_module_path(false)
        .input_path(release.join(file))
        .generate(dir)?;
    Ok(())
}
