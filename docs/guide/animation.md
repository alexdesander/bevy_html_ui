# Animation

Transitions and keyframe animations run from CSS alone.

```css
.toast { opacity: 1; transition: opacity 0.3s, transform 0.3s ease-out }
.toast.gone { opacity: 0; transform: translateY(20px) }

.radar { animation: sweep 2s linear infinite }
@keyframes sweep { from { transform: rotate(0deg) } to { transform: rotate(360deg) } }
```

Toggle the class with `data-class-gone="..."`, and the element fades. To animate an element that has just appeared, give its first style in `@starting-style`.

`transform` and `opacity` are the cheapest properties to animate, because they need no new layout.

## Time

Animations run on Bevy's `Time<Virtual>`, so they pause with the game. Put a `UiClock` on the document's entity to change that.

```rust
use bevy::prelude::*;
use bevy_html_ui::{UiClock, UiDocument};

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        UiDocument::new(assets.load("ui/intro.html")),
        UiClock { speed: 0.5, paused: false },
    ));
}
```

The caret, the grouping of undo steps and smooth scrolling run on real time, also while the game is paused. A hidden document catches up when it is shown.

## A finished animation hides my hover style

With `animation-fill-mode: forwards` or `both`, the last keyframe stays and overrides ordinary rules. Remove the animation when it ends, or put the final values in the base rule and drop the fill mode.
