//! A grid over the document that knows which steps are near a point, so that
//! hit testing looks at a few steps instead of all of them.
//!
//! Each cell lists the steps that a point in it may hit. Steps can also move
//! without a new grid, when only transforms changed: those are then listed
//! apart, see [`HitGrid::follow`].

use std::{cmp::Reverse, ops::ControlFlow};

use crate::{
    Rect,
    layout::BoxId,
    limits::MAX_PAINT_ITEMS,
    paint::{
        geometry::{bounds_of, is_finite, scaled},
        stacking::{KeptScene, Step},
    },
};

/// About how many cells a grid has at most.
const MAX_CELLS: f32 = 1024.0;
/// How many cells a grid has at most along each side.
const MAX_SIDE: f32 = 1024.0;
/// The smallest side of a cell, in CSS px.
const MIN_CELL: f32 = 32.0;
/// How many cells list the same step at most. A step that covers more is
/// listed once for the whole grid. So is one that would make the cells list
/// more than [`MAX_PAINT_ITEMS`] steps in all.
const MAX_STEP_CELLS: usize = 64;

/// Finds the steps of a kept scene that a point may hit.
///
/// All lists of steps have the last one in painting order first.
pub(crate) struct HitGrid {
    /// The top left corner of the grid, in CSS px.
    origin: (f32, f32),
    /// The side of a cell, in CSS px.
    cell: f32,
    columns: usize,
    rows: usize,
    /// Where the steps of each cell start in `entries`, and at the end where
    /// those of the last cell end.
    starts: Vec<u32>,
    /// The steps of all cells, one cell after the other.
    entries: Vec<u32>,
    /// The steps that cover too many cells to be listed in them.
    everywhere: Vec<u32>,
    /// By space, how far the area of a point reaches in it, as [`reaches`]
    /// found.
    reach: Vec<(f32, f32)>,

    // What follows the steps that moved. All of it is empty until one does.
    /// The steps in a space with their space, the first one first.
    in_spaces: Vec<(u32, u32)>,
    /// By step, whether it moved. `moved` then lists it, and what the cells
    /// say about it is outdated.
    has_moved: Vec<bool>,
    /// The steps that moved and can still be hit, with where they are in the
    /// document now.
    moved: Vec<(u32, Rect)>,
}

/// The cells that a rectangle covers.
#[derive(Clone, Copy)]
struct CellRange {
    first_column: usize,
    first_row: usize,
    last_column: usize,
    last_row: usize,
}

impl CellRange {
    fn count(self) -> usize {
        (self.last_column - self.first_column + 1) * (self.last_row - self.first_row + 1)
    }

    /// Calls `visit` with the index of each cell in a grid of `columns`.
    fn for_each(self, columns: usize, mut visit: impl FnMut(usize)) {
        for row in self.first_row..=self.last_row {
            for column in self.first_column..=self.last_column {
                visit(row * columns + column);
            }
        }
    }
}

impl HitGrid {
    /// The grid of the steps of `scene`.
    pub(in crate::paint) fn new(scene: &KeptScene, scale: f32) -> HitGrid {
        let reach = reaches(scene);
        let mut inline_bounds = Vec::new();
        let steps = scene.steps();
        let mut bounds: Vec<Option<Rect>> = Vec::with_capacity(steps.len());
        for &step in steps {
            bounds.push(step_bounds(scene, &reach, &mut inline_bounds, step, scale));
        }
        let extent = bounds_of(bounds.iter().flatten().copied()).unwrap_or_default();
        let mut grid = HitGrid::empty(extent, reach);
        grid.list_steps(&bounds);
        grid
    }

    /// A grid without steps that covers `extent`.
    fn empty(extent: Rect, reach: Vec<(f32, f32)>) -> HitGrid {
        let (width, height) = (extent.width.max(0.0), extent.height.max(0.0));
        // Square cells that are as small as the limits allow.
        let cell = (width * height / MAX_CELLS)
            .sqrt()
            .max(width / (MAX_SIDE - 1.0))
            .max(height / (MAX_SIDE - 1.0))
            .max(MIN_CELL);
        let count = |length: f32| (length / cell).floor() as usize + 1;
        let (columns, rows) = (count(width), count(height));
        HitGrid {
            origin: (extent.x, extent.y),
            cell,
            columns,
            rows,
            starts: vec![0; columns * rows + 1],
            entries: Vec::new(),
            everywhere: Vec::new(),
            reach,
            in_spaces: Vec::new(),
            has_moved: Vec::new(),
            moved: Vec::new(),
        }
    }

    /// Fills the lists of the grid with the steps, given by where each can be
    /// hit.
    fn list_steps(&mut self, bounds: &[Option<Rect>]) {
        let mut listed = 0;
        let ranges: Vec<Option<CellRange>> = bounds
            .iter()
            .map(|rect| {
                let range = self.cells_of(rect.as_ref()?);
                let count = range.count();
                let fits = count <= MAX_STEP_CELLS && listed + count <= MAX_PAINT_ITEMS;
                fits.then(|| {
                    listed += count;
                    range
                })
            })
            .collect();

        // Count the steps of each cell to know where its list starts.
        for range in ranges.iter().flatten() {
            range.for_each(self.columns, |cell| self.starts[cell + 1] += 1);
        }
        for index in 1..self.starts.len() {
            self.starts[index] += self.starts[index - 1];
        }

        self.entries = vec![0; listed];
        let mut next = self.starts.clone();
        for (step, range) in ranges.iter().enumerate().rev() {
            match range {
                Some(range) => range.for_each(self.columns, |cell| {
                    let slot = &mut next[cell];
                    self.entries[*slot as usize] = step as u32;
                    *slot += 1;
                }),
                None if bounds[step].is_some() => self.everywhere.push(step as u32),
                None => {}
            }
        }
    }

    /// The column and row of the cell at `(x, y)`, or the nearest one if that
    /// is outside of the grid.
    fn cell_at(&self, x: f32, y: f32) -> (usize, usize) {
        let index = |at: f32, origin: f32, count: usize| {
            // `as` saturates, and turns NaN into 0.
            (((at - origin) / self.cell).floor().max(0.0) as usize).min(count - 1)
        };
        (
            index(x, self.origin.0, self.columns),
            index(y, self.origin.1, self.rows),
        )
    }

    fn cells_of(&self, rect: &Rect) -> CellRange {
        let (first_column, first_row) = self.cell_at(rect.x, rect.y);
        let (last_column, last_row) = self.cell_at(rect.x + rect.width, rect.y + rect.height);
        CellRange {
            first_column,
            first_row,
            last_column,
            last_row,
        }
    }

    /// The steps that the cell at `(x, y)` lists. None outside of the grid.
    fn listed_at(&self, x: f32, y: f32) -> &[u32] {
        let (left, top) = self.origin;
        let right = left + self.cell * self.columns as f32;
        let bottom = top + self.cell * self.rows as f32;
        if !(x >= left && x < right && y >= top && y < bottom) {
            return &[];
        }
        let (column, row) = self.cell_at(x, y);
        let cell = row * self.columns + column;
        &self.entries[self.starts[cell] as usize..self.starts[cell + 1] as usize]
    }

    /// Calls `visit` with the index of each step that the point `(x, y)`, in
    /// CSS px, may hit, the last in painting order first, until it breaks.
    ///
    /// No step that is hit is missing, but some are not hit.
    pub(super) fn visit(&self, x: f32, y: f32, mut visit: impl FnMut(usize) -> ControlFlow<()>) {
        // The bounds of the steps reach out from the middle of the square that
        // hit testing tests.
        let (x, y) = (x + 0.5, y + 0.5);
        let is_current = |&&step: &&u32| {
            let moved = self.has_moved.get(step as usize).copied();
            !moved.unwrap_or(false)
        };
        // The right and bottom edges count too, unlike in `Rect::contains`.
        let is_near = |rect: &Rect| {
            x >= rect.x && x <= rect.x + rect.width && y >= rect.y && y <= rect.y + rect.height
        };
        let mut listed = self
            .listed_at(x, y)
            .iter()
            .filter(is_current)
            .copied()
            .peekable();
        let mut everywhere = self
            .everywhere
            .iter()
            .filter(is_current)
            .copied()
            .peekable();
        let mut moved = self
            .moved
            .iter()
            .filter(|(_, rect)| is_near(rect))
            .map(|&(step, _)| step)
            .peekable();
        // Merges the three lists. No step is in two of them.
        loop {
            let next = [listed.peek(), everywhere.peek(), moved.peek()];
            let Some(last) = next.into_iter().flatten().copied().max() else {
                return;
            };
            if listed.next_if_eq(&last).is_none() && everywhere.next_if_eq(&last).is_none() {
                moved.next();
            }
            if visit(last as usize).is_break() {
                return;
            }
        }
    }

    /// Updates the grid after the transforms of the spaces marked in `changed`
    /// changed. `scene` is the scene of the grid with the new transforms.
    ///
    /// Returns `false` if so many steps moved that a new grid is better.
    pub(in crate::paint) fn follow(
        &mut self,
        scene: &KeptScene,
        changed: &[bool],
        scale: f32,
    ) -> bool {
        let reach = reaches(scene);
        let steps = scene.steps();
        // The area of a point in a space also depends on the spaces around it.
        let moved_spaces: Vec<bool> = (0..reach.len())
            .map(|space| changed[space] || reach[space] != self.reach[space])
            .collect();
        self.reach = reach;
        if self.has_moved.len() != steps.len() {
            self.has_moved = vec![false; steps.len()];
            self.in_spaces = (steps.iter().enumerate())
                .filter(|(_, step)| !step.is_group())
                .filter_map(|(index, &step)| Some((index as u32, scene.step_space(step)?)))
                .collect();
        }

        let mut inline_bounds = Vec::new();
        // The steps that moved, in order, with where they can be hit now.
        let mut found = Vec::new();
        for &(index, space) in &self.in_spaces {
            let (Some(&step), Some(true)) =
                (steps.get(index as usize), moved_spaces.get(space as usize))
            else {
                continue;
            };
            self.has_moved[index as usize] = true;
            let bounds = step_bounds(scene, &self.reach, &mut inline_bounds, step, scale);
            found.push((index, bounds));
        }
        self.moved.retain(|(step, _)| {
            found
                .binary_search_by_key(step, |&(index, _)| index)
                .is_err()
        });
        self.moved.extend(
            found
                .into_iter()
                .filter_map(|(index, bounds)| Some((index, bounds?))),
        );
        self.moved.sort_unstable_by_key(|&(step, _)| Reverse(step));
        // Each hit test looks through all steps that moved.
        self.moved.len() <= steps.len() / 4 + MAX_STEP_CELLS
    }
}

/// The rectangle of the document in which a point can hit what `step` paints.
///
/// `reach` is that of [`reaches`]. `inline_bounds` keeps the results of
/// [`inline_rect`] by the index of the inline root, as several steps share one.
// Without inlining, building a grid of thousands of steps takes a tenth longer.
#[inline(always)]
fn step_bounds(
    scene: &KeptScene,
    reach: &[(f32, f32)],
    inline_bounds: &mut Vec<Option<Option<Rect>>>,
    step: Step,
    scale: f32,
) -> Option<Rect> {
    let rect = match step {
        Step::BeginGroup(..) | Step::EndGroup(_) => None,
        Step::Box(id) | Step::Replaced(id) => scene.rect(id),
        Step::Span(root, _) | Step::InlineBoxes(root, _) | Step::Text(root, _) => {
            let index = root.index();
            if inline_bounds.len() <= index {
                inline_bounds.resize(index + 1, None);
            }
            *inline_bounds[index].get_or_insert_with(|| inline_rect(scene, root))
        }
    };
    let space = scene.step_space(step);
    rect.and_then(|rect| document_bounds(scene, reach, space, rect, scale))
}

/// For each space, how far the area that hit testing tests there can reach
/// along x and y, in CSS px of the space.
///
/// In the document the area is a square of 1 CSS px. In a space it is the
/// rectangle around the mapped area of the space around it.
fn reaches(scene: &KeptScene) -> Vec<(f32, f32)> {
    /// The area is rounded outward to 64ths of a px. This is more than that.
    const ROUNDING: f32 = 0.1;
    let mut reach: Vec<(f32, f32)> = Vec::with_capacity(scene.spaces().len());
    for space in scene.spaces() {
        let (width, height) = space
            .parent
            .and_then(|parent| reach.get(parent as usize).copied())
            .unwrap_or((1.0, 1.0));
        let [a, b, c, d, ..] = space
            .local
            .inverse()
            .map_or([f32::INFINITY; 6], |inverse| inverse.0);
        reach.push((
            a.abs() * width + c.abs() * height + ROUNDING,
            b.abs() * width + d.abs() * height + ROUNDING,
        ));
    }
    reach
}

/// The rectangle of the document in which a point can hit something in `rect`,
/// which is in CSS px of `space`. `None` if nothing in the space can be hit.
fn document_bounds(
    scene: &KeptScene,
    reach: &[(f32, f32)],
    space: Option<u32>,
    rect: Rect,
    scale: f32,
) -> Option<Rect> {
    let (width, height) = match space {
        None => (1.0, 1.0),
        Some(space) => *reach.get(space as usize)?,
    };
    // The area reaches that far in all directions from the middle of the square
    // it belongs to.
    let around = Rect {
        x: rect.x - width,
        y: rect.y - height,
        width: rect.width + 2.0 * width,
        height: rect.height + 2.0 * height,
    };
    let bounds = match space {
        None => around,
        Some(space) => {
            let absolute = scene.spaces().get(space as usize)?.absolute?;
            let bounds = absolute.bounds(scaled(around, scale));
            Rect {
                x: bounds.x / scale - 1.0,
                y: bounds.y / scale - 1.0,
                width: bounds.width / scale + 2.0,
                height: bounds.height / scale + 2.0,
            }
        }
    };
    is_finite(bounds).then_some(bounds)
}

/// The rectangle around the lines and all boxes on them of the inline root
/// `root`, in CSS px of its space.
fn inline_rect(scene: &KeptScene, root: BoxId) -> Option<Rect> {
    let (inline, origin) = scene.inline(root)?;
    let fragments = inline.placed.fragments.iter();
    let rects = inline
        .line_boxes()
        .chain(fragments.map(|fragment| fragment.rect));
    bounds_of(rects.map(|rect| rect.translate(origin)))
}
