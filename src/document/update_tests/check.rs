//! The two checks that most tests here make after an update: that the document
//! equals one built from nothing, and that the changed display list equals one
//! built whole.

use super::*;
use crate::{
    ImageId, ImageState, UsedImage, dump,
    paint::Item,
    paint::{DisplayList, ListChange},
};

/// Compares `document` with a new one that has a clone of its tree, the
/// `sheets`, the same viewport, the same images and the same scroll offsets.
///
/// Returns what differs as an error.
pub(super) fn compare(
    document: &Document,
    sheets: &[SheetEntry],
    fonts: &mut TestFonts,
) -> Result<(), String> {
    let mut fresh = fresh_build(document, sheets, fonts)?;
    copy_scroll_offsets(document, &mut fresh, fonts)?;
    compare_dumps(document, &fresh)?;
    compare_styles(document, &fresh)?;
    compare_hits(document, &fresh)?;
    if document.content_size() != fresh.content_size()
        || document.display_list().size != fresh.display_list().size
    {
        return Err(String::from("the sizes differ"));
    }
    // Nothing piles up: as much is kept as in a new document.
    if document.sizes() != fresh.sizes() {
        return Err(format!(
            "the caches hold {:?}, those of a fresh build {:?}",
            document.sizes(),
            fresh.sizes()
        ));
    }
    Ok(())
}

/// A new document with the tree, viewport, images and hovered scrollbar parts
/// of `document`, updated once. Fails if it uses other images.
fn fresh_build(
    document: &Document,
    sheets: &[SheetEntry],
    fonts: &mut TestFonts,
) -> Result<Document, String> {
    let mut fresh = Document::new(document.dom().clone());
    fresh.set_sheets(sheets.to_vec());
    fresh.set_viewport(document.viewport());
    let dom = document.dom();
    for node in dom.descendants(dom.root()) {
        fresh.set_scrollbar_part(node, document.scrollbar_part(node));
    }
    fresh.update_styles();
    let images = |document: &Document| -> Vec<UsedImage> {
        let mut images: Vec<UsedImage> = document.images().cloned().collect();
        images.sort_by_key(|image| format!("{:?}", image.source));
        images
    };
    let (used, anew) = (images(document), images(&fresh));
    let sources = |images: &[UsedImage]| -> Vec<_> {
        images.iter().map(|image| image.source.clone()).collect()
    };
    if sources(&used) != sources(&anew) {
        return Err(format!("the images differ, {used:?}, fresh {anew:?}"));
    }
    for (image, anew) in used.iter().zip(&anew) {
        fresh.set_image(anew.id, image.state);
    }
    fresh.update(&mut fonts.env());
    Ok(fresh)
}

/// Scrolls `fresh` as `document` is scrolled and updates it. Fails if an offset
/// or a range differs afterwards.
fn copy_scroll_offsets(
    document: &Document,
    fresh: &mut Document,
    fonts: &mut TestFonts,
) -> Result<(), String> {
    let dom = document.dom();
    let scrolled: Vec<(NodeId, Option<(f32, f32)>)> = dom
        .descendants(dom.root())
        .map(|node| (node, document.scroll_offset(node)))
        .collect();
    for &(node, offset) in &scrolled {
        if let Some((x, y)) = offset {
            fresh.scroll_to(node, x, y);
        }
    }
    fresh.update(&mut fonts.env());
    for (node, offset) in scrolled {
        if fresh.scroll_offset(node) != offset
            || fresh.scroll_range(node) != document.scroll_range(node)
        {
            return Err(format!("the scroll offset or range of {node:?} differs"));
        }
    }
    Ok(())
}

/// Compares the styles, the boxes and the display lists as text.
fn compare_dumps(document: &Document, fresh: &Document) -> Result<(), String> {
    let parts = [None].into_iter().chain(PseudoElement::ALL.map(Some));
    let properties: Vec<_> = parts
        .flat_map(|part| {
            let longhands = PropertyId::LONGHANDS.iter();
            longhands.map(move |property| (part, property.clone()))
        })
        .collect();
    let dumps = [
        (
            "styles",
            dump::styles(document, &properties),
            dump::styles(fresh, &properties),
        ),
        ("boxes", dump::boxes(document), dump::boxes(fresh)),
        (
            "display list",
            dump::display_list(document),
            dump::display_list(fresh),
        ),
    ];
    for (name, found, expected) in dumps {
        if found != expected {
            return Err(format!(
                "{name} differ, {}\n{}",
                first_difference(&found, &expected),
                dump::tree(document.dom())
            ));
        }
    }
    Ok(())
}

/// The first line in which `found` and `expected` differ.
fn first_difference(found: &str, expected: &str) -> String {
    let mut found_lines = found.lines();
    let mut expected_lines = expected.lines();
    for line in 1.. {
        match (found_lines.next(), expected_lines.next()) {
            (None, None) => break,
            (a, b) if a == b => {}
            (a, b) => return format!("line {line}: updated {a:?}, fresh {b:?}"),
        }
    }
    String::from("no line differs")
}

/// Compares the computed styles themselves. They hold the custom properties,
/// which the dumps leave out.
fn compare_styles(document: &Document, fresh: &Document) -> Result<(), String> {
    let dom = document.dom();
    for node in dom.descendants(dom.root()) {
        if document.style(node) != fresh.style(node) {
            return Err(format!("the style of {node:?} differs (custom properties)"));
        }
        for pseudo in PseudoElement::ALL {
            if document.pseudo_style(node, pseudo) != fresh.pseudo_style(node, pseudo) {
                return Err(format!("the style of {node:?}{} differs", pseudo.as_str()));
            }
        }
    }
    Ok(())
}

/// Compares what is found under a grid of points, and under two more on the
/// scrollbars of some viewports.
fn compare_hits(document: &Document, fresh: &Document) -> Result<(), String> {
    // The grid, in CSS px, covers where the random documents have boxes.
    let grid =
        (0..7).flat_map(|x| (0..6).map(move |y| (2.0 + x as f32 * 23.0, 1.5 + y as f32 * 13.0)));
    for (x, y) in grid.chain([(2.0, 290.0), (120.0, 30.0)]) {
        let found = document.elements_at(x, y);
        if found != fresh.elements_at(x, y) || found != fresh.whole_elements_at(x, y) {
            return Err(format!("the elements at {x} {y} differ"));
        }
        if document.hit_test(x, y) != fresh.hit_test(x, y) {
            return Err(format!("the element hit at {x} {y} differs"));
        }
        if document.cursor_at(x, y) != fresh.cursor_at(x, y) {
            return Err(format!("the cursor at {x} {y} differs"));
        }
    }
    Ok(())
}

/// Lets the loading images of the `<img>` elements fail.
///
/// Until its new image is there, an `<img>` keeps the old one, which a new
/// document does not know. So documents are only compared after this.
pub(super) fn settle(document: &mut Document) {
    let dom = document.dom();
    let named: HashSet<String> = dom
        .descendants(dom.root())
        .filter_map(|node| dom.attribute(node, "src"))
        .map(|source| source.trim().to_owned())
        .collect();
    let loading: Vec<ImageId> = document
        .images()
        .filter(|image| image.state == ImageState::Loading)
        .filter(|image| named.contains(&*image.source.url))
        .map(|image| image.id)
        .collect();
    for id in loading {
        document.set_image(id, ImageState::Failed);
    }
}

/// Updates `document` and checks its display list.
///
/// The list must have the content and the text digest of one that is built
/// whole from the same boxes. Its revision must have moved exactly if the
/// content changed. Its change, applied to the earlier items, must give the new
/// ones.
pub(super) fn checked_update(document: &mut Document, fonts: &mut TestFonts) -> Result<(), String> {
    let before = document.display_list().clone();
    document.update(&mut fonts.env());
    let list = document.display_list();
    check_content(list, &document.whole_display_list())?;
    if (list.revision != before.revision) == list.same_content(&before) {
        return Err(format!(
            "the revision went from {} to {} with the content {}",
            before.revision,
            list.revision,
            if list.same_content(&before) {
                "the same"
            } else {
                "changed"
            }
        ));
    }
    match &list.change {
        Some(change) if change.from == before.revision => check_change(&before, list, change),
        _ => Ok(()),
    }
}

/// Checks that `list` has the content of `whole`.
fn check_content(list: &DisplayList, whole: &DisplayList) -> Result<(), String> {
    if list.same_content(whole) && list.text == whole.text {
        return Ok(());
    }
    let item = list
        .items
        .iter()
        .zip(&whole.items)
        .position(|(a, b)| a != b);
    Err(format!(
        "the display list differs from a whole build at item {item:?} of {} and {}, text {} and {}",
        list.items.len(),
        whole.items.len(),
        list.text,
        whole.text
    ))
}

/// Checks that `change` is what turns `before` into `list`.
fn check_change(
    before: &DisplayList,
    list: &DisplayList,
    change: &ListChange,
) -> Result<(), String> {
    let transforms = change.transforms || list.transforms == before.transforms;
    let opacities = change.opacities || list.opacities == before.opacities;
    if (list.clips.as_slice(), list.size) != (before.clips.as_slice(), before.size)
        || list.transforms.len() != before.transforms.len()
        || list.opacities.len() != before.opacities.len()
        || !transforms
        || !opacities
    {
        return Err(String::from(
            "a change came with other clips, transforms, opacities or size",
        ));
    }
    if spliced(before, list, change)? != list.items {
        return Err(format!(
            "the splices {:?} do not give the new items",
            change.splices
        ));
    }
    let texts_painted = change.texts.iter().all(|key| {
        list.items
            .iter()
            .any(|item| matches!(item, Item::Text { inline, .. } if inline == key))
    });
    if !texts_painted
        || (change.splices.is_empty() && change.texts.is_empty() && list.text != before.text)
    {
        return Err(format!(
            "the changed texts {:?} are not those painted",
            change.texts
        ));
    }
    Ok(())
}

/// The items of `before` with the splices of `change` applied.
fn spliced(
    before: &DisplayList,
    list: &DisplayList,
    change: &ListChange,
) -> Result<Vec<Item>, String> {
    let mut items = Vec::new();
    let mut at = 0;
    for splice in &change.splices {
        if splice.old.start < at || splice.old.end > before.items.len() {
            return Err(format!(
                "the splices {:?} overlap or go past the end",
                change.splices
            ));
        }
        items.extend_from_slice(&before.items[at..splice.old.start]);
        if splice.new.start != items.len() || splice.new.end > list.items.len() {
            return Err(format!(
                "the splices {:?} name other new items",
                change.splices
            ));
        }
        items.extend_from_slice(&list.items[splice.new.clone()]);
        at = splice.old.end;
    }
    items.extend_from_slice(&before.items[at..]);
    Ok(items)
}

/// Checks at `points` that the kept hit grid finds the same elements as a walk
/// over the whole document.
pub(super) fn check_grid(
    document: &Document,
    points: impl IntoIterator<Item = (f32, f32)>,
) -> Result<(), String> {
    for (x, y) in points {
        if document.elements_at(x, y) != document.whole_elements_at(x, y) {
            return Err(format!("the elements at {x} {y} differ uncached"));
        }
    }
    Ok(())
}
