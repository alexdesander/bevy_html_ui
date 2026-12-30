//! Pans: which container scrolls, and how far.

use super::{super::support::*, LIST, ROW, finger, kinds, list_offset};
use crate::{EventKind, UiCapture};
use bevy::{
    app::App,
    input::touch::TouchPhase::{Ended, Moved, Started},
};

#[test]
fn panning_follows_the_finger_without_momentum_focus_or_click() {
    let mut app = app_with(true, true);
    let doc = spawn(
        &mut app,
        0,
        "body{margin:0} #outer,#inner{width:180px;height:100px;overflow:auto}
         #inner{width:140px;height:80px} button{display:block;width:100px;height:70px}
         p{height:400px;margin:0}",
        "<div id=outer><div id=inner><button id=b>go</button><p></p></div><p></p></div><input id=a autofocus>",
    );
    frame(&mut app);
    let offset = |app: &App, id| {
        instance(app, doc)
            .scroll_offset(element(app, doc, id))
            .unwrap()
            .1
    };
    finger(&mut app, 1, Started, 35., 60.);
    finger(&mut app, 1, Moved, 35., 51.);
    frame(&mut app);
    assert_eq!(offset(&app, "inner"), 9.);
    finger(&mut app, 1, Moved, 35., 21.);
    frame(&mut app);
    assert_eq!(offset(&app, "inner"), 39.);
    assert_eq!(offset(&app, "outer"), 0.);
    finger(&mut app, 1, Ended, 35., 16.);
    frames(&mut app, 5);
    assert_eq!(offset(&app, "inner"), 44.);
    let inner = element(&app, doc, "inner");
    instance_mut(&mut app, doc).scroll_to(inner, 0., 999.);
    frame(&mut app);
    finger(&mut app, 2, Started, 35., 60.);
    finger(&mut app, 2, Ended, 35., 35.);
    frame(&mut app);
    assert_eq!(offset(&app, "outer"), 25.);
    assert_eq!(focused(&app, doc), Some(element(&app, doc, "a")));
    assert!(kinds(&mut app).is_empty());
}

#[test]
fn a_horizontal_drag_scrolls_the_outer_row_past_a_vertical_scroller() {
    let mut app = app(true);
    let doc = spawn(
        &mut app,
        0,
        "body{margin:0} #row{width:160px;height:120px;overflow:auto}
         #column{width:320px;height:90px;overflow:auto} #content{height:250px}",
        "<div id=row><div id=column><div id=content></div></div></div>",
    );
    finger(&mut app, 18, Started, 100., 50.);
    finger(&mut app, 18, Moved, 50., 45.);
    finger(&mut app, 18, Ended, 40., 42.);
    frame(&mut app);
    let instance = instance(&app, doc);
    assert_eq!(
        instance.scroll_offset(element(&app, doc, "row")),
        Some((60., 0.))
    );
    assert_eq!(
        instance.scroll_offset(element(&app, doc, "column")),
        Some((0., 0.))
    );
    assert!(kinds(&mut app).is_empty());
}

#[test]
fn a_pan_stays_with_its_container_when_the_finger_drifts_across() {
    let mut app = app(true);
    let doc = spawn(
        &mut app,
        0,
        "body{margin:0} #row{width:160px;height:120px;overflow:auto}
         #column{width:320px;height:90px;overflow:auto} #content{height:250px}",
        "<div id=row><div id=column><div id=content></div></div></div>",
    );
    finger(&mut app, 1, Started, 100., 60.);
    for (x, y) in [(99., 40.), (94., 39.), (90., 38.)] {
        finger(&mut app, 1, Moved, x, y);
    }
    frame(&mut app);
    let instance = instance(&app, doc);
    let offset = |id| instance.scroll_offset(element(&app, doc, id));
    assert_eq!(offset("column"), Some((0., 22.)));
    assert_eq!(offset("row"), Some((0., 0.)));
}

#[test]
fn a_pan_over_a_text_area_that_the_user_cannot_scroll_moves_the_page() {
    let mut app = app(true);
    let doc = spawn(
        &mut app,
        0,
        "html{overflow:auto} body{margin:0;height:1000px}
         textarea{display:block;margin:0;width:200px;height:60px;overflow:hidden;resize:none}",
        "<textarea id=t>1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12</textarea>",
    );
    finger(&mut app, 1, Started, 50., 50.);
    finger(&mut app, 1, Moved, 50., 20.);
    finger(&mut app, 1, Ended, 50., 20.);
    frame(&mut app);
    let instance = instance(&app, doc);
    let field = element(&app, doc, "t");
    assert!(instance.scroll_range(field).unwrap().1 > 0.);
    assert_eq!(instance.scroll_offset(field), Some((0., 0.)));
    assert_eq!(scrolled(&app, doc), 30.);
}

#[test]
fn a_panel_pans_and_taps_in_its_own_pixels() {
    let mut app = app(true);
    let panel = panel(&mut app, LIST, ROW);
    // The panel shows at half its size.
    aim(&mut app, panel, |position| position * 2.);
    finger(&mut app, 1, Started, 20., 130.);
    frame(&mut app);
    assert!(capture(&app).pointer && !capture(&app).screen_pointer);
    finger(&mut app, 1, Moved, 20., 120.);
    frame(&mut app);
    finger(&mut app, 1, Ended, 20., 115.);
    frame(&mut app);
    assert_eq!(list_offset(&app, panel), 30.);
    assert!(kinds(&mut app).is_empty());
    assert_eq!(key_focus(&app), None);
    // 6 CSS px of drift.
    finger(&mut app, 2, Started, 20., 130.);
    frame(&mut app);
    finger(&mut app, 2, Ended, 20., 127.);
    frame(&mut app);
    assert!(kinds(&mut app).contains(&EventKind::Click));
    assert_eq!(key_focus(&app), Some(panel));
    assert_eq!(list_offset(&app, panel), 30.);
    frame(&mut app);
    assert!(!capture(&app).pointer);
}

#[test]
fn a_pan_whose_container_or_document_goes_away_ends_without_a_click() {
    for hide in [false, true] {
        let mut app = app(true);
        let doc = spawn(&mut app, 0, LIST, ROW);
        finger(&mut app, 1, Started, 40., 250.);
        finger(&mut app, 1, Moved, 40., 220.);
        frame(&mut app);
        assert_eq!(list_offset(&app, doc), 30.);
        if hide {
            document_mut(&mut app, doc).visible = false;
        } else {
            let list = element(&app, doc, "list");
            let mut instance = instance_mut(&mut app, doc);
            instance.dom_mut().remove(list);
        }
        frame(&mut app);
        assert_eq!(capture(&app).pointer, !hide);
        for y in [200., 230.] {
            finger(&mut app, 1, Moved, 40., y);
            frame(&mut app);
        }
        finger(&mut app, 1, Ended, 40., 250.);
        frames(&mut app, 2);
        assert!(kinds(&mut app).is_empty());
        assert_eq!(capture(&app), UiCapture::default());
        assert_eq!(key_focus(&app), None);
    }
}

#[test]
fn a_finger_catches_a_glide_that_heads_for_the_end() {
    let mut app = app_with(true, true);
    let doc = wheeled(&mut app);
    wheel(&mut app, -100.);
    frame(&mut app);
    let caught = scrolled(&app, doc);
    assert!(caught > 0. && caught < 300., "{caught}");
    finger(&mut app, 1, Started, 40., 140.);
    finger(&mut app, 1, Moved, 40., 110.);
    frame(&mut app);
    assert_eq!(scrolled(&app, doc), caught + 30.);
    frames(&mut app, 20);
    assert_eq!(scrolled(&app, doc), caught + 30.);
    finger(&mut app, 1, Ended, 40., 110.);
    frame(&mut app);
    assert_eq!(scrolled(&app, doc), caught + 30.);
}
