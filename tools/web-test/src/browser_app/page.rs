//! The page of the browser: what a user does in it, and what is expected of
//! it afterwards.

use std::io::{PipeReader, PipeWriter};

use serde_json::{Value, json};

use super::keys::{F9, Key, NONE};
use crate::{Result, cdp};

pub type Connection = cdp::Connection<PipeReader, PipeWriter>;

pub struct Page<'a> {
    pub conn: &'a mut Connection,
    pub session: &'a str,
}

impl Page<'_> {
    pub fn send(&mut self, method: &str, params: Value) -> Result<Value> {
        Ok(self.conn.send(method, params, Some(self.session))?)
    }

    /// The value of `expression` in the page. Waits for it if it is a promise.
    pub fn eval(&mut self, expression: &str) -> Result<Value> {
        let reply = self.send(
            "Runtime.evaluate",
            json!({"expression":expression, "awaitPromise":true, "returnByValue":true}),
        )?;
        if !reply["exceptionDetails"].is_null() {
            return Err(format!("{expression}: {reply}").into());
        }
        Ok(reply["result"]["value"].clone())
    }

    /// Waits until `condition` holds, for at most 300 frames.
    ///
    /// In it, `s` is the state that the first game publishes (`observe` in
    /// `app.rs`), and `el` is the focused element.
    pub fn expect(&mut self, condition: &str) -> Result<()> {
        let result = self.eval(&format!(
            r#"(async () => {{
            for(let i=0; i<300; ++i) {{
                const s=window['#game'], el=document.activeElement;
                if(window.failure) return window.failure;
                if (s && ({condition})) return true;
                await new Promise(requestAnimationFrame);
            }}
            return [window['#game'],document.activeElement.outerHTML];
        }})()"#
        ))?;
        if result != true {
            return Err(format!("expected {condition}, got {result}").into());
        }
        Ok(())
    }

    /// Waits until what the user sees at `(x, y)` is `color`.
    pub fn shows(&mut self, x: i32, y: i32, color: [u8; 3]) -> Result<()> {
        let mut seen = Value::Null;
        for _ in 0..100 {
            let shot = self.send(
                "Page.captureScreenshot",
                json!({"clip":{"x":x,"y":y,"width":1,"height":1,"scale":1}}),
            )?;
            seen = self.eval(&format!(
                r#"(async()=>{{
                const image=new Image();
                image.src='data:image/png;base64,'+{};
                await image.decode();
                const g=document.createElement('canvas').getContext('2d');
                g.drawImage(image,0,0);
                return [...g.getImageData(0,0,1,1).data].slice(0,3);
            }})()"#,
                shot["data"]
            ))?;
            if seen == json!(color) {
                return Ok(());
            }
            self.frames()?;
        }
        Err(format!("expected {color:?} at {x},{y}, got {seen}").into())
    }

    /// Waits for two frames.
    pub fn frames(&mut self) -> Result<()> {
        self.eval("new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r(true))))")?;
        Ok(())
    }

    pub fn click(&mut self, x: i32, y: i32) -> Result<()> {
        for kind in ["mouseMoved", "mousePressed", "mouseReleased"] {
            self.send(
                "Input.dispatchMouseEvent",
                json!({"type":kind,"x":x,"y":y,"button":"left","clickCount":1}),
            )?;
        }
        Ok(())
    }

    /// Sends a key event of `kind`, one of the protocol's `keyDown`,
    /// `rawKeyDown` (which types nothing) and `keyUp`.
    pub fn key(&mut self, kind: &str, key: Key, modifiers: u32, text: &str) -> Result<()> {
        self.send(
            "Input.dispatchKeyEvent",
            json!({
                "type":kind,"key":key.key,"code":key.code,"windowsVirtualKeyCode":key.virtual_key,
                "modifiers":modifiers,"text":text
            }),
        )?;
        Ok(())
    }

    /// Presses and releases a key that types nothing.
    pub fn press(&mut self, key: Key, modifiers: u32) -> Result<()> {
        self.key("rawKeyDown", key, modifiers, "")?;
        self.key("keyUp", key, modifiers, "")
    }

    /// Sets the text of an input method's composition, with the caret at its
    /// end.
    pub fn compose(&mut self, text: &str) -> Result<()> {
        let end = text.encode_utf16().count();
        self.send(
            "Input.imeSetComposition",
            json!({"text":text,"selectionStart":end,"selectionEnd":end}),
        )?;
        Ok(())
    }

    /// Inserts text without a key, and in place of a composition.
    pub fn insert(&mut self, text: &str) -> Result<()> {
        self.send("Input.insertText", json!({"text":text}))?;
        Ok(())
    }

    /// Empties the form, which the game does on F9.
    pub fn reset_form(&mut self) -> Result<()> {
        self.press(F9, NONE)?;
        self.expect("s.name==='' && el.value===''")
    }

    pub fn grant_clipboard(&mut self) -> Result<()> {
        self.conn.send(
            "Browser.grantPermissions",
            json!({"permissions":["clipboardReadWrite","clipboardSanitizedWrite"]}),
            None,
        )?;
        Ok(())
    }

    /// Fails unless the clipboard holds `expected`.
    pub fn clip(&mut self, expected: &str) -> Result<()> {
        let clip = self.eval("navigator.clipboard.readText()")?;
        if clip != expected {
            return Err(format!("clipboard: expected {expected}, got {clip}").into());
        }
        Ok(())
    }

    /// Hides the asynchronous clipboard API, as it is on plain HTTP. The
    /// clipboard's events stay.
    pub fn hide_clipboard(&mut self) -> Result<()> {
        self.eval(
            "void Object.defineProperty(navigator,'clipboard',{value:undefined,configurable:true})",
        )?;
        Ok(())
    }

    /// Undoes [`hide_clipboard`](Self::hide_clipboard).
    pub fn show_clipboard(&mut self) -> Result<()> {
        self.eval("delete navigator.clipboard")?;
        Ok(())
    }
}
