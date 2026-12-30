use super::{unsupported::UNSUPPORTED, *};
use crate::{
    Location,
    css::{Declared, Shorthand, parse_declarations, parse_value},
};

/// A longhand's name, accepted values with what `to_css` gives for
/// them, and rejected values.
type Case = (
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static [&'static str],
);

/// The cases of every longhand.
#[rustfmt::skip]
const CASES: &[Case] = &[
    ("display",
        &[("block", "block"), ("inline", "inline"), ("Inline-Block", "inline-block"),
          ("flex", "flex"), ("inline-flex", "inline-flex"), ("none", "none"),
          ("block flow", "block"), ("flow block", "block"), ("inline flow", "inline"),
          ("inline flow-root", "inline-block"), ("flow-root inline", "inline-block"),
          ("block flex", "flex"), ("Flex Block", "flex"), ("inline flex", "inline-flex"),
          ("flex inline", "inline-flex")],
        &["grid", "contents", "blocky", "1px", "\"block\"", "inline grid", "block flow-root",
          "list-item", "inline list-item", "block flow list-item", "block block", "flex grid",
          "block inline", "list-item grid", "block flow list-item none", "block 1px",
          "inline-block flow"]),
    ("box-sizing", &[("content-box", "content-box"), ("border-box", "border-box")],
        &["padding-box", "auto"]),
    ("width",
        &[("auto", "auto"), ("12px", "12px"), ("0", "0px"), ("1.5em", "1.5em"),
          ("2rem", "2rem"), ("50%", "50%"), ("10vw", "10vw"), ("10vh", "10vh"),
          ("5vmin", "5vmin"), ("5vmax", "5vmax"), ("calc(10px + 5px)", "15px"),
          ("calc(50% - 10px)", "calc(50% - 10px)"), ("calc(-5px)", "0px"),
          ("1e999px", "3.40282e+38px"), ("0.1px", "0.1px"), ("1.23456789px", "1.23457px")],
        &["-1px", "-5%", "12", "12pt", "max-content", "min(1px, 2px)", "1px 2px", "none",
          "calc(5)", "calc(1px + 2)"]),
    ("height", &[("auto", "auto"), ("100px", "100px"), ("25%", "25%")], &["-1px", "fit-content"]),
    ("min-width", &[("auto", "auto"), ("10px", "10px"), ("0", "0px")], &["none", "-2px"]),
    ("min-height", &[("auto", "auto"), ("10%", "10%")], &["none", "-10%"]),
    ("max-width", &[("none", "none"), ("10px", "10px"), ("50%", "50%")], &["auto", "-1px", "max-content"]),
    ("max-height", &[("none", "none"), ("1em", "1em")], &["auto", "-1em"]),
    ("margin-top", &[("auto", "auto"), ("-10px", "-10px"), ("5%", "5%"), ("0", "0px")], &["none", "1px 2px"]),
    ("margin-right", &[("auto", "auto"), ("1em", "1em")], &["red"]),
    ("margin-bottom", &[("-1.5rem", "-1.5rem")], &["1"]),
    ("margin-left", &[("calc(1em + 2px)", "calc(1em + 2px)")], &["calc(1em + )"]),
    ("padding-top", &[("10px", "10px"), ("5%", "5%"), ("0", "0px")], &["auto", "-1px"]),
    ("padding-right", &[("1em", "1em")], &["-1em"]),
    ("padding-bottom", &[("2vh", "2vh")], &["auto"]),
    ("padding-left", &[("0", "0px")], &["-5%"]),
    ("border-top-width",
        &[("thin", "1px"), ("medium", "3px"), ("thick", "5px"), ("2px", "2px"), ("0", "0px"),
          ("0.5em", "0.5em")],
        &["10%", "-1px", "thicker", "auto"]),
    ("border-right-width", &[("4px", "4px")], &["50%"]),
    ("border-bottom-width", &[("thick", "5px")], &["-thick"]),
    ("border-left-width", &[("1rem", "1rem")], &["1"]),
    ("border-top-style", &[("none", "none"), ("solid", "solid"), ("SOLID", "solid")],
        &["dotted", "dashed", "hidden", "wavy", "1px"]),
    ("border-right-style", &[("solid", "solid")], &["double"]),
    ("border-bottom-style", &[("none", "none")], &["groove"]),
    ("border-left-style", &[("solid", "solid")], &["inset"]),
    ("border-top-color", &[("red", "rgb(255, 0, 0)"), ("currentcolor", "currentcolor")],
        &["1px", "reddish"]),
    ("border-right-color", &[("#00ff0080", "rgba(0, 255, 0, 0.5)")], &["#ggg"]),
    ("border-bottom-color", &[("transparent", "rgba(0, 0, 0, 0)")], &["none"]),
    ("border-left-color", &[("rgb(1 2 3)", "rgb(1, 2, 3)")], &["rgb(1 2)"]),
    ("border-top-left-radius",
        &[("10px", "10px"), ("10px 20px", "10px 20px"), ("10px 10px", "10px"),
          ("50%", "50%"), ("0", "0px")],
        &["-1px", "1px 2px 3px", "auto"]),
    ("border-top-right-radius", &[("1em 5%", "1em 5%")], &["1px / 2px"]),
    ("border-bottom-right-radius", &[("3px", "3px")], &["-3px"]),
    ("border-bottom-left-radius", &[("calc(10% + 2px)", "calc(10% + 2px)")], &["none"]),
    ("position",
        &[("static", "static"), ("relative", "relative"), ("absolute", "absolute"),
          ("fixed", "fixed")],
        &["sticky", "float"]),
    ("top", &[("auto", "auto"), ("-10px", "-10px"), ("50%", "50%")], &["none"]),
    ("right", &[("0", "0px")], &["1"]),
    ("bottom", &[("1em", "1em")], &["left"]),
    ("left", &[("calc(100% - 1rem)", "calc(100% - 1rem)")], &["calc(100%-1rem)"]),
    ("z-index", &[("auto", "auto"), ("5", "5"), ("-3", "-3"), ("99999999999", "2147483647")],
        &["1.5", "none", "1px"]),
    ("flex-direction",
        &[("row", "row"), ("row-reverse", "row-reverse"), ("column", "column"),
          ("column-reverse", "column-reverse")],
        &["wrap", "reverse"]),
    ("flex-wrap", &[("nowrap", "nowrap"), ("wrap", "wrap"), ("wrap-reverse", "wrap-reverse")],
        &["row"]),
    ("flex-grow", &[("0", "0"), ("1", "1"), ("2.5", "2.5"), ("1e30", "1e+30")],
        &["-1", "1px", "auto"]),
    ("flex-shrink", &[("0", "0"), ("3", "3")], &["-0.5"]),
    ("flex-basis", &[("auto", "auto"), ("10px", "10px"), ("0%", "0%"), ("0", "0px")],
        &["content", "-1px", "none"]),
    ("justify-content",
        &[("normal", "normal"), ("start", "start"), ("end", "end"),
          ("flex-start", "flow-start"), ("flex-end", "flow-end"), ("center", "center"),
          ("flow-start", "flow-start"), ("FLOW-END", "flow-end"),
          ("stretch", "stretch"), ("space-between", "space-between"),
          ("space-around", "space-around"), ("space-evenly", "space-evenly")],
        &["left", "safe center", "baseline"]),
    ("align-items",
        &[("normal", "normal"), ("stretch", "stretch"), ("start", "start"), ("end", "end"),
          ("flex-start", "flow-start"), ("flex-end", "flow-end"), ("center", "center"),
          ("flow-start", "flow-start"), ("flow-end", "flow-end"), ("baseline", "baseline")],
        &["auto", "self-start", "space-between", "last baseline"]),
    ("align-self",
        &[("auto", "auto"), ("normal", "normal"), ("stretch", "stretch"),
          ("flex-start", "flow-start"), ("center", "center"), ("baseline", "baseline"),
          ("start", "start"), ("end", "end"), ("flex-end", "flow-end"),
          ("flow-start", "flow-start"), ("flow-end", "flow-end")],
        &["space-around", "self-end"]),
    ("align-content",
        &[("normal", "normal"), ("start", "start"), ("end", "end"),
          ("flex-start", "flow-start"), ("flex-end", "flow-end"), ("center", "center"),
          ("flow-start", "flow-start"), ("flow-end", "flow-end"),
          ("stretch", "stretch"), ("space-between", "space-between"),
          ("space-around", "space-around"), ("space-evenly", "space-evenly")],
        &["baseline", "auto"]),
    ("row-gap", &[("normal", "normal"), ("10px", "10px"), ("5%", "5%"), ("0", "0px")],
        &["-1px", "auto"]),
    ("column-gap", &[("1em", "1em")], &["10px 20px"]),
    ("order", &[("0", "0"), ("-2", "-2"), ("7", "7")], &["1.5", "auto"]),
    ("overflow-x", &[("visible", "visible"), ("hidden", "hidden"), ("clip", "clip"),
          ("auto", "auto"), ("SCROLL", "scroll")],
        &["overlay", "hidden hidden"]),
    ("overflow-y", &[("clip", "clip")], &["overlay"]),
    ("visibility", &[("visible", "visible"), ("hidden", "hidden"), ("collapse", "collapse")],
        &["none"]),
    ("scrollbar-width", &[("auto", "auto"), ("thin", "thin"), ("None", "none")],
        &["10px", "thick", "auto thin"]),
    ("pointer-events", &[("auto", "auto"), ("NONE", "none")], &["hidden", "auto none", "1"]),
    ("cursor",
        &[("auto", "auto"), ("Pointer", "pointer"), ("not-allowed", "not-allowed"),
          ("-webkit-grab", "grab"), ("-webkit-zoom-out", "zoom-out"), ("nwse-resize", "nwse-resize")],
        &["hand", "pointer text", "\"pointer\"", "1px", "pointer,"]),
    ("color",
        &[("red", "rgb(255, 0, 0)"), ("#123", "rgb(17, 34, 51)"),
          ("rgba(1, 2, 3, 0.5)", "rgba(1, 2, 3, 0.5)"), ("currentColor", "currentcolor"),
          ("transparent", "rgba(0, 0, 0, 0)")],
        &["canvastext", "lab(50 0 0)", "red blue", "#12345"]),
    ("image-rendering",
        &[("auto", "auto"), ("pixelated", "pixelated"), ("Crisp-Edges", "crisp-edges")],
        &["smooth", "none", "auto auto", "1px"]),
    ("background-color", &[("rgb(0 128 0 / 25%)", "rgba(0, 128, 0, 0.25)")], &["url(a.png)"]),
    ("background-image",
        &[("none", "none"), ("none, None", "none, none"),
          ("linear-gradient(red)", "linear-gradient(rgb(255, 0, 0))"),
          ("linear-gradient(to bottom, red, blue)",
           "linear-gradient(rgb(255, 0, 0), rgb(0, 0, 255))"),
          ("LINEAR-GRADIENT(TO Top Left, red 10%, 30%, blue 10px 1em)",
           "linear-gradient(to left top, rgb(255, 0, 0) 10%, 30%, rgb(0, 0, 255) 10px, \
            rgb(0, 0, 255) 1em)"),
          ("linear-gradient(0, red)", "linear-gradient(0deg, rgb(255, 0, 0))"),
          ("linear-gradient(0.5rad, red)", "linear-gradient(28.6479deg, rgb(255, 0, 0))"),
          ("linear-gradient(0.5turn, red)", "linear-gradient(rgb(255, 0, 0))"),
          ("linear-gradient(-100grad, currentcolor)",
           "linear-gradient(-90deg, currentcolor)"),
          ("linear-gradient(1e40deg, red)", "linear-gradient(2.86708e+15deg, rgb(255, 0, 0))"),
          ("radial-gradient(ellipse farthest-corner at center, red)",
           "radial-gradient(rgb(255, 0, 0))"),
          ("radial-gradient(closest-corner circle at right 10px top 5%, red)",
           "radial-gradient(circle closest-corner at calc(100% - 10px) 5%, rgb(255, 0, 0))"),
          ("radial-gradient(10px circle at left, red)",
           "radial-gradient(10px at 0% 50%, rgb(255, 0, 0))"),
          ("radial-gradient(10% calc(1em + 2px) ellipse, red)",
           "radial-gradient(10% calc(1em + 2px), rgb(255, 0, 0))"),
          ("radial-gradient(0, red), none", "radial-gradient(0px, rgb(255, 0, 0)), none"),
          ("url(a.png)", "url(\"a.png\")"), ("url( 'a b.png' )", "url(\"a b.png\")"),
          ("URL(\"a\\22 b\")", "url(\"a\\\"b\")"), ("url(a\\20 b)", "url(\"a b\")"),
          ("url(), none", "url(\"\"), none"),
          ("linear-gradient(red), url(a)", "linear-gradient(rgb(255, 0, 0)), url(\"a\")")],
        &["none none", "red", "linear-gradient()", "linear-gradient(red blue)",
          "linear-gradient(30%, red)", "linear-gradient(red, 30%)",
          "linear-gradient(red, 1%, 2%, blue)", "linear-gradient(10px red, blue)",
          "linear-gradient(red 1px 2px 3px)", "linear-gradient(to center, red)",
          "linear-gradient(to left right, red)", "linear-gradient(0px, red)",
          "linear-gradient(45deg red)", "linear-gradient(red,)", "linear-gradient(red 5)",
          "linear-gradient(in oklab, red, blue)", "linear-gradient(calc(1deg), red)",
          "radial-gradient(10%, red)", "radial-gradient(ellipse 10px, red)",
          "radial-gradient(circle 1px 2px, red)", "radial-gradient(-1px, red)",
          "radial-gradient(1px 2px 3px, red)", "radial-gradient(circle circle, red)",
          "radial-gradient(closest-side 10px, red)", "radial-gradient(at, red)",
          "radial-gradient(at right 10px top, red)", "radial-gradient(circle red)",
          "radial-gradient(calc(10% + 1em) 5px, red)", "conic-gradient(red, blue)",
          "repeating-linear-gradient(red, blue)", "url(a b.png)", "url('a.png' b)",
          "url(a'b.png)", "url(1px, 2px)", "\"a.png\"",
          "linear-gradient(red), bogus"]),
    ("background-position-x",
        &[("left", "0%"), ("center", "50%"), ("right", "100%"), ("10px, 5%", "10px, 5%"),
          ("right 10px", "calc(100% - 10px)"), ("right 10%", "90%"), ("left -5%", "-5%"),
          ("right 0", "100%"), ("right calc(10% + 1em)", "calc(90% - 1em)"),
          ("right 100%", "0%"), ("right calc(100% + 5px)", "-5px")],
        &["top", "center 10px", "10% 20%", "10px left", "auto"]),
    ("background-position-y",
        &[("top", "0%"), ("bottom 1em", "calc(100% - 1em)"), ("bottom, top 5px", "100%, 5px")],
        &["left", "center 1px"]),
    ("border-image-source",
        &[("none", "none"), ("url(a.png)", "url(\"a.png\")"),
          ("linear-gradient(red, blue)", "linear-gradient(rgb(255, 0, 0), rgb(0, 0, 255))")],
        &["auto", "none, none", "conic-gradient(red, blue)"]),
    ("border-image-slice",
        &[("0", "0"), ("10", "10"), ("10%", "10%"), ("fill 1 2", "1 2 fill"),
          ("1 2 3 4 fill", "1 2 3 4 fill"), ("5 5 5 5", "5"), ("1 2 1", "1 2"),
          ("1e999", "3.40282e+38"), ("calc(10% + 5%) 1 calc(10% - 20%) fill", "15% 1 0% fill"),
          ("calc(1% - 1%)", "0%")],
        &["-1", "-1%", "1px", "fill", "1 fill 2", "1 2 3 4 5", "fill 1 fill", "calc(1)",
          "calc(10% + 1px)", "calc(0px)", "calc(1px + 0%)", "auto"]),
    ("border-image-width",
        &[("1", "1"), ("0", "0"), ("2px", "2px"), ("10%", "10%"), ("auto 1 2px 3%", "auto 1 2px 3%"),
          ("1 1", "1"), ("calc(1em + 2px)", "calc(1em + 2px)")],
        &["-1", "-1px", "1px 2px 3px 4px 5px", "none", "calc(1)"]),
    ("border-image-outset",
        &[("0", "0"), ("1.5 2px", "1.5 2px"), ("1em 2em 1em 3em", "1em 2em 1em 3em")],
        &["-1", "-1px", "5%", "auto", "calc(1)"]),
    ("border-image-repeat",
        &[("stretch", "stretch"), ("Round Space", "round space"), ("repeat repeat", "repeat")],
        &["no-repeat", "repeat-x", "round round round", "1px"]),
    ("box-shadow",
        &[("none", "none"), ("1px 2px", "currentcolor 1px 2px 0px 0px"),
          ("INSET 0 0 1em -2px red", "rgb(255, 0, 0) 0px 0px 1em -2px inset"),
          ("red 1px 2px 3px inset", "rgb(255, 0, 0) 1px 2px 3px 0px inset"),
          ("1px 1px, inset 2px 2px blue",
           "currentcolor 1px 1px 0px 0px, rgb(0, 0, 255) 2px 2px 0px 0px inset")],
        &["1px", "1px 1px -1px", "1px 1px 1px 1px 1px", "red", "1px 1px red red",
          "inset 1px 1px inset", "none, 1px 1px", "1px 1px,", "5% 1px", "1 1", "1px red 1px",
          "1pt 1px"]),
    ("object-fit",
        &[("fill", "fill"), ("Contain", "contain"), ("cover", "cover"), ("none", "none"),
          ("scale-down", "scale-down")],
        &["auto", "contain scale-down", "stretch", "fill, fill"]),
    ("object-position",
        &[("50% 50%", "50% 50%"), ("left", "0% 50%"), ("top", "50% 0%"), ("center", "50% 50%"),
          ("bottom right", "100% 100%"), ("10px", "10px 50%"), ("right 10px bottom 1em",
          "calc(100% - 10px) calc(100% - 1em)"), ("-5px top", "-5px 0%")],
        &["left left", "10px left", "right 10px top", "left, top", "auto", "1px 2px 3px"]),
    ("content",
        &[("normal", "normal"), ("None", "none"), ("\"\"", "\"\""), ("'a'", "\"a\""),
          ("\"a\" 'b'", "\"ab\""), ("\"\\\"\\a q\"", "\"\\\"\\a q\"")],
        &["a", "normal \"a\"", "\"a\" none", "attr(title)", "url(a.png)", "open-quote",
          "counter(a)", "\"a\" / \"b\"", "\"a\", \"b\"", "1px", "none none"]),
    ("transform",
        &[("none", "none"), ("translate(1em)", "translate(1em, 0px)"),
          ("translate(10%, -2px)", "translate(10%, -2px)"), ("translateX(0)", "translate(0px, 0px)"),
          ("TRANSLATEY(calc(1px + 10%))", "translate(0px, calc(10% + 1px))"),
          ("scale(2)", "scale(2, 2)"), ("scale(50%, -.5)", "scale(0.5, -0.5)"),
          ("scaleX(0)", "scale(0, 1)"), ("scaleY(3)", "scale(1, 3)"),
          ("rotate(0)", "rotate(0deg)"), ("rotate(.5turn)", "rotate(180deg)"),
          ("rotate(100grad)", "rotate(90deg)"), ("skew(10deg)", "skew(10deg, 0deg)"),
          ("skew(0, 1rad)", "skew(0deg, 57.2958deg)"), ("skewX(5deg)", "skew(5deg, 0deg)"),
          ("skewY(5deg)", "skew(0deg, 5deg)"),
          ("matrix(1, 2, 3, 4, 5, 6)", "matrix(1, 2, 3, 4, 5, 6)"),
          ("scale(1e40) rotate(1deg)scale(2)", "scale(3.40282e+38, 3.40282e+38) rotate(1deg) scale(2, 2)")],
        &["rotate(1)", "rotate(1px)", "scale(1px)", "scale()", "scale(1, 2, 3)", "scale(1 2)",
          "translate(1)", "translate()", "translate(1px,)", "translateX(1px, 2px)", "skewX(1deg, 2deg)",
          "matrix(1, 2, 3, 4, 5)", "matrix(1, 2, 3, 4, 5, 6, 7)", "none none", "none scale(2)",
          "scale(2), scale(2)", "bogus(1)", "scale", "rotate(calc(1deg))", "scale(calc(1))",
          "translate3d(1px, 2px, 3px)", "rotateX(1deg)", "perspective(1px)"]),
    ("transform-origin",
        &[("left", "0% 50%"), ("top", "50% 0%"), ("top left", "0% 0%"), ("10px", "10px 50%"),
          ("1em 5%", "1em 5%"), ("right 5px", "100% 5px"), ("5px bottom", "5px 100%"),
          ("center", "50% 50%"), ("bottom center", "50% 100%")],
        &["5px left", "top 5px", "left right", "right 10px top 5px", "left 1px 2px", "auto", "1px 2px 3px",
          "1px 2px 3%", "1px, 2px", "top top"]),
    ("opacity",
        &[("0", "0"), ("1", "1"), (".5", "0.5"), ("50%", "0.5"), ("2", "2"), ("-1", "-1"),
          ("1e40", "3.40282e+38")],
        &["1px", "auto", "none", "0.5 0.5", "0.5, 0.5", "calc(0.5)", ""]),
    ("background-size",
        &[("auto", "auto"), ("auto auto", "auto"), ("cover, Contain", "cover, contain"),
          ("10px", "10px auto"), ("auto 10%", "auto 10%"), ("10px 10px", "10px 10px"),
          ("calc(-5px)", "0px auto")],
        &["-1px", "1px -1%", "cover 1px", "1px 2px 3px", "none", "min-content"]),
    ("background-repeat",
        &[("repeat", "repeat"), ("repeat no-repeat", "repeat-x"),
          ("no-repeat repeat", "repeat-y"), ("repeat-y", "repeat-y"), ("space space", "space"),
          ("round Space, no-repeat", "round space, no-repeat")],
        &["repeat-x repeat", "repeat repeat-y", "none", "space round space"]),
    ("background-origin",
        &[("padding-box", "padding-box"), ("border-box, content-box", "border-box, content-box")],
        &["text", "margin-box", "border-box border-box"]),
    ("background-clip",
        &[("border-box", "border-box"), ("content-box, padding-box", "content-box, padding-box")],
        &["text", "border-area", "border-box text"]),
    ("font-family",
        &[("Arial", "Arial"), ("'Arial'", "Arial"),
          ("Times New Roman, serif", "\"Times New Roman\", serif"),
          ("\"my font\", sans-serif", "\"my font\", sans-serif"), ("a\\ b", "\"a b\""),
          ("\"1abc\"", "\"1abc\""), ("\"serif\"", "\"serif\""), ("system-ui", "system-ui"),
          ("monospace, cursive, fantasy, math", "monospace, cursive, fantasy, math"),
          ("Serif", "serif"), ("\"\"", "\"\""), ("-a", "-a"), ("--a, b", "\"--a\", b")],
        &["\"a\" b", "serif, inherit", "default", "1px", "a,", ", a"]),
    ("font-size",
        &[("medium", "medium"), ("xx-small", "xx-small"), ("xxx-large", "xxx-large"),
          ("larger", "larger"), ("smaller", "smaller"), ("12px", "12px"), ("150%", "150%"),
          ("2em", "2em")],
        &["-1px", "huge", "math"]),
    ("font-weight",
        &[("normal", "400"), ("bold", "700"), ("100", "100"), ("450.5", "450.5"), ("1", "1"),
          ("1000", "1000"), ("bolder", "bolder"), ("LIGHTER", "lighter")],
        &["0", "1001", "1e30", "heavy", "bolder bolder"]),
    ("font-style", &[("normal", "normal"), ("italic", "italic"), ("oblique", "oblique")],
        &["oblique 10deg", "slanted"]),
    ("font-stretch",
        &[("normal", "100%"), ("ultra-condensed", "50%"), ("extra-condensed", "62.5%"),
          ("condensed", "75%"), ("semi-condensed", "87.5%"), ("semi-expanded", "112.5%"),
          ("expanded", "125%"), ("extra-expanded", "150%"), ("ultra-expanded", "200%"),
          ("110%", "110%")],
        &["-10%", "wide", "100"]),
    ("line-height",
        &[("normal", "normal"), ("1.5", "1.5"), ("0", "0"), ("20px", "20px"),
          ("150%", "150%"), ("1.123456789", "1.12346")],
        &["-1", "-1px", "auto"]),
    ("letter-spacing", &[("normal", "normal"), ("2px", "2px"), ("-0.1em", "-0.1em")],
        &["10%", "wide"]),
    ("word-spacing", &[("normal", "normal"), ("0.5em", "0.5em")], &["5%"]),
    ("text-align",
        &[("start", "start"), ("end", "end"), ("left", "left"), ("right", "right"),
          ("center", "center"), ("justify", "justify")],
        &["match-parent", "middle"]),
    ("text-decoration-line",
        &[("none", "none"), ("underline", "underline"), ("line-through", "line-through"),
          ("line-through underline", "underline line-through")],
        &["overline", "underline underline", "none underline", "red"]),
    ("white-space",
        &[("normal", "normal"), ("nowrap", "nowrap"), ("pre", "pre"), ("pre-wrap", "pre-wrap"),
          ("pre-line", "pre-line")],
        &["break-spaces", "wrap"]),
    ("vertical-align",
        &[("baseline", "baseline"), ("top", "top"), ("middle", "middle"),
          ("bottom", "bottom")],
        &["sub", "text-top", "10px", "center"]),
    // Recorded from Chromium 158 in `cascade/transition-*`, `animation-*`,
    // `easing-functions` and `scroll-behavior`.
    ("transition-property",
        &[("all", "all"), ("none", "none"), ("OPACITY", "opacity"), ("Color, opacity", "color, opacity"),
          ("opacity, all", "opacity, all"), ("bogus", "bogus"), ("-x-y", "-x-y"), ("--custom", "--custom"),
          ("margin", "margin"), ("transition", "transition"), ("Rotate", "rotate"), ("BOGUS", "BOGUS"),
          ("-webkit-transform", "-webkit-transform"),
          ("Display, OPACITY, Rotate, BOGUS", "display, opacity, rotate, BOGUS")],
        &["all, none", "width, none", "none, width", "default", "opacity, initial", "opacity,", "1px",
          "\"opacity\"", "opacity color", "unset, opacity"]),
    ("transition-duration",
        &[("0s", "0s"), (".5s", "0.5s"), ("250ms", "0.25s"), ("1.25S", "1.25s"), ("1000ms", "1s"),
          ("1s, 2s", "1s, 2s"), ("1e3s", "1000s"), ("123456789s", "1.23457e+08s"), ("1e-7s", "1e-07s"),
          ("0.5ms", "0.0005s"), ("1E3MS", "1s"), ("1.000001s", "1s")],
        &["0", "-1s", "1", "1px", "1s,", "1s 2s", "auto"]),
    ("transition-timing-function",
        &[("linear", "linear"), ("EASE-IN", "ease-in"), ("cubic-bezier(.1, 2, .3, -3)", "cubic-bezier(0.1, 2, 0.3, -3)"),
          ("steps(4, end)", "steps(4)"), ("steps(4, start)", "steps(4, start)"),
          ("steps(4, jump-start)", "steps(4, jump-start)"), ("steps(2, jump-none)", "steps(2, jump-none)"),
          ("step-start", "steps(1, start)"), ("step-end", "steps(1)"),
          ("linear(0, 0.5, 1)", "linear(0 0%, 0.5 50%, 1 100%)"),
          ("linear(0, 2, -1, 1)", "linear(0 0%, 2 33.3333%, -1 66.6667%, 1 100%)"),
          ("linear(0 20%, 0.5 10%, 1)", "linear(0 20%, 0.5 20%, 1 100%)"),
          ("linear(0, 0.5 25% 75%, 1 100%)", "linear(0 0%, 0.5 25%, 0.5 75%, 1 100%)"),
          ("ease, linear", "ease, linear"), ("cubic-bezier(0, 0, 0, 0)", "cubic-bezier(0, 0, 0, 0)"),
          ("steps(+2)", "steps(2)"), ("STEPS(2, JUMP-BOTH)", "steps(2, jump-both)"),
          ("linear(0, 1 1e39%)", "linear(0 0%, 1 3.40282e+38%)"), ("linear(50% 0, 1)", "linear(0 50%, 1 100%)"),
          ("linear(0, 1 50%, 2, 3 40%, 4)", "linear(0 0%, 1 50%, 2 50%, 3 50%, 4 100%)"),
          ("linear(0, 0.1, 0.2, 1 10%)", "linear(0 0%, 0.1 3.33333%, 0.2 6.66667%, 1 10%)")],
        &["cubic-bezier(1.1, 0, 1, 1)", "cubic-bezier(0, 0, 1)", "steps(1, jump-none)", "steps(0)",
          "steps(1.5)", "steps(3, middle)", "linear()", "linear(0)", "linear(0 1px, 1)",
          "linear(0, , 1)", "bounce", "ease ease", "linear(0 0% 100%)", "steps(2.0)", "steps(1e1)",
          "linear(0 10% 20% 30%, 1)"]),
    ("transition-delay",
        &[("0s", "0s"), ("-1s", "-1s"), ("-250ms", "-0.25s"), ("1s, -2s, 3ms", "1s, -2s, 0.003s"),
          ("1e40s", "3.40282e+38s"), ("-0s", "0s"), ("+1s", "1s")],
        &["0", "1", "auto"]),
    ("transition-behavior",
        &[("normal", "normal"), ("ALLOW-DISCRETE", "allow-discrete"),
          ("normal, allow-discrete", "normal, allow-discrete")],
        &["discrete", "normal allow-discrete", "none", "normal,"]),
    ("animation-name",
        &[("none", "none"), ("Spin", "Spin"), ("none, spin", "none, spin"), ("\"spin\"", "spin"),
          ("'a b'", "a\\ b"), ("ease", "ease"), ("auto", "auto"), ("-spin", "-spin"), ("--spin", "--spin"),
          ("\"none\"", "\"none\""), ("\"initial\"", "\"initial\""), ("\"1a\"", "\\31 a"), ("\"-\"", "\\-"),
          ("none, \"none\", None", "none, \"none\", none")],
        &["spin, initial", "default", "1px", "spin fade", "spin,", "unset, spin", "spin, \"\"", "\"\""]),
    ("animation-duration",
        &[("auto", "0s"), ("1s", "1s"), ("250ms", "0.25s"), ("1s, auto", "1s, 0s")],
        &["-1s", "infinite"]),
    ("animation-timing-function",
        &[("ease", "ease"), ("steps(2, jump-both), linear(0, 1)", "steps(2, jump-both), linear(0 0%, 1 100%)")],
        &["ease ease"]),
    ("animation-delay", &[("-1s", "-1s"), ("1.5s, 20ms", "1.5s, 0.02s")], &["1"]),
    ("animation-iteration-count",
        &[("1", "1"), ("0", "0"), ("2.5", "2.5"), ("INFINITE", "infinite"),
          ("1, infinite, 0.5", "1, infinite, 0.5"), ("1e40", "3.40282e+38"), ("1e-7", "1e-07"), ("-0", "0"),
          ("0.333333333", "0.333333")],
        &["-1", "1s", "auto"]),
    ("animation-direction",
        &[("normal", "normal"), ("reverse", "reverse"), ("alternate", "alternate"),
          ("alternate-reverse", "alternate-reverse"), ("normal, reverse", "normal, reverse")],
        &["forwards"]),
    ("animation-fill-mode",
        &[("none", "none"), ("forwards", "forwards"), ("backwards", "backwards"), ("both", "both"),
          ("forwards, both", "forwards, both")],
        &["normal"]),
    ("animation-play-state",
        &[("running", "running"), ("paused", "paused"), ("paused, running", "paused, running")],
        &["stopped"]),
    ("scroll-behavior", &[("auto", "auto"), ("SMOOTH", "smooth")], &["instant", "none", "smooth auto"]),
    ("appearance",
        &[("none", "none"), ("AUTO", "auto"), ("base-select", "base-select"),
          ("menulist-button", "menulist-button"), ("textfield", "textfield")],
        &["base", "push-button", "slider-horizontal", "1px"]),
    ("accent-color",
        &[("auto", "auto"), ("red", "rgb(255, 0, 0)"), ("currentcolor", "currentcolor")],
        &["none", "1px"]),
    ("caret-color",
        &[("auto", "auto"), ("red", "rgb(255, 0, 0)"), ("currentcolor", "currentcolor")],
        &["none", "1px"]),
];

fn cases(property: &PropertyId) -> Option<&'static Case> {
    CASES.iter().find(|case| case.0 == property.name())
}

#[test]
fn every_longhand_has_cases_and_every_case_names_a_longhand() {
    for property in PropertyId::LONGHANDS {
        assert!(
            cases(property).is_some(),
            "no cases for {}",
            property.name()
        );
    }
    for (name, _, _) in CASES {
        let property = PropertyId::from_name(name).unwrap();
        assert!(PropertyId::LONGHANDS.contains(&property), "{name}");
    }
}

#[test]
fn accepted_values_parse_to_what_chromium_serializes() {
    for (name, accepted, _) in CASES {
        let property = PropertyId::from_name(name).unwrap();
        for (input, expected) in *accepted {
            let source = format!("{name}: {input}");
            let (block, diagnostics) = parse_declarations(&source, Location::START);
            assert!(diagnostics.is_empty(), "{source}: {diagnostics:?}");
            let [declaration] = &block.declarations[..] else {
                panic!("{source}: {block:?}");
            };
            assert_eq!(declaration.property, property);
            let Declared::Value(value) = &declaration.value else {
                panic!("{source}: {declaration:?}");
            };
            assert_eq!(value.to_css(), *expected, "{source}");
            let again = parse_value(&property, expected).unwrap();
            assert_eq!(again.to_css(), *expected, "{source} again");
        }
    }
}

#[test]
fn rejected_values_drop_only_their_declaration_with_a_diagnostic_at_it() {
    for (name, _, rejected) in CASES {
        let property = PropertyId::from_name(name).unwrap();
        for input in *rejected {
            let source = format!("--before: 1;\n  {name}: {input};\n  --after: 2");
            let (block, diagnostics) = parse_declarations(&source, Location::START);
            let names: Vec<&str> = block
                .declarations
                .iter()
                .map(|d| d.property.name())
                .collect();
            assert_eq!(names, ["--before", "--after"], "{source}");
            let [diagnostic] = &diagnostics[..] else {
                panic!("{source}: {diagnostics:?}");
            };
            assert_eq!(
                diagnostic.location,
                Location { line: 2, column: 3 },
                "{source}"
            );
            assert!(diagnostic.message.contains(name), "{source}: {diagnostic}");
            assert!(parse_value(&property, input).is_err(), "{source}");
        }
    }
}

/// Chromium 158 drops the first list and accepts the second (checked on
/// 2026-11-21).
#[test]
fn display_keywords_outside_the_grammar_are_invalid_and_valid_ones_not_supported() {
    let message = |value: &str| {
        let source = format!("display: {value}");
        let (block, diagnostics) = parse_declarations(&source, Location::START);
        assert!(block.declarations.is_empty(), "{source}");
        let [diagnostic] = &diagnostics[..] else {
            panic!("{source}: {diagnostics:?}");
        };
        diagnostic.message.clone()
    };
    for value in [
        "block flex block",
        "flex flex",
        "inline inline",
        "flow flow-root",
        "list-item flex",
        "list-item list-item",
        "none block",
        "contents block",
        "inline-block flow",
        "block flow extra",
        "inline, flex",
        "inline 1px",
        "inline flex 1px",
    ] {
        assert_eq!(message(value), "invalid value for `display`", "{value}");
    }
    for value in [
        "block list-item",
        "list-item flow",
        "flow list-item",
        "inline flow-root list-item",
        "inline table",
        "block math",
        "grid inline",
    ] {
        assert_eq!(
            message(value),
            format!("`{value}` is not supported in `display`")
        );
    }
    let (block, _) = parse_declarations("display: inline flex !important", Location::START);
    assert!(block.declarations[0].important);
    assert_eq!(
        block.declarations[0].value,
        Declared::Value(V::Display(Display::InlineFlex))
    );
}

#[test]
fn lists_of_layers_and_of_color_stops_end_at_their_limits() {
    use crate::limits::{MAX_BACKGROUND_LAYERS, MAX_COLOR_STOPS};
    let layers = |count: usize| vec!["none"; count].join(", ");
    let stops = |count: usize| format!("linear-gradient({})", vec!["red"; count].join(", "));
    let hints = |count: usize| format!("radial-gradient(red{})", ", 5%, red 1px 2px".repeat(count));
    for (value, fits) in [
        (layers(MAX_BACKGROUND_LAYERS), true),
        (layers(MAX_BACKGROUND_LAYERS + 1), false),
        (stops(MAX_COLOR_STOPS), true),
        (stops(MAX_COLOR_STOPS + 1), false),
        (hints(MAX_COLOR_STOPS / 3), true),
        (hints(MAX_COLOR_STOPS / 3 + 1), false),
    ] {
        for name in ["background-image", "background"] {
            let source = format!("{name}: {value}; top: 1px");
            let (block, diagnostics) = parse_declarations(&source, Location::START);
            assert_eq!(block.declarations.len() > 1, fits, "{source}");
            assert_eq!(diagnostics.len(), usize::from(!fits), "{source}");
            assert!(
                diagnostics
                    .iter()
                    .all(|diagnostic| diagnostic.message.contains("more than")),
                "{diagnostics:?}"
            );
        }
    }
    let positions = vec!["1px"; MAX_BACKGROUND_LAYERS + 1].join(", ");
    let (block, _) = parse_declarations(
        &format!("background-position: {positions}"),
        Location::START,
    );
    assert!(block.declarations.is_empty());
}

#[test]
fn valid_images_that_the_crate_lacks_are_reported_as_not_supported() {
    for (value, what) in [
        ("src(\"a.png\")", "`src()`"),
        ("url(\"a.png\" crossorigin(anonymous))", "`crossorigin()`"),
        ("conic-gradient(red, blue)", "`conic-gradient()`"),
        (
            "repeating-radial-gradient(red, blue)",
            "`repeating-radial-gradient()`",
        ),
        ("image-set(\"a.png\" 1x)", "`image-set()`"),
        (
            "linear-gradient(in oklab, red, blue)",
            "a color interpolation method",
        ),
        (
            "linear-gradient(45deg in oklab, red, blue)",
            "a color interpolation method",
        ),
        (
            "radial-gradient(circle in oklch, red, blue)",
            "a color interpolation method",
        ),
        (
            "linear-gradient(calc(45deg), red, blue)",
            "`calc()` on angles",
        ),
        ("linear-gradient(oklab(0 0 0), blue)", "`oklab()`"),
        ("linear-gradient(red 1pt, blue)", "the unit `pt`"),
    ] {
        let source = format!("background-image: {value}");
        let (block, diagnostics) = parse_declarations(&source, Location::START);
        assert!(block.declarations.is_empty(), "{source}");
        assert_eq!(
            diagnostics[0].message,
            format!("{what} is not supported in `background-image`")
        );
    }
}

#[test]
fn every_initial_value_reads_back_from_its_serialization() {
    for property in PropertyId::LONGHANDS {
        let initial = property.initial().unwrap();
        let css = initial.to_css();
        assert_eq!(
            parse_value(property, &css),
            Ok(initial),
            "{}: {css}",
            property.name()
        );
    }
}

#[test]
fn no_supported_property_is_listed_as_unsupported() {
    for name in UNSUPPORTED {
        assert_eq!(PropertyId::from_name(name), None, "{name}");
        assert_eq!(Shorthand::from_name(name), None, "{name}");
    }
}

#[test]
fn names_match_without_regard_to_ascii_case_except_custom_ones() {
    assert_eq!(
        PropertyId::from_name("Background-COLOR"),
        Some(PropertyId::BackgroundColor)
    );
    assert_eq!(PropertyId::from_name("--Main").unwrap().name(), "--Main");
    assert_eq!(PropertyId::from_name("--"), None);
    assert_eq!(PropertyId::from_name("margin"), None);
    assert_eq!(PropertyId::from_name("colour"), None);
}

#[test]
fn text_and_font_properties_inherit_and_box_properties_do_not() {
    let inherited: Vec<&str> = PropertyId::LONGHANDS
        .iter()
        .filter(|property| property.inherited())
        .map(PropertyId::name)
        .collect();
    assert_eq!(
        inherited,
        [
            "visibility",
            "pointer-events",
            "cursor",
            "accent-color",
            "caret-color",
            "color",
            "image-rendering",
            "font-family",
            "font-size",
            "font-weight",
            "font-style",
            "font-stretch",
            "line-height",
            "letter-spacing",
            "word-spacing",
            "text-align",
            "white-space",
        ]
    );
    assert!(PropertyId::Custom("--x".into()).inherited());
}
