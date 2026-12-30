//! Tests that send input to an app without a renderer.
//!
//! They lay documents out with Ahem and look at the state of the UI. A document
//! counts as drawn from its first frame on.
//!
//! | Module | What it tests |
//! | --- | --- |
//! | `events` | how events and actions reach the systems of the game |
//! | `pointer` | moves of the pointer, which document gets them, and the cursor |
//! | `still_pointer` | documents that change under a pointer that does not move |
//! | `presses` | a held button keeps the pointer where it was pressed |
//! | `key_focus` | which document gets the keys, and navigation |
//! | `text_fields` | typing, shortcuts and keyboard layouts |
//! | `clipboard` | cut, copy and paste |
//! | `window_focus` | a window that loses and regains the focus, and other windows |
//! | `wheel` | the wheel and smooth scrolling |
//! | `motion` | the clocks of documents, and the events of animations and transitions |
//! | `panels` | world panels, which get the window's pointer through `UiPanelCursor` |
//! | `injected_input` | input that the game sends to one document with `UiInject` |
//! | `debug_overlay` | the debug overlay: its shortcuts, what it inspects, and its texts |
//! | `random_streams` | random presses and keys, cut into frames in different ways |
//! | `touch` | touch: taps, pans and the fingers that count |
//! | `input_method` | text input through an input method (IME) |
//! | `support` | what these tests share: the app, its documents and its input |

mod clipboard;
mod debug_overlay;
mod events;
mod injected_input;
mod input_method;
mod key_focus;
mod motion;
mod panels;
mod pointer;
mod presses;
mod random_streams;
mod still_pointer;
mod support;
mod text_fields;
mod touch;
mod wheel;
mod window_focus;
