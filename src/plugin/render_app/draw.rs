//! Drawing the documents of a frame, in the render graph.

use super::UiRender;
use bevy_ecs::prelude::*;
use bevy_render::{
    render_asset::RenderAssets, renderer::RenderContext, texture::GpuImage,
    view::ViewTargetAttachments,
};
use std::mem;

/// Draws the panels, before the cameras use their images.
pub(super) fn draw_panels(
    mut render: ResMut<UiRender>,
    images: Res<RenderAssets<GpuImage>>,
    mut context: RenderContext,
) {
    if !render.panels.is_empty() {
        let panels = mem::take(&mut render.panels);
        render.draw(&panels, context.command_encoder(), &images);
        render.panels = panels;
    }
    render.resolve.end_frame();
}

/// Draws the screen documents and blends them over the cameras' output.
pub(super) fn draw_screen(
    mut render: ResMut<UiRender>,
    images: Res<RenderAssets<GpuImage>>,
    attachments: Res<ViewTargetAttachments>,
    mut context: RenderContext,
) {
    let render = &mut *render;
    if let Some(output) = render.compositor.output.take() {
        let encoder = context.command_encoder();
        let visible = mem::take(&mut render.visible);
        render.draw(&visible, encoder, &images);
        render.visible = visible;
        let layers = render.visible.iter().map(|entity| {
            let picture = &render.documents[entity];
            (picture.drawn.unwrap(), picture.gpu.view())
        });
        let current = render
            .target
            .as_ref()
            .and_then(|target| attachments.get(target));
        render
            .compositor
            .draw(&render.gpu.device, encoder, output, current, layers);
    }
    render.groups.end_frame();
    render.ready = true;
}

impl UiRender {
    /// Draws each of `entities` whose picture is out of date into its texture.
    fn draw(
        &mut self,
        entities: &[Entity],
        encoder: &mut wgpu::CommandEncoder,
        images: &RenderAssets<GpuImage>,
    ) {
        for entity in entities {
            let picture = self.documents.get_mut(entity).unwrap();
            let missing = picture
                .game
                .values()
                .filter(|game| images.get(game.id).is_none())
                .count();
            picture.shown = true;
            // Bevy may bring an image to the GPU late or never. So the document is
            // drawn without it, and again once it is there.
            if picture.drawn == Some(picture.revision) && missing >= picture.missing {
                continue;
            }
            picture.missing = missing;
            picture.gpu.draw(encoder, &self.gpu, &self.groups, &|id| {
                if let Some(game) = picture.game.get(&id) {
                    return game.binding(images.get(game.id)?, &self.gpu.device);
                }
                let file = picture.files.get(&id)?;
                Some(self.images.get(file)?.binding.clone())
            });
            if let Some(panel) = picture.panel {
                self.resolve.draw(
                    &self.gpu.device,
                    encoder,
                    picture.gpu.view(),
                    images.get(panel).unwrap(),
                );
            } else {
                self.compositor.layers.clear();
            }
            picture.drawn = Some(picture.revision);
            #[cfg(test)]
            {
                self.draws += 1;
            }
        }
    }
}
