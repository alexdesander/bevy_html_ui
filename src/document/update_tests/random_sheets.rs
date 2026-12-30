//! The stylesheets of the random documents.

use super::*;
use crate::css::MediaQueryList;

/// A sheet with most of what an update has to tell apart: selectors that read
/// siblings, structure, states and attributes, `@media` rules, viewport units,
/// custom properties, and properties of every kind of damage.
pub(super) const RICH: &str = "
body { margin: 0; font: 10px/1.2 Ahem }
ul { display: flex; gap: 1px } li, b { margin-left: 0.3rem }
.flex { display: flex; gap: 2px; flex-wrap: wrap }
.o1 { order: 1 } .o2 { order: -1 }
.ib { display: inline-block; padding: 1px; width: 3em }
.if { display: inline-flex; align-items: center }
.blk { display: block; margin: 2px 0 }
.rel { position: relative; top: 1px; left: 2px }
.abs { position: absolute; right: 3px; top: 4px; width: 10px; height: 5px }
.fix { position: fixed; left: 1px; bottom: 2px; width: 8px; height: 8px }
.clip { overflow: hidden; height: 30px; border-radius: 8px }
.z1 { z-index: 1 } .zn { z-index: -1 }
.none { display: none }
.pad { padding: 3px 5px; border: 1px solid rgb(200, 0, 0); margin: 0 2px; border-radius: 3px }
.var { --w: 20px; --c: rgb(1, 2, 3) }
.usevar { width: var(--w, 5px); color: var(--c, blue); --inner: var(--w) }
.c1 { color: rgb(255, 0, 0) } .c2 { color: rgb(0, 128, 0); background-color: rgb(9, 9, 9) }
.ul { text-decoration: underline }
.vw { width: 10vw; padding-left: 1vh }
.ws { white-space: pre }
.big { font-size: 20px } .lh { line-height: 30px } .ta { text-align: center }
.hid { visibility: hidden }
.pen { pointer-events: none; cursor: grab } .pea { pointer-events: auto; cursor: text }
.scr { overflow: auto; height: 25px; max-width: 60px } .scrs { overflow-y: scroll; scrollbar-width: thin }
.scr::-webkit-scrollbar { width: 6px; height: 4px; background: rgb(40, 40, 40) }
.scr::-webkit-scrollbar-thumb { background: rgb(90, 0, 0); min-height: 9px }
p:hover { color: rgb(200, 0, 0) }
.flex > :focus { background-color: rgb(0, 0, 200) }
li:first-child { margin-left: 3px }
li:nth-child(2n) { background-color: rgb(0, 9, 0) }
.c1 + p { padding-top: 2px }
.c2 ~ span { font-size: 14px }
div:empty { min-height: 2px; background-color: rgb(3, 3, 3) }
.grad { background: url(a.png) no-repeat, linear-gradient(90deg, red, currentcolor 1em) 1px 2px / 1em 5px repeat-x }
.big { image-rendering: pixelated } p:hover { background-image: url(hover.png) }
.inh { background: inherit; background-origin: content-box }
[data-x] { border-left: 2px solid blue }
[data-x=\"2\"] { display: none }
.rem { width: 3rem; margin-left: 0.5rem }
#k { border-top: 2px solid rgb(0, 90, 0) }
div:empty + p { color: rgb(7, 0, 0) }
section:empty ~ div { padding-left: 4px }
li:last-child { padding-right: 2px }
span:only-child { letter-spacing: 1px }
p:nth-last-child(2) { text-align: right }
b:first-of-type { font-weight: 400 }
:not(.c1) > i { font-style: normal }
:is(.c2, [data-x]) em { color: rgb(0, 0, 9) }
.c1::before { content: \"b\" } .c2::after { content: \" a \" \"b\"; color: red }
.pad::before { content: \"\"; display: block; height: 3px; background: url(p.png) blue }
.rel::after { content: \"abs\"; position: absolute; right: 0; top: 0; z-index: 1 }
.flex::before { content: \"f\"; order: 2 } .flex::after { content: \"\"; flex: 1; background: lime }
.ib::after { content: \"ib\"; display: inline-block; padding: 1px; text-decoration: underline }
.var::before { content: var(--t, \"t t\"); white-space: pre; border-left: 1px solid }
.ul::after { content: \"u\"; position: relative; left: 1px }
.o1::before { content: \"\" } .big::before { content: \" \" } .none::before { content: \"n\" }
.lh::before { content: \"if\"; display: inline-flex; width: 1em } .ta::after { content: none }
p:hover::before { content: \"hover\"; font-size: 2em } li:first-child::after { content: \"!\" }
:empty::before { content: \"e\" } [data-x]::before { display: block; color: blue }
@media (max-width: 300px) { .flex { flex-direction: column } .m { display: none } }
@media (min-width: 500px) { .m { color: rgb(5, 5, 5); --w: 2em } }
";

/// A sheet without viewport units whose selectors read no siblings, structure,
/// states or attributes.
pub(super) const PLAIN: &str = "
body { margin: 0; font: 10px Ahem }
.flex { display: flex } .ib { display: inline-block; width: 15px } .none { display: none }
.c1 { color: rgb(255, 0, 0) } .c2 { background-color: rgb(1, 2, 3) }
.rel { position: relative; left: 1px } .pad { padding: 2px; border: 1px solid rgb(0, 0, 9) }
section { display: flex } .o1 { order: 1 } .o2 { order: -1 } .rem { width: 2rem }
.abs { position: absolute; left: 0; top: 0; width: 5px; height: 5px }
.grad { background-image: url(a.png), radial-gradient(red, blue 2rem) } .inh { background: inherit }
.c1::before { content: \"b \" } .grad::after { content: \"\"; display: flex; width: 5px; height: 5px }
.pad::after { content: var(--t, \"t\"); display: inline-block; --t: \"u\" }
.ul { text-decoration: line-through } .var { --w: 30px } .usevar { width: var(--w, 1px) }
";

/// A sheet that applies only in wide viewports.
pub(super) const WIDE: &str = ".blk, .pad { margin: 4px } .c1 { color: rgb(0, 0, 255) }";

/// Sheets that each add one thing that [`PLAIN`] leaves out: siblings,
/// structure, states, attributes, the state of descendants, pseudo-elements,
/// and viewport units.
pub(super) const EXTRAS: [&str; 7] = [
    ".c1 + * { padding-top: 2px } .c2 ~ span { font-size: 14px } \
     .big + .big { margin-top: 1px } .pad ~ * { letter-spacing: 1px }",
    "li:first-child { margin-left: 3px } :nth-child(3n) { background-color: rgb(0, 9, 0) } \
     div:empty { min-height: 2px } span:only-child { padding: 0 1px } \
     :last-child { font-style: italic } p:nth-last-of-type(2) { text-align: right }",
    "p:hover { color: rgb(200, 0, 0) } :focus { background-color: rgb(0, 0, 200) } \
     span:hover { display: inline-block }",
    "[data-x] { border-left: 2px solid blue } [data-x=\"2\"] { display: none } \
     #k { padding-bottom: 3px }",
    "div:focus-within { background-color: rgb(0, 50, 0) } \
     :focus-within > span { padding-left: 2px }",
    ".c1 + .c2::before { content: \"s\" } span::after { content: \"a\"; color: red } \
     p:last-child::before, :hover::before { content: \"h\"; display: block }",
    ".vw { width: 10vw } .big { margin-right: 1vh }",
];

/// More rules for both [`RICH`] and [`PLAIN`], with the [`VISUAL_CLASSES`]:
/// shadows, border images, gradients, transforms, fading and round clips, on
/// elements and on their pseudo-elements.
pub(super) const VISUAL: &str = "
.v1 { box-shadow: 1px 2px 3px, inset 0 0 1em blue; border-radius: 6px 2px / 50% }
.v2 { border: 2px solid red; border-image: url(a.png) 2 fill / 3px auto / 1px round space; overflow: clip }
.v3 { transform: rotate(20deg) scale(1.5); transform-origin: 1em 100% } .v4 { opacity: 0.5 }
.v5 { overflow: hidden; border-radius: 9px; background: url(texture:t) center / cover red }
.v1::before { content: \"v\"; opacity: 0.5; box-shadow: 0 0 2px red; background: lime }
.v2::after { content: \"w\"; display: inline-block; transform: translate(50%, 2px) rotate(9deg); border: inherit; border-image: inherit }
.v3::before { content: \"\"; position: absolute; inset: 0; z-index: -1; opacity: inherit; background: url(b.png) round }
.v4::after { content: var(--t, \"v v\"); display: block; overflow: hidden; border-radius: 4px; transform: inherit; box-shadow: inherit }
.v5::before { content: \"z\"; order: 1; z-index: 2; opacity: var(--o, 0.3); background-image: var(--g, radial-gradient(red, blue)) }
";
pub(super) const VISUAL_CLASSES: &[&str] = &["v1", "v2", "v3", "v4", "v5"];

/// The sheets that a document may have. [`RICH`] and [`PLAIN`] include
/// [`VISUAL`].
pub(super) struct Sheets {
    rich: SheetEntry,
    plain: SheetEntry,
    wide: SheetEntry,
    extras: Vec<SheetEntry>,
}

impl Sheets {
    pub(super) fn new() -> Sheets {
        let mut wide = sheet(WIDE);
        let mut rich = sheet(&[RICH, VISUAL].concat());
        rich.base = ImageBase::Sheet("rich.css".into());
        wide.conditions = vec![MediaQueryList::parse("(min-width: 400px)", Location::START).0];
        Sheets {
            rich,
            plain: sheet(&[PLAIN, VISUAL].concat()),
            wide,
            extras: EXTRAS.iter().map(|css| sheet(css)).collect(),
        }
    }

    /// A random set of sheets: none, the rich one, or the plain one with some
    /// extras. So everything that selectors read also comes alone. The wide
    /// sheet may be added to each.
    pub(super) fn pick(&self, random: &mut Random) -> Vec<SheetEntry> {
        let mut sheets = Vec::new();
        match random.below(8) {
            0 => {}
            1..=3 => sheets.push(self.rich.clone()),
            _ => {
                sheets.push(self.plain.clone());
                for extra in &self.extras {
                    if random.below(4) == 0 {
                        sheets.push(extra.clone());
                    }
                }
            }
        }
        if random.below(3) == 0 {
            sheets.push(self.wide.clone());
        }
        sheets
    }
}
