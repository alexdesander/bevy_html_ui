//! What the clipboard, the page and the game get while a field is edited.

use serde_json::json;

use super::{
    keys::{
        A, ALT, AT, B, C, CONTROL, CTRL, CYRILLIC_A, CYRILLIC_C, CYRILLIC_V, CYRILLIC_Z, END, F8,
        NONE, SHIFT, UPPER_A, UPPER_Z, V, X, Y, Z,
    },
    page::Page,
};
use crate::Result;

impl Page<'_> {
    /// What the clipboard, the page and the game get while a field is edited.
    /// The checks build on each other.
    pub fn fields(&mut self) -> Result<()> {
        self.clipboard_without_a_selection()?;
        self.clipboard_of_a_password()?;
        self.page_sees_keys()?;
        self.redo_by_both_chords()?;
        self.shortcuts_of_other_layouts()?;
        self.document_hidden_during_a_composition()?;
        self.focus_leaves_with_a_key_held()?;
        self.another_tab()?;
        self.paste_windows_lines()?;
        self.copy_from_a_readonly_field()?;
        self.editor_follows_the_canvas()?;
        self.random_edits()?;
        println!("fields passed");
        Ok(())
    }

    /// Without a selection nothing replaces the clipboard.
    fn clipboard_without_a_selection(&mut self) -> Result<()> {
        self.click(30, 60)?;
        self.expect("el.inputMode==='email'")?;
        self.reset_form()?;
        self.insert("abc")?;
        self.expect("el.value==='abc' && el.selectionStart===3")?;
        self.eval("navigator.clipboard.writeText('kept')")?;
        for key in [C, X] {
            self.press(key, CTRL)?;
            self.frames()?;
            self.clip("kept")?;
        }
        self.expect("s.name==='abc'")?;
        Ok(())
    }

    /// Nothing of a password goes to the clipboard.
    fn clipboard_of_a_password(&mut self) -> Result<()> {
        self.click(20, 140)?;
        self.expect("el.type==='password'")?;
        self.insert("secret")?;
        self.expect("s.password==='secret' && el.value==='secret'")?;
        self.press(A, CTRL)?;
        self.expect("el.selectionStart===0 && el.selectionEnd===6")?;
        for key in [C, X] {
            self.press(key, CTRL)?;
            self.frames()?;
            self.clip("kept")?;
        }
        self.expect("s.password==='secret'")?;
        Ok(())
    }

    /// The page and the game see each key once, as it was pressed.
    fn page_sees_keys(&mut self) -> Result<()> {
        self.click(30, 60)?;
        self.expect("el.inputMode==='email'")?;
        self.reset_form()?;
        self.eval(
            r#"window.seen=[];
            window.note=e=>seen.push([e.type,e.key,e.code,e.keyCode,e.shiftKey,e.ctrlKey,e.altKey,e.repeat,e.target.id].join());
            for(const kind of ['keydown','keyup']) document.addEventListener(kind,note);
            window.before=window['#game'].presses; void 0"#,
        )?;
        self.key("keyDown", UPPER_A, SHIFT, "A")?;
        self.send(
            "Input.dispatchKeyEvent",
            json!({"type":"keyDown","key":"A","code":"KeyA","windowsVirtualKeyCode":65,"modifiers":8,"text":"A","autoRepeat":true}),
        )?;
        self.expect("s.name==='AA' && s.down")?;
        self.key("keyUp", UPPER_A, SHIFT, "")?;
        // AltGr is Control with Alt on Windows, and the text follows it.
        self.key("rawKeyDown", AT, CTRL | ALT, "")?;
        self.insert("@")?;
        self.key("keyUp", AT, CTRL | ALT, "")?;
        self.expect("s.name==='AA@' && el.value===s.name && !s.down && s.presses===before+3")?;
        let seen = self.eval(
            "for(const kind of ['keydown','keyup']) document.removeEventListener(kind,note); seen",
        )?;
        let expected = json!([
            "keydown,A,KeyA,65,true,false,false,false,game",
            "keydown,A,KeyA,65,true,false,false,true,game",
            "keyup,A,KeyA,65,true,false,false,false,game",
            "keydown,@,KeyQ,81,false,true,true,false,game",
            "keyup,@,KeyQ,81,false,true,true,false,game"
        ]);
        if seen != expected {
            return Err(format!("page keys: {seen}").into());
        }
        Ok(())
    }

    /// Ctrl+Y and Ctrl+Shift+Z both redo.
    fn redo_by_both_chords(&mut self) -> Result<()> {
        for (key, modifiers) in [(Y, CTRL), (UPPER_Z, CTRL | SHIFT)] {
            self.press(Z, CTRL)?;
            self.expect("s.name!=='AA@' && el.value===s.name")?;
            self.press(key, modifiers)?;
            self.expect("s.name==='AA@' && el.value===s.name")?;
        }
        Ok(())
    }

    /// Shortcuts of a Cyrillic layout, and with Caps Lock.
    fn shortcuts_of_other_layouts(&mut self) -> Result<()> {
        self.eval("navigator.clipboard.writeText('old')")?;
        self.press(CYRILLIC_A, CTRL)?;
        self.expect("el.selectionStart===0 && el.selectionEnd===3")?;
        self.press(CYRILLIC_C, CTRL)?;
        self.clip("AA@")?;
        self.press(END, NONE)?;
        self.expect("el.selectionStart===3")?;
        self.press(CYRILLIC_V, CTRL)?;
        self.expect("s.name==='AA@AA@'")?;
        self.press(CYRILLIC_Z, CTRL)?;
        self.expect("s.name==='AA@' && el.value===s.name")?;
        self.press(UPPER_A, CTRL)?;
        self.expect("el.selectionStart===0 && el.selectionEnd===3")?;
        self.press(END, NONE)?;
        self.expect("el.selectionStart===3")?;
        Ok(())
    }

    /// The game keeps focus when it hides the document during a composition.
    fn document_hidden_during_a_composition(&mut self) -> Result<()> {
        self.eval("window.lost=window['#game'].losses")?;
        self.compose("ka")?;
        self.expect("s.composing && s.name==='AA@ka'")?;
        self.press(F8, NONE)?;
        self.expect("el===game && s.focused && s.losses===lost")?;
        self.press(F8, NONE)?;
        self.click(30, 60)?;
        self.expect("el.inputMode==='email' && !s.composing && el.value===s.name")?;
        self.press(END, NONE)?;
        self.insert("!")?;
        self.expect("s.name.endsWith('!') && s.losses===lost")?;
        Ok(())
    }

    /// A key that is held while focus leaves the page counts as released, and
    /// the open composition stays as text.
    fn focus_leaves_with_a_key_held(&mut self) -> Result<()> {
        self.reset_form()?;
        self.key("keyDown", A, NONE, "a")?;
        self.expect("s.down && el.value==='a'")?;
        self.compose("ka")?;
        self.expect("s.composing && s.name==='aka'")?;
        self.eval(
            "window.away=document.body.appendChild(document.createElement('input')); away.focus()",
        )?;
        self.expect(
            "!s.focused && !s.down && !s.composing && s.name==='aka' && s.losses===lost+1",
        )?;
        self.insert("elsewhere")?;
        self.eval("game.focus()")?;
        self.expect(
            "s.focused && el.inputMode==='email' && el.value==='aka' && away.value==='elsewhere'",
        )?;
        self.eval("away.remove()")?;
        Ok(())
    }

    /// Another tab comes to the front, with a key held and a composition open.
    fn another_tab(&mut self) -> Result<()> {
        self.key("keyDown", B, NONE, "b")?;
        self.expect("el.value==='akab'")?;
        self.key("keyDown", A, NONE, "")?;
        self.compose("ni")?;
        self.expect("s.composing && s.down")?;
        self.other_tab()?;
        self.expect("s.focused && s.losses===lost+2 && !s.composing && s.name==='akabni' && el.inputMode==='email' && el.value===s.name")?;
        self.key("keyUp", A, NONE, "")?;
        self.insert("c")?;
        self.expect("s.name==='akabnic' && !s.down")?;
        Ok(())
    }

    /// Lines pasted from Windows get plain line feeds.
    fn paste_windows_lines(&mut self) -> Result<()> {
        self.click(30, 100)?;
        self.expect("el.inputMode==='text'")?;
        self.eval("navigator.clipboard.writeText('a\\r\\nb')")?;
        self.press(V, CTRL)?;
        self.expect("s.note==='a\\nb' && el.value===s.note && el.selectionStart===3")?;
        Ok(())
    }

    /// A readonly field takes the selection and the copy on the canvas.
    fn copy_from_a_readonly_field(&mut self) -> Result<()> {
        self.click(20, 180)?;
        self.expect("el===game")?;
        self.key("rawKeyDown", CONTROL, CTRL, "")?;
        self.press(A, CTRL)?;
        self.expect("s.selection[0]===0 && s.selection[1]===5")?;
        self.press(C, CTRL)?;
        self.frames()?;
        self.clip("fixed")?;
        self.hide_clipboard()?;
        self.press(C, CTRL)?;
        self.press(V, CTRL)?;
        self.frames()?;
        self.expect("s.focused")?;
        self.key("keyUp", CONTROL, NONE, "")?;
        self.show_clipboard()?;
        Ok(())
    }

    /// Opens another tab in front of this page and closes it again.
    fn other_tab(&mut self) -> Result<()> {
        let tab = self
            .conn
            .send("Target.createTarget", json!({"url":"about:blank"}), None)?;
        self.conn.send(
            "Target.activateTarget",
            json!({"targetId":tab["targetId"]}),
            None,
        )?;
        self.eval(
            "(async()=>{while(document.hasFocus()) await new Promise(r=>setTimeout(r,10))})()",
        )?;
        self.conn.send(
            "Target.closeTarget",
            json!({"targetId":tab["targetId"]}),
            None,
        )?;
        self.send("Page.bringToFront", json!({}))?;
        Ok(())
    }

    /// The editor follows the caret where the page moved the canvas.
    fn editor_follows_the_canvas(&mut self) -> Result<()> {
        self.eval(
            "game.style.position='absolute'; game.style.left='40px'; game.style.top='30px'; void 0",
        )?;
        self.click(40 + 170, 30 + 60)?;
        self.expect("el.inputMode==='email'")?;
        self.reset_form()?;
        self.eval("window.start=document.activeElement.getBoundingClientRect(); void 0")?;
        // Each letter is 13 1/3 px wide.
        self.insert("xxx")?;
        self.expect(
            r#"(()=>{const a=start,b=el.getBoundingClientRect();
            return a.left>=40 && a.left<50 && Math.abs(b.left-a.left-40)<0.6 && a.top>70 && a.bottom<110 && b.top===a.top})()"#,
        )?;
        self.eval("game.style.position=game.style.left=game.style.top=''; void 0")?;
        Ok(())
    }
}
