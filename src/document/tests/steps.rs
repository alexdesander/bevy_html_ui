//! The limit on the steps of one styling pass.

use super::*;

#[test]
fn an_adversarial_sheet_runs_out_of_steps_and_says_so_once() {
    // Each match counts every later sibling, so 3,000 elements take about 4.5
    // million steps for each rule.
    let body = "<b></b>".repeat(3000);
    let rules = ":nth-last-child(2n+1):nth-last-child(3n+1) { padding-left: 1px }\n".repeat(10);
    let css = format!("{rules}b {{ color: rgb(1, 2, 3) }}");
    let (mut document, diagnostics) = styled(&css, &body);
    assert_eq!(exhausted(&diagnostics), 1, "{diagnostics:?}");
    // For the elements after the end of the budget, the last rule is not
    // reached.
    assert_eq!(
        first_and_last(&document, "color"),
        ["rgb(1, 2, 3)", "rgb(0, 0, 0)"]
    );
    // Without a change the pass is not run again.
    let styled = document.work().styled;
    assert!(document.update_styles().is_empty());
    assert_eq!(document.work().styled, styled);
}

/// The value of `property` on the first and on the last child of the
/// body.
fn first_and_last(document: &Document, property: &str) -> [String; 2] {
    let dom = document.dom();
    let body = dom.body().unwrap();
    let property = PropertyId::from_name(property).unwrap();
    [dom.first_child(body), dom.last_child(body)].map(|node| {
        document
            .style(node.unwrap())
            .unwrap()
            .get(&property)
            .to_css()
    })
}

#[test]
fn the_declarations_of_matching_rules_spend_the_steps_too() {
    // 3,000 elements times 12,288 declarations is past the budget.
    let rule = format!("b {{ {} }}\n", "padding-left: 1px;".repeat(4096));
    let (document, diagnostics) = styled(&rule.repeat(3), &"<b></b>".repeat(3000));
    assert_eq!(exhausted(&diagnostics), 1, "{diagnostics:?}");
    assert_eq!(first_and_last(&document, "padding-left"), ["1px", "0px"]);
}

#[test]
fn a_substitution_that_fails_spends_the_steps_it_took() {
    // Each element has its own custom properties, so each one fails anew
    // after producing more than 64 KiB.
    let css = format!(
        ":root {{ --long: {} }} \
         b {{ --own: rgb(1, 2, 3); padding-left: var(--long) var(--long); color: var(--own) }}",
        "x".repeat(60_000)
    );
    let (document, diagnostics) = styled(&css, &"<b></b>".repeat(600));
    assert_eq!(exhausted(&diagnostics), 1, "{diagnostics:?}");
    assert_eq!(
        first_and_last(&document, "color"),
        ["rgb(1, 2, 3)", "rgb(0, 0, 0)"]
    );
}

#[test]
fn declaring_custom_properties_spends_steps_for_what_is_copied_and_read() {
    let css = format!("b {{ --long: {} }}", "x".repeat(30_000));
    let (document, diagnostics) = styled(&css, &"<b></b>".repeat(1200));
    assert_eq!(exhausted(&diagnostics), 1, "{diagnostics:?}");
    let [first, last] = first_and_last(&document, "--long");
    assert_eq!((first.len(), last.len()), (30_000, 0));
}

#[test]
fn copying_a_value_near_the_length_limit_a_thousand_times_spends_the_budget_once() {
    let mut declarations = vec![format!("--long: {}", "x".repeat(60_000))];
    declarations.extend((0..1000).map(|i| format!("--p{i}: var(--long)")));
    in_either_order(&declarations, |document, diagnostics| {
        assert_eq!(exhausted(diagnostics), 1, "{diagnostics:?}");
        let resolved = (0..1000)
            .filter(|i| !value(document, "a", &format!("--p{i}")).is_empty())
            .count();
        // A copy takes 60,000 of the 2^25 steps. The properties after the last
        // full copy have no value.
        assert!((500..=600).contains(&resolved), "{resolved}");
    });
}

#[test]
fn an_honest_document_of_a_thousand_elements_and_rules_stays_within_the_steps() {
    let css: String = (0..1000)
        .map(|rule| {
            let selector = match rule % 4 {
                0 => format!("section .c{} span", rule % 50),
                1 => format!("div.c{} > p:first-child", rule % 50),
                2 => format!("article li:nth-child({}n+1)", rule % 5 + 1),
                _ => format!(":is(p, span).c{}:not(.x)", rule % 50),
            };
            format!(
                "{selector} {{ color: rgb({}, 0, 0); padding: 1px 2px; margin: 1em 0 }}\n",
                rule % 256
            )
        })
        .collect();
    // 46 sections of 22 elements, up to 5 levels deep.
    let body: String = (0..46)
        .map(|section| {
            let c = |offset: usize| (section + offset) % 50;
            format!(
                "<section class=\"c{}\"><div class=\"c{}\"><p class=\"c{}\"><span class=\"c{}\">a</span></p>\
                 <span class=\"c{}\"><span>b</span></span></div><article><ul><li>1</li><li>2</li>\
                 <li class=\"c{}\">3</li><li>4</li><li>5</li><li>6</li></ul></article>\
                 <div><div><p class=\"c{}\"><span>c</span><span>d</span></p></div></div>\
                 <p><span class=\"c{}\">e</span></p><span>f</span></section>",
                c(0),
                c(1),
                c(2),
                c(3),
                c(4),
                c(5),
                c(6),
                c(7)
            )
        })
        .collect();
    let (document, diagnostics) = styled(&css, &body);
    assert!(document.work().styled > 1000, "{}", document.work().styled);
    assert_eq!(exhausted(&diagnostics), 0, "{diagnostics:?}");
}
