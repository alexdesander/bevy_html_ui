use crate::shared::{InputStep, Key, KeyName, MouseButton, input_steps};

#[test]
fn every_kind_of_step_parses_and_prints_back_as_written() {
    let lines = [
        "# a comment, then every kind of step",
        "move 10 20.5",
        "down 1 2",
        "down 1 2 right",
        "down 1 2 left 2",
        "up -0 1e1 middle",
        "click 3 4",
        "click 3 4 2",
        "wheel 5 6 0 -120",
        "key Tab",
        "key Shift+Tab",
        "key Space",
        "key PageDown",
        "key ArrowLeft",
        "key #",
        "keydown Shift+a",
        "keyup End",
        "focus #a > .b:not([c])",
        "scroll #a > .b 10.5 -0",
        "remove #a > .b",
        "hide .c",
        "leave",
        "key Ctrl+A",
        "key Shift+Ctrl+ArrowLeft",
        "keydown Alt+Shift++",
        "key Backspace",
        "key Delete",
        "keyup Ctrl+Insert",
        "type  a  b ",
        "select input[name=a b] 1 3",
        "value #t a \"b\"  c",
        "value #t",
        "check .a > input on",
        "check #c off",
        "wait 250",
        "wait 0.5",
        "class #a>.b +big   -small +red",
        "style .c transform translate(1px, 2px)  rotate(3deg)",
        "style .c color",
        "show #a > .b",
        "compose ka",
        "compose a😀b 1 2",
        "compose-cancel",
        "commit か",
    ]
    .map(str::to_owned);
    let steps = input_steps(&lines).unwrap();
    let printed: Vec<String> = steps.iter().map(InputStep::to_string).collect();
    assert_eq!(
        printed,
        [
            "move 10 20.5",
            "down 1 2 left",
            "down 1 2 right",
            "down 1 2 left 2",
            "up 0 10 middle",
            "click 3 4 1",
            "click 3 4 2",
            "wheel 5 6 0 -120",
            "key Tab",
            "key Shift+Tab",
            "key Space",
            "key PageDown",
            "key ArrowLeft",
            "key #",
            "keydown Shift+a",
            "keyup End",
            "focus #a > .b:not([c])",
            "scroll #a > .b 10.5 0",
            "remove #a > .b",
            "hide .c",
            "leave",
            "key Ctrl+A",
            "key Ctrl+Shift+ArrowLeft",
            "keydown Alt+Shift++",
            "key Backspace",
            "key Delete",
            "keyup Ctrl+Insert",
            "type  a  b ",
            "select input[name=a b] 1 3",
            "value #t a \"b\"  c",
            "value #t",
            "check .a > input on",
            "check #c off",
            "wait 250",
            "wait 0.5",
            "class #a>.b +big +red -small",
            "style .c transform translate(1px, 2px)  rotate(3deg)",
            "style .c color",
            "show #a > .b",
            "compose ka",
            "compose a😀b 1 2",
            "compose-cancel",
            "commit か",
        ]
    );
    for (step, line) in steps.iter().zip(&printed) {
        assert_eq!(&InputStep::parse(line).unwrap(), step, "{line}");
    }
    assert_eq!(
        steps[3],
        InputStep::Down {
            x: 1.0,
            y: 2.0,
            button: MouseButton::Left,
            count: 2
        }
    );
    assert_eq!(
        steps[4],
        InputStep::Up {
            x: 0.0,
            y: 10.0,
            button: MouseButton::Middle
        }
    );
    assert_eq!(
        steps[13],
        InputStep::Key(Key {
            ctrl: false,
            alt: false,
            shift: false,
            name: KeyName::Char('#')
        })
    );
    assert_eq!(
        steps[22],
        InputStep::Key(Key {
            ctrl: true,
            alt: false,
            shift: true,
            name: KeyName::ArrowLeft
        })
    );
    assert_eq!(
        steps[23],
        InputStep::KeyDown(Key {
            ctrl: false,
            alt: true,
            shift: true,
            name: KeyName::Char('+')
        })
    );
    assert_eq!(steps[27], InputStep::Type(" a  b ".to_owned()));
    assert_eq!(
        steps[28],
        InputStep::Select {
            selector: "input[name=a b]".to_owned(),
            start: 1,
            end: 3
        }
    );
    assert_eq!(
        steps[29],
        InputStep::Value {
            selector: "#t".to_owned(),
            text: "a \"b\"  c".to_owned()
        }
    );
    assert_eq!(
        steps[30],
        InputStep::Value {
            selector: "#t".to_owned(),
            text: String::new()
        }
    );
    assert_eq!(
        steps[31],
        InputStep::Check {
            selector: ".a > input".to_owned(),
            checked: true
        }
    );
    assert_eq!(steps[27].position(), None);
    assert_eq!(steps[34], InputStep::Wait(0.5));
    assert_eq!(
        steps[35],
        InputStep::Class {
            selector: "#a>.b".to_owned(),
            add: vec!["big".to_owned(), "red".to_owned()],
            remove: vec!["small".to_owned()],
        }
    );
    assert_eq!(
        steps[37],
        InputStep::Style {
            selector: ".c".to_owned(),
            property: "color".to_owned(),
            value: String::new(),
        }
    );
    assert_eq!(steps[0].position(), Some([10.0, 20.5]));
    assert_eq!(steps[9].position(), None);
}

#[test]
fn a_malformed_step_is_refused_with_its_line() {
    for bad in [
        "compose",
        "compose x 2 2",
        "compose ab 2 1",
        "compose-cancel x",
        "commit",
        "move 1",
        "move 1 2 3",
        "move 1 inf",
        "move x 2",
        "down 1 2 both",
        "down 1 2 left 0",
        "down 1 2 2",
        "down 1 2 left 2 3",
        "up 1 2 left 3",
        "click 1 2 0",
        "click 1 2 -1",
        "click 1 2 1.5",
        "wheel 1 2 3",
        "wheel 1 2 3 NaN",
        "key",
        "key Tab Tab",
        "key tab",
        "key Meta+a",
        "key Ctrl+Ctrl+a",
        "key Shift+Shift+Tab",
        "key Ctrl+",
        "key ctrl+a",
        "key Shift+",
        "key é",
        "keydown ab",
        "focus",
        "remove",
        "hide ",
        "leave now",
        "scroll 1 2",
        "scroll #a 1",
        "scroll #a 1 inf",
        "scroll #a x 2",
        "wait",
        "wait -1",
        "wait 1 2",
        "wait inf",
        "wait NaN",
        "class #a",
        "class #a big",
        "class #a +",
        "class #a +big -",
        "class",
        "style #a",
        "style",
        "show",
        "type",
        "type ",
        "type a\tb",
        "select #a 1",
        "select 1 2",
        "select #a 1 -2",
        "select #a 1.5 2",
        "value",
        "value ",
        "value  #a b",
        "check #a",
        "check #a yes",
        "check on",
        "",
    ] {
        let error = input_steps(&[bad.to_owned()]).unwrap_err();
        assert!(
            error.starts_with(&format!("`{bad}` in a .input file is not a step")),
            "{error}"
        );
    }
}
