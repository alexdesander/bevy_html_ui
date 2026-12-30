//! The caret, the selection and the composed text of the focused text field:
//! where they are, and how an update shows them.

use super::{
    Document,
    geometry::viewport_rect,
    paint::change_of_items,
    scroll::{content_width, nearest_offset},
};
use crate::{
    NodeId, Owner, Rect, ScrollBehavior,
    controls::palette,
    css::PseudoElement,
    interact::CARET_BLINK,
    layout::{BoxId, Caret, Composition, Highlight},
    paint::{self, Item, Splice, bytes},
};

/// What the focused text field shows beside its text.
#[derive(Default)]
struct FieldMarks {
    caret: Option<Caret>,
    selection: Option<Highlight>,
    composition: Option<Composition>,
}

/// The place of the caret in the text of a field.
struct CaretPlace {
    /// The inline root of the text.
    root: BoxId,
    index: usize,
    affinity: parley::Affinity,
}

impl Document {
    /// Brings the caret, the selection and the composed text up to date for
    /// paint. After a move or an edit, the field scrolls to keep the caret in
    /// view.
    ///
    /// Returns whether the caret only blinked. That changes its item in the
    /// display list and paints nothing.
    pub(super) fn update_caret(&mut self) -> bool {
        self.autoscroll();
        let field = self.caret_field();
        let is_stale = std::mem::take(&mut self.caret_stale);
        if is_stale && let Some(field) = field {
            self.reveal_caret(field);
        }
        let marks = field.and_then(|field| self.field_marks(field));
        let marks = marks.unwrap_or_default();
        self.show_composition(marks.composition);
        self.show_selection(marks.selection);

        let (old, new) = (self.boxes.caret, marks.caret);
        if old == new && !is_stale {
            return false;
        }
        self.boxes.caret = new;
        if let (Some(old), Some(new)) = (old, new)
            && self.blink(old, new)
        {
            return true;
        }
        if old != new {
            let roots = [old, new].into_iter().flatten().map(|caret| caret.root);
            self.boxes.changed.roots.extend(roots);
            self.paint_stale = true;
        }
        false
    }

    /// What the text field `field` shows. A selection hides the caret, and so
    /// does an input method that shows its own.
    fn field_marks(&self, field: NodeId) -> Option<FieldMarks> {
        let root = self.field_root(field)?;
        let style = self.styles.get(field, None)?;
        let value = self.dom.value(field)?;
        let field_editor = self.dom.editor(field)?;
        let editor = field_editor.clamped(&value);
        let (start, end) = editor.selection();
        let has_selection = start != end;
        let composition = field_editor.composition.map(|range| Composition {
            field,
            root,
            range,
            clause: has_selection.then_some((start, end)),
            color: style.color,
        });
        if composition.is_some() && (has_selection || field_editor.cursor_hidden) {
            return Some(FieldMarks {
                composition,
                ..FieldMarks::default()
            });
        }
        if has_selection {
            let (color, background) = match self.styles.get(field, Some(PseudoElement::Selection)) {
                Some(selection) => (selection.color, selection.background_color),
                None => (palette::SELECTION_TEXT, palette::SELECTION),
            };
            return Some(FieldMarks {
                selection: Some(Highlight {
                    field,
                    root,
                    start: self.shown_index(field, &value, start),
                    end: self.shown_index(field, &value, end),
                    color,
                    background,
                }),
                ..FieldMarks::default()
            });
        }
        let since_move = self.interaction.now.saturating_sub(editor.moved_at);
        let blinks = since_move.as_millis() / CARET_BLINK.as_millis();
        Some(FieldMarks {
            caret: Some(Caret {
                field,
                root,
                index: self.shown_index(field, &value, editor.caret),
                affinity: editor.affinity,
                color: style.caret_color.unwrap_or(style.color),
                on: !self.interaction.window_blurred && blinks.is_multiple_of(2),
            }),
            selection: None,
            composition,
        })
    }

    fn show_composition(&mut self, new: Option<Composition>) {
        let old = self.boxes.composition;
        if new == old {
            return;
        }
        let roots = [old, new].into_iter().flatten().map(|mark| mark.root);
        self.boxes.changed.roots.extend(roots);
        self.boxes.composition = new;
        self.paint_stale = true;
    }

    fn show_selection(&mut self, new: Option<Highlight>) {
        let old = self.boxes.selection;
        if new == old {
            return;
        }
        let roots = [old, new].into_iter().flatten().map(|mark| mark.root);
        self.boxes.changed.roots.extend(roots);
        self.boxes.selection = new;
        self.paint_stale = true;
    }

    /// Shows or hides the caret in its item of the display list. Returns false,
    /// and does nothing, if more than its blinking changed or the list is
    /// painted again anyway.
    fn blink(&mut self, old: Caret, new: Caret) -> bool {
        let Some(at) = self.caret_item else {
            return false;
        };
        if (Caret { on: new.on, ..old }) != new || self.paint_stale {
            return false;
        }
        let Some(Item::Fill { color, .. }) = self.display_list.items.get_mut(at) else {
            return false;
        };
        color[3] = if new.on { bytes(new.color)[3] } else { 0 };
        let from = self.display_list.revision;
        self.display_list.revision = from.wrapping_add(1);
        let splice = Splice {
            old: at..at + 1,
            new: at..at + 1,
        };
        self.display_list.change = Some(change_of_items(from, vec![splice]));
        self.work.blinked += 1;
        true
    }

    /// Finds the item of the caret in a new display list.
    pub(super) fn find_caret_item(&mut self) {
        self.caret_item = self.boxes.caret.and_then(|caret| {
            let owner = Owner::value_of(caret.field);
            self.display_list
                .items
                .iter()
                .rposition(|item| matches!(item, Item::Fill { node, .. } if *node == owner))
        });
    }

    fn caret_place(&self, field: NodeId) -> Option<CaretPlace> {
        let root = self.field_root(field)?;
        let value = self.dom.value(field)?;
        let editor = self.dom.editor(field)?.clamped(&value);
        Some(CaretPlace {
            root,
            index: self.shown_index(field, &value, editor.caret),
            affinity: editor.affinity,
        })
    }

    /// Scrolls the text field `field` as little as brings the caret into view.
    fn reveal_caret(&mut self, field: NodeId) {
        if let Some((x, y)) = self.offset_showing_caret(field) {
            // Chromium scrolls at once, whatever the `scroll-behavior`.
            self.scroll_to_with(field, x, y, ScrollBehavior::Instant);
        }
    }

    /// The scroll offset of the text field `field` nearest to the present one
    /// at which its caret is in view.
    fn offset_showing_caret(&self, field: NodeId) -> Option<(f32, f32)> {
        let place = self.caret_place(field)?;
        let inline = self.boxes.inline(place.root)?;
        let caret = inline.caret(place.index, place.affinity, 1.0)?;
        let caret = caret.translate(self.boxes.get(place.root).rect?);
        let (old_x, old_y) = self.scroll_offset(field).unwrap_or_default();
        if self.multiline(field) {
            let port = self.scrollport(field)?;
            return Some((
                nearest_offset(caret.x, caret.width, port.x, port.width, old_x),
                nearest_offset(caret.y, caret.height, port.y, port.height, old_y),
            ));
        }
        let field_box = self.boxes.get(self.boxes.box_of(field)?);
        let layout = &field_box.layout;
        let left = field_box.rect?.x + layout.border.left + layout.padding.left;
        let width = content_width(layout);
        let x = nearest_offset(caret.x, caret.width, left, width, old_x);
        Some((x, 0.0))
    }

    /// The caret of the text field `field`, in CSS px of the viewport, for an
    /// input method to place its window at.
    pub(crate) fn ime_caret(&self, field: NodeId) -> Option<Rect> {
        let place = self.caret_place(field)?;
        self.with_scene(|scene, scale| {
            let (inline, origin) = scene.inline(place.root)?;
            let mut rect = inline.caret(place.index, place.affinity, 1.0)?;
            rect.x += origin.x;
            rect.y += origin.y;
            if let Some(clip) = scene.content_clip(place.root) {
                let mut visible = scene.clips()[clip as usize].rect;
                // The clip stays with the field while the text scrolls.
                if let Some(&(_, y)) = self.boxes.scroll_offsets.get(&field) {
                    visible.y += (y * scale).round() / scale;
                }
                let bottom = (rect.y + rect.height).min(visible.y + visible.height);
                rect.y = rect.y.max(visible.y);
                rect.height = (bottom - rect.y).max(0.0);
            }
            let space = scene.step_space(paint::Step::Text(place.root, 0));
            viewport_rect(scene, scale, rect, space)
        })
    }
}
