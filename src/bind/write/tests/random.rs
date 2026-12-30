//! Random input and changes of the data. The data and the controls have to
//! agree, and the document has to equal a fresh build.

use super::*;

/// The controls of the random page and the paths they show.
const RANDOM_PAGE: &str = "<input id=name size=30 data-value=\"settings.name\">\
    <input id=volume type=range min=0 max=1 step=0.25 data-value=\"settings.volume\">\
    <input id=music type=checkbox data-checked=\"settings.music\">\
    <input id=Easy type=radio name=d value=Easy data-checked=\"settings.difficulty\">\
    <input id=Normal type=radio name=d value=Normal data-checked=\"settings.difficulty\">\
    <input id=Hard type=radio name=d value=Hard data-checked=\"settings.difficulty\">\
    <select id=pick data-value=\"settings.difficulty\"><option>Easy</option><option>Normal</option>\
    <option>Hard</option></select>\
    <div data-for=\"channel, i : settings.channels\">\
    <input type=range min=0 max=1 step=0.25 data-value=\"channel.volume\" data-attr-id=\"'c' + i\"></div>";

/// Whether the data equals what the controls show.
fn agrees(document: &Document, data: &Settings) -> Result<(), String> {
    let range = |name: &str| value(document, name).parse::<f32>().unwrap();
    let difficulty = match data.difficulty {
        Difficulty::Easy => "Easy",
        Difficulty::Normal => "Normal",
        Difficulty::Hard => "Hard",
        Difficulty::Custom(_) => "",
    };
    let shown = (
        value(document, "name"),
        range("volume"),
        checked(document, "music"),
        ["Easy", "Normal", "Hard"].map(|name| checked(document, name)),
        value(document, "pick"),
        (0..data.channels.len())
            .map(|index| range(&format!("c{index}")))
            .collect::<Vec<_>>(),
    );
    let wanted = (
        data.name.clone(),
        data.volume,
        data.music,
        ["Easy", "Normal", "Hard"].map(|name| name == difficulty),
        difficulty.to_owned(),
        data.channels.iter().map(|channel| channel.volume).collect(),
    );
    if shown == wanted {
        Ok(())
    } else {
        Err(format!("{shown:?} != {wanted:?}"))
    }
}

#[test]
fn random_input_and_data_changes_keep_data_and_controls_equal_and_match_a_fresh_build() {
    let names = ["Bo", "Cy", "", "Dee"];
    let difficulties = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];
    let steps = [0.0, 0.25, 0.5, 0.75, 1.0];
    for seed in 0..60 {
        let mut random = Random::new(seed);
        let mut data = Data::new();
        let (mut document, _) = page(RANDOM_PAGE, &data);
        for _ in 0..40 {
            let channels = data.settings.channels.len();
            match random.below(9) {
                0 => {
                    let text = random.pick(&["a", "b c", "1", "\u{e9}"]);
                    if value(&document, "name").len() < 12 {
                        type_into(&mut document, &data, "name", text);
                    }
                }
                1 => {
                    let nav = if random.below(2) == 0 {
                        Nav::Left
                    } else {
                        Nav::Right
                    };
                    step(&mut document, &data, "volume", nav);
                }
                2 => activate(&mut document, &data, "music"),
                3 => activate(
                    &mut document,
                    &data,
                    random.pick(&["Easy", "Normal", "Hard"]),
                ),
                4 => {
                    let select = id(&document, "pick");
                    let index = random.below(3);
                    document.dom_mut().set_selected_index(select, Some(index));
                    document.queue_write(select, &data, &Formatters::new());
                }
                5 if channels > 0 => {
                    let name = format!("c{}", random.below(channels));
                    let nav = if random.below(2) == 0 {
                        Nav::Left
                    } else {
                        Nav::Right
                    };
                    step(&mut document, &data, &name, nav);
                }
                6 => {
                    let name = random.pick(&names).to_owned();
                    let volume = steps[random.below(steps.len())];
                    let difficulty = difficulties[random.below(3)].clone();
                    let music = random.below(2) == 0;
                    data.change(|settings| match random.below(4) {
                        0 => settings.name = name,
                        1 => settings.volume = volume,
                        2 => settings.difficulty = difficulty,
                        _ => settings.music = music,
                    });
                }
                7 => {
                    let volume = steps[random.below(steps.len())];
                    let grow = random.below(2) == 0;
                    data.change(|settings| {
                        if grow && settings.channels.len() < 4 {
                            settings.channels.push(Channel {
                                name: "new".into(),
                                volume,
                            });
                        } else {
                            settings.channels.pop();
                        }
                    });
                }
                _ => document.blur(),
            }
            let (results, _) = frame(&mut document, &mut data);
            assert!(
                results.iter().all(Result::is_ok),
                "seed {seed}: {results:?}"
            );
            if let Err(message) = agrees(&document, &data.settings) {
                panic!("seed {seed}: {message}");
            }
        }
        document.blur();
        frame(&mut document, &mut data);
        let (fresh, _) = page(RANDOM_PAGE, &data);
        assert_eq!(
            dump::controls(document.dom()),
            dump::controls(fresh.dom()),
            "seed {seed}"
        );
        assert_eq!(
            dump::display_list(&document),
            dump::display_list(&fresh),
            "seed {seed}"
        );
    }
}
