// Draws glyphs. `common.wgsl` and `slug.wgsl` come before it, and `render/text/records.rs` describes the
// instances and blocks.

@group(0) @binding(3) var blocks: texture_2d<u32>;
@group(0) @binding(4) var atlas: texture_2d_array<f32>;
@group(0) @binding(5) var filtering: sampler;

const BITMAP: u32 = 1;
const BITMAP_PAGE_SHIFT: u32 = 8;
const COLOR_LAYER: u32 = 1;

struct Varyings {
    @builtin(position) pos: vec4f,
    // The place in the glyph: in em for an outline, and from 0 to 1 for a bitmap.
    @location(0) em: vec2f,
    // For an outline, the scale and the offset from em to its bands. For a bitmap, those from `em` to
    // the page of the atlas.
    @location(1) @interpolate(flat) banding: vec4f,
    // The index of the glyph, the first word of the glyph, the index of its paint, and the flags of the
    // instance.
    @location(2) @interpolate(flat) glyph: vec4u,
    @location(3) @interpolate(flat) color: vec4f,
    // The rectangle and the chain of the clip.
    @location(4) @interpolate(flat) clip: vec4f,
    @location(5) @interpolate(flat) chain: u32,
}

// A texel of the table of blocks. A `BlockRecord` has six of them.
fn blockRow(i: u32) -> vec4f {
    return bitcast<vec4f>(textureLoad(blocks, coords(i,textureDimensions(blocks).x), 0));
}

// A word of the glyphs as a number.
fn value(i: u32) -> f32 {
    return bitcast<f32>(blob(i));
}

@vertex
fn vertex(@builtin(vertex_index) index: u32,
          @location(0) color: vec4f, @location(1) axes: vec4f,
          @location(2) origin: vec2f, @location(3) ids: vec2u,
          @location(4) info: vec4u) -> Varyings {
    if info.x >= params.capacity / 24u || any(ids >= vec2u(params.glyphLimit)) {
        var empty: Varyings;
        empty.pos = vec4f(0.0, 0.0, 2.0, 1.0);
        return empty;
    }
    let block = info.x * 6u;
    let m0 = blockRow(block);
    let m1 = blockRow(block+1u);
    let glyph = ids.x;
    let flags = blob(glyph);
    let lo = vec2f(value(glyph+2u),value(glyph+3u));
    let hi = vec2f(value(glyph+4u),value(glyph+5u));
    let corner = cornerOf(index);
    var em = mix(lo,hi,corner);
    var local = origin + axes.xy * em.x + axes.zw * em.y;

    // Makes the box of the glyph larger by half a pixel on each side, so that it holds all pixels that
    // the glyph is smoothed into. The box can be turned or slanted.
    let det = axes.x * axes.w - axes.z * axes.y;
    if det != 0.0 {
        let x = vec2f(axes.w,-axes.z) / det;
        let y = vec2f(-axes.y,axes.x) / det;
        let sign = corner * 2.0 - 1.0;
        let normal = normalize(x) * sign.x + normalize(y) * sign.y;
        let n = normalize(normal);
        let extent = length(vec2f(dot(m0.xy,n), dot(m1.xy,n)) * params.viewport);
        if extent > 0.0 {
            let d = normal / extent;
            local += d;
            em += vec2f(dot(x,d),dot(y,d));
        }
    }

    let point = vec4f(local,0.0,1.0);
    let pixel = (vec2f(dot(m0,point), dot(m1,point)) + 1.0) * 0.5 * params.viewport;
    var banding = vec4f(value(glyph+6u),value(glyph+7u),value(glyph+8u),value(glyph+9u));
    if (flags & BITMAP) != 0u {
        em = (em - lo) / (hi - lo);
        banding = vec4f(banding.xy * (hi-lo), lo * banding.xy + banding.zw);
    }
    return Varyings(position(pixel),em,banding,vec4u(glyph,flags,ids.y,info.y),color,blockRow(block+5u),info.z);
}

@fragment
fn fragment(input: Varyings) -> @location(0) vec4f {
    let dx = dpdx(input.em);
    let dy = dpdy(input.em);
    let pixel = input.pos.xy + params.origin;
    if any(pixel < input.clip.xy) || any(pixel >= input.clip.zw) { return vec4f(0.0); }
    var color = input.color;
    if (input.glyph.y & BITMAP) != 0u {
        if any(input.em < vec2f(0.0)) || any(input.em > vec2f(1.0)) { return vec4f(0.0); }
        let scale = input.banding.xy;
        let uv = input.em * scale + input.banding.zw;
        let page = input.glyph.y >> BITMAP_PAGE_SHIFT;
        color = textureSampleGrad(atlas, filtering, uv, page, dx * scale, dy * scale) * color.a;
    } else {
        let coverage = slugRender(input.glyph.x, input.glyph.y, input.banding, input.em, abs(dx)+abs(dy));
        if input.glyph.z != 0u { color = slugPaint(input.glyph.z,input.em,color); }
        color *= coverage;
    }
    if (input.glyph.w & COLOR_LAYER) != 0u && color.a > 0.0 {
        color = vec4f(srgbEncode(saturate(color.rgb / color.a)) * color.a, color.a);
    }
    if input.chain != 0u { color *= clipCoverage(input.chain,pixel); }
    return color;
}
