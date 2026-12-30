//! The bindings of a document and the translator that they use.

use std::sync::Arc;

use super::Document;
use crate::{
    Diagnostic,
    bind::{Bindings, Formatters, Sources},
    limits::MAX_DIAGNOSTICS,
    translation::Translator,
};

impl Document {
    /// Sets the translator that `t()` asks in bindings and in the arguments of
    /// actions.
    ///
    /// Actions use it at once. The next
    /// [`update_bindings`](Self::update_bindings) evaluates the bindings with
    /// `t()` again if this is another translator or its revision changed.
    /// Without a translator, `t()` is an error of the binding.
    pub fn set_translator(&mut self, translator: Option<Arc<dyn Translator>>) {
        self.bindings.set_translator(translator);
    }

    /// Brings the bindings up to date with `sources`. Call it before
    /// [`update`](Self::update).
    ///
    /// The document has the bindings that
    /// [`with_binding_locations`](Self::with_binding_locations) lists. The
    /// first call compiles them from the tree. Text and attributes that Rust
    /// sets are never read as bindings, whether before or after that call.
    /// `formatters` are the functions that expressions can call after a `|`.
    ///
    /// # What the bindings write
    ///
    /// - `{{expression}}` in a text or an attribute shows the text of the
    ///   value.
    /// - `data-class-<name>` adds the class while its value is truthy and
    ///   removes it otherwise. The other classes are those of the evaluated
    ///   `class` attribute, or the value of `data-attr-class`.
    /// - `data-style-<property>` appends `property: value` to the evaluated
    ///   `style` attribute, or to the value of `data-attr-style`. Null and
    ///   false leave the declaration out.
    /// - `data-show` appends `display: none` after those while its value is
    ///   falsy.
    /// - `data-attr-<name>` sets the attribute to the text of the value, which
    ///   is empty for true. Null and false remove the attribute. It wins over
    ///   `{{...}}` in the same attribute.
    /// - `data-value="path"` and `data-checked="path"` show the value at the
    ///   path in a control, as [`Dom::set_value`](crate::Dom::set_value) and
    ///   [`Dom::set_checked`](crate::Dom::set_checked) set it. A text field
    ///   keeps its caret, clamped to the new text. The control writes its
    ///   value back through [`take_writes`](Self::take_writes). A path that
    ///   cannot be written to is reported at the first call.
    ///
    /// The binding attributes themselves stay as written.
    ///
    /// # Templates
    ///
    /// `data-if` keeps its element in the tree only while its value is truthy.
    /// It removes the element, and later puts a fresh copy at the same place.
    ///
    /// `data-for="item : list"` or `data-for="item, index : list"` makes one
    /// copy of its element per entry of a list or an array, in order. The
    /// names are in scope inside the copy, and `index` counts from 0. Inner
    /// names hide outer ones and sources. With `data-if` on the same element,
    /// the loop comes first and `data-if` filters each copy.
    ///
    /// When the list changes, the copies are updated in place. Missing ones
    /// are added at the end, and extra ones are removed from the end. A null
    /// list makes no copies. Any other value that is not a list makes none
    /// either and is reported.
    ///
    /// Copies are ordinary nodes, and no node marks the place of a template.
    /// Copies are left out, with one diagnostic, past
    /// [`MAX_LOOP_COPIES`](crate::limits::MAX_LOOP_COPIES) entries,
    /// [`MAX_LOOP_ENTRIES`](crate::limits::MAX_LOOP_ENTRIES) entries in the
    /// document or [`MAX_NODES`](crate::limits::MAX_NODES) nodes.
    ///
    /// # What is evaluated again
    ///
    /// Each call asks every source that the bindings read for its
    /// [`revision`](Sources::revision) once. Only bindings that read a source
    /// of another revision are evaluated again. The translator counts as a source
    /// of those that call `t()`.
    ///
    /// In a copy whose list entry did not change, only the bindings that read
    /// something else that changed are evaluated. An entry always counts as
    /// changed if the document keeps no copy of it to compare: if it holds a
    /// type that is not copied or more than
    /// [`MAX_SNAPSHOT_VALUES`](crate::limits::MAX_SNAPSHOT_VALUES) values, or
    /// if all copies together would pass
    /// [`MAX_SNAPSHOT_BYTES`](crate::limits::MAX_SNAPSHOT_BYTES).
    ///
    /// A value that equals the last one changes nothing. Another value
    /// overwrites what Rust set.
    ///
    /// Moving or removing a bound node ends its bindings. A copy that was
    /// moved or removed is made again at its place when its list or condition
    /// is next evaluated. A template whose parent was removed ends.
    ///
    /// # Actions and hover
    ///
    /// Actions (`data-on-<event>`) are compiled together with the bindings. If
    /// the last update painted the document anew under the pointer, this call
    /// also computes hover again, with its events and actions.
    ///
    /// # Diagnostics
    ///
    /// Returns at most [`MAX_DIAGNOSTICS`] problems. Those of the actions sent
    /// since the last call come first. Then come the expressions that do not
    /// parse, at the first call, and the bindings that fail. A binding reports
    /// each kind of failure once until it succeeds again.
    ///
    /// A binding that fails shows empty text, removes its attribute, turns its
    /// class off, leaves its declaration out or hides its element.
    pub fn update_bindings(
        &mut self,
        sources: &dyn Sources,
        formatters: &Formatters,
    ) -> Vec<Diagnostic> {
        let evaluated = &mut self.work.evaluated;
        let found = self
            .bindings
            .update(&mut self.dom, sources, formatters, evaluated);
        self.dispatch_frame_events(sources, formatters);
        let mut diagnostics = self.interaction.take_reports();
        diagnostics.extend(found);
        diagnostics.truncate(MAX_DIAGNOSTICS);
        diagnostics
    }

    /// The bindings and the actions of the markup.
    pub(crate) fn bindings(&self) -> &Bindings {
        &self.bindings
    }

    /// The bindings and the actions of the markup, to change them.
    pub(crate) fn bindings_mut(&mut self) -> &mut Bindings {
        &mut self.bindings
    }

    /// Compiles the bindings and the actions, unless an earlier call or
    /// [`update_bindings`](Self::update_bindings) did.
    pub(crate) fn compile_actions(&mut self) -> Vec<Diagnostic> {
        self.bindings.compile_now(&mut self.dom)
    }

    /// The estimated bytes of the copies of loop entries that are kept to tell
    /// which entries changed.
    #[cfg(test)]
    pub(crate) fn binding_snapshot_bytes(&self) -> usize {
        self.bindings.snapshot_bytes()
    }
}
