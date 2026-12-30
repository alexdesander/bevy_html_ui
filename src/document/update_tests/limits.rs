//! Updates of documents that run out of layout steps, styling steps or
//! generated text.

use super::*;
use crate::layout::tests::LAYOUT_BUDGET;

/// Sets the layout budget of this thread. Dropping it restores the full budget.
struct LayoutBudget;

impl LayoutBudget {
    fn set(budget: u64) -> LayoutBudget {
        LAYOUT_BUDGET.with(|cell| cell.set(Some(budget)));
        LayoutBudget
    }
}

impl Drop for LayoutBudget {
    fn drop(&mut self) {
        LAYOUT_BUDGET.with(|cell| cell.set(None));
    }
}

/// A sheet and a body for layouts that run out of steps: two halves of flex
/// rows with inline-blocks, relative spans and absolute boxes.
fn rows() -> (&'static str, String) {
    let css = "body { margin: 0; font: 10px Ahem } .f { display: flex; gap: 2px } \
               i { display: inline-block; width: 12px } em { position: relative; left: 1px } \
               .abs { position: absolute; left: 2px; top: 3px; width: 5px; height: 5px } \
               .gone { display: none } .wide { width: 300px }";
    let row = "<div class=\"f\"><p>ab <i>cd</i> <em>ef<b class=\"abs\">x</b></em></p>\
               <span>gh</span></div>";
    let body = format!(
        "<div id=\"head\">{}</div><div id=\"tail\">{}</div>",
        row.repeat(10),
        row.repeat(10)
    );
    (css, body)
}

#[test]
fn updates_after_layout_ran_out_of_steps_equal_fresh_builds_with_the_same_budget() {
    let (css, body) = rows();
    let needed = updated(css, &body).0.work().laid_out;
    // Enough for the head alone, not for both halves.
    let _budget = LayoutBudget::set(needed * 3 / 4);
    let (mut document, mut fonts, sheets) = updated(css, &body);
    assert!(document.boxes.out_of_steps);
    compare(&document, &sheets, &mut fonts).unwrap();
    let dom = document.dom();
    let (head, tail) = (
        dom.element_by_id("head").unwrap(),
        dom.element_by_id("tail").unwrap(),
    );
    let first_text = child_at(dom, head, &[0, 0, 0]);
    // No step makes the document larger than one whose layout fits. Boxes that
    // answer from their cache cost nothing, so such an update would fit where a
    // new document runs out.
    type Change<'a> = &'a dyn Fn(&mut Document, &mut TestFonts);
    let steps: [(&str, Change); 8] = [
        ("a text while out of steps", &|document, _| {
            let dom = document.dom_mut();
            dom.set_text(first_text, "abc abc ").unwrap();
        }),
        ("a new viewport while out of steps", &|document, _| {
            document.set_viewport(VIEWPORTS[4]);
        }),
        ("the tail hidden, which fits", &|document, _| {
            document.dom_mut().add_class(tail, "gone").unwrap();
        }),
        ("a text that fits", &|document, _| {
            document.dom_mut().set_text(first_text, "a ").unwrap();
        }),
        ("a wider head, which fits", &|document, _| {
            document.dom_mut().add_class(head, "wide").unwrap();
        }),
        ("the tail shown again in new fonts", &|document, fonts| {
            document.dom_mut().remove_class(tail, "gone").unwrap();
            fonts.generation += 1;
        }),
        ("a narrower head while out of steps", &|document, _| {
            document.dom_mut().remove_class(head, "wide").unwrap();
        }),
        ("the tail removed, which fits", &|document, _| {
            document.dom_mut().remove(tail);
        }),
    ];
    let mut out_of_steps = Vec::new();
    for (name, change) in steps {
        change(&mut document, &mut fonts);
        document.update(&mut fonts.env());
        out_of_steps.push(document.boxes.out_of_steps);
        compare(&document, &sheets, &mut fonts).unwrap_or_else(|error| panic!("{name}: {error}"));
    }
    assert_eq!(
        out_of_steps,
        [true, true, false, false, false, true, true, false]
    );
}

#[test]
fn boxes_a_layout_out_of_steps_no_longer_reaches_keep_nothing_of_an_earlier_layout() {
    // Rows of text, and rows of blocks with an absolute box. After rows are
    // inserted at the start, the layout runs out of steps earlier than before.
    let (text_css, text_body) = rows();
    let block_css = "body { margin: 0 } .r { position: relative; height: 5px } \
                     .abs { position: absolute; left: 2px; top: 1px; width: 3px; height: 3px } \
                     i { display: block; height: 2px }";
    let row = "<div class=\"r\"><b class=\"abs\"></b><i></i></div>";
    let block_body = format!(
        "<div id=\"head\">{}</div><div id=\"tail\">{}</div>",
        row.repeat(10),
        row.repeat(10)
    );
    let (mut differences, mut cases) = (Vec::new(), 0);
    for (css, body) in [(text_css, &text_body), (block_css, &block_body)] {
        let needed = updated(css, body).0.work().laid_out;
        for budget in (needed / 2..needed).step_by(5) {
            for inserted in 1..3 {
                let _budget = LayoutBudget::set(budget);
                let (mut document, mut fonts, sheets) = updated(css, body);
                let dom = document.dom_mut();
                let head = dom.element_by_id("head").unwrap();
                for _ in 0..inserted {
                    let row = dom.create_element("div").unwrap();
                    dom.insert_before(head, row, dom.first_child(head)).unwrap();
                    dom.set_text_content(row, "new").unwrap();
                }
                document.update(&mut fonts.env());
                cases += 1;
                if let Err(error) = compare(&document, &sheets, &mut fonts) {
                    let first = error.lines().next().unwrap_or_default().to_owned();
                    differences.push(format!("budget {budget}, {inserted} rows: {first}"));
                }
            }
        }
    }
    assert!(
        differences.is_empty(),
        "{} of {} cases differ, as\n{}",
        differences.len(),
        cases,
        differences[..differences.len().min(4)].join("\n")
    );
}

#[test]
fn updates_after_styling_ran_out_of_steps_equal_fresh_builds() {
    // Each `b` in `.x` spends 12,288 steps on declarations: 3,000 of them
    // are past the budget.
    let rule = format!(".x > b {{ {} }}\n", "padding-left: 1px;".repeat(4096));
    let css = format!(
        "body {{ margin: 0; font: 10px Ahem }} {} b {{ display: block; height: 1px }} \
         .c1 {{ color: rgb(255, 0, 0) }}",
        rule.repeat(3)
    );
    let body = format!(
        "<div id=\"a\">{}</div><p id=\"t\">text</p>",
        "<b></b>".repeat(3000)
    );
    let (mut document, mut fonts, sheets) = updated(&css, &body);
    let dom = document.dom();
    let (a, t) = (
        dom.element_by_id("a").unwrap(),
        dom.element_by_id("t").unwrap(),
    );
    let exhausted = |diagnostics: &[crate::StyleDiagnostic]| {
        diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.diagnostic.message.contains("steps"))
            .count()
    };
    // Styling the subtree of `a` runs out of steps. So the whole document is
    // styled again, like a new one.
    document.dom_mut().add_class(a, "x").unwrap();
    assert_eq!(exhausted(&document.update(&mut fonts.env())), 1);
    compare(&document, &sheets, &mut fonts).unwrap();
    let last = document.dom().last_child(a).unwrap();
    let padding = PropertyId::from_name("padding-left").unwrap();
    assert_eq!(document.style(last).unwrap().get(&padding).to_css(), "0px");
    // The next change fits. Every element gets the rules that the last pass
    // left out, also `t`, which is outside of `a`.
    document.dom_mut().remove_class(a, "x").unwrap();
    assert_eq!(exhausted(&document.update(&mut fonts.env())), 0);
    compare(&document, &sheets, &mut fonts).unwrap();
    // The change after that styles only what it affects.
    let styled = document.work().styled;
    document.dom_mut().add_class(t, "c1").unwrap();
    document.update(&mut fonts.env());
    assert_eq!(document.work().styled - styled, 1);
    compare(&document, &sheets, &mut fonts).unwrap();
}
