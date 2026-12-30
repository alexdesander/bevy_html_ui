//! Which radio of a group is checked.

use super::*;

#[test]
fn the_last_matching_radio_in_a_loop_wins_even_when_its_entry_did_not_change() {
    let radio = r#"<input type=radio name=r id="r{{i}}" value=voice data-checked="c.name">"#;
    for body in [
        format!(r#"<div data-for="c, i : settings.channels">{radio}</div>"#),
        // The inner template of an unchanged entry is not evaluated again.
        format!(
            r#"<div data-for="c, i : settings.channels"><p data-if="c.name">{radio}</p></div>"#
        ),
    ] {
        last_matching_radio_wins(&body);
    }
}

fn last_matching_radio_wins(body: &str) {
    let mut data = Data::new();
    let (mut document, _) = page(body, &data);
    assert!(checked(&document, "r1"));
    data.change(|s| s.channels[0].name = "voice".into());
    frame(&mut document, &mut data);
    assert!(!checked(&document, "r0"));
    assert!(checked(&document, "r1"));
    let (fresh, _) = page(body, &data);
    for radio in ["r0", "r1"] {
        assert!(document.style(id(&document, radio)) == fresh.style(id(&fresh, radio)));
    }
    data.change(|s| {
        s.channels.pop();
    });
    frame(&mut document, &mut data);
    assert!(checked(&document, "r0"));
}

/// The markup of a random page of radios: a radio with its group, its
/// `value` and the path it is bound to, or a `data-if` or `data-for`
/// around others.
enum Radios {
    Radio(usize, String, String),
    If(String, Vec<Radios>),
    For(Vec<Radios>),
}

/// Random radios below `level` loops, whose entries are `c0`, `c1` and on.
fn random_radios(random: &mut Random, level: usize, depth: usize) -> Vec<Radios> {
    let count = 1 + random.below(3);
    let entry = |random: &mut Random| format!("c{}", random.below(level));
    (0..count)
        .map(|_| match random.below(if depth < 3 { 5 } else { 2 }) {
            3 => Radios::If(
                match random.below(2) {
                    1 if level > 0 => format!("{}.volume", entry(random)),
                    _ => "settings.music".into(),
                },
                random_radios(random, level, depth + 1),
            ),
            4 => Radios::For(random_radios(random, level + 1, depth + 1)),
            _ => Radios::Radio(
                random.below(2),
                match random.below(4) {
                    3 if level > 0 => format!("{{{{{}.name}}}}", entry(random)),
                    _ => random.pick(&["x", "y"]).into(),
                },
                match random.below(4) {
                    0 => "settings.name".into(),
                    1 => format!("settings.channels[{}].name", random.below(3)),
                    _ if level > 0 => format!("{}.name", entry(random)),
                    _ => "settings.name".into(),
                },
            ),
        })
        .collect()
}

/// The HTML of `radios`, numbering them through `next`.
fn radios_html(radios: &[Radios], level: usize, next: &mut usize, out: &mut String) {
    for radio in radios {
        match radio {
            Radios::Radio(group, value, path) => {
                let copy: String = (0..level).map(|at| format!("-{{{{i{at}}}}}")).collect();
                *out += &format!(
                    "<input type=radio name=g{group} id=\"r{next}{copy}\" value=\"{value}\" data-checked=\"{path}\">"
                );
                *next += 1;
            }
            Radios::If(condition, inner) => {
                *out += &format!("<div data-if=\"{condition}\">");
                radios_html(inner, level, next, out);
                *out += "</div>";
            }
            Radios::For(inner) => {
                *out += &format!("<div data-for=\"c{level}, i{level} : settings.channels\">");
                radios_html(inner, level + 1, next, out);
                *out += "</div>";
            }
        }
    }
}

/// A radio in the page: its id, group, value and what its data says.
type Shown = (String, usize, String, Option<String>);

/// The radios of `radios` with `data`, in document order, inside the loop
/// entries `at`.
fn shown_radios(
    radios: &[Radios],
    data: &Settings,
    at: &mut Vec<usize>,
    next: &mut usize,
    out: &mut Vec<Shown>,
) {
    let entry = |path: &str, at: &[usize]| {
        let level = path[1..].split('.').next().unwrap().parse::<usize>();
        &data.channels[at[level.unwrap()]]
    };
    for radio in radios {
        match radio {
            Radios::Radio(group, value, path) => {
                let copy: String = at.iter().map(|index| format!("-{index}")).collect();
                let value = match value.strip_prefix("{{") {
                    Some(path) => entry(path, at).name.clone(),
                    None => value.clone(),
                };
                let says = if path == "settings.name" {
                    Some(data.name.clone())
                } else if let Some(index) = path.strip_prefix("settings.channels[") {
                    let index: usize = index[..1].parse().unwrap();
                    data.channels.get(index).map(|channel| channel.name.clone())
                } else {
                    Some(entry(path, at).name.clone())
                };
                out.push((format!("r{next}{copy}"), *group, value, says));
                *next += 1;
            }
            Radios::If(condition, inner) => {
                let on = match condition.as_str() {
                    "settings.music" => data.music,
                    path => entry(path, at).volume != 0.0,
                };
                if on {
                    shown_radios(inner, data, at, next, out);
                } else {
                    // Its radios keep their numbers.
                    radios_html(inner, at.len(), next, &mut String::new());
                }
            }
            Radios::For(inner) => {
                let first = *next;
                radios_html(inner, at.len() + 1, next, &mut String::new());
                for index in 0..data.channels.len() {
                    at.push(index);
                    let mut next = first;
                    shown_radios(inner, data, at, &mut next, out);
                    at.pop();
                }
            }
        }
    }
}

/// In every group, the last radio in document order whose data equals its
/// value is checked, and no other, after any data change, click or change
/// of the page's loops and conditions, as in a fresh build.
#[test]
fn random_radio_groups_check_the_last_radio_that_its_data_names() {
    for seed in 0..400 {
        let mut random = Random::new(seed);
        let radios = random_radios(&mut random, 0, 0);
        let mut body = String::new();
        radios_html(&radios, 0, &mut 0, &mut body);
        let mut data = Data::new();
        data.settings.name = "x".into();
        for (channel, name) in data.settings.channels.iter_mut().zip(["x", "y"]) {
            channel.name = name.into();
        }
        let (mut document, diagnostics) = page(&body, &data);
        assert!(diagnostics.is_empty(), "seed {seed}: {diagnostics:?}");
        for step in 0..25 {
            let mut shown = Vec::new();
            shown_radios(&radios, &data.settings, &mut Vec::new(), &mut 0, &mut shown);
            let wanted: Vec<bool> = (0..shown.len())
                .map(|at| {
                    let names = |radio: &Shown| radio.3.as_ref() == Some(&radio.2);
                    names(&shown[at])
                        && !shown[at + 1..]
                            .iter()
                            .any(|later| later.1 == shown[at].1 && names(later))
                })
                .collect();
            let found: Vec<bool> = shown
                .iter()
                .map(|radio| checked(&document, &radio.0))
                .collect();
            assert_eq!(
                found, wanted,
                "seed {seed}, step {step}: {body}\n{shown:?}\n{:?}",
                data.settings.channels
            );
            document.blur();
            document.paint();
            let (fresh, _) = page(&body, &data);
            for (name, ..) in &shown {
                assert!(
                    document.style(id(&document, name)) == fresh.style(id(&fresh, name)),
                    "seed {seed}, step {step}, {name}: {body}"
                );
            }

            let name = random.pick(&["x", "y", "z"]).to_owned();
            let at = random.below(data.settings.channels.len());
            match random.below(7) {
                0 | 1 if !shown.is_empty() => {
                    let index = random.below(shown.len());
                    let (radio, _, value, says) = &shown[index];
                    activate(&mut document, &data, radio);
                    let (results, _) = frame(&mut document, &mut data);
                    assert_eq!(results.len(), usize::from(!wanted[index]));
                    let mut after = Vec::new();
                    shown_radios(&radios, &data.settings, &mut Vec::new(), &mut 0, &mut after);
                    if !wanted[index] && says.is_some() {
                        assert_eq!(results, [Ok(())]);
                        let after = after.iter().find(|after| after.0 == *radio);
                        // Its own value can move with the write, or it can leave.
                        assert!(after.is_none_or(|after| after.3.as_ref() == Some(value)));
                    }
                    // A refused write moves no source by itself.
                    data.change(|_| {});
                }
                2 => data.change(|settings| settings.name = name),
                3 => data.change(|settings| settings.music = !settings.music),
                4 if at < data.settings.channels.len() => data.change(|settings| {
                    let volume = &mut settings.channels[at].volume;
                    *volume = 0.5 - volume.min(0.5);
                }),
                5 if at < data.settings.channels.len() => {
                    data.change(|settings| settings.channels[at].name = name);
                }
                _ => {
                    let grow = random.below(2) == 0;
                    data.change(|settings| {
                        if grow && settings.channels.len() < 4 {
                            settings.channels.insert(at, Channel { name, volume: 0.5 });
                        } else if at < settings.channels.len() {
                            settings.channels.remove(at);
                        }
                    });
                }
            }
            frame(&mut document, &mut data);
        }
    }
}

/// A loop or condition before a radio of its group, and one after it.
#[test]
fn the_last_matching_radio_wins_across_loops_and_the_radios_beside_them() {
    let each = "<input type=radio name=r id=\"r{{i}}\" value=voice data-checked=c.name \
                data-for=\"c, i : settings.channels\">";
    let one = "<input type=radio name=r id=one value=Ann data-checked=settings.name>";
    let maybe = "<input type=radio name=r id=maybe value=7 data-checked=settings.pair.0 \
                 data-if=settings.music>";
    for (body, wanted) in [
        (format!("{one}{each}"), "r1"),
        (format!("{each}{one}"), "one"),
        (format!("{one}{maybe}"), "maybe"),
        (format!("{maybe}{one}"), "one"),
        (format!("{each}{maybe}"), "maybe"),
        (format!("{maybe}{each}"), "r1"),
        (format!("<div>{each}</div><p>{one}</p>"), "one"),
    ] {
        let mut data = Data::new();
        let (mut document, diagnostics) = page(&body, &data);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(checked(&document, wanted), "{body}");
        data.change(|settings| settings.volume = 1.0);
        frame(&mut document, &mut data);
        assert!(checked(&document, wanted), "after an update: {body}");
    }
}

/// Data that checks a radio of a group from Rust changes the others'
/// `:indeterminate`, which their look shows.
#[test]
fn a_radio_group_that_gains_or_loses_its_checked_radio_styles_every_radio_as_a_fresh_build() {
    let body = "<input id=a type=radio name=r value=x><input id=b type=radio name=r value=y>";
    let (mut document, _) = page(body, &Data::new());
    let (a, b) = (id(&document, "a"), id(&document, "b"));
    for (step, (node, on)) in [(a, true), (b, true), (a, true), (a, false)]
        .into_iter()
        .enumerate()
    {
        document.dom_mut().set_checked(node, on);
        document.update_styles();
        let mut fresh = Document::new(document.dom().clone());
        fresh.set_sheets(vec![sheet(CSS)]);
        fresh.update_styles();
        for node in [a, b] {
            assert!(document.style(node) == fresh.style(node), "step {step}");
        }
    }
}
