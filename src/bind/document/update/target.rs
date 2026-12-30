//! Updates the bindings of a node.

use super::{Update, report_once};
use crate::{
    Location, NodeId,
    bind::{
        document::{
            attributes::{class_attribute, style_attribute},
            definition::{BindingDef, ControlProperty, DOCUMENT, Role, TargetDef},
            evaluate::Evaluated,
            state::{BindingState, TargetState},
        },
        write::control::{self, DataValue},
    },
};

/// The attributes that bindings share, and that are written once all of them
/// are evaluated.
#[derive(Default)]
struct SharedAttributes {
    class_changed: bool,
    style_changed: bool,
}

impl Update<'_, '_> {
    /// Updates the bindings of `node`, a target of the block `block`.
    pub(super) fn target(
        &mut self,
        block: usize,
        target: &TargetDef,
        node: NodeId,
        state: &mut TargetState,
    ) {
        if state.ended || !self.any_needs_update(target, state) {
            return;
        }
        if !self.dom.contains(node) || self.dom.parent(node) != state.parent {
            // The game moved or removed it.
            state.ended = true;
            if block == DOCUMENT {
                self.source_table.remove_user(&target.sources);
            }
            return;
        }
        let mut shared = SharedAttributes::default();
        for (binding, binding_state) in target.bindings.iter().zip(&mut state.bindings) {
            if self.needs_update(binding, binding_state) {
                self.binding(node, binding, binding_state, &mut shared);
            }
        }
        let at = target.bindings[0].location();
        if shared.class_changed {
            let class = class_attribute(target, state);
            self.write_attribute(node, "class", class.as_deref(), at);
        }
        if shared.style_changed {
            let style = style_attribute(target, state);
            self.write_attribute(node, "style", style.as_deref(), at);
        }
    }

    fn any_needs_update(&self, target: &TargetDef, state: &TargetState) -> bool {
        let mut bindings = target.bindings.iter().zip(&state.bindings);
        bindings.any(|(binding, state)| self.needs_update(binding, state))
    }

    fn needs_update(&self, binding: &BindingDef, state: &BindingState) -> bool {
        state.shown.is_none() || self.is_stale(&binding.reads)
    }

    /// Evaluates a binding of `node` and shows its value, or notes in
    /// `shared` that it changes an attribute that others share.
    fn binding(
        &mut self,
        node: NodeId,
        binding: &BindingDef,
        state: &mut BindingState,
        shared: &mut SharedAttributes,
    ) {
        let Evaluated { shown, numeric } = self.evaluate(binding, state);
        // The control is always compared with the value, as the user changes
        // it too. Anything else changes only if the binding does.
        if !matches!(binding.role, Role::TwoWay(_)) && state.shown.as_ref() == Some(&shown) {
            return;
        }
        match &binding.role {
            Role::Text => {
                // It fails only for a node that is no text, which this is.
                let _ = self.dom.set_text(node, shown.as_deref().unwrap_or(""));
            }
            Role::Attribute(name) => {
                self.write_attribute(node, name, shown.as_deref(), binding.location());
            }
            Role::ClassBase | Role::Class(_) => shared.class_changed = true,
            Role::StyleBase | Role::Style(_) | Role::Show => shared.style_changed = true,
            Role::TwoWay(ControlProperty::Value) => {
                let value = DataValue {
                    text: shown.as_deref().unwrap_or(""),
                    numeric,
                    previous: state
                        .shown
                        .as_ref()
                        .map(|shown| shown.as_deref().unwrap_or("")),
                };
                control::show_value(self.dom, node, value);
            }
            Role::TwoWay(ControlProperty::Checkbox) => {
                control::show_checked(self.dom, node, shown.is_some());
            }
            Role::TwoWay(ControlProperty::Radio) => {
                control::show_radio(self.dom, node, shown.as_deref());
            }
        }
        state.shown = Some(shown);
    }

    /// Evaluates a binding. A failure is reported.
    fn evaluate(&mut self, binding: &BindingDef, state: &mut BindingState) -> Evaluated {
        *self.evaluated += 1;
        match binding.evaluate(&self.scope(), self.formatters, self.translator) {
            Ok(evaluated) => {
                state.reported.clear();
                evaluated
            }
            Err(failure) => {
                let at = binding.part_location(failure.part);
                report_once(self.diagnostics, &mut state.reported, at, &failure.error);
                binding.failed()
            }
        }
    }

    /// Sets the attribute `name` of `node`, or removes it for `None`. `at` is
    /// where the binding is that does it.
    fn write_attribute(&mut self, node: NodeId, name: &str, value: Option<&str>, at: Location) {
        let result = match value {
            Some(value) => self.dom.set_attribute(node, name, value),
            None => self.dom.remove_attribute(node, name),
        };
        if let Err(error) = result {
            let message = format!("a binding cannot set `{name}`: {error}");
            self.diagnostics.push(at, &message);
        }
    }
}
