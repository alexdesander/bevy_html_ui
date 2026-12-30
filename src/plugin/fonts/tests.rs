use super::*;
use std::{fs, path::Path, sync::Arc};

#[test]
fn the_first_family_loaded_is_the_default() {
    let mut fonts = Fonts::default();
    assert_eq!(fonts.default_family(), "");
    assert_eq!(fonts.load(font_test_data::AHEM).unwrap(), "Ahem");
    assert_eq!(
        fonts
            .load(font_test_data::NOTOSERIFHEBREW_AUTOHINT_METRICS.to_vec())
            .unwrap(),
        "Noto Serif Hebrew"
    );
    assert_eq!(fonts.default_family(), "Ahem");
    assert_eq!(
        fonts.families().collect::<Vec<_>>(),
        ["Ahem", "Noto Serif Hebrew"]
    );
    assert!(fonts.contains("ahem") && !fonts.contains("Inter"));

    fonts.set_default_family("Noto Serif Hebrew");
    assert_eq!(fonts.default_family(), "Noto Serif Hebrew");
}

#[test]
fn a_font_can_be_loaded_under_another_name() {
    let mut fonts = Fonts::default();
    let data: Arc<[u8]> = font_test_data::AHEM.into();
    assert_eq!(fonts.load_as("Boxes", data).unwrap(), "Boxes");
    assert!(fonts.contains("Boxes") && !fonts.contains("Ahem"));
}

#[test]
fn loading_the_same_family_twice_lists_it_once() {
    let mut fonts = Fonts::default();
    fonts.load(font_test_data::AHEM).unwrap();
    let generation = fonts.generation();
    fonts.load(font_test_data::AHEM).unwrap();
    assert_eq!(fonts.families().count(), 1);
    assert!(fonts.generation() > generation);
}

#[test]
fn an_asset_registration_is_replaced_and_removed_by_its_serial() {
    let mut fonts = Fonts::default();
    let id = FontFile::new("ahem.ttf");
    let (family, first) = fonts
        .register_asset(&id, font_test_data::AHEM.to_vec())
        .unwrap();
    assert_eq!(family, "Ahem");
    // A reload registers again before the old value is unloaded.
    let (_, second) = fonts
        .register_asset(&id, font_test_data::AHEM.to_vec())
        .unwrap();
    fonts.unregister_asset(&id, first);
    assert!(fonts.contains("Ahem"));
    assert_eq!(fonts.default_family(), "Ahem");

    let generation = fonts.generation();
    fonts.unregister_asset(&id, second);
    assert!(!fonts.contains("Ahem"));
    assert_eq!(fonts.default_family(), "");
    assert!(fonts.generation() > generation);
    // It can come back.
    fonts
        .register_asset(&id, font_test_data::AHEM.to_vec())
        .unwrap();
    assert_eq!(fonts.default_family(), "Ahem");
}

#[test]
fn a_broken_reload_keeps_the_old_font() {
    let mut fonts = Fonts::default();
    let id = FontFile::named("boxes.ttf", "Boxes");
    let (family, serial) = fonts
        .register_asset(&id, font_test_data::AHEM.to_vec())
        .unwrap();
    assert_eq!(family, "Boxes");
    assert!(fonts.register_asset(&id, b"broken".to_vec()).is_err());
    assert!(fonts.contains("Boxes"));
    // The old value's registration is still the current one.
    fonts.unregister_asset(&id, serial);
    assert!(!fonts.contains("Boxes"));
}

#[test]
fn a_reload_keeps_the_family_order_and_the_default() {
    let mut fonts = Fonts::default();
    let ahem = FontFile::new("ahem.ttf");
    fonts
        .register_asset(&ahem, font_test_data::AHEM.to_vec())
        .unwrap();
    fonts
        .load(font_test_data::NOTOSERIFHEBREW_AUTOHINT_METRICS.to_vec())
        .unwrap();
    fonts
        .register_asset(&ahem, font_test_data::AHEM.to_vec())
        .unwrap();
    assert_eq!(fonts.default_family(), "Ahem");
    assert_eq!(
        fonts.families().collect::<Vec<_>>(),
        ["Ahem", "Noto Serif Hebrew"]
    );
    // A reload that fails keeps them too.
    assert!(fonts.register_asset(&ahem, b"broken".to_vec()).is_err());
    assert_eq!(fonts.default_family(), "Ahem");
    assert_eq!(fonts.families().next(), Some("Ahem"));
}

#[test]
fn the_first_family_left_becomes_the_default() {
    let mut fonts = Fonts::default();
    let ahem = FontFile::new("ahem.ttf");
    let (_, serial) = fonts
        .register_asset(&ahem, font_test_data::AHEM.to_vec())
        .unwrap();
    fonts
        .load(font_test_data::NOTOSERIFHEBREW_AUTOHINT_METRICS.to_vec())
        .unwrap();
    fonts.unregister_asset(&ahem, serial);
    assert_eq!(fonts.default_family(), "Noto Serif Hebrew");
    assert_eq!(fonts.families().collect::<Vec<_>>(), ["Noto Serif Hebrew"]);
}

#[test]
fn data_without_a_font_is_an_error() {
    let mut fonts = Fonts::default();
    let generation = fonts.generation();
    let error = fonts.load(b"not a font".as_slice()).unwrap_err();
    assert_eq!(error.to_string().trim_end(), "no usable font in the data");
    assert_eq!(fonts.generation(), generation);

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/no-such-font.ttf");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, b"nothing").unwrap();
    let error = fonts.load_path(&path).unwrap_err();
    fs::remove_file(&path).unwrap();
    assert_eq!(
        error.to_string().trim_end(),
        format!("no usable font in {}", path.display())
    );
    assert!(fonts.load_path("/nonexistent/x.ttf").is_err());
    assert_eq!(fonts.default_family(), "");
}
