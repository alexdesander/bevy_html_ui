//! Images from files, in CSS and in `<img>`.
//!
//! | File | What it tests |
//! | --- | --- |
//! | `first_show` | a document shows once its images have loaded or failed |
//! | `usage` | images that come into use, go out of use, and are shared |
//! | `reloading` | changed image files |
//! | `urls` | which file a URL names, and what is reported when there is none |

mod first_show;
mod reloading;
mod urls;
mod usage;

use super::support::*;
use crate::render::{encode::Batch, image::UiImage};
use bevy::{app::App, asset::AssetId};
use bevy_ecs::prelude::*;

/// The image files that a document draws, one for each box drawn.
fn file_slots(app: &App, entity: Entity) -> Vec<AssetId<UiImage>> {
    let live = instance(app, entity);
    live.encoded
        .as_ref()
        .unwrap()
        .batches
        .iter()
        .flat_map(|batch| {
            if let Batch::Quads {
                image: Some((id, _)),
                range,
            } = batch
            {
                let file = live.files().find(|(image, _)| image == id).unwrap().1;
                Some(std::iter::repeat_n(file, range.len()))
            } else {
                None
            }
        })
        .flatten()
        .collect()
}
