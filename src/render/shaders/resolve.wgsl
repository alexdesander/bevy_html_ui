// Turns the texture of a document into a panel with all its mip levels. `gpu/panel_image.rs` runs one
// pass for each level, which draws one large triangle.

@group(0) @binding(0) var source: texture_2d<f32>;

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(vec2f(f32(i & 1u), f32(i >> 1u)) * 4.0 - 1.0, 0.0, 1.0);
}

// Converts a color from premultiplied sRGB-encoded to premultiplied linear.
fn linear(color: vec4f) -> vec4f {
    if color.a == 0.0 { return vec4f(0.0); }
    let x = saturate(color.rgb / color.a);
    let rgb = select(pow((x + 0.055) / 1.055, vec3f(2.4)), x / 12.92, x <= vec3f(0.04045));
    return vec4f(rgb * color.a, color.a);
}

// The full size of the panel, from the document.
@fragment
fn base(@builtin(position) p: vec4f) -> @location(0) vec4f {
    return linear(textureLoad(source, vec2u(p.xy), 0));
}

// Each smaller level goes to the panel, and to the texture that the next level is made from.
struct Targets {
    @location(0) panel: vec4f,
    @location(1) scratch: vec4f,
}

// The average of the pixels of `source` that a pixel of the next smaller level covers. `document` says
// whether `source` is the document.
fn average(pixel: vec2u, document: bool) -> Targets {
    // With an odd size, a pixel covers a part of a texel. Both grids are scaled so that all edges are
    // whole numbers, and the parts are exact.
    let src = textureDimensions(source);
    let size = max(src / 2u, vec2u(1u));
    let lo = pixel * src;
    let hi = lo + src;
    let end = (hi + size - 1u) / size;
    var sum = vec4f(0.0);
    for (var y = pixel.y * 2u; y < end.y; y++) {
        for (var x = pixel.x * 2u; x < end.x; x++) {
            let edge = vec2u(x, y) * size;
            let overlap = min(hi, edge + size) - max(lo, edge);
            var color = textureLoad(source, vec2u(x, y), 0);
            if document { color = linear(color); }
            sum += color * f32(overlap.x * overlap.y);
        }
    }
    let result = sum / f32(src.x * src.y);
    return Targets(result, result);
}

// The first smaller level, from the document.
@fragment
fn first(@builtin(position) p: vec4f) -> Targets {
    return average(vec2u(p.xy), true);
}

// Every further level, from the copy of the level before.
@fragment
fn mip(@builtin(position) p: vec4f) -> Targets {
    return average(vec2u(p.xy), false);
}
