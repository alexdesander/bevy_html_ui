//! The system that makes the hidden field follow the focused text field.

use super::{
    bridge::{Bridge, Mounted},
    fields::Fields,
};
use crate::{
    interact::CARET_BLINK,
    plugin::{
        UiDocument, UiInstance,
        input::{State, TextTarget},
    },
};
use bevy::window::{PrimaryWindow, Window};
use bevy_ecs::prelude::*;
use bevy_winit::{EventLoopProxyWrapper, WINIT_WINDOWS};
use web_sys::HtmlCanvasElement;
use winit::platform::web::WindowExtWebSys;

/// Gives the hidden field the focus, text, selection and place of the
/// [`TextTarget`], and wakes the app when the caret must blink.
pub(super) fn sync(
    mut bridge: NonSendMut<Bridge>,
    proxy: Option<Res<EventLoopProxyWrapper>>,
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    documents: Query<(&UiDocument, &UiInstance)>,
    target: Option<Res<TextTarget>>,
    state: Res<State>,
) {
    let Some(proxy) = proxy else { return };
    let window = windows.single().ok();
    let Some((window, canvas)) =
        window.and_then(|(entity, window)| Some((window, canvas_of(entity)?)))
    else {
        bridge.0 = None;
        return;
    };
    let is_mounted = |mounted: &Mounted| mounted.fields.canvas == canvas;
    if !bridge.0.as_ref().is_some_and(is_mounted) {
        bridge.0 = Mounted::new(canvas, proxy.clone())
            .map_err(|error| tracing::warn!("Failed to create browser editor: {error:?}"))
            .ok();
    }
    let Some(mounted) = bridge.0.as_mut() else {
        return;
    };
    mounted.schedule(next_blink(&documents));

    let session = target.as_ref().map(|target| target.session());
    let switched = mounted.session != session;
    mounted.session = session;
    let fields = &mounted.fields;
    // What a listener of the page kept from winit does not come any more.
    fields.copies.borrow_mut().clear();
    fields.restore_tab_index();
    // The document has already committed the composition in its old field. The one
    // of the browser must end before the hidden field is used for another.
    if switched && fields.composing.replace(false) {
        fields.release_focus();
    }
    if state.blurred || !window.focused {
        return;
    }
    match target {
        Some(target) => fields.follow(&target, window, switched),
        None => fields.remove(),
    }
}

/// The canvas of a window, if it is in the page.
fn canvas_of(window: Entity) -> Option<HtmlCanvasElement> {
    WINIT_WINDOWS
        .with_borrow(|windows| windows.get_window(window)?.canvas())
        .filter(|canvas| canvas.is_connected())
}

/// The milliseconds until a caret changes between shown and hidden.
fn next_blink(documents: &Query<(&UiDocument, &UiInstance)>) -> Option<i32> {
    documents
        .iter()
        .filter_map(|(document, instance)| {
            if !document.visible || instance.interaction().window_blurred {
                return None;
            }
            let editor = instance.dom().editor(instance.caret_field()?)?;
            if editor.anchor != editor.caret || editor.cursor_hidden {
                return None;
            }
            let elapsed = instance
                .interaction()
                .now
                .saturating_sub(editor.moved_at)
                .as_millis();
            let period = CARET_BLINK.as_millis();
            Some((period - elapsed % period) as i32)
        })
        .min()
}

impl Fields {
    /// Makes a hidden field the image of `target`. `switched` says whether that is
    /// another text field than in the last frame.
    fn follow(&self, target: &TextTarget, window: &Window, switched: bool) {
        let password = !target.field.ime;
        self.place(password, target, window);
        if !self.composing.get() {
            // A phone's keyboard can move the caret, and the event for it comes
            // later. So the caret is read before it would be overwritten.
            if !switched && self.send_selection(password) {
                self.wake();
            } else {
                self.copy_target(password, target);
            }
        }
        // While a finger is down on a text field, focus waits for the tap.
        if self.tap.get().is_none() {
            self.focus(password, target.field.mode);
        }
    }

    /// Moves a field to the caret, where the browser opens the window of the input
    /// method.
    fn place(&self, password: bool, target: &TextTarget, window: &Window) {
        // The page can show the canvas at another size.
        let bounds = self.canvas.get_bounding_client_rect();
        let x = bounds.left() + target.rect.x as f64 * bounds.width() / window.width() as f64;
        let y = bounds.top() + target.rect.y as f64 * bounds.height() / window.height() as f64;
        let style = self.field(password).style();
        let _ = style.set_property("left", &format!("{x}px"));
        let _ = style.set_property("top", &format!("{y}px"));
    }
}
