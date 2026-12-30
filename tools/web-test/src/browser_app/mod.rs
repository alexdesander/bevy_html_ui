//! Drives a game with a form through Chromium's input, as a user does.
//!
//! The game is `app` in `app.rs`. It publishes its state to the page after
//! each frame, which is what the checks look at.
//!
//! | Module | What it checks |
//! | --- | --- |
//! | `text` | editing in each kind of field: keys, compositions, clipboard, focus |
//! | `fields` | what the page, the game and the clipboard get while a field is edited |
//! | `random_edits` | that random edits have the result they have in Chromium's own fields |
//! | `touch` | which taps open a keyboard, and that drags scroll |
//! | `second_app` | two games on one page |
//!
//! `page` has what a user can do, `keys` the keys, and `form` the document.

mod fields;
mod form;
mod keys;
mod page;
mod random_edits;
mod second_app;
mod text;
mod touch;

pub use form::form;

use page::{Connection, Page};
use serde_json::json;

use crate::Result;

/// Starts the game in the page of `session` and runs the checks that `only`
/// names, or all of them.
pub fn check(conn: &mut Connection, session: &str, only: Option<&str>) -> Result<()> {
    let mut page = Page { conn, session };
    page.start_game()?;
    if only.is_none_or(|s| s == "text") {
        page.grant_clipboard()?;
        page.text()?;
    }
    if only.is_none_or(|s| s == "fields") {
        page.grant_clipboard()?;
        page.fields()?;
    }
    if only.is_none_or(|s| s == "touch") {
        page.touches()?;
    }
    if only.is_none_or(|s| s.starts_with("app-")) {
        page.second_app()?;
    }
    Ok(())
}

impl Page<'_> {
    fn start_game(&mut self) -> Result<()> {
        self.send("Page.bringToFront", json!({}))?;
        self.eval(
            r#"import('/web_test.js').then(m=>{
        window.onerror=(message,_,line,col,error)=>window.failure=String(message)+' '+error?.stack;
        window.onunhandledrejection=e=>window.failure=String(e.reason);
        // A page that keeps a key from the game.
        game.addEventListener('keydown',e=>{if(e.key==='F2')e.stopImmediatePropagation()});
        m.app('#game');
    })"#,
        )?;
        self.expect("s.scroll===0")
            .map_err(|e| format!("startup: {e}"))?;
        self.shows(8, 8, [224, 32, 64])?;
        self.click(20, 20)?;
        self.expect("s.clicks===1")?;
        println!("app and stack passed");
        Ok(())
    }
}
