# Rendering

You rarely need this page. Read it if your game recovers from lost GPU devices, uses your own render passes, or hits a limit of the GPU.

## Backends

The same shaders run on native wgpu, WebGL2 and WebGPU. HDR and MSAA of your cameras depend on Bevy's support for the backend. The UI itself needs neither. It also works without floating-point textures, but the small mip levels of world panels are then less exact.

A side of a [world panel](world-panels.md) is limited by `MAX_PANEL_SIZE` and by the device's largest 2D texture. If a document needs more GPU data than fits, the excess is left out with a warning.

## Lost devices

The plugin makes its GPU resources again when Bevy recovers a device. Your game decides whether and when that happens. Afterward:

- Show a hidden panel once to fill its texture again.
- Keep materials pointed at the current handles of the panels.
- Register game textures before the recovery. Insert images again that were created while rendering was stopped.

If you use Bevy's `RenderAssetBytesPerFrame`, a texture that waits in its queue can be missing in the first frame.
