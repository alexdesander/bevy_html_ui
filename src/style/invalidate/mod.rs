//! Restyling after a change.
//!
//! 1. [`dirty_nodes`] lists the nodes of a [`Dom`](crate::Dom) that changed.
//! 2. [`marks`] decides which elements to style again, from what changed and
//!    from what the selectors of the sheets depend on.
//! 3. [`Restyler`] styles these elements, goes on to the children where that
//!    is needed, and notes in [`Changes`] what layout and paint have to redo.
//!    [`Damage`] says how much a new style changes.

mod changes;
mod damage;
mod marks;
mod restyle;

pub(crate) use changes::Changes;
pub(crate) use damage::{Damage, renders};
pub(crate) use marks::{Marks, dirty_nodes, marks};
pub(crate) use restyle::Restyler;
