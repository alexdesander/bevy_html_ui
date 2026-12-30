use crate::{
    ElementState, Location,
    css::selector::{
        AttributeOperator, Component, Nth, PseudoElement, SelectorFeatures, SelectorList,
        Specificity,
    },
    limits::{MAX_CSS_BYTES, MAX_CSS_NESTING, MAX_SELECTOR_COMBINATORS},
};

fn parse(input: &str) -> SelectorList {
    SelectorList::parse(input).unwrap_or_else(|error| panic!("{input}: {error}"))
}

fn specificity(input: &str) -> (u32, u32, u32) {
    let list = parse(input);
    let specificity = list.selectors()[0].specificity();
    (
        specificity.ids(),
        specificity.classes(),
        specificity.types(),
    )
}

#[test]
fn every_selector_form_has_the_specificity_the_standard_gives() {
    let cases = [
        ("*", (0, 0, 0)),
        ("div", (0, 0, 1)),
        ("DIV", (0, 0, 1)),
        (".a", (0, 1, 0)),
        ("#a", (1, 0, 0)),
        ("[a]", (0, 1, 0)),
        ("[a=b]", (0, 1, 0)),
        ("[a~=b]", (0, 1, 0)),
        ("[a|=b]", (0, 1, 0)),
        ("[a^=b]", (0, 1, 0)),
        ("[a$=b]", (0, 1, 0)),
        ("[a*=\"b\" i]", (0, 1, 0)),
        ("*.a", (0, 1, 0)),
        ("ul li", (0, 0, 2)),
        ("ul > li + li ~ p", (0, 0, 4)),
        ("div#x.a.b[c]", (1, 3, 1)),
        (":root", (0, 1, 0)),
        (":first-child", (0, 1, 0)),
        (":last-child", (0, 1, 0)),
        (":only-child", (0, 1, 0)),
        (":nth-child(2n+1)", (0, 1, 0)),
        (":nth-last-child(odd)", (0, 1, 0)),
        (":first-of-type", (0, 1, 0)),
        (":last-of-type", (0, 1, 0)),
        (":only-of-type", (0, 1, 0)),
        ("li:nth-of-type(3)", (0, 1, 1)),
        ("li:nth-last-of-type(2n)", (0, 1, 1)),
        (":empty", (0, 1, 0)),
        (":hover", (0, 1, 0)),
        (":active", (0, 1, 0)),
        (":focus", (0, 1, 0)),
        (":focus-visible", (0, 1, 0)),
        (":focus-within", (0, 1, 0)),
        (":disabled", (0, 1, 0)),
        (":checked", (0, 1, 0)),
        // `:not()` and `:is()` count as their most specific argument.
        (":not(p)", (0, 0, 1)),
        (":not(#a, .b, p)", (1, 0, 0)),
        ("p:not(.a.b)", (0, 2, 1)),
        (":is(p, .a, #b)", (1, 0, 0)),
        (":is(ul li, .a)", (0, 1, 0)),
        ("div :is(p span, #x .y)", (1, 1, 1)),
        // An invalid selector is left out of `:is()` and does not count.
        (":is(p, ::before)", (0, 0, 1)),
        (":is()", (0, 0, 0)),
        // `:where()` never counts.
        (":where(#a, .b)", (0, 0, 0)),
        ("p:where(#a) .c", (0, 1, 1)),
        (":not(:is(#a), :where(#b))", (1, 0, 0)),
    ];
    for (input, expected) in cases {
        assert_eq!(specificity(input), expected, "{input}");
    }
}

#[test]
fn specificity_orders_ids_before_classes_before_types_and_saturates() {
    assert!(Specificity::new(1, 0, 0) > Specificity::new(0, 1023, 1023));
    assert!(Specificity::new(0, 1, 0) > Specificity::new(0, 0, 1023));
    assert_eq!(Specificity::new(5000, 0, 0).ids(), 1023);
    let many = ".a".repeat(2000);
    assert_eq!(specificity(&many), (0, 1023, 0));
}

#[test]
fn a_list_holds_each_selector_with_its_own_specificity() {
    let list = parse(" p , #a.b ,\tul li ");
    let specificities: Vec<u32> = list
        .selectors()
        .iter()
        .map(|selector| selector.specificity().0)
        .collect();
    assert_eq!(
        specificities,
        [
            Specificity::new(0, 0, 1).0,
            Specificity::new(1, 1, 0).0,
            Specificity::new(0, 0, 2).0
        ]
    );
    assert!(
        list.selectors()
            .iter()
            .all(|s| s.pseudo_element().is_none())
    );
}

#[test]
fn features_name_siblings_structure_state_and_attributes() {
    let features = |input: &str| parse(input).selectors()[0].features();
    assert_eq!(features("div.a#b p > q"), SelectorFeatures::empty());
    assert_eq!(features("a + b"), SelectorFeatures::SIBLINGS);
    assert_eq!(features("a ~ b"), SelectorFeatures::SIBLINGS);
    assert_eq!(features("li:nth-child(2)"), SelectorFeatures::STRUCTURAL);
    assert_eq!(
        features(":empty"),
        SelectorFeatures::STRUCTURAL | SelectorFeatures::EMPTY
    );
    assert_eq!(
        features("p:not(:empty)"),
        SelectorFeatures::STRUCTURAL | SelectorFeatures::EMPTY
    );
    assert_eq!(features("a:hover"), SelectorFeatures::STATE);
    assert_eq!(features(":focus-within"), SelectorFeatures::STATE);
    assert_eq!(features("[x]"), SelectorFeatures::ATTRIBUTES);
    assert_eq!(
        features(":not(:is(a + b, [x]):where(:checked))"),
        SelectorFeatures::SIBLINGS | SelectorFeatures::ATTRIBUTES | SelectorFeatures::STATE
    );
    assert_eq!(features(":root"), SelectorFeatures::empty());
}

#[test]
fn invalid_selectors_are_refused_with_the_place_of_the_problem() {
    let cases = [
        ("", "expected a selector", 1),
        ("p,", "expected a selector", 3),
        (",p", "expected a selector", 1),
        ("p >", "expected a selector", 4),
        ("> p", "expected a selector, found `>`", 1),
        ("p > > q", "expected a selector, found `>`", 5),
        ("p..a", "`.` must be followed by a class name", 2),
        ("#1a", "an id selector must be a name", 1),
        (
            "p*",
            "a type selector or `*` must come first in a compound",
            2,
        ),
        (".a p.b div", "", 0),
        ("[]", "an attribute selector must start with a name", 2),
        ("[a=]", "an attribute value must be a name or a string", 4),
        ("[a=1]", "an attribute value must be a name or a string", 4),
        ("[a b]", "expected `=`, `~=`, `|=`, `^=`, `$=` or `*=`", 4),
        (
            "[a=b x]",
            "an attribute selector may end only in `i` or `s`",
            6,
        ),
        (
            "[a=b i i]",
            "an attribute selector may end only in `i` or `s`",
            8,
        ),
        ("p:unknown", "unknown pseudo-class `:unknown`", 2),
        ("p:unknown()", "unknown pseudo-class `:unknown()`", 2),
        (
            ":a123456789012345678901234567890123456789",
            "unknown pseudo-class `:a1234567890123456789012345678901`",
            1,
        ),
        (":nth-child(x)", "expected `An+B`, `odd` or `even`", 1),
        (":nth-child(2n+1 x)", "expected `An+B`, `odd` or `even`", 1),
        (
            ":nth-of-type(1 of p)",
            "expected `An+B`, `odd` or `even`",
            1,
        ),
        (
            ":nth-last-of-type(1 of p)",
            "expected `An+B`, `odd` or `even`",
            1,
        ),
        (
            ":not(p, ::before)",
            "a pseudo-class cannot hold pseudo-elements",
            9,
        ),
        (
            "::before:hover",
            "a pseudo-element must come last in a selector",
            9,
        ),
        (
            "::before b",
            "a pseudo-element must come last in a selector",
            10,
        ),
        ("p::before(x)", "unknown pseudo-element `::before`", 2),
        (":not()", "expected a selector", 6),
        ("p!", "unexpected `!` in a selector", 2),
        ("p)", "unexpected `)` in a selector", 2),
        ("p @x", "expected a selector, found `@x`", 3),
        ("p \"x\"", "expected a selector, found a string", 3),
        ("p{", "unexpected `{` in a selector", 2),
        ("p 1px", "expected a selector, found a number", 3),
        ("p f(", "expected a selector, found `f(`", 3),
        ("p !", "expected a selector, found `!`", 3),
        ("p :", "`:` must be followed by a pseudo-class", 3),
    ];
    for (input, message, column) in cases {
        if message.is_empty() {
            assert!(SelectorList::parse(input).is_ok(), "{input}");
            continue;
        }
        let error = SelectorList::parse(input).unwrap_err();
        assert_eq!(error.message, message, "{input}");
        assert_eq!(error.location, Location { line: 1, column }, "{input}");
    }
}

#[test]
fn valid_selectors_that_the_crate_lacks_are_reported_as_not_supported() {
    let cases = [
        ("::MARKER", "the pseudo-element `::marker` is not supported"),
        (
            "p:first-line",
            "the pseudo-element `::first-line` is not supported",
        ),
        ("::part(x)", "the pseudo-element `::part` is not supported"),
        ("::nope", "unknown pseudo-element `::nope`"),
        (":has(p)", "the pseudo-class `:has()` is not supported"),
        (":lang(en)", "the pseudo-class `:lang()` is not supported"),
        (":link", "the pseudo-class `:link` is not supported"),
        (
            ":nth-child(2 of .a)",
            "`of` in `:nth-child()` is not supported",
        ),
        (
            ":nth-last-child(2 of .a)",
            "`of` in `:nth-child()` is not supported",
        ),
        ("svg|a", "namespaces in selectors are not supported"),
        ("*|a", "namespaces in selectors are not supported"),
        ("|a", "namespaces in selectors are not supported"),
        ("[*|a]", "namespaces in selectors are not supported"),
        ("[svg|a]", "namespaces in selectors are not supported"),
        (
            "[a=b s]",
            "the `s` flag of attribute selectors is not supported",
        ),
        (
            "[a=b S]",
            "the `s` flag of attribute selectors is not supported",
        ),
        (
            "::-webkit-scrollbar-button",
            "the pseudo-element `::-webkit-scrollbar-button` is not supported",
        ),
        (
            "::-webkit-scrollbar-track-piece",
            "the pseudo-element `::-webkit-scrollbar-track-piece` is not supported",
        ),
        (
            "::-webkit-scrollbar:vertical",
            "only `:hover` and `:active` may follow a scrollbar pseudo-element",
        ),
        (
            "::-webkit-scrollbar-thumb:hover p",
            "a pseudo-element must come last in a selector",
        ),
        (
            "p::before:hover",
            "a pseudo-element must come last in a selector",
        ),
    ];
    for (input, message) in cases {
        let error = SelectorList::parse(input).unwrap_err();
        assert_eq!(error.message, message, "{input}");
    }
}

#[test]
fn hover_and_active_after_a_scrollbar_part_are_its_states_and_count_as_classes() {
    for (input, states, classes) in [
        ("::-webkit-scrollbar-thumb", ElementState::empty(), 0),
        ("::-webkit-scrollbar-thumb:hover", ElementState::HOVER, 1),
        ("::-webkit-scrollbar:ACTIVE", ElementState::ACTIVE, 1),
        (
            "div:hover::-webkit-scrollbar-track:hover:active",
            ElementState::HOVER | ElementState::ACTIVE,
            3,
        ),
    ] {
        let list = parse(input);
        let selector = &list.selectors()[0];
        assert_eq!(selector.part_states(), states, "{input}");
        assert_eq!(selector.specificity().classes(), classes, "{input}");
    }
}

#[test]
fn slider_parts_parse_with_their_own_hover_and_active_and_no_other_pseudo_class() {
    for (input, pseudo, states) in [
        (
            "input::-webkit-slider-runnable-track",
            PseudoElement::SliderTrack,
            ElementState::empty(),
        ),
        (
            "::-WEBKIT-SLIDER-THUMB:hover:active",
            PseudoElement::SliderThumb,
            ElementState::HOVER | ElementState::ACTIVE,
        ),
    ] {
        let list = parse(input);
        let selector = &list.selectors()[0];
        assert_eq!(selector.pseudo_element(), Some(pseudo), "{input}");
        assert_eq!(selector.part_states(), states, "{input}");
    }
    let error = SelectorList::parse("::-webkit-slider-thumb:focus").unwrap_err();
    assert_eq!(
        error.message,
        "only `:hover` and `:active` may follow a control pseudo-element"
    );
}

#[test]
fn a_selector_that_ends_in_a_pseudo_element_matches_no_element_and_counts_it_as_a_type() {
    for (input, pseudo, specificity) in [
        ("::before", PseudoElement::Before, (0, 0, 1)),
        ("p.a::AFTER", PseudoElement::After, (0, 1, 2)),
        ("#m p:before", PseudoElement::Before, (1, 0, 2)),
        ("p ::after", PseudoElement::After, (0, 0, 2)),
        ("::-webkit-scrollbar", PseudoElement::Scrollbar, (0, 0, 1)),
        (
            ".a::-WEBKIT-SCROLLBAR-TRACK",
            PseudoElement::ScrollbarTrack,
            (0, 1, 1),
        ),
        (
            "p::-webkit-scrollbar-thumb",
            PseudoElement::ScrollbarThumb,
            (0, 0, 2),
        ),
        (
            "::-webkit-scrollbar-corner",
            PseudoElement::ScrollbarCorner,
            (0, 0, 1),
        ),
    ] {
        let list = parse(input);
        let selector = &list.selectors()[0];
        assert_eq!(selector.pseudo_element(), Some(pseudo), "{input}");
        let (ids, classes, types) = specificity;
        assert_eq!(
            selector.specificity(),
            Specificity::new(ids, classes, types),
            "{input}"
        );
        let source = "<!DOCTYPE html><html><head></head><body id=\"m\"><p class=\"a\"><b></b></p></body></html>";
        let dom = crate::html::parse(source).unwrap().dom;
        let matched = dom.query_selector_all(dom.root(), &list);
        assert!(matched.is_empty(), "{input}");
    }
}

#[test]
fn is_and_where_forgive_invalid_selectors_and_not_does_not() {
    let list = parse(":is(p, :unknown, 1, ::before, .a)");
    let Component::Is(inner) = &list.selectors()[0].components[0] else {
        panic!("{list:?}");
    };
    assert_eq!(inner.selectors().len(), 2);
    assert!(SelectorList::parse(":where(:has(p), )").is_ok());
    assert!(SelectorList::parse(":not(p, :unknown)").is_err());
    assert!(SelectorList::parse(":is(p) :unknown").is_err());
}

#[test]
fn selectors_left_out_of_is_and_where_are_reported_where_they_fail() {
    let (list, warnings) =
        SelectorList::parse_with_warnings("p, :is(a, :unknown),\n:where(::before, b, )").unwrap();
    assert_eq!(list.selectors().len(), 3);
    let reported: Vec<(&str, Location)> = warnings
        .iter()
        .map(|warning| (warning.message.as_str(), warning.location))
        .collect();
    assert_eq!(
        reported,
        [
            (
                "unknown pseudo-class `:unknown`: the selector is left out",
                Location {
                    line: 1,
                    column: 11
                }
            ),
            (
                "a pseudo-class cannot hold pseudo-elements: the selector is left out",
                Location { line: 2, column: 8 }
            ),
            (
                "expected a selector: the selector is left out",
                Location {
                    line: 2,
                    column: 21
                }
            ),
        ]
    );
    // If a selector is left out, those left out inside of it are not reported.
    let (_, warnings) = SelectorList::parse_with_warnings(":is(:is(:unknown) !, a)").unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].message.contains("found `!`"), "{warnings:?}");
    // An empty list leaves nothing out.
    let (_, warnings) = SelectorList::parse_with_warnings(":is(), :where( )").unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    // If the whole list fails, only its error is reported.
    assert!(SelectorList::parse_with_warnings(":is(:x), :y").is_err());
}

#[test]
fn values_of_the_attributes_html_lists_compare_case_insensitively() {
    let insensitive = |input: &str| {
        let list = parse(input);
        let Component::Attribute(attribute) = &list.selectors()[0].components[0] else {
            panic!("{list:?}");
        };
        attribute.case_insensitive
    };
    assert!(insensitive("[type=text]"));
    assert!(insensitive("[TYPE=text]"));
    assert!(insensitive("[lang|=en]"));
    assert!(insensitive("[http-equiv=refresh]"));
    assert!(insensitive("[vlink*=a]"));
    assert!(!insensitive("[title=text]"));
    assert!(!insensitive("[data-type=text]"));
    assert!(insensitive("[title=text i]"));
}

#[test]
fn names_are_case_insensitive_where_html_says_so() {
    let list = parse("DIV.Cls#Id[DATA-X=Val]:FIRST-CHILD:NTH-CHILD(EVEN)");
    let components = &list.selectors()[0].components;
    assert_eq!(components[0], Component::Type("div".into()));
    assert_eq!(components[1], Component::Class("Cls".into()));
    assert_eq!(components[2], Component::Id("Id".into()));
    let Component::Attribute(attribute) = &components[3] else {
        panic!("{components:?}");
    };
    assert_eq!(attribute.name, "data-x");
    assert_eq!(
        attribute.test,
        Some((AttributeOperator::Equal, "Val".into()))
    );
    assert_eq!(components[5], Component::NthChild(Nth { a: 2, b: 0 }));
}

#[test]
fn combinators_and_nesting_are_limited() {
    let fits = vec!["a"; MAX_SELECTOR_COMBINATORS + 1].join(" ");
    assert!(SelectorList::parse(&fits).is_ok());
    let long = vec!["a"; MAX_SELECTOR_COMBINATORS + 2].join(" > ");
    let error = SelectorList::parse(&long).unwrap_err();
    assert!(error.message.contains("combinators"), "{error}");

    let too_deep = format!("a selector nests deeper than {MAX_CSS_NESTING} levels");
    for function in [":not(", ":is(", ":where(", ":is(:not("] {
        let nested = |depth: usize| {
            let closing = function.matches('(').count() * depth;
            format!("{}p{}", function.repeat(depth), ")".repeat(closing))
        };
        let levels = MAX_CSS_NESTING as usize / function.matches('(').count();
        assert!(SelectorList::parse(&nested(levels)).is_ok(), "{function}");
        for depth in [levels + 1, 100_000] {
            let error = SelectorList::parse(&nested(depth)).unwrap_err();
            assert_eq!(error.message, too_deep, "{function} {depth}");
        }
    }
    let error = SelectorList::parse(&" ".repeat(MAX_CSS_BYTES + 1)).unwrap_err();
    assert!(error.message.contains("bytes"), "{error}");
}
