# Headless core

Without the plugin, the crate has no app, no renderer and no GPU. You give it HTML, CSS, fonts and input, and it gives you a display list. Use it for tools, tests or an engine of your own.

```toml
[dependencies]
bevy_html_ui = { version = "0.1", default-features = false }
bevy_reflect = "0.20"
```

## A document from start to finish

This is `hello.html`.

```html
<!DOCTYPE html>
<html>
<head>
<link rel="stylesheet" href="hello.css">
</head>
<body>
<div class="panel" id="panel" data-class-tick="clock.seconds % 2 == 1"><h1>Hello</h1><p>Seconds: <span id="seconds">{{clock.seconds}}</span></p></div>
</body>
</html>
```

And this is `hello.css`. The counter changes its color on odd seconds.

```css
.panel { padding: 8px; color: white; background: #232333 }
.tick #seconds { color: #f08c28 }
```

The data comes from a `Sources`. It gives each name a value and a revision. A new revision means that the value may have changed.

```rust
use std::sync::Arc;

use bevy_html_ui::{Document, FontEnv, Formatters, Location, Sources, Viewport, css, html};
use bevy_reflect::{PartialReflect, Reflect};

#[derive(Reflect)]
struct Clock { seconds: u64 }

impl Sources for Clock {
    fn revision(&self, name: &str) -> Option<u64> {
        (name == "clock").then_some(self.seconds)
    }

    fn value(&self, name: &str) -> Option<&dyn PartialReflect> {
        (name == "clock").then_some(self)
    }
}

fn hello(source: &str, styles: &str, fonts: &mut FontEnv<'_>) -> Document {
    // 1. Parse the HTML and the sheet it links.
    let parsed = html::parse(source).unwrap();
    let (sheet, _) = css::Stylesheet::parse(styles, Location { line: 1, column: 1 });
    let sheet = Arc::new(sheet);

    // 2. Put the sheets in order. The first closure loads a linked or
    //    imported file, the second parses a `<style>`.
    let (sheets, _) = css::expand_sheets(
        &parsed.styles,
        &mut |url, _| {
            (url == "hello.css").then(|| css::LoadedSheet { url: url.into(), sheet: sheet.clone() })
        },
        &mut |text, at| css::Stylesheet::parse(text, at).0.into(),
    );

    // 3. Make the document. The locations are for messages.
    let mut document = Document::with_style_locations(parsed.dom, parsed.style_attributes)
        .with_binding_locations(parsed.binding_locations);
    document.set_sheets(sheets);
    document.set_viewport(Viewport { width: 800.0, height: 600.0, scale: 1.0 });

    // 4. In every frame: apply the bindings, then update.
    document.update_bindings(&Clock { seconds: 3 }, &Formatters::new());
    document.update(fonts);
    document
}
```

`document.display_list()` then holds what to paint, in physical pixels. Every step returns its problems as `Diagnostic` values, which this example ignores.

The [fixture document](../../tests/fixtures/ui/hello.html) shows more: controls, images and motion.

## In every frame

| Step | Call |
| --- | --- |
| Input | `handle` with a `Clipboard` such as `MemoryClipboard`, then `take_events` and `take_actions` |
| Time | `set_clock` with the scene time for animations and the real time for the caret and smooth scrolling |
| Bindings | `update_bindings`. It evaluates only what reads a source with a new revision. |
| Update | `update` styles, lays out and paints what has changed |

## Fonts

A `FontEnv` holds parley's `FontContext` with your fonts, its `LayoutContext`, the default family and the `LanguageFonts`. Give it a new `generation` whenever the fonts change.

Text is shaped on the calling thread. To shape long documents on several threads, pass an `Arc<dyn Parallel>` to `Document::set_parallel`. Small changes stay on the calling thread.

## Images

`Document::images` lists the images that a document uses. Load them yourself, and report the state and size of each with `Document::set_image`. When you draw the display list, you supply the pixels.

## Two-way bindings

Each `input` event of a bound control queues a write.

1. `take_writes` gives the last write of each control.
2. `write.source()` names the source. Call `write.apply(&mut data)` on its value.
3. Pass the result to `report_write(&write, result)`. The next `update_bindings` reports a failure.

## Translation

Implement `translation::Translator`, or build a `translation::Catalog` from Fluent files with `Catalog::from_files` (feature `fluent`). Pass it in an `Arc` to `Document::set_translator` before `update_bindings`, and again if you replace it. Without a translator, `t()` is an error. `translation::os_languages` reads the languages of the system or the browser, and with Fluent `translation::negotiate` picks the best one.
