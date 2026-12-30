//! Tests that draw documents and read the pictures back.
//!
//! They need a graphics adapter. Most build an app without a window, whose camera
//! draws into an image. Images and distances are small, so a test can name every
//! pixel that it expects.
//!
//! | Module | What it tests |
//! | --- | --- |
//! | `startup` | apps without a renderer, a surface or a window, and one with a real window |
//! | `showing` | when a document shows, and what a change of its source or its visibility does |
//! | `ordering` | which document lies over which |
//! | `reloading` | changed HTML files and stylesheets. Changed images are in `images/reloading` |
//! | `stylesheets` | which stylesheets a document loads: links, `<style>` and `@import` |
//! | `fonts` | fonts from `@font-face` and from the game, and hinting |
//! | `sizes` | the size and the scale of the window and of documents |
//! | `animations` | animations and the clocks they run on |
//! | `redraws` | what draws a document again, and when the app asks for another frame |
//! | `bindings` | bindings to resources and components |
//! | `translations` | translated texts |
//! | `logging` | what is logged when a file cannot be used |
//! | `frame_order` | changes show in the frame they are made in, on the screen and in screenshots |
//! | `compositing` | documents over what the cameras draw |
//! | `device_loss` | lost GPU devices |
//! | `random_changes` | random changes of the screen, of documents and of files |
//! | `images` | images from files, in CSS and in `<img>` |
//! | `game_textures` | images of the game in documents, by `texture:` URLs |
//! | `panels` | world panels: documents drawn into an image of their own |
//! | `pointer` | the pointer over documents that are reloaded, resized or drawn again |
//! | `text_input` | text input and the window's input method |
//! | `debug_overlay` | the debug overlay as it is drawn |
//! | `picking` | Bevy's pointer events with a button in front of the game's entities |
//! | `support` | what these tests share: the app, its files, documents and pictures |

mod animations;
mod bindings;
mod compositing;
mod debug_overlay;
mod device_loss;
mod fonts;
mod frame_order;
mod game_textures;
mod images;
#[cfg(feature = "fluent")]
mod logging;
mod ordering;
mod panels;
#[cfg(feature = "picking")]
mod picking;
mod pointer;
mod random_changes;
mod redraws;
mod reloading;
mod showing;
mod sizes;
mod startup;
mod stylesheets;
mod support;
mod text_input;
#[cfg(feature = "fluent")]
mod translations;

pub(in crate::plugin) use support::Target;
