//! Random changes of the screen, of documents and of files.

use super::support::*;
use crate::{
    DocumentSource, SheetSource, UiDocument, render::gpu::tests::inside, test_support::Random,
};
use bevy::{app::App, asset::Handle, camera::Hdr, prelude::Camera};
use bevy_ecs::prelude::*;
use glam::UVec2;

#[test]
fn screen_changes_match_a_fresh_app() {
    let folder = Folder::new("fresh-screen");
    folder.write("page.html", page("<div></div>"));
    folder.write("page.css", format!("{BASE} div{{height:10px;width:13px}}"));
    let build = || {
        let mut app = ui_app(&folder, 32, 24);
        let source = load(&mut app, "page.html");
        let documents =
            std::array::from_fn::<_, 2, _>(|_| show(&mut app, UiDocument::new(source.clone())));
        (app, documents)
    };
    let (mut live, documents) = build();
    let mut random = Random::new(73);
    for step in 0..10 {
        let width = [32, 48][random.below(2)];
        let scale = [1., 1.5, 2.][random.below(3)];
        let visible = random.below(4);
        let order = random.below(3) as i32 - 1;
        let hdr = random.below(2) == 1;
        let color = random.pick(&["red", "lime", "white"]);
        let frame = |app: &mut App, [bottom, top]: [Entity; 2]| {
            if app.world().resource::<Target>().size.x != width {
                resize(app, width, 24);
            }
            let mut target = app.world_mut().resource_mut::<Target>();
            target.scale = scale;
            let camera = target.camera;
            if hdr {
                app.world_mut().entity_mut(camera).insert(Hdr);
            } else {
                app.world_mut().entity_mut(camera).remove::<Hdr>();
            }
            document_mut(app, bottom).order = order;
            document_mut(app, bottom).visible = visible & 1 != 0;
            document_mut(app, top).visible = visible & 2 != 0;
            set_style(app, bottom, "background", color);
            set_style(app, top, "background", "rgba(0,255,255,0.5)");
            run(app);
            picture(app)
        };
        let actual = frame(&mut live, documents);
        let (mut fresh, pair) = build();
        let reference = frame(&mut fresh, pair);
        assert!(actual == reference, "different output at step {step}");
    }
}

/// The colors of the boxes, as CSS and as premultiplied bytes.
const COLORS: [(&str, [u8; 4]); 5] = [
    ("rgb(255,0,0)", RED),
    ("rgb(0,255,0)", GREEN),
    ("rgb(255,255,255)", WHITE),
    ("rgba(200,100,50,0.5)", [100, 50, 25, 128]),
    ("rgba(0,200,255,0.2)", [0, 40, 51, 51]),
];

/// What is known about a document of [`RandomDocuments`].
struct Expected {
    entity: Entity,
    /// The page that it names.
    page: usize,
    /// The page that its tree was built from, and the version of that page.
    built: Option<(usize, u32)>,
    /// The color of its box, as an index into [`COLORS`].
    color: usize,
    /// The width of its box.
    width: u32,
    order: i32,
    scale: Option<f32>,
    visible: bool,
    panel: bool,
    /// Whether the entity has its [`UiDocument`].
    attached: bool,
}

impl Expected {
    /// Whether it lies over the picture, unless the camera is off.
    fn on_screen(&self) -> bool {
        self.attached && self.visible && !self.panel
    }
}

/// A page with one box, which lies `page * 4` px from the left.
#[derive(Clone, Copy)]
struct Page {
    /// The color of the box, as an index into [`COLORS`].
    color: usize,
    /// How often the file was changed.
    version: u32,
}

/// An app whose documents and files change at random, and what it must show.
struct RandomDocuments {
    app: App,
    folder: Folder,
    random: Random,
    sheet: Handle<SheetSource>,
    sources: [Handle<DocumentSource>; 3],
    pages: [Page; 3],
    /// The height of every box, which the stylesheet sets.
    height: u32,
    documents: Vec<Expected>,
    /// The documents in the order they were built, once for each time.
    ready: Vec<Entity>,
    /// Whether the camera draws.
    active: bool,
}

impl RandomDocuments {
    /// Writes the files and builds an app without documents.
    fn new() -> Self {
        let folder = Folder::new("random-documents");
        let height = 4;
        let pages = [0, 1, 3].map(|color| Page { color, version: 0 });
        folder.write("page.css", Self::css(height));
        for (page, Page { color, .. }) in pages.iter().enumerate() {
            folder.write(&Self::file(page), Self::html(page, *color));
        }
        let mut app = ui_app(&folder, 32, 16);
        let sources = [0, 1, 2].map(|page| load(&mut app, &Self::file(page)));
        let sheet = asset(&app, "page.css");
        Self {
            app,
            folder,
            random: Random::new(5),
            sheet,
            sources,
            pages,
            height,
            documents: Vec::new(),
            ready: Vec::new(),
            active: true,
        }
    }

    fn css(height: u32) -> String {
        format!("body{{margin:0}}div{{position:absolute;top:0;width:8px;height:{height}px}}")
    }

    fn html(index: usize, color: usize) -> String {
        page(&format!(
            "<div style=\"left:{}px;background:{}\"></div>",
            index * 4,
            COLORS[color].0
        ))
    }

    fn file(page: usize) -> String {
        format!("{page}.html")
    }

    /// Makes a random change of the app or of a document. Returns its number.
    fn change(&mut self) -> usize {
        let kind = self.random.below(17);
        match kind {
            0 | 1 if self.documents.len() < 4 => self.spawn_document(),
            2 => {
                self.active = self.random.below(4) > 0;
                let camera = self.app.world().resource::<Target>().camera;
                let mut camera = self.app.world_mut().get_mut::<Camera>(camera).unwrap();
                camera.is_active = self.active;
            }
            3 => {
                let [w, h] = [[32, 16], [40, 16], [32, 24]][self.random.below(3)];
                resize(&mut self.app, w, h);
            }
            4 => {
                let scale = [1., 2.][self.random.below(2)];
                self.app.world_mut().resource_mut::<Target>().scale = scale;
            }
            _ if self.documents.is_empty() => {}
            _ => self.change_document(kind),
        }
        kind
    }

    fn spawn_document(&mut self) {
        let page = self.random.below(3);
        let source = self.sources[page].clone();
        self.documents.push(Expected {
            entity: self.app.world_mut().spawn(UiDocument::new(source)).id(),
            page,
            built: None,
            color: 0,
            width: 8,
            order: 0,
            scale: None,
            visible: true,
            panel: false,
            attached: true,
        });
    }

    /// Makes the change `kind` to a random document.
    fn change_document(&mut self, kind: usize) {
        let random = &mut self.random;
        let index = random.below(self.documents.len());
        let world = self.app.world_mut();
        if kind == 5 && self.documents.len() > 2 {
            world.despawn(self.documents.remove(index).entity);
            return;
        }
        let known = &mut self.documents[index];
        if kind == 6 || !known.attached {
            if known.attached {
                world.entity_mut(known.entity).remove::<UiDocument>();
            } else {
                let mut document = UiDocument::new(self.sources[known.page].clone());
                document.order = known.order;
                document.scale = known.scale;
                document.visible = known.visible;
                document.size = known.panel.then(|| UVec2::splat(8));
                world.entity_mut(known.entity).insert(document);
            }
            known.attached = !known.attached;
            return;
        }
        let mut document = world.get_mut::<UiDocument>(known.entity).unwrap();
        match kind {
            7 | 8 => {
                known.visible = random.below(4) > 0;
                document.visible = known.visible;
            }
            9 | 10 => {
                known.order = random.below(3) as i32 - 1;
                document.order = known.order;
            }
            11 => {
                known.page = random.below(3);
                document.source = self.sources[known.page].clone();
            }
            12 => {
                known.scale = [None, Some(1.), Some(2.)][random.below(3)];
                document.scale = known.scale;
            }
            13 => {
                known.panel = random.below(4) == 0;
                document.size = known.panel.then(|| UVec2::splat(8));
            }
            _ if known.built.is_some_and(|(page, _)| page == known.page) => {
                let (property, value) = if kind == 14 {
                    known.width = 2 + random.below(10) as u32;
                    ("width", format!("{}px", known.width))
                } else {
                    known.color = random.below(COLORS.len());
                    ("background", COLORS[known.color].0.to_owned())
                };
                set_style(&mut self.app, known.entity, property, &value);
            }
            _ => {}
        }
    }

    /// Runs a frame, and at random changes a file and runs until it is reloaded.
    /// Returns what changed.
    fn run_and_change_a_file(&mut self) -> String {
        let kind = self.random.below(20);
        run(&mut self.app);
        self.note_built();
        let changed = match kind {
            0 => {
                self.height = 2 + self.random.below(6) as u32;
                self.folder.write("page.css", Self::css(self.height));
                reload(&mut self.app, &self.sheet);
                format!("height {}", self.height)
            }
            1 => {
                let page = self.random.below(3);
                let color = self.random.below(COLORS.len());
                self.pages[page].color = color;
                self.pages[page].version += 1;
                self.folder
                    .write(&Self::file(page), Self::html(page, color));
                reload(&mut self.app, &self.sources[page]);
                format!("page {page} color {color}")
            }
            _ => String::new(),
        };
        self.note_built();
        changed
    }

    /// Notes the documents that the last frame built anew.
    fn note_built(&mut self) {
        for known in self.documents.iter_mut().filter(|known| known.attached) {
            let Page { color, version } = self.pages[known.page];
            if known.built != Some((known.page, version)) {
                known.built = Some((known.page, version));
                (known.color, known.width) = (color, 8);
                self.ready.push(known.entity);
            }
        }
    }

    /// The documents over the picture, from the lowest to the topmost.
    fn stack(&self) -> Vec<&Expected> {
        let mut stack: Vec<_> = self
            .documents
            .iter()
            .filter(|known| known.on_screen())
            .collect();
        // The sort keeps those of one order as they were spawned.
        stack.sort_by_key(|known| known.order);
        stack
    }

    /// Compares every pixel of the picture. `step` tells what happened before.
    fn check_picture(&self, step: &str) {
        let target = self.app.world().resource::<Target>();
        let stack = self.stack();
        let image = picture(&self.app);
        assert_eq!((image.width, image.height), target.size.into());
        let wrong: Vec<_> = (0..image.height)
            .flat_map(|y| (0..image.width).map(move |x| (x, y)))
            .filter_map(|(x, y)| {
                let color = stack.iter().fold(BLUE, |below, known| {
                    let scale = known.scale.unwrap_or(target.scale) as u32;
                    let left = known.page as u32 * 4;
                    let area = [left, 0, left + known.width, self.height].map(|side| side * scale);
                    if inside(x, y, area) {
                        under(below, COLORS[known.color].1)
                    } else {
                        below
                    }
                });
                let found = image.at(x, y);
                // Several layers are rounded one by one.
                let close = found.iter().zip(color).all(|(a, b)| a.abs_diff(b) <= 3);
                (!close).then_some((x, y, found, color))
            })
            .collect();
        assert!(wrong.is_empty(), "{step}: {:?}", wrong[0]);
    }

    /// Runs a frame without a change. It may only blend the documents over the
    /// picture again.
    fn check_idle_frame(&mut self, step: &str) {
        let work = |app: &App| {
            let ui = render(app);
            let compositor = &ui.compositor;
            (
                ui.draws,
                ui.uploads,
                compositor.overlays,
                compositor.composites,
            )
        };
        let (draws, uploads, overlays, composites) = work(&self.app);
        run(&mut self.app);
        let composites = composites + usize::from(self.active && !self.stack().is_empty());
        let idle = (draws, uploads, overlays, composites);
        assert_eq!(work(&self.app), idle, "{step}");
        for known in self.stack() {
            let state = &instance(&self.app, known.entity).state;
            assert_eq!(state.shows, self.active, "{step}");
        }
    }
}

#[test]
fn random_changes_of_documents_and_files_show_in_their_frame_and_nothing_is_done_without_one() {
    let mut model = RandomDocuments::new();
    let mut stacks = 0;
    for step in 0..400 {
        let mut did = String::new();
        for _ in 0..model.random.below(4) {
            did += &format!("{} ", model.change());
        }
        // One file at most, and last, as it takes several frames.
        did += &model.run_and_change_a_file();
        let step = format!("step {step} ({did})");
        if model.active {
            model.check_picture(&step);
        }
        model.check_idle_frame(&step);
        stacks += usize::from(model.active && model.stack().len() > 1);
    }
    assert!(stacks > 100, "{stacks}");
    let RandomDocuments {
        mut app, mut ready, ..
    } = model;
    run(&mut app);
    let mut written = std::mem::take(&mut app.world_mut().resource_mut::<Ready>().0);
    written.sort();
    ready.sort();
    assert_eq!(written, ready);
}
