//! Building the document of an instance from its files, and again after a reload.

use super::{InstanceState, Pool, UiDocument, UiInstance, sheets::sheet_files};
use crate::{
    Document,
    plugin::{
        HtmlUiPlugin,
        assets::{DocumentSource, SheetSource},
        input,
    },
    translation::{Translator, UiTranslator, is_same},
};
use bevy::{
    asset::{AssetId, AssetServer, Assets},
    tasks::ComputeTaskPool,
};
use bevy_ecs::prelude::*;
use std::sync::Arc;

/// Ends the input to every document that [`build_instances`] is about to replace.
pub(in crate::plugin) fn release_replaced(
    world: &mut World,
    instances: &mut QueryState<(Entity, &UiDocument, &UiInstance)>,
    mut replaced: Local<Vec<Entity>>,
) {
    let sources = world.resource::<Assets<DocumentSource>>();
    let is_replaced = |document: &UiDocument, instance: &UiInstance| {
        let Some((id, version)) = instance.built else {
            return false;
        };
        if id != document.source.id() {
            return true;
        }
        // After a reload it stays until the new stylesheets are loaded too.
        sources.get(id).is_some_and(|source| {
            source.version != version
                && sheet_files(world.resource(), world.resource(), source).is_some()
        })
    };
    replaced.extend(
        instances
            .iter(world)
            .filter(|(_, document, instance)| is_replaced(document, instance))
            .map(|(entity, _, _)| entity),
    );
    for entity in replaced.drain(..) {
        input::release(world, entity);
    }
}

/// Builds each document whose files are loaded and new, and sets the stylesheets
/// again if only they changed.
pub(in crate::plugin) fn build_instances(
    server: Res<AssetServer>,
    sources: Res<Assets<DocumentSource>>,
    sheets: Res<Assets<SheetSource>>,
    translator: Option<Res<UiTranslator>>,
    settings: Res<HtmlUiPlugin>,
    mut instances: Query<(&UiDocument, &mut UiInstance)>,
) {
    for (document, mut instance) in &mut instances {
        let instance = instance.bypass_change_detection();
        let id = document.source.id();
        if instance.built.is_some_and(|(built, _)| built != id) {
            instance.clear();
        }
        let Some(source) = sources.get(id) else {
            continue;
        };
        let rebuild = instance.built != Some((id, source.version));
        if !rebuild && !instance.sheets.iter().any(|sheet| sheet.changed(&sheets)) {
            continue;
        }
        let Some(files) = sheet_files(&server, &sheets, source) else {
            continue;
        };
        if rebuild {
            instance.build(id, source);
            instance.set_parallel(Some(Arc::new(Pool(ComputeTaskPool::get()))));
            instance.set_translator(translator.as_ref().map(|translator| translator.0.clone()));
            instance.set_smooth_scrolling(settings.smooth_scrolling);
        }
        instance.use_sheets(source, files, &sheets);
    }
}

impl UiInstance {
    /// Empties the instance, because its document shows another source.
    fn clear(&mut self) {
        *self = UiInstance {
            panel: self.panel.take(),
            ..UiInstance::with_serial(self.serial)
        };
    }

    /// Starts a new document with the tree of `source`.
    fn build(&mut self, id: AssetId<DocumentSource>, source: &DocumentSource) {
        *self = UiInstance {
            document: Document::of_fork(
                &source.dom,
                &source.style_attributes,
                &source.image_sources,
                &source.binding_locations,
            ),
            built: Some((id, source.version)),
            binds: !source.binding_locations.is_empty(),
            unannounced: true,
            // After a reload the time goes on.
            clock: self.built.and(self.clock),
            panel: self.panel.take(),
            // The old picture stays until the new one is drawn.
            state: InstanceState {
                shows: self.state.shows,
                size: self.state.size,
                ..Default::default()
            },
            #[cfg(test)]
            logged: std::mem::take(&mut self.logged),
            ..UiInstance::with_serial(self.serial)
        };
    }
}

/// Gives the documents another translator, if it was replaced.
pub(in crate::plugin) fn set_translators(
    translator: Option<Res<UiTranslator>>,
    mut given: Local<Option<Arc<dyn Translator>>>,
    mut instances: Query<&mut UiInstance>,
) {
    let translator = translator.map(|translator| translator.0.clone());
    if !is_same(translator.as_ref(), given.as_ref()) {
        for mut instance in &mut instances {
            instance
                .bypass_change_detection()
                .set_translator(translator.clone());
        }
        *given = translator;
    }
}
