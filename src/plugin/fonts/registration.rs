//! Adding the faces of a font file to [`Fonts`], and removing them.
//!
//! A font that the game loads stays. The font of an asset is registered under
//! its [`FontFile`], so that a reload replaces it and an unload removes it.

use super::Fonts;
use crate::revision::next_revision;
use bevy_ecs::error::Result;
use parley::fontique::{
    Blob, FamilyId, FontInfoOverride, FontStyle, FontWeight, FontWidth, GenericFamily,
};
use smol_str::SmolStr;
use std::{path::PathBuf, sync::Arc};

/// Which font it is: a file, and the family name it is offered under.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct FontFile {
    pub path: PathBuf,
    /// The name that replaces the families in the file, as in
    /// [`Fonts::load_as`].
    pub family: Option<SmolStr>,
}

impl FontFile {
    /// The font file at `path`, under the families that it names.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            family: None,
        }
    }

    /// The font file at `path`, under the family name `family`.
    pub fn named(path: impl Into<PathBuf>, family: &str) -> Self {
        Self {
            family: Some(family.into()),
            ..Self::new(path)
        }
    }
}

/// A font asset that was registered. It identifies the faces that one version
/// of the asset added.
pub(crate) struct RegisteredFont {
    id: FontFile,
    /// The [`Registration::serial`] of these faces.
    serial: u64,
    family: SmolStr,
}

impl RegisteredFont {
    /// Registers the font of an asset under `id`, in place of the one that has
    /// this id.
    ///
    /// It is an error if `data` holds no usable font. The font that has this id
    /// then stays.
    pub(crate) fn register(
        fonts: &mut Fonts,
        id: FontFile,
        data: impl AsRef<[u8]> + Send + Sync + 'static,
    ) -> Result<Self> {
        let (family, serial) = fonts.register_asset(&id, data)?;
        Ok(Self { family, id, serial })
    }

    /// Removes its faces, unless `id` was registered again since.
    pub(crate) fn unregister(self, fonts: &mut Fonts) {
        fonts.unregister_asset(&self.id, self.serial);
    }

    /// The name of the font's first family.
    pub fn family(&self) -> &str {
        &self.family
    }
}

/// A font asset that is registered.
pub(in crate::plugin) struct ActiveFont {
    /// The version of the asset.
    pub(in crate::plugin) version: u64,
    pub(in crate::plugin) font: RegisteredFont,
}

/// The faces that a font asset added.
pub(super) struct Registration {
    /// Another number for each time the id was registered.
    serial: u64,
    data: Blob<u8>,
    faces: Vec<Face>,
}

/// What identifies a face in fontique.
#[derive(Clone, Copy)]
struct Face {
    family: FamilyId,
    width: FontWidth,
    style: FontStyle,
    weight: FontWeight,
}

/// What [`Fonts::register`] added.
struct Registered {
    first_family: SmolStr,
    faces: Vec<Face>,
}

impl Fonts {
    /// Loads the font in `data` for the game, and returns its first family.
    ///
    /// `family` replaces the family names in the file. `source` names the data
    /// in the error.
    pub(super) fn load_named(
        &mut self,
        data: impl AsRef<[u8]> + Send + Sync + 'static,
        family: Option<&str>,
        source: &str,
    ) -> Result<SmolStr> {
        self.register(Blob::new(Arc::new(data)), family, source)
            .map(|registered| registered.first_family)
    }

    /// Does what [`RegisteredFont::register`] says. Returns the first family and the
    /// serial of the registration.
    pub(super) fn register_asset(
        &mut self,
        id: &FontFile,
        data: impl AsRef<[u8]> + Send + Sync + 'static,
    ) -> Result<(SmolStr, u64)> {
        let old = self.registrations.remove(id);
        // The families stay in the list until the new faces are in, so that a
        // reload keeps the fallback order and the default family.
        if let Some(old) = &old {
            self.unregister_faces(&old.faces);
        }
        let data = Blob::new(Arc::new(data));
        let source = id.path.display().to_string();
        let family = id.family.as_deref();
        let result = match self.register(data.clone(), family, &source) {
            Ok(registered) => {
                let serial = next_revision();
                let registration = Registration {
                    serial,
                    data,
                    faces: registered.faces,
                };
                self.registrations.insert(id.clone(), registration);
                Ok((registered.first_family, serial))
            }
            Err(error) => {
                if let Some(mut old) = old {
                    // Its data registered before, so it does again.
                    if let Ok(registered) = self.register(old.data.clone(), family, &source) {
                        old.faces = registered.faces;
                    }
                    self.registrations.insert(id.clone(), old);
                }
                Err(error)
            }
        };
        self.drop_empty_families();
        result
    }

    /// Removes the faces registered under `id`, unless their serial is another.
    pub(super) fn unregister_asset(&mut self, id: &FontFile, serial: u64) {
        if self
            .registrations
            .get(id)
            .is_some_and(|registration| registration.serial == serial)
        {
            let registration = self.registrations.remove(id).unwrap();
            self.unregister_faces(&registration.faces);
            self.drop_empty_families();
        }
    }

    fn unregister_faces(&mut self, faces: &[Face]) {
        let collection = &mut self.context.collection;
        for face in faces {
            collection.unregister_font(face.family, face.width, face.style, face.weight);
        }
        self.generation = next_revision();
    }

    /// Takes the families without a face out of the list. If the default family
    /// is one of them, the first family in the list becomes the default.
    fn drop_empty_families(&mut self) {
        let collection = &mut self.context.collection;
        let count = self.families.len();
        let mut default_gone = false;
        self.families.retain(|family| {
            let kept = collection
                .family_by_name(family)
                .is_some_and(|info| !info.fonts().is_empty());
            default_gone |= !kept && *family == self.default_family;
            kept
        });
        if self.families.len() == count {
            return;
        }
        if default_gone {
            self.default_family = self.families.first().cloned().unwrap_or_default();
        }
        let ids: Vec<FamilyId> = self
            .families
            .iter()
            .filter_map(|family| collection.family_id(family))
            .collect();
        collection.set_generic_families(GenericFamily::SansSerif, ids.into_iter());
        self.generation = next_revision();
    }

    /// Adds every face in `data`.
    ///
    /// `family` replaces the family names in the file. `source` names the data
    /// in the error.
    fn register(
        &mut self,
        data: Blob<u8>,
        family: Option<&str>,
        source: &str,
    ) -> Result<Registered> {
        let info_override = family.map(|family| FontInfoOverride {
            family_name: Some(family),
            ..Default::default()
        });
        let collection = &mut self.context.collection;
        let mut registered = collection.register_fonts(data, info_override);
        // fontique gives the families in no fixed order. Sort them by their
        // first face in the file.
        registered.sort_by_key(|(_, faces)| faces.iter().map(|face| face.index()).min());
        if registered.is_empty() {
            return Err(format!("no usable font in {source}").into());
        }

        let mut new_families = Vec::new();
        for (id, _) in &registered {
            let Some(name) = collection.family_name(*id) else {
                continue;
            };
            if !self.families.iter().any(|loaded| loaded == name) {
                self.families.push(name.into());
                new_families.push(*id);
            }
        }
        // When no family of a text matches, parley looks only at the generic
        // families.
        collection.append_generic_families(GenericFamily::SansSerif, new_families.into_iter());

        let first_family = collection
            .family_name(registered[0].0)
            .map(SmolStr::from)
            .unwrap_or_default();
        if self.default_family.is_empty() {
            self.default_family = first_family.clone();
        }
        self.generation = next_revision();
        let faces = registered
            .iter()
            .flat_map(|(family, faces)| {
                faces.iter().map(|face| Face {
                    family: *family,
                    width: face.width(),
                    style: face.style(),
                    weight: face.weight(),
                })
            })
            .collect();
        Ok(Registered {
            first_family,
            faces,
        })
    }
}
