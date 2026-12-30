//! The side of the browser: [`run`] draws the cases of the server and sends
//! the pixels back, and `app` is the game that the program drives.
#![cfg(target_arch = "wasm32")]

mod app;

use std::collections::HashMap;

use bevy_html_ui::testing::{Renderer, readback_level};
use bevy_render::renderer::RenderQueue;
use js_sys::Uint8Array;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{OffscreenCanvas, RequestInit, Response};

/// What the server sends for a case: the HTML or the name of a scene, the
/// lines of the `.input` file, the style sheets by name, and the width, height
/// and scale of the viewport.
type CaseData = (String, Vec<String>, HashMap<String, String>, f32, f32, f32);

/// Draws the first `count` cases of the server.
#[wasm_bindgen]
pub async fn run(webgpu: bool, count: usize) -> Result<(), JsValue> {
    console_error_panic_hook::set_once();
    let mut renderer = renderer(webgpu).await?;
    let images: HashMap<String, Vec<u8>> =
        serde_json::from_slice(&request("/images", None).await?).unwrap();
    for index in 0..count {
        let data = request(&format!("/case/{index}"), None).await?;
        let (html, steps, sheets, width, height, scale): CaseData =
            serde_json::from_slice(&data).unwrap();
        renderer.steps = steps;
        let result = if html == "hud" {
            serde_json::to_vec(&renderer.hud_timings()).unwrap()
        } else {
            let texture = match html.as_str() {
                "panel" => renderer.draw_panel(webgpu),
                "atlas" => renderer.draw_atlas(),
                "depth" => renderer.draw_depth(),
                "glyphs" => renderer.draw_glyphs(),
                "patched" => renderer.draw_patched(),
                _ => renderer.draw_case(&html, &sheets, &images, (width, height), scale),
            };
            let level = if html == "panel" { 2 } else { 0 };
            pixels(&renderer, &texture, level).await?
        };
        request(&format!("/pixels/{index}"), Some(&result)).await?;
    }
    Ok(())
}

/// A renderer on the device that the browser gives.
async fn renderer(webgpu: bool) -> Result<Renderer, JsValue> {
    let (backends, backend) = if webgpu {
        (wgpu::Backends::BROWSER_WEBGPU, wgpu::Backend::BrowserWebGpu)
    } else {
        (wgpu::Backends::GL, wgpu::Backend::Gl)
    };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let surface = instance
        .create_surface(wgpu::SurfaceTarget::OffscreenCanvas(OffscreenCanvas::new(
            1, 1,
        )?))
        .map_err(|e| e.to_string())?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        })
        .await
        .map_err(|e| e.to_string())?;
    assert_eq!(adapter.get_info().backend, backend);
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                .using_resolution(adapter.limits()),
            ..Default::default()
        })
        .await
        .map_err(|e| e.to_string())?;
    Ok(Renderer::new(device.into(), RenderQueue::new(queue)))
}

/// The pixels of a mip level of `texture`.
async fn pixels(
    renderer: &Renderer,
    texture: &wgpu::Texture,
    level: u32,
) -> Result<Vec<u8>, JsValue> {
    let (buffer, stride) = readback_level(&renderer.device, &renderer.queue, texture, level);
    let (send, mut recv) = futures_channel::oneshot::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = send.send(r);
    });
    // A WebGL fence can signal only after the browser gets control back.
    loop {
        renderer.device.poll(wgpu::PollType::Poll).unwrap();
        if let Some(result) = recv.try_recv().unwrap() {
            result.unwrap();
            break;
        }
        give_control_back().await?;
    }
    let data = buffer.slice(..).get_mapped_range().unwrap();
    let pixels = data
        .chunks_exact(stride)
        .flat_map(|row| &row[..(texture.width() >> level) as usize * 4])
        .copied()
        .collect();
    drop(data);
    buffer.unmap();
    Ok(pixels)
}

/// Waits for 1 ms.
async fn give_control_back() -> Result<(), JsValue> {
    JsFuture::from(js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 1)
            .unwrap();
    }))
    .await?;
    Ok(())
}

/// Gets `path` from the server, or posts `body` to it, and returns the answer.
async fn request(path: &str, body: Option<&[u8]>) -> Result<Vec<u8>, JsValue> {
    let init = RequestInit::new();
    if let Some(bytes) = body {
        init.set_method("POST");
        init.set_body_opt_u8_array(Some(&Uint8Array::from(bytes)));
    }
    let response: Response = JsFuture::from(
        web_sys::window()
            .unwrap()
            .fetch_with_str_and_init(path, &init),
    )
    .await?
    .dyn_into()?;
    if !response.ok() {
        return Err(format!("{}: {}", path, response.status()).into());
    }
    Ok(Uint8Array::new(&JsFuture::from(response.array_buffer()?).await?).to_vec())
}
