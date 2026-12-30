# Fonts and translation

## Fonts

Name a font file in CSS.

```css
@font-face { font-family: Voyage; src: url(AdwaitaSans-Regular.ttf) }
body { font: 16px Voyage }
```

Or load its bytes with `Fonts`.

```rust
use bevy::prelude::*;
use bevy_html_ui::Fonts;

fn load(mut fonts: ResMut<Fonts>) {
    let bytes = std::fs::read("assets/fonts/Voyage.ttf").unwrap();
    let family = fonts.load(bytes).unwrap();
    fonts.set_default_family(&family);
}
```

- A browser has no file system. Use `@font-face` there, or `include_bytes!`.
- Fonts of the system and fonts registered with `bevy_text` are not used.
- The first loaded family is the default until you set another.
- A missing glyph is looked up in the default family, then in the families of the language, then in all other loaded fonts.
- Outlines, color glyphs (COLR) and bitmap emoji are drawn.

`HtmlUiPlugin` has two switches for the sharpness of small text, both on by default: `hinting` fits the outlines to the pixel grid, but only while `pixel_snap` is on too.

## Translation

`{{t('inventory')}}` shows a message, see [translated text](bindings.md#translated-text). Its text comes from the [Fluent files](#fluent-files) of the game, or from [a library of your choice](#your-own-translator).

### Fluent files

Turn on the feature `fluent`. Messages are [Fluent](https://projectfluent.org) files, in one folder per language.

```text
assets/locales/en/menu.ftl    inventory = Inventory
assets/locales/fr/menu.ftl    inventory = Inventaire
```

Declare the languages, and add the plugin after `DefaultPlugins`, before or after `HtmlUiPlugin`.

```rust
use bevy_html_ui::translation::{LanguageSpec, Languages, TranslationPlugin};

fn translations() -> TranslationPlugin {
    let languages = Languages::new(LanguageSpec::new("en", "English"))
        .language(LanguageSpec::new("fr", "Français"))
        .file("menu.ftl");
    TranslationPlugin { languages: Some(languages), ..Default::default() }
}
```

**Choosing the language.** Set `language` on the plugin to the tag the player saved. If it is unset, the plugin picks the best match for the languages of the system or the browser. Switch later with the `Translations` resource:

| Method of `Translations` | Does |
| --- | --- |
| `set_language("fr")` | Requests a switch. The old texts stay until the new files have loaded. |
| `requested()`, `language()` | The requested language, and the one on screen |
| `ready()` | Whether the first language has loaded |
| `revision()` | Changes whenever the texts change |
| `format(id, &args)` | Formats a message for use outside of documents |

**Missing messages** fall back to the declared parent languages, then to the first language of `Languages::new`.

**Fonts per language.** `LanguageSpec::fonts` names fallback families, for example for Japanese. The `lang` attribute in HTML overrides the language for shaping text.

**Testing.** `Languages::pseudo(true)` adds a made-up language that shows which texts are not translated. `translation::check` looks for missing messages and broken references in a folder of Fluent files, for use in a test (not on the web).

### Your own translator

Implement `Translator`, and insert it as the resource `UiTranslator`.

```rust
use std::sync::Arc;
use bevy::prelude::*;
use bevy_html_ui::translation::{Args, TranslateError, Translator, UiTranslator};

struct German;

impl Translator for German {
    fn revision(&self) -> u64 {
        0
    }

    fn translate(&self, id: &str, _args: &Args) -> Result<String, TranslateError> {
        match id {
            "inventory" => Ok("Inventar".into()),
            _ => Err(TranslateError::new(format!("there is no message `{id}`"))),
        }
    }
}

fn add_translator(app: &mut App) {
    app.insert_resource(UiTranslator(Arc::new(German)));
}
```

- Change the `revision` when any text changes, or replace the resource. The documents then ask for their texts again.
- An error is reported with the file, line and column of the binding, and the text stays empty. For a fallback, return its text.
- For fallback fonts per language, pass `LanguageFonts::new` a list of `LanguageSpec`, call `set_active` with the language on screen, and give the result to `Fonts::set_languages`.
- `translation::os_languages` gives the languages of the system or the browser.
