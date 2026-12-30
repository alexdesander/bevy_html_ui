//! Random edits in the fields of the game and in Chromium's own.

use serde_json::Value;

use super::{
    keys::{
        A, BACKSPACE, C, CTRL, DELETE, ENTER, F9, HOME, INSERT, Key, LEFT, NONE, RIGHT, SHIFT, V, X,
    },
    page::Page,
};
use crate::Result;

/// A field of the form, and Chromium's field to compare it with.
struct Field {
    /// What the state of the game calls it.
    name: &'static str,
    y: i32,
    chromium: &'static str,
}

const FIELDS: [Field; 3] = [
    Field {
        name: "name",
        y: 60,
        chromium: "<input>",
    },
    Field {
        name: "note",
        y: 100,
        chromium: "<textarea wrap=off></textarea>",
    },
    Field {
        name: "password",
        y: 140,
        chromium: "<input type=password>",
    },
];

impl Page<'_> {
    /// Random edits leave each kind of field as they leave Chromium's own.
    pub fn random_edits(&mut self) -> Result<()> {
        for (seed, field) in (1..).zip(&FIELDS) {
            self.same_edits_as_chromium(seed, field)?;
        }
        Ok(())
    }

    fn same_edits_as_chromium(&mut self, seed: u32, field: &Field) -> Result<()> {
        let Field { name, y, chromium } = field;
        self.eval("navigator.clipboard.writeText('clip two')")?;
        self.click(20, *y)?;
        self.press(F9, NONE)?;
        self.expect(&format!("s.{name}==='' && el.value===''"))?;
        let ours = self.edits(seed, name, true)?;
        self.expect(&format!("s.{name}===el.value && !s.composing"))?;
        self.eval(&format!(
            r#"navigator.clipboard.writeText('clip two').then(()=>{{
                const frame=document.body.appendChild(document.createElement('iframe'));
                frame.id='reference';
                frame.contentDocument.body.innerHTML='{chromium}';
                frame.contentDocument.body.firstChild.focus();
            }})"#
        ))?;
        let theirs = self.edits(seed, name, false)?;
        self.eval("reference.remove(); game.focus()")?;
        if let Some(at) = (0..ours.len()).find(|&at| ours[at] != theirs[at]) {
            return Err(format!(
                "{name}: Chromium has {:?} after {:?}",
                theirs[at],
                &ours[at.saturating_sub(4)..=at]
            )
            .into());
        }
        Ok(())
    }

    /// Makes 20 random edits in the focused field. Returns what each one did
    /// and the state of the field after it.
    ///
    /// The game (`ours`) shows an edit only after a frame.
    fn edits(&mut self, seed: u32, name: &str, ours: bool) -> Result<Vec<(String, Value)>> {
        let mut random = Random(seed);
        let mut steps = Vec::new();
        for _ in 0..20 {
            let edit = self.edit(&mut random, name)?;
            if ours {
                self.frames()?;
            }
            steps.push((edit, self.field()?));
        }
        Ok(steps)
    }

    /// Makes a random edit in the field `name` and returns what it did.
    fn edit(&mut self, random: &mut Random, name: &str) -> Result<String> {
        let modifiers = random.of([NONE, NONE, SHIFT, CTRL, CTRL | SHIFT]);
        let word = random.of([NONE, NONE, CTRL, SHIFT]);
        Ok(match random.below(16) {
            0..=4 => {
                let text = random.of(["a", "b", " ", "7"]);
                let key = Key {
                    key: text,
                    code: "",
                    virtual_key: text.as_bytes()[0].to_ascii_uppercase().into(),
                };
                self.key("keyDown", key, NONE, text)?;
                self.key("keyUp", key, NONE, "")?;
                format!("type {text}")
            }
            // Chromium's own caret ends one unit too far after an emoji in a
            // password.
            5 if name != "password" => {
                self.insert("🙂é")?;
                "insert".into()
            }
            6 | 7 => {
                self.press(LEFT, modifiers)?;
                format!("left {modifiers}")
            }
            8 => {
                self.press(RIGHT, modifiers)?;
                format!("right {modifiers}")
            }
            9 => {
                self.press(BACKSPACE, word)?;
                format!("backspace {word}")
            }
            10 => {
                self.press(DELETE, word)?;
                format!("delete {word}")
            }
            // The fields wrap their lines at different places.
            11 if name != "note" => {
                self.press(HOME, modifiers & SHIFT)?;
                format!("home {modifiers}")
            }
            12 => {
                let key = random.of([C, X, A]);
                self.press(key, CTRL)?;
                format!("control {}", key.key)
            }
            13 => {
                if modifiers == SHIFT {
                    self.press(INSERT, SHIFT)?;
                } else {
                    self.press(V, CTRL)?;
                }
                format!("paste {modifiers}")
            }
            14 if name == "note" => {
                self.key("keyDown", ENTER, NONE, "\r")?;
                self.key("keyUp", ENTER, NONE, "")?;
                "enter".into()
            }
            _ => {
                self.compose("n")?;
                self.compose("ni")?;
                self.insert("nin")?;
                "compose".into()
            }
        })
    }

    /// The value and the selection of the focused text field, also of one in a
    /// frame.
    fn field(&mut self) -> Result<Value> {
        self.eval(
            r#"(()=>{
            let el=document.activeElement;
            if(el.contentDocument) el=el.contentDocument.activeElement;
            return [el.value,el.selectionStart,el.selectionEnd];
        })()"#,
        )
    }
}

/// A linear congruential generator. Only its high bits are random enough.
struct Random(u32);

impl Random {
    fn below(&mut self, count: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 16) % count
    }

    fn of<T: Copy, const N: usize>(&mut self, choices: [T; N]) -> T {
        choices[self.below(N as u32) as usize]
    }
}
