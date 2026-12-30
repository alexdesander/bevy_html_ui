//! The stylesheets, `style` attributes and image sources that are listed.

use std::cell::Cell;

use super::*;
use crate::diagnostic::LOCATOR_BYTES;

#[test]
fn link_without_href_is_ignored_with_a_warning() {
    let parsed = parse(&document(
        "<link rel=stylesheet><link rel=stylesheet href=b.css>",
    ))
    .unwrap();
    assert_eq!(
        parsed.styles,
        [StyleSource::Link {
            href: "b.css".to_owned(),
            media: None,
            location: Location {
                line: 3,
                column: 22
            },
        }]
    );
    assert_eq!(parsed.warnings[0].location, Location { line: 3, column: 1 });
}

#[test]
fn only_links_to_a_preferred_stylesheet_are_style_sources() {
    let links = "<link rel=\"ALTERNATE stylesheet\" href=a.css><link rel=\"stylesheet alternate\" href=b.css><link rel=icon href=c.png><link rel=stylesheets href=d.css><link rel=\"icon\tStyleSheet\" href=e.css>";
    let parsed = parse(&document(links)).unwrap();
    let hrefs: Vec<&str> = parsed
        .styles
        .iter()
        .filter_map(|style| match style {
            StyleSource::Link { href, .. } => Some(href.as_str()),
            StyleSource::Inline { .. } => None,
        })
        .collect();
    assert_eq!(hrefs, ["e.css"]);
    let dom = &parsed.dom;
    let kept = dom
        .children(dom.body().unwrap())
        .filter(|&node| dom.tag(node) == Some("link"))
        .count();
    assert_eq!(kept, 5);
    assert!(parsed.warnings.is_empty());
}

#[test]
fn the_sources_of_images_are_listed_with_where_their_values_start() {
    let body = "<img src=\"a.png\" style=\"top: 0\"><img alt=x>\n<img style='left: 0' SRC=b.png>\
                <img src><i src=\"c.png\"></i>";
    let parsed = parse(&document(body)).unwrap();
    let columns = |list: &[(NodeId, Location)]| -> Vec<(u32, u32)> {
        let places = list.iter().map(|&(_, location)| location);
        places.map(|at| (at.line, at.column)).collect()
    };
    let sources = parsed
        .image_sources
        .iter()
        .map(|&(node, _)| parsed.dom.attribute(node, "src").unwrap());
    assert_eq!(sources.collect::<Vec<_>>(), ["a.png", "b.png", ""]);
    let found = columns(&parsed.image_sources);
    let line = found[0].0;
    assert_eq!(found[1..], [(line + 1, 26), (line + 1, 40)]);
    assert_eq!(found[0].1 + 14, columns(&parsed.style_attributes)[0].1);
    assert_eq!(columns(&parsed.style_attributes)[1], (line + 1, 13));
}

#[test]
fn style_attributes_are_listed_with_where_their_values_start() {
    let body = "<p style=\"color: red\">a</p><span title=x style='top: 0' >b</span>\n<b style=width:0>c</b><i style>d</i>";
    let parsed = parse(&document(body)).unwrap();
    let found: Vec<(&str, Location)> = parsed
        .style_attributes
        .iter()
        .map(|&(node, location)| (parsed.dom.tag(node).unwrap(), location))
        .collect();
    assert_eq!(
        found,
        [
            (
                "p",
                Location {
                    line: 3,
                    column: 11
                }
            ),
            (
                "span",
                Location {
                    line: 3,
                    column: 49
                }
            ),
            (
                "b",
                Location {
                    line: 4,
                    column: 10
                }
            ),
            (
                "i",
                Location {
                    line: 4,
                    column: 31
                }
            ),
        ]
    );
}

#[test]
fn stylesheets_keep_their_media_and_need_a_css_type() {
    let body = "<style media=\"screen and (min-width: 1px)\" type=TEXT/CSS>a{}</style><style type=\"\">b{}</style><style type=text/less>c{}</style><link rel=stylesheet href=d.css media=\" print \"><link rel=stylesheet href=e.css type=text/plain><link rel=stylesheet href=f.css type=\"text/css\">";
    let parsed = parse(&document(body)).unwrap();
    let line = |column| Location { line: 3, column };
    assert_eq!(
        parsed.styles,
        [
            StyleSource::Inline {
                css: "a{}".to_owned(),
                media: Some("screen and (min-width: 1px)".to_owned()),
                location: line(58),
            },
            StyleSource::Inline {
                css: "b{}".to_owned(),
                media: None,
                location: line(84),
            },
            StyleSource::Link {
                href: "d.css".to_owned(),
                media: Some(" print ".to_owned()),
                location: line(128),
            },
            StyleSource::Link {
                href: "f.css".to_owned(),
                media: None,
                location: line(224),
            },
        ]
    );
    // A style of another type stays in the tree.
    assert!(body_tree(body).contains("style [type=\"text/less\"]\n  \"c{}\""));
}

#[test]
fn a_style_needs_exactly_text_css_and_a_link_its_mime_type_essence() {
    // Chromium 158 applies neither of these.
    let styles = "<style type=\"text/css; charset=utf-8\">a{}</style><style type=\" text/css\">b{}</style><style type=\"text/css;\">c{}</style><style type=\" \">d{}</style><style type=\"text/css-x\">e{}</style>";
    assert!(parse(&document(styles)).unwrap().styles.is_empty());

    // It loads the first five and not the others.
    let types = [
        " TEXT/CSS ",
        "text/css; charset=utf-8",
        "\ttext/css\n;x",
        " ",
        ";text/css",
        "text/css-x",
        "text/plain; text/css",
    ];
    let links: String = types
        .iter()
        .enumerate()
        .map(|(index, kind)| format!("<link rel=stylesheet href={index}.css type=\"{kind}\">"))
        .collect();
    let parsed = parse(&document(&links)).unwrap();
    let loaded: Vec<&str> = parsed
        .styles
        .iter()
        .map(|style| match style {
            StyleSource::Link { href, .. } => href.as_str(),
            StyleSource::Inline { css, .. } => css.as_str(),
        })
        .collect();
    assert_eq!(loaded, ["0.css", "1.css", "2.css", "3.css", "4.css"]);
}

#[test]
fn stylesheets_in_the_head_keep_their_decoded_media() {
    let head = "<link rel=stylesheet href=a.css media=\"a&amp;b\"><style media=\"\" type=\"Text/CSS\">b</style>";
    let source = format!("<!DOCTYPE html>\n<html><head>{head}</head><body></body></html>");
    let parsed = parse(&source).unwrap();
    let styles: Vec<(&str, Option<&str>)> = parsed
        .styles
        .iter()
        .map(|style| match style {
            StyleSource::Link { href, media, .. }
            | StyleSource::Inline {
                css: href, media, ..
            } => (href.as_str(), media.as_deref()),
        })
        .collect();
    assert_eq!(styles, [("a.css", Some("a&b")), ("b", Some(""))]);
}

#[test]
fn links_that_are_not_stylesheets_never_warn_about_a_missing_href() {
    let links = "<link rel=\"alternate stylesheet\"><link rel=stylesheet type=text/plain><link rel=icon><link rel=stylesheet href=\" \n \">";
    let parsed = parse(&document(links)).unwrap();
    assert!(parsed.styles.is_empty());
    let locations: Vec<Location> = parsed
        .warnings
        .iter()
        .map(|warning| warning.location)
        .collect();
    // Only the stylesheet link whose `href` is blank warns.
    assert_eq!(
        locations,
        [Location {
            line: 3,
            column: 86
        }]
    );
}

#[test]
fn locations_are_found_in_one_walk_over_the_source() {
    // A stylesheet link with a `style` attribute has two locations, the
    // tag's before the attribute's.
    let links = "<link rel=stylesheet href=a style=x><link rel=stylesheet style=y>";
    let source = document(&links.repeat(1000));
    let walked = || LOCATOR_BYTES.with(Cell::get);
    let before = walked();
    let parsed = parse(&source).unwrap();
    assert_eq!(parsed.styles.len(), 1000);
    assert_eq!(parsed.warnings.len(), 1000);
    assert_eq!(parsed.style_attributes.len(), 2000);
    let walked = walked() - before;
    assert!(walked <= source.len(), "{walked} of {}", source.len());
}
