//! Updates the entries of a `data-for` or `data-if`, and their copies.

use super::{
    Update,
    copies::{CopyPlaces, node_after_copies},
    report_once,
};
use crate::{
    DomError, NodeId,
    bind::{
        EvalError, EvalErrorKind, Value,
        document::{
            definition::{BlockDef, DOCUMENT, TemplateDef, TemplateExpression},
            scope::LoopFrame,
            snapshot::Snapshot,
            source_table::TRANSLATOR,
            state::{BlockState, EntryState, Held, TemplateState},
        },
    },
    limits::{MAX_LOOP_COPIES, MAX_LOOP_ENTRIES, MAX_SNAPSHOT_BYTES},
};

/// A template during its update.
struct TemplateUpdate<'u, 't, 's> {
    template: &'u TemplateDef,
    /// Its index in the block around it.
    index: usize,
    /// The block around it.
    outer: &'u BlockDef,
    outer_state: &'t BlockState,
    /// The parent of the copies.
    parent: NodeId,
    /// The list of `data-for`. `None` if it is null or failed, and for a
    /// `data-if` alone.
    list: Option<Value<'s>>,
    /// Whether the list can have other entries than at the last update.
    list_changed: bool,
    /// Where new copies go.
    places: CopyPlaces,
    /// Whether a copy could not be made. No more are tried then.
    copy_failed: bool,
    /// Whether a template in a copy had entries left out.
    inner_entries_left_out: bool,
}

impl<'u, 's> Update<'u, 's> {
    /// Updates the template `index` of the block `outer`, whose state
    /// `outer_state` is without `state`.
    pub(super) fn template(
        &mut self,
        outer: usize,
        index: usize,
        outer_state: &BlockState,
        state: &mut TemplateState,
    ) {
        let template = &self.blocks[outer].templates[index];
        if state.ended {
            return;
        }
        let parent = outer_state.nodes[template.parent];
        if !self.dom.contains(parent) {
            // The game removed it, and the copies with it.
            state.ended = true;
            state.entries.clear();
            state.held = Held::default();
            if outer == DOCUMENT {
                self.source_table.remove_user(&template.sources);
            }
            return;
        }
        let lost_copies = self.forget_moved_copies(state, parent);
        if !lost_copies && self.is_up_to_date(template, state) {
            self.progress.held += state.held;
            return;
        }

        let held_before = self.progress.held;
        let entries_left = MAX_LOOP_ENTRIES.saturating_sub(held_before.entries);
        let first = !std::mem::replace(&mut state.started, true);
        let list_changed =
            (template.list.as_ref()).is_some_and(|list| first || self.is_stale(&list.reads));
        // Without any entry left, nothing of the list is held.
        let list = (template.list.as_ref())
            .filter(|_| entries_left > 0)
            .and_then(|list| self.list(template, list, list_changed, state));

        let length = match template.list {
            Some(_) => list.as_ref().and_then(Value::len).unwrap_or(0),
            None => 1,
        };
        let too_long = length > MAX_LOOP_COPIES;
        if too_long && !state.copies_left_out {
            let message = format!(
                "the list has more than {MAX_LOOP_COPIES} entries: the ones after them are left out"
            );
            self.diagnostics.push(template.location(), &message);
        }
        let wanted = length.min(MAX_LOOP_COPIES);
        let entries_left_out = entries_left == 0 || wanted > entries_left;
        if entries_left_out {
            self.report_entries_left_out(template, state);
        }
        let count = wanted.min(entries_left);
        self.progress.held.entries += count;
        self.resize(state, count);

        let mut update = TemplateUpdate {
            template,
            index,
            outer: &self.blocks[outer],
            outer_state,
            parent,
            list,
            list_changed,
            places: CopyPlaces::default(),
            copy_failed: false,
            inner_entries_left_out: false,
        };
        for position in 0..count {
            self.entry(&mut update, state, position);
        }
        state.copies_left_out = too_long || update.copy_failed;
        state.entries_left_out = entries_left_out;
        state.any_entries_left_out = entries_left_out || update.inner_entries_left_out;
        state.held = self.progress.held - held_before;
    }

    /// Forgets the copies that the game moved away from `parent` or removed,
    /// and returns whether there were any. New copies take their place.
    fn forget_moved_copies(&self, state: &mut TemplateState, parent: NodeId) -> bool {
        let mut any = false;
        for entry in &mut state.entries {
            if let Some(copy) = &entry.copy
                && self.dom.parent(copy.root) != Some(parent)
            {
                entry.copy = None;
                any = true;
            }
        }
        any
    }

    /// Whether nothing that the template or anything in it reads changed, and
    /// all that it holds still fits.
    fn is_up_to_date(&self, template: &TemplateDef, state: &TemplateState) -> bool {
        let held = self.progress.held + state.held;
        state.started
            && !self.progress.frames.iter().any(|frame| frame.changed)
            && !self.source_table.any_changed(&template.sources)
            && !state.any_entries_left_out
            && held.entries <= MAX_LOOP_ENTRIES
            && held.snapshot_bytes <= MAX_SNAPSHOT_BYTES
    }

    /// The value of `list`, the list of `template`. `None` if it is null, or
    /// if it fails or is no list, which is reported.
    fn list(
        &mut self,
        template: &TemplateDef,
        list: &TemplateExpression,
        list_changed: bool,
        state: &mut TemplateState,
    ) -> Option<Value<'s>> {
        let expression = list.expression.as_ref()?;
        let result = if template.sources.contains(&TRANSLATOR) {
            // A new language makes templates with `t()` stale. That must not
            // run an unchanged list and its formatters again.
            let has_entries = !state.entries_left_out || !state.entries.is_empty();
            if !list_changed && has_entries {
                return expression.borrow_list(&self.scope(), &state.list_path);
            }
            expression.evaluate_list(
                &self.scope(),
                self.formatters,
                self.translator,
                &mut state.list_path,
            )
        } else {
            expression.evaluate(&self.scope(), self.formatters, self.translator)
        };
        *self.evaluated += 1;
        let error = match result {
            Ok(Value::Null) => {
                state.reported.clear();
                return None;
            }
            Ok(value) if value.len().is_some() => {
                state.reported.clear();
                return Some(value);
            }
            Ok(value) => EvalError::new(
                EvalErrorKind::NotAList,
                format!("`data-for` reads {}, which is not a list", value.describe()),
            ),
            Err(error) => error,
        };
        report_once(self.diagnostics, &mut state.reported, list.location, &error);
        None
    }

    /// Reports that entries are left out, unless they already were at the
    /// last update, or another template did so in this one.
    fn report_entries_left_out(&mut self, template: &TemplateDef, state: &TemplateState) {
        if !state.entries_left_out && !self.progress.entries_left_out {
            let message = format!(
                "the document holds more than {MAX_LOOP_ENTRIES} loop entries: the ones from here on are left out"
            );
            self.diagnostics.push(template.location(), &message);
        }
        self.progress.entries_left_out = true;
    }

    /// Removes the entries after the first `count` with their copies, or
    /// adds new ones.
    fn resize(&mut self, state: &mut TemplateState, count: usize) {
        for entry in state.entries.drain(count.min(state.entries.len())..) {
            if let Some(copy) = entry.copy {
                self.dom.remove(copy.root);
            }
        }
        state.entries.resize_with(count, EntryState::default);
    }

    /// Updates the entry `position` and its copy.
    fn entry(
        &mut self,
        update: &mut TemplateUpdate<'u, '_, 's>,
        state: &mut TemplateState,
        position: usize,
    ) {
        let entry = &mut state.entries[position];
        let frame = self.frame(update, entry, position);
        let is_loop = frame.is_some();
        self.progress.frames.extend(frame);
        if !self.condition(update.template, entry) {
            if let Some(copy) = entry.copy.take() {
                self.dom.remove(copy.root);
            }
        } else if entry.copy.is_none() && !update.copy_failed {
            self.add_copy(update, state, position);
        }
        if let Some(copy) = &mut state.entries[position].copy {
            self.block(update.template.block, &mut copy.block);
            let mut inner = copy.block.templates.iter();
            update.inner_entries_left_out |= inner.any(|inner| inner.any_entries_left_out);
        }
        if is_loop {
            self.progress.frames.pop();
        }
    }

    /// The frame of a loop for the entry `position`, whose snapshot is
    /// renewed. `None` for a `data-if` alone.
    fn frame(
        &mut self,
        update: &TemplateUpdate<'u, '_, 's>,
        entry: &mut EntryState,
        position: usize,
    ) -> Option<LoopFrame<'u, 's>> {
        let list = update.list.as_ref()?;
        let names = self.blocks[update.template.block].loops.last()?;
        let value = list.entry(position);
        let changed = entry.snapshot.differs(value, update.list_changed);
        let held = &mut self.progress.held;
        let bytes_left = MAX_SNAPSHOT_BYTES.saturating_sub(held.snapshot_bytes);
        if changed {
            entry.snapshot = Snapshot::of(value, bytes_left);
        } else if entry.snapshot.size() > bytes_left {
            // The snapshots of earlier entries grew.
            entry.snapshot = Snapshot::NotKept;
        }
        held.snapshot_bytes += entry.snapshot.size();
        Some(LoopFrame {
            names,
            value: value.map_or(Value::Null, Value::from_reflect),
            position,
            changed,
        })
    }

    /// Whether the `data-if` of `template` is truthy for `entry`, whose frame
    /// is the current one. It is evaluated only if it can have changed. A
    /// failure is reported and counts as falsy.
    fn condition(&mut self, template: &TemplateDef, entry: &mut EntryState) -> bool {
        let Some(condition) = &template.condition else {
            return true;
        };
        if let Some(holds) = entry.condition
            && !self.is_stale(&condition.reads)
        {
            return holds;
        }
        let holds = condition.expression.as_ref().is_some_and(|expression| {
            *self.evaluated += 1;
            match expression.evaluate(&self.scope(), self.formatters, self.translator) {
                Ok(value) => {
                    entry.reported.clear();
                    value.truthy()
                }
                Err(error) => {
                    let at = condition.location;
                    report_once(self.diagnostics, &mut entry.reported, at, &error);
                    false
                }
            }
        });
        entry.condition = Some(holds);
        holds
    }

    /// Makes the copy of the entry `position`. A failure is reported.
    fn add_copy(
        &mut self,
        update: &mut TemplateUpdate<'u, '_, 's>,
        state: &mut TemplateState,
        position: usize,
    ) {
        let before = update.places.before(&state.entries, position, || {
            node_after_copies(self.dom, update.outer, update.outer_state, update.index)
        });
        match self.copy(update.template, update.parent, before) {
            Ok(copy) => state.entries[position].copy = Some(copy),
            Err(error) => {
                update.copy_failed = true;
                self.report_copy_failed(update.template, state, &error);
            }
        }
    }

    /// Reports that a copy could not be made, unless copies were already left
    /// out at the last update, or another template failed in this one.
    fn report_copy_failed(
        &mut self,
        template: &TemplateDef,
        state: &TemplateState,
        error: &DomError,
    ) {
        if !state.copies_left_out && !self.progress.copy_failed {
            let message = format!(
                "a copy of the template cannot be made ({error}): it and the copies after it are left out"
            );
            self.diagnostics.push(template.location(), &message);
        }
        self.progress.copy_failed = true;
    }
}
