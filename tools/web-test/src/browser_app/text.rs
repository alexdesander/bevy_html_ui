//! Editing in each kind of field: keys, compositions, the clipboard and focus.

use serde_json::json;

use super::{
    keys::{
        A, BACKSPACE, C, CTRL, DELETE, END, ENTER, F2, INSERT, LEFT, NONE, RIGHT, SHIFT, TAB, V, X,
        Z,
    },
    page::Page,
};
use crate::Result;

impl Page<'_> {
    /// Editing in each kind of field. The checks build on each other: each
    /// one starts with the text and the focus that the last one left.
    pub fn text(&mut self) -> Result<()> {
        self.type_and_delete()?;
        self.compose_with_caret()?;
        self.copy_cut_and_paste()?;
        self.other_kinds_of_field()?;
        self.focus_leaves_and_returns()?;
        self.edits_as_a_textarea()?;
        self.press_during_a_composition()?;
        self.delete_by_the_keyboard()?;
        self.key_kept_from_the_game()?;
        self.replace_by_a_composition()?;
        self.reopen_a_word()?;
        self.caret_moved_by_the_keyboard()?;
        self.focus_and_text_in_one_frame()?;
        self.compose_in_a_password()?;
        self.press_kept_from_the_game()?;
        println!("text passed");
        Ok(())
    }

    /// Typing, moving the caret, deleting and undo.
    fn type_and_delete(&mut self) -> Result<()> {
        self.eval("window.keys=0; game.addEventListener('keydown',()=>window.keys++); void 0")?;
        self.click(30, 60)?;
        self.expect("el.type==='textarea' && el.inputMode==='email' && s.focused && s.losses===0")?;
        self.key("keyDown", A, NONE, "a")?;
        self.expect("s.down && s.presses===1 && keys===1 && s.name==='a' && el.value==='a'")?;
        self.key("keyUp", A, NONE, "")?;
        self.insert("bc")?;
        self.press(LEFT, NONE)?;
        self.insert("z")?;
        self.expect("!s.down && s.name==='abzc'")?;
        self.press(BACKSPACE, NONE)?;
        self.expect("s.name==='abc' && el.selectionStart===2")?;
        self.press(DELETE, NONE)?;
        self.expect("s.name==='ab'")?;
        self.press(Z, CTRL)?;
        self.expect("s.name==='abc'")?;
        Ok(())
    }

    /// A composition has a caret of its own and ends as text.
    fn compose_with_caret(&mut self) -> Result<()> {
        self.press(END, NONE)?;
        self.send(
            "Input.imeSetComposition",
            json!({"text":"にほ","selectionStart":1,"selectionEnd":1}),
        )?;
        self.expect(
            "s.composing && s.name==='abcにほ' && s.selection[0]===4 && s.selection[1]===4",
        )?;
        self.compose("ni")?;
        self.expect("s.composing && s.name==='abcni'")?;
        self.insert("你")?;
        self.expect("!s.composing && s.name==='abc你' && el.value===s.name")?;
        Ok(())
    }

    /// The clipboard, by both sets of shortcuts.
    fn copy_cut_and_paste(&mut self) -> Result<()> {
        self.press(LEFT, SHIFT)?;
        self.expect("el.selectionStart===3 && el.selectionEnd===4")?;
        self.press(C, CTRL)?;
        self.clip("你")?;
        self.press(A, CTRL)?;
        self.expect("el.selectionStart===0 && el.selectionEnd===4")?;
        self.hide_clipboard()?;
        self.press(X, CTRL)?;
        self.expect("s.name===''")?;
        self.press(V, CTRL)?;
        self.expect("s.name==='abc你'")?;
        self.show_clipboard()?;
        self.press(A, CTRL)?;
        self.expect("el.selectionStart===0 && el.selectionEnd===4")?;
        self.eval("navigator.clipboard.writeText('sentinel')")?;
        self.press(INSERT, CTRL)?;
        self.clip("abc你")?;
        self.press(DELETE, SHIFT)?;
        self.expect("s.name===''")?;
        self.press(INSERT, SHIFT)?;
        self.expect("s.name==='abc你'")?;
        Ok(())
    }

    /// A textarea takes several lines, and a password gives nothing to the
    /// clipboard.
    fn other_kinds_of_field(&mut self) -> Result<()> {
        self.press(TAB, NONE)?;
        self.expect("el.type==='textarea' && el.inputMode==='text' && el.value===''")?;
        self.insert("one")?;
        self.press(ENTER, NONE)?;
        self.insert("two")?;
        self.expect("s.note==='one\\ntwo'")?;
        self.click(20, 140)?;
        self.expect("el.type==='password' && el.inputMode==='numeric' && el.autocomplete==='off' && !el.spellcheck && ['none','off'].includes(el.autocapitalize)")?;
        self.insert("secret")?;
        self.expect("s.password==='secret' && !s.composing")?;
        self.press(A, CTRL)?;
        self.expect("el.selectionEnd===6 && el.selectionStart===0")?;
        self.press(X, CTRL)?;
        self.frames()?;
        self.expect("s.password==='secret'")?;
        Ok(())
    }

    /// The game loses focus only to another element of the page. The caret
    /// blinks when focus is back.
    fn focus_leaves_and_returns(&mut self) -> Result<()> {
        self.click(20, 180)?;
        self.expect("el===game && s.losses===0 && s.focused")?;
        self.click(20, 60)?;
        self.expect("el.type==='textarea' && s.losses===0")?;
        self.eval("document.body.appendChild(document.createElement('input')).focus()")?;
        self.expect("!s.focused && s.losses===1")?;
        self.eval("game.focus()")?;
        self.expect("s.focused && s.losses===1 && el.type==='textarea'")?;
        self.eval("window.beforeBlink=window['#game'].blinks")?;
        self.expect("s.blinks>beforeBlink")?;
        Ok(())
    }

    /// A sequence of edits leaves the same text and selection as in a
    /// `textarea` of the page.
    fn edits_as_a_textarea(&mut self) -> Result<()> {
        self.edit_sequence()?;
        self.eval("window.reference=document.body.appendChild(document.createElement('textarea')); reference.focus()")?;
        self.edit_sequence()?;
        self.expect("s.name===reference.value && !s.focused")?;
        self.eval("game.focus()")?;
        self.expect("el.inputMode==='email' && s.focused && el.selectionStart===reference.selectionStart && el.selectionEnd===reference.selectionEnd")?;
        Ok(())
    }

    /// A press in the composing field keeps the composition, and one in
    /// another field ends it.
    fn press_during_a_composition(&mut self) -> Result<()> {
        self.compose("ka")?;
        self.expect("s.composing")?;
        self.click(30, 60)?;
        self.frames()?;
        self.expect("s.composing && el.inputMode==='email'")?;
        self.click(30, 100)?;
        self.expect("el.inputMode==='text' && !s.composing && el.value===s.note")?;
        self.insert("hello")?;
        self.expect("s.note.includes('hello')")?;
        Ok(())
    }

    /// A keyboard on the screen deletes a selection that it made itself.
    fn delete_by_the_keyboard(&mut self) -> Result<()> {
        self.eval("document.activeElement.setSelectionRange(0,2);document.activeElement.dispatchEvent(new InputEvent('beforeinput',{inputType:'deleteContentBackward',bubbles:true,cancelable:true}))")?;
        self.expect("s.selection[0]===0 && s.selection[1]===0 && s.note===el.value")?;
        Ok(())
    }

    /// A key that the page keeps from the game does not disturb the next one.
    fn key_kept_from_the_game(&mut self) -> Result<()> {
        self.click(30, 60)?;
        self.expect("el.inputMode==='email'")?;
        self.press(A, CTRL)?;
        self.insert("hello")?;
        self.expect("s.name==='hello' && el.value===s.name")?;
        self.press(F2, NONE)?;
        self.key("keyDown", X, NONE, "x")?;
        self.expect("s.name==='hellox' && el.value===s.name")?;
        self.key("keyUp", X, NONE, "")?;
        Ok(())
    }

    /// A composition can replace a part of the text.
    fn replace_by_a_composition(&mut self) -> Result<()> {
        self.send(
            "Input.imeSetComposition",
            json!({"text":"J","selectionStart":1,"selectionEnd":1,"replacementStart":0,"replacementEnd":1}),
        )?;
        self.expect("s.composing && s.name==='Jellox'")?;
        self.insert("J")?;
        self.expect("!s.composing && s.name==='Jellox' && s.selection[0]===1")?;
        Ok(())
    }

    /// An Android keyboard reopens the word at the caret, then edits and
    /// empties it.
    fn reopen_a_word(&mut self) -> Result<()> {
        self.press(END, NONE)?;
        self.expect("el.selectionStart===6")?;
        self.eval(
            r#"window.reopen=text=>{
            const el=document.activeElement;
            el.dispatchEvent(new CompositionEvent('compositionstart',{data:''}));
            el.dispatchEvent(new CompositionEvent('compositionupdate',{data:text}));
        };
        window.recompose=(start,end,data)=>{
            const el=document.activeElement;
            el.setSelectionRange(start,end);
            el.dispatchEvent(new CompositionEvent('compositionupdate',{data}));
            el.dispatchEvent(new InputEvent('beforeinput',{inputType:'insertCompositionText',data,isComposing:true}));
            el.setRangeText(data,start,end,'end');
        };
        window.finish=data=>document.activeElement.dispatchEvent(new CompositionEvent('compositionend',{data}));
        reopen('Jellox')"#,
        )?;
        self.frames()?;
        self.expect("s.name==='Jellox' && !s.composing")?;
        self.eval("recompose(0,6,'Jelloxy')")?;
        self.expect("s.composing && s.name==='Jelloxy' && s.selection[0]===7")?;
        self.eval("recompose(0,7,'Jell'); finish('Jell')")?;
        self.expect("!s.composing && s.name==='Jell' && el.value===s.name")?;
        self.eval("reopen('Jell'); recompose(0,4,''); finish('')")?;
        self.expect("!s.composing && s.name==='' && el.value===''")?;
        Ok(())
    }

    /// A keyboard on the screen moves the caret, also right before a frame.
    fn caret_moved_by_the_keyboard(&mut self) -> Result<()> {
        self.insert("abc")?;
        self.expect("el.value==='abc'")?;
        for at in [1, 0, 2] {
            self.eval(&format!("new Promise(r=>requestAnimationFrame(()=>{{document.activeElement.setSelectionRange({at},{at});r()}}))"))?;
            self.expect(&format!("s.selection[0]==={at} && s.selection[1]==={at}"))?;
        }
        Ok(())
    }

    /// Focus moves, and text comes in the same frame. It goes to the new
    /// field.
    fn focus_and_text_in_one_frame(&mut self) -> Result<()> {
        self.eval(
            r#"document.activeElement.dispatchEvent(new KeyboardEvent('keydown',{key:'Tab',code:'Tab',bubbles:true,cancelable:true}));
            document.activeElement.dispatchEvent(new InputEvent('beforeinput',{inputType:'insertText',data:'T',cancelable:true}))"#,
        )?;
        self.expect("el.inputMode==='text' && s.note.includes('T') && s.name==='abc'")?;
        Ok(())
    }

    /// A composition in a password, as for an accent.
    fn compose_in_a_password(&mut self) -> Result<()> {
        self.click(20, 140)?;
        self.expect("el.type==='password'")?;
        self.press(A, CTRL)?;
        self.compose("´")?;
        self.insert("é")?;
        self.expect("s.password==='é' && el.value==='é'")?;
        Ok(())
    }

    /// A press that the page keeps from the game leaves the canvas focusable.
    fn press_kept_from_the_game(&mut self) -> Result<()> {
        self.eval("game.addEventListener('pointerdown',e=>e.stopImmediatePropagation(),{capture:true,once:true})")?;
        self.click(20, 180)?;
        self.expect("game.tabIndex===0 && el.type==='password'")?;
        Ok(())
    }

    /// Selects all and makes pseudo-random edits.
    fn edit_sequence(&mut self) -> Result<()> {
        self.press(A, CTRL)?;
        self.insert("prefix")?;
        let mut seed = 1928_u32;
        for _ in 0..32 {
            // The high bits of a linear congruential generator are the random ones.
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            match seed >> 29 {
                0 => self.press(LEFT, NONE)?,
                1 => self.press(BACKSPACE, NONE)?,
                2 => self.press(RIGHT, NONE)?,
                3 => self.press(LEFT, SHIFT)?,
                4 => self.insert("🙂")?,
                _ => self.insert("x")?,
            }
        }
        self.frames()
    }
}
