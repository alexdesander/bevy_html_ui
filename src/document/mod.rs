//! A live document: its tree, its stylesheets and its viewport, and the
//! styles, boxes and display list computed from them.
//!
//! Call [`Document::update_bindings`] and then [`Document::update`] in every
//! frame. An update does only the work that a change makes necessary, in this
//! order:
//!
//! | Step | File | Brings up to date |
//! | --- | --- | --- |
//! | Bindings | `bindings` | What the data of the game shows in the tree |
//! | Styles | `styles`, `style_attributes`, `motion_events` | The computed styles, animations and used images |
//! | Boxes | `layout`, `box_changes` | The box tree |
//! | Layout | `layout` | The sizes, places and shaped text of the boxes |
//! | Caret | `caret` | The caret and the selection of the focused field |
//! | Paint | `paint`, `sweeps`, `highlight` | The display list |
//!
//! The result is what a new document with the same tree, sheets, viewport and
//! fonts would have. One exception: an `<img>` whose `src` changed keeps
//! showing its old image while the new one loads.
//!
//! The other files answer questions about the last update, or take input:
//!
//! - `geometry`: the boxes of an element
//! - `hit`: what is under a point
//! - `scroll`: scroll offsets and smooth scrolling
//! - `parts`: which part of a scrollbar or slider is hovered or pressed
//! - `images`: the image files in use
//! - `inspect`: the rules that match an element
//! - `diagnostics`: which problems were returned already
//! - `environment`: the viewport, clock, fonts and threads that the owner of
//!   the document gives
//! - `work`: counters of the work done

mod bindings;
mod box_changes;
mod caret;
mod diagnostics;
mod environment;
mod geometry;
mod highlight;
mod hit;
mod images;
mod inspect;
mod layout;
mod motion_events;
mod paint;
mod parts;
#[cfg(test)]
mod phases;
mod scroll;
mod style_attributes;
mod styles;
mod sweeps;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) mod update_tests;
mod work;

pub use environment::{Clock, FontEnv, Parallel, Viewport};
pub use geometry::{BoxFragment, BoxModel};
pub use inspect::{MatchedDeclaration, MatchedRule};
#[cfg(test)]
pub(crate) use phases::{PHASES, phase};
pub use work::Work;

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use smol_str::SmolStr;

use crate::{
    Dom, Location, NodeId, Owner, StyleDiagnostic,
    bind::Bindings,
    css::{PseudoElement, SheetEntry},
    image::Images,
    interact::{Glide, Interaction},
    layout::{BoxTree, ScrollbarPart, Shapers, SliderPart},
    paint::{DisplayList, Kept},
    style::{SourceLocations, Styles, animate::Motions, index::RuleIndex, invalidate::Changes},
};
use layout::FontSettings;
use style_attributes::StyleAttributes;
use sweeps::Sweeps;

/// An HTML document that is styled, laid out and painted.
///
/// Change its tree with [`dom_mut`](Self::dom_mut), its sheets with
/// [`set_sheets`](Self::set_sheets) and its size with
/// [`set_viewport`](Self::set_viewport). Then call [`update`](Self::update),
/// and read the result with [`display_list`](Self::display_list).
pub struct Document {
    dom: Dom,
    bindings: Bindings,
    /// The focus, the pointer, the text editing and the waiting events.
    interaction: Interaction,
    viewport: Viewport,
    /// The time that the owner gave last.
    clock: Clock,
    work: Work,

    // What styling reads.
    /// The sheets that the next styling builds the index from, if they were
    /// set since the last one.
    sheets: Option<Vec<SheetEntry>>,
    index: RuleIndex,
    attributes: StyleAttributes,
    /// The `src` attributes of the parsed source and where they start.
    source_locations: SourceLocations,
    /// Which part of the scrollbars of a scroll container is hovered or
    /// pressed. A container without such a part has no entry.
    scrollbar_parts: HashMap<NodeId, ScrollbarPart>,
    /// The same for the parts of sliders.
    slider_parts: HashMap<NodeId, SliderPart>,

    // The computed styles, and what makes them stale.
    styles: Styles,
    /// Whether every element must be styled again.
    restyle_all: bool,
    /// Whether the size of the viewport changed since the last styling.
    viewport_resized: bool,
    /// The scroll containers and sliders whose hovered or pressed part changed
    /// since the last styling.
    parts_changed: Vec<NodeId>,
    /// Whether the last styling ran out of steps. The next change then styles
    /// every element again, because a new document would run out at another
    /// element.
    out_of_steps: bool,
    /// The animations of the elements and pseudo-elements.
    motions: Motions,
    /// The scene time of the last styling.
    sampled_at: Duration,
    /// The diagnostics that were returned already.
    reported: HashSet<StyleDiagnostic>,
    /// The image files that the styles and the `<img>` elements name.
    images: Images,

    // The boxes, and what makes them stale.
    pub(crate) boxes: BoxTree,
    /// What styling changed since the last layout.
    changes: Changes,
    /// Whether the viewport changed since the last layout.
    viewport_changed: bool,
    /// Whether an `<img>` may show an image of another size than at the last
    /// layout.
    image_sizes_changed: bool,
    /// The font settings of the last layout. `None` before the first one.
    laid_out_with: Option<FontSettings>,
    /// The threads that shape long texts, if the owner gave some.
    shapers: Option<Shapers>,

    // The display list, and what makes it stale.
    display_list: DisplayList,
    /// What the display list was painted from. While it is there, an update
    /// can paint only the boxes that changed. `None` makes the next paint
    /// build the list whole.
    kept: Option<Kept>,
    /// Whether something must be painted again.
    paint_stale: bool,
    /// The counters at the last paint. They tell whether anything was laid out
    /// since.
    work_at_paint: Work,
    /// Whether a scroll offset changed since the last paint.
    scroll_stale: bool,
    /// The elements and pseudo-elements of which only the transform or the
    /// opacity changed since the last paint. The display list keeps those in
    /// tables, so nothing is painted for them.
    changed_tables: Vec<Owner>,
    sweeps: Sweeps,
    /// The index of the caret in the items of the display list.
    caret_item: Option<usize>,
    /// The element or pseudo-element to highlight.
    debug_highlight: Option<(NodeId, Option<PseudoElement>)>,
    /// Whether the highlight must be drawn again.
    highlight_stale: bool,

    // Scrolling.
    /// The smooth scrolls that run, by scroll container, in the order in which
    /// they started.
    glides: Vec<(NodeId, Glide)>,
    /// Whether scrolls of the user are smooth.
    smooth_scrolling: bool,
    /// The scroll containers whose offset changed, each once, until
    /// [`take_scrolled`](Self::take_scrolled) takes them.
    pub(crate) scrolled: Vec<NodeId>,
    /// Whether the next update scrolls the caret of the focused field into
    /// view.
    pub(crate) caret_stale: bool,
}

/// Making a document.
impl Document {
    /// A document of `dom` without author stylesheets, in a viewport of zero
    /// size and scale 1.
    ///
    /// The diagnostics of a `style` attribute count lines and columns from the
    /// start of the attribute's value. Use
    /// [`with_style_locations`](Self::with_style_locations) to locate them in
    /// the HTML file.
    pub fn new(dom: Dom) -> Document {
        Document::with_style_locations(dom, Vec::new())
    }

    /// A document of the parsed tree `dom`, whose `style` attributes start at
    /// the given locations. [`Parsed::style_attributes`] lists them.
    ///
    /// Otherwise the same as [`new`](Self::new).
    ///
    /// [`Parsed::style_attributes`]: crate::html::Parsed::style_attributes
    pub fn with_style_locations(dom: Dom, style_attributes: Vec<(NodeId, Location)>) -> Document {
        Document {
            dom,
            bindings: Bindings::default(),
            interaction: Interaction::default(),
            viewport: Viewport {
                width: 0.0,
                height: 0.0,
                scale: 1.0,
            },
            clock: Clock::default(),
            work: Work::default(),

            sheets: Some(Vec::new()),
            index: RuleIndex::default(),
            attributes: StyleAttributes::new(style_attributes),
            source_locations: SourceLocations::new(),
            scrollbar_parts: HashMap::new(),
            slider_parts: HashMap::new(),

            styles: Styles::default(),
            restyle_all: true,
            viewport_resized: false,
            parts_changed: Vec::new(),
            out_of_steps: false,
            motions: Motions::default(),
            sampled_at: Duration::ZERO,
            reported: HashSet::new(),
            images: Images::default(),

            boxes: BoxTree::default(),
            changes: Changes::default(),
            viewport_changed: false,
            image_sizes_changed: false,
            laid_out_with: None,
            shapers: None,

            display_list: DisplayList::default(),
            kept: None,
            paint_stale: true,
            work_at_paint: Work::default(),
            scroll_stale: false,
            changed_tables: Vec::new(),
            sweeps: Sweeps::default(),
            caret_item: None,
            debug_highlight: None,
            highlight_stale: false,

            glides: Vec::new(),
            smooth_scrolling: false,
            scrolled: Vec::new(),
            caret_stale: false,
        }
    }

    /// The document with the locations where the `src` attributes of its
    /// `<img>` elements start. [`Parsed::image_sources`] lists them.
    ///
    /// They become the [`location`] of the images that these attributes name.
    ///
    /// [`Parsed::image_sources`]: crate::html::Parsed::image_sources
    /// [`location`]: crate::UsedImage::location
    pub fn with_image_locations(mut self, image_sources: Vec<(NodeId, Location)>) -> Document {
        let dom = &self.dom;
        let located = image_sources.into_iter().filter_map(|(node, location)| {
            Some((node, (dom.attribute(node, "src")?.into(), location)))
        });
        self.source_locations = located.collect();
        self
    }

    /// The document with the bindings of its parsed source.
    /// [`Parsed::binding_locations`] lists where they are.
    ///
    /// The first [`update_bindings`](Self::update_bindings) compiles them from
    /// the tree as it is then. Without this call, a document has no bindings.
    ///
    /// [`Parsed::binding_locations`]: crate::html::Parsed::binding_locations
    pub fn with_binding_locations(
        mut self,
        binding_locations: Vec<(NodeId, Option<SmolStr>, Vec<Location>)>,
    ) -> Document {
        self.bindings = Bindings::new(binding_locations, self.bindings.translator.take());
        self
    }

    /// A document of a [`fork`](Dom::fork) of the parsed tree `dom`, with the
    /// locations that `with_style_locations`, `with_image_locations` and
    /// `with_binding_locations` take.
    #[cfg(any(test, feature = "plugin"))]
    pub(crate) fn of_fork(
        dom: &Dom,
        style_attributes: &[(NodeId, Location)],
        image_sources: &[(NodeId, Location)],
        binding_locations: &[(NodeId, Option<SmolStr>, Vec<Location>)],
    ) -> Document {
        let fork = dom.fork();
        let forked = |locations: &[(NodeId, Location)]| {
            locations
                .iter()
                .filter_map(|&(node, at)| Some((dom.fork_id(&fork, node)?, at)))
                .collect()
        };
        let (style_attributes, image_sources) = (forked(style_attributes), forked(image_sources));
        let bindings: Vec<_> = binding_locations
            .iter()
            .filter_map(|(node, name, at)| {
                Some((dom.fork_id(&fork, *node)?, name.clone(), at.clone()))
            })
            .collect();
        Document::with_style_locations(fork, style_attributes)
            .with_image_locations(image_sources)
            .with_binding_locations(bindings)
    }
}

/// What the owner of the document reads and sets.
impl Document {
    /// The tree.
    pub fn dom(&self) -> &Dom {
        &self.dom
    }

    /// The tree, to change it. The next [`update`](Self::update) shows the
    /// change.
    pub fn dom_mut(&mut self) -> &mut Dom {
        &mut self.dom
    }

    /// The area that the document is laid out in.
    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    /// Sets the area that the document is laid out in. Viewport units and
    /// `@media` queries read it too.
    pub fn set_viewport(&mut self, viewport: Viewport) {
        if viewport == self.viewport {
            return;
        }
        if viewport.scale != self.viewport.scale {
            // Border widths snap to physical pixels.
            self.restyle_all = true;
        }
        if (viewport.width, viewport.height) != (self.viewport.width, self.viewport.height) {
            self.viewport_resized = true;
        }
        self.viewport = viewport;
        self.viewport_changed = true;
    }

    /// Sets both clocks of the document. The next [`update`](Self::update)
    /// shows the animations at that time.
    ///
    /// A new document's clocks are at zero, and the document reads no clock by
    /// itself. A clock never goes back: an earlier time than the last one
    /// counts as the last one.
    pub fn set_clock(&mut self, clock: Clock) {
        self.clock = Clock {
            scene: clock.scene.max(self.clock.scene),
            real: clock.real.max(self.clock.real),
        };
        self.interaction.now = self.clock.real;
    }

    /// Sets only the real time that text editing reads.
    ///
    /// [`set_clock`](Self::set_clock) sets it as well, so call one of the two
    /// in every frame. The caret of a focused text field blinks by this time,
    /// however fast the scene time runs. It shows for 500 ms and hides for
    /// 500 ms, like in Chromium, counted from its last move or edit. It blinks
    /// only while the window has focus.
    pub fn set_time(&mut self, now: Duration) {
        self.interaction.now = now;
    }

    /// Whether the document would change if only time passed: an animation
    /// runs, a scroll glides or events wait to be sent.
    ///
    /// An indeterminate `<progress>` in its default look counts as an
    /// animation. The blinking caret of a focused text field does not count.
    pub fn is_animating(&self) -> bool {
        self.needs_frame(true)
    }

    /// [`is_animating`](Self::is_animating), where animations count only if
    /// `scene_running`.
    pub(crate) fn needs_frame(&self, scene_running: bool) -> bool {
        (scene_running && (self.motions.is_animating() || !self.sweeps.is_empty()))
            || !self.glides.is_empty()
            || self.interaction.has_pending()
    }

    /// Shapes large batches of text on the threads of `parallel`. With `None`,
    /// the default, all text is shaped on the calling thread.
    pub fn set_parallel(&mut self, parallel: Option<Arc<dyn Parallel>>) {
        self.shapers = parallel.map(Shapers::new);
    }

    /// Counters of the work that the updates did so far.
    pub fn work(&self) -> &Work {
        &self.work
    }

    /// The state of the focus, the pointer and the text editing.
    pub(crate) fn interaction(&self) -> &Interaction {
        &self.interaction
    }

    /// The state of the focus, the pointer and the text editing, to change it.
    pub(crate) fn interaction_mut(&mut self) -> &mut Interaction {
        &mut self.interaction
    }

    /// How much is kept from one update to the next. First the sizes of the
    /// box tree. Then the number of styles, parsed `style` attributes, those
    /// of them with viewport units, changes that wait for a layout, and
    /// images.
    #[cfg(test)]
    pub(crate) fn sizes(&self) -> ([usize; 4], [usize; 5]) {
        let (attributes, with_viewport_units) = self.attributes.sizes();
        let own = [
            self.styles.len(),
            attributes,
            with_viewport_units,
            self.changes.len(),
            self.images.iter().count(),
        ];
        (self.boxes.sizes(), own)
    }
}

/// The update.
impl Document {
    /// Styles, lays out and paints what changed since the last call.
    ///
    /// [`display_list`](Self::display_list) then holds the result. Its
    /// revision changes only if its content does.
    ///
    /// Returns the diagnostics of
    /// [`update_layout`](Self::update_layout). It also reports if the display
    /// list ran out of [`MAX_PAINT_ITEMS`], [`MAX_GROUPS`] or
    /// [`MAX_GROUP_DEPTH`].
    ///
    /// # Hover
    ///
    /// The new display list may put another element under the pointer. Hover
    /// follows only at the next [`update_bindings`](Self::update_bindings) or
    /// [`handle`](Self::handle), because only they have the data that actions
    /// read. Call one of them in every frame.
    ///
    /// # Focus
    ///
    /// A focused element that was removed, hidden or disabled loses the focus.
    /// Its `blur` and `focusout` events follow later, as
    /// [`interact`](crate::interact) describes.
    ///
    /// The first update of a tree in which an element has focus already, such
    /// as a clone of another document's tree, keeps that focus and sends no
    /// events. Otherwise the first update focuses the first focusable element
    /// with the `autofocus` attribute.
    ///
    /// [`MAX_PAINT_ITEMS`]: crate::limits::MAX_PAINT_ITEMS
    /// [`MAX_GROUPS`]: crate::limits::MAX_GROUPS
    /// [`MAX_GROUP_DEPTH`]: crate::limits::MAX_GROUP_DEPTH
    pub fn update(&mut self, fonts: &mut FontEnv) -> Vec<StyleDiagnostic> {
        let mut diagnostics = self.update_layout(fonts);
        if self.interaction.checks_focus() && self.fix_focus() {
            // The focus moved, so the styles of `:focus` change too.
            diagnostics.extend(self.update_layout(fonts));
        }
        self.advance_glides();

        let revision = self.display_list.revision;
        let item_count = self.display_list.items.len();
        // These change the display list in place where they can. Where they
        // cannot, they ask for a paint.
        let has_blinked = self.update_caret();
        self.follow_scrolls(has_blinked);
        self.follow_changed_tables(revision);
        self.follow_sweeps();
        if self.paint_stale {
            self.paint_changes(&mut diagnostics);
        }
        if std::mem::take(&mut self.highlight_stale) {
            self.patch_highlight(revision, item_count);
        }
        diagnostics
    }
}
