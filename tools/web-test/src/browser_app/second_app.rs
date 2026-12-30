//! Two games on one page.

use super::{
    keys::{A, NONE},
    page::Page,
};
use crate::Result;

impl Page<'_> {
    /// Two games share the page, then the second one is removed.
    pub fn second_app(&mut self) -> Result<()> {
        self.start_second_app()?;
        self.one_app_has_focus()?;
        self.remove_the_composing_app()?;
        println!("canvas removal passed");
        Ok(())
    }

    /// Each game has its own wasm instance and winit event loop.
    fn start_second_app(&mut self) -> Result<()> {
        self.eval(
            r#"import('/web_test.js#other').then(async m=>{
            const canvas=document.body.appendChild(document.createElement('canvas'));
            canvas.id='other';
            canvas.style.position='fixed';canvas.style.left='480px';canvas.style.top='0';
            await m.default({module_or_path:'/web_test_bg.wasm'});
            m.app('#other');
        })"#,
        )?;
        self.shows(488, 8, [224, 32, 64])?;
        Ok(())
    }

    /// One game has focus at a time, and a key goes only to it.
    fn one_app_has_focus(&mut self) -> Result<()> {
        self.click(520, 60)?;
        self.expect("el.type==='textarea' && el.previousElementSibling===other")?;
        self.insert("second")?;
        self.expect("window['#other'].name==='second' && s.name!=='second'")?;
        self.expect("window['#other'].focused && !s.focused")?;
        self.key("keyDown", A, NONE, "")?;
        self.expect("window['#other'].down && !s.down")?;
        self.click(30, 60)?;
        self.expect("s.focused && el.previousElementSibling===game && !window['#other'].focused && !window['#other'].down")?;
        self.key("keyUp", A, NONE, "")?;
        let releases = self.eval("window['#other'].releases")?;
        self.click(520, 60)?;
        // Regaining window focus can restore the editor before Bevy handles the click.
        self.expect(&format!("el.previousElementSibling===other && window['#other'].focused && window['#other'].releases>{releases}"))?;
        Ok(())
    }

    /// The canvas of a game goes away during a composition.
    fn remove_the_composing_app(&mut self) -> Result<()> {
        self.compose("ka")?;
        self.expect("window['#other'].composing")?;
        self.eval("other.remove(); game.focus()")?;
        self.click(40, 60)?;
        self.expect("el.type==='textarea' && el.previousElementSibling===game")?;
        self.insert("first")?;
        self.expect(
            "s.name.includes('first') && document.querySelectorAll('textarea').length===1",
        )?;
        Ok(())
    }
}
