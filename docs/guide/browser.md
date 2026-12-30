# Running in a browser

The same game runs in a browser as WebAssembly, on WebGL2 or WebGPU.

## Build

Install the tools once. The version of `wasm-bindgen-cli` must match the `wasm-bindgen` in your game's `Cargo.lock`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
cargo install basic-http-server
```

Create `web/index.html` for the game `voyage`. Bevy adds the canvas.

```html
<!DOCTYPE html>
<meta charset="utf-8">
<title>Voyage</title>
<style>body { margin: 0 } canvas { display: block }</style>
<script type="module">import init from "./voyage.js"; await init({module_or_path: "./voyage_bg.wasm"});</script>
```

Build, copy the assets and serve the folder. Then open [localhost:4000](http://localhost:4000/).

```sh
cargo build --release --target wasm32-unknown-unknown --features bevy/webgl2
wasm-bindgen --target web --out-dir web target/wasm32-unknown-unknown/release/voyage.wasm
cp -R assets web/
basic-http-server web -a 127.0.0.1:4000
```

**WebGPU:** build with `bevy/webgpu` instead. Bevy chooses at compile time and prefers WebGPU if both are enabled, so ship two builds.

**Size:** see [download size](../performance.md#download-size) for a smaller build.

## Hosting

- Serve over HTTPS or from localhost.
- Send the `.wasm` file as `application/wasm`.
- Answer 404 for missing files. Bevy asks for `.meta` files, and an index page in their place breaks loading.
- To use a canvas of your own page, set `Window.canvas`. To follow the size of its container, set `fit_canvas_to_parent`.

## Text input

While a text field is edited, a hidden text element of the page has the focus, at the caret. This gives you the browser's IME, its clipboard and the phone keyboard, which follows the field's `inputmode`. Passwords turn off composition and suggestions.

Keys still reach the canvas and Bevy, but the page notices:

- `document.activeElement` changes, and listeners that capture keys on the page can see a key twice.
- Within a frame, edits of the text field come before the other events of the window.
- Text typed in the frame in which the focus moves can reach the previous field or get lost.
- Copy or cut in the same frame as Select All can use the previous selection.

## Phones

- Use the clipboard buttons of the phone's keyboard, or the shortcuts of a hardware keyboard. There is no long-press menu.
- The keyboard for a text field on a [world panel](world-panels.md) opens only in browsers that allow focus after the touch handler returns, because the game finds the panel one frame later.

See [Status](../../README.md#status) for what has been tested.
