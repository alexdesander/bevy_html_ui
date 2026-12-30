//! Taps and drags. A tap on a field must focus the page's editor while the
//! finger lifts, because only then does a phone open its keyboard.
//!
//! The checks look at `atLift`, the element that had focus when the last
//! finger lifted.

use serde_json::{Value, json};

use super::page::Page;
use crate::Result;

impl Page<'_> {
    /// The checks build on each other: each one starts with the text, focus
    /// and scrolling that the last one left.
    pub fn touches(&mut self) -> Result<()> {
        self.send(
            "Emulation.setTouchEmulationEnabled",
            json!({"enabled":true}),
        )?;
        self.eval(
            "document.addEventListener('touchend',()=>window.atLift=document.activeElement)",
        )?;
        self.touches_without_a_field()?;
        self.taps_on_fields()?;
        self.scroll_during_a_composition()?;
        self.labels_and_disabled_fields()?;
        self.drift_during_a_tap()?;
        self.taps_within_a_frame()?;
        self.second_finger()?;
        println!("touch passed");
        Ok(())
    }

    /// A tap on something else than a field, a covered or clipped field, a
    /// drag and a cancelled touch open no keyboard.
    fn touches_without_a_field(&mut self) -> Result<()> {
        self.tap(50, 20)?;
        self.expect("s.clicks===2 && el===game")?;
        for y in [220, 265] {
            self.tap(30, y)?;
            self.expect("el===game && atLift===game")?;
        }
        self.drag((250, 20), (160, 100))?;
        self.expect("el===game && atLift===game")?;
        self.touch("touchStart", Some((250, 20)))?;
        self.touch("touchCancel", None)?;
        self.expect("el===game")
    }

    fn taps_on_fields(&mut self) -> Result<()> {
        self.tap(250, 20)?;
        self.expect("el.type==='textarea' && el.inputMode==='tel' && atLift===el")?;
        self.tap(30, 60)?;
        self.expect("el.inputMode==='email' && atLift===el")
    }

    /// Neither a tap in the composing field nor a drag that scrolls ends the
    /// composition.
    fn scroll_during_a_composition(&mut self) -> Result<()> {
        self.compose("ka")?;
        self.expect("s.composing")?;
        self.tap(20, 60)?;
        self.expect("s.composing && el===atLift && el.type==='textarea'")?;
        self.drag((250, 175), (250, 70))?;
        self.expect("s.scroll>80 && s.composing && el===atLift && el.inputMode==='email'")?;
        self.insert("か")?;
        self.expect("!s.composing && s.name.includes('か') && s.clicks===2")
    }

    /// A label stands for its field. A disabled field takes no focus, also
    /// not from its label.
    fn labels_and_disabled_fields(&mut self) -> Result<()> {
        self.tap(290, 225)?;
        self.expect("el.inputMode==='url' && atLift===el")?;
        self.compose("abcdefg")?;
        self.insert("abcdefg")?;
        self.expect("el.value==='abcde' && el.selectionStart===5")?;
        for y in [320, 350] {
            self.tap(290, y)?;
            self.expect("el===game && atLift===game")?;
        }
        Ok(())
    }

    /// A finger that moves a few pixels still taps.
    fn drift_during_a_tap(&mut self) -> Result<()> {
        self.drag((250, 150), (250, 390))?;
        self.expect("s.scroll===0 && el===game")?;
        self.drag((250, 20), (254, 24))?;
        self.expect("el.inputMode==='tel' && atLift===el")
    }

    /// A tap can be shorter than a frame. The text after it goes to the new
    /// field.
    fn taps_within_a_frame(&mut self) -> Result<()> {
        for (x, y, mode) in [(30, 60, "email"), (290, 260, "url"), (30, 60, "email")] {
            self.send_touch("touchStart", json!([{"x":x,"y":y,"id":1}]))?;
            self.send_touch("touchEnd", json!([]))?;
            self.expect(&format!("el.inputMode==='{mode}'"))?;
        }
        self.insert("quick")?;
        self.expect("s.name.includes('quick')")
    }

    /// The first finger is the pointer. Another one is left to the game.
    fn second_finger(&mut self) -> Result<()> {
        self.tap(440, 300)?;
        self.expect("el===game")?;
        let first = json!({"x":440,"y":300,"id":1});
        let second = json!({"x":30,"y":60,"id":2});
        for (kind, fingers) in [
            ("touchStart", json!([first])),
            ("touchStart", json!([first, second])),
            ("touchEnd", json!([first])),
        ] {
            self.send_touch(kind, fingers)?;
            self.frames()?;
        }
        self.expect("el===game && atLift===game")?;
        self.touch("touchEnd", None)?;
        self.tap(30, 60)?;
        self.expect("el.inputMode==='email' && atLift===el")
    }

    fn tap(&mut self, x: i32, y: i32) -> Result<()> {
        self.eval("window.atLift=null")?;
        self.touch("touchStart", Some((x, y)))?;
        self.touch("touchEnd", None)
    }

    fn drag(&mut self, from: (i32, i32), to: (i32, i32)) -> Result<()> {
        self.touch("touchStart", Some(from))?;
        self.touch("touchMove", Some(to))?;
        self.touch("touchEnd", None)
    }

    /// Sends a touch event with one finger at `point`, or none, and waits two
    /// frames.
    fn touch(&mut self, kind: &str, point: Option<(i32, i32)>) -> Result<()> {
        let fingers: Vec<_> = point
            .into_iter()
            .map(|(x, y)| json!({"x":x,"y":y,"id":1}))
            .collect();
        self.send_touch(kind, fingers.into())?;
        self.frames()
    }

    /// Sends a touch event of `kind`, with the fingers that are down after it.
    fn send_touch(&mut self, kind: &str, fingers: Value) -> Result<()> {
        self.send(
            "Input.dispatchTouchEvent",
            json!({"type":kind,"touchPoints":fingers}),
        )?;
        Ok(())
    }
}
