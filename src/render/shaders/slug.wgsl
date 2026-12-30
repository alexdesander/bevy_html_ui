// Glyph coverage with the Slug algorithm, derived from the reference shaders at
// https://github.com/EricLengyel/Slug, which are under the MIT License:
//
// Copyright 2017 by Eric Lengyel
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

@group(0) @binding(2) var blobs: texture_2d<u32>;

// A word of the glyphs. `render/glyph` describes the format.
fn blob(i: u32) -> u32 {
    return textureLoad(blobs, coords(i / 4u, textureDimensions(blobs).x), 0)[i % 4u];
}

const SLUG_HEADER_WORDS: u32 = 10;
const SLUG_HORIZONTAL_BANDS_SHIFT: u32 = 8;
const SLUG_VERTICAL_BANDS_SHIFT: u32 = 16;
const SLUG_BAND_OFFSET_SHIFT: u32 = 12;
const SLUG_BAND_COUNT_MASK: u32 = 4095;
const SLUG_MAX_BANDS: u32 = 32;
const SLUG_MAX_CURVES_PER_BAND: u32 = 1024;
const SLUG_MAX_STOPS: u32 = 32;
const SLUG_PAINT_HEADER_WORDS: u32 = 12;
const SLUG_PAINT_STOP_WORDS: u32 = 5;
const SLUG_PAINT_EXTEND_SHIFT: u32 = 4;
const SLUG_PAINT_STOPS_SHIFT: u32 = 8;
const SLUG_PAINT_RADIAL: u32 = 2;
const SLUG_PAINT_SWEEP: u32 = 3;
const SLUG_EXTEND_REPEAT: u32 = 1;
const SLUG_EXTEND_REFLECT: u32 = 2;

// Which roots of a curve count, from the signs of the y coordinates of its points: bit 0 for the first
// root, and bit 8 for the second.
fn slugRootCode(y1: f32, y2: f32, y3: f32) -> u32 {
    let i1 = bitcast<u32>(y1) >> 31u;
    let i2 = bitcast<u32>(y2) >> 30u;
    let i3 = bitcast<u32>(y3) >> 29u;

    var shift: u32 = (i2 & 2u) | (i1 & ~2u);
    shift = (i3 & 4u) | (shift & ~4u);

    return (0x2E74u >> shift) & 0x0101u;
}

// The two x coordinates at which a curve crosses the line y = 0. The points of the curve are relative
// to the sample. A curve that bends less than `threshold` is taken as straight.
fn slugSolve(p1: vec2f, p2: vec2f, p3: vec2f, threshold: f32) -> vec2f {
    let a = p1 - p2 * 2.0 + p3;
    let b = p1 - p2;
    var t1 = 0.0;
    var t2 = 0.0;
    if abs(a.y) < threshold {
        if b.y != 0.0 { t1 = p1.y * (0.5 / b.y); }
        t2 = t1;
    } else {
        let d = sqrt(max(b.y * b.y - a.y * p1.y, 0.0));
        t1 = (b.y - d) / a.y;
        t2 = (b.y + d) / a.y;
    }
    return vec2f((a.x * t1 - b.x * 2.0) * t1 + p1.x, (a.x * t2 - b.x * 2.0) * t2 + p1.x);
}

// A point of a curve: two signed numbers of 16 bits.
fn slugPoint(word: u32) -> vec2f {
    return vec2f(f32(i32(word << 16u) >> 16u), f32(i32(word) >> 16u));
}

// How much of a pixel the curves of one band cover along one axis, and how much that result counts.
fn slugBand(glyph: u32, points: u32, header: u32, point: vec2f, pixelsPerUnit: f32, threshold: f32,
                       vertical: bool) -> vec2f {
    let count = min(header & SLUG_BAND_COUNT_MASK, SLUG_MAX_CURVES_PER_BAND);
    let first = header >> SLUG_BAND_OFFSET_SHIFT;
    var coverage: f32 = 0.0;
    var weight: f32 = 0.0;
    for (var index: u32 = 0; index < count; index++) {
        let entry = first + index;
        let curve = points + ((blob(glyph + (entry >> 1u)) >> ((entry & 1u) << 4u)) & 0xFFFFu);
        var p1: vec2f = slugPoint(blob(curve + 0)) - point;
        var p2: vec2f = slugPoint(blob(curve + 1)) - point;
        var p3: vec2f = slugPoint(blob(curve + 2)) - point;
        if (vertical) {
            p1 = p1.yx;
            p2 = p2.yx;
            p3 = p3.yx;
        }

        // The curves are sorted by their largest x, from high to low. No later one reaches the pixel.
        if (max(max(p1.x, p2.x), p3.x) * pixelsPerUnit < -0.5) { break; }
        let code = slugRootCode(p1.y, p2.y, p3.y);
        if (code != 0u) {
            let r = slugSolve(p1, p2, p3, threshold) * pixelsPerUnit;
            if ((code & 1u) != 0u) {
                coverage += saturate(r.x + 0.5);
                weight = max(weight, saturate(1.0 - abs(r.x) * 2.0));
            }
            if (code > 1u) {
                coverage -= saturate(r.y + 0.5);
                weight = max(weight, saturate(1.0 - abs(r.y) * 2.0));
            }
        }
    }
    return vec2f(coverage, weight);
}

// How much of a pixel the glyph with the index `glyph` covers. `flags` is the first word of the glyph,
// and `emsPerPixel` the size of a pixel in em.
fn slugRender(glyph: u32, flags: u32, banding: vec4f, em: vec2f, emsPerPixel: vec2f) -> f32 {
    let bandMax = vec2u(
        min((flags >> SLUG_VERTICAL_BANDS_SHIFT) & 0xFFu, SLUG_MAX_BANDS - 1),
        min((flags >> SLUG_HORIZONTAL_BANDS_SHIFT) & 0xFFu, SLUG_MAX_BANDS - 1));
    let bandIndex = clamp(vec2i(em * banding.xy + banding.zw), vec2i(0, 0), vec2i(bandMax));

    // The number is a power of two. Changing the exponent bits gives its exact reciprocal.
    let emPerUnit = bitcast<f32>(blob(glyph + 1));
    let unitsPerEm = bitcast<f32>(0x7F000000u - blob(glyph + 1));
    let point = em * unitsPerEm;
    let pixelsPerUnit = (1.0 / emsPerPixel) * emPerUnit;
    let threshold = unitsPerEm * (1.0 / 65536.0);

    let headers = glyph + SLUG_HEADER_WORDS;
    let points = headers + (bandMax.x + bandMax.y + 2);
    let x = slugBand(glyph, points, blob(headers + u32(bandIndex.y)), point, pixelsPerUnit.x, threshold, false);
    let y = slugBand(glyph, points, blob(headers + bandMax.y + 1 + u32(bandIndex.x)), point, pixelsPerUnit.y, threshold, true);
    let xcov = x.x;
    let ycov = -y.x;

    let weighted = abs(xcov * x.y + ycov * y.y) / max(x.y + y.y, 1.0 / 65536.0);
    return saturate(max(weighted, min(abs(xcov), abs(ycov))));
}

// The premultiplied color of a stop. `mask` has a bit for each stop that takes the color of the text.
fn slugStop(stop: u32, index: u32, mask: u32, foreground: vec3f) -> vec4f {
    let alpha = bitcast<f32>(blob(stop + 4));
    let rgb = select(vec3f(bitcast<f32>(blob(stop + 1)), bitcast<f32>(blob(stop + 2)), bitcast<f32>(blob(stop + 3))), foreground, ((mask >> index) & 1u) != 0u);
    return vec4f(rgb * alpha, alpha);
}

// The color of a gradient of a color glyph at the place `em`. `foreground` is the color of the text, and
// its alpha fades the whole gradient.
fn slugPaint(paint: u32, em: vec2f, foreground: vec4f) -> vec4f {
    let header = blob(paint + 0);
    let kind = header & 0xFu;
    let extend = (header >> SLUG_PAINT_EXTEND_SHIFT) & 0xFu;
    let count = min((header >> SLUG_PAINT_STOPS_SHIFT) & 0xFFu, SLUG_MAX_STOPS);
    let g = vec2f(
        bitcast<f32>(blob(paint + 1)) * em.x + bitcast<f32>(blob(paint + 2)) * em.y + bitcast<f32>(blob(paint + 3)),
        bitcast<f32>(blob(paint + 4)) * em.x + bitcast<f32>(blob(paint + 5)) * em.y + bitcast<f32>(blob(paint + 6)));
    var t: f32 = g.x;
    if (kind == SLUG_PAINT_RADIAL) {
        let c1 = vec2f(bitcast<f32>(blob(paint + 7)), bitcast<f32>(blob(paint + 8)));
        let r0 = bitcast<f32>(blob(paint + 9));
        let dr = bitcast<f32>(blob(paint + 10)) - r0;
        let a = c1.x * c1.x + c1.y * c1.y - dr * dr;
        let b = g.x * c1.x + g.y * c1.y + r0 * dr;
        let c = g.x * g.x + g.y * g.y - r0 * r0;
        var found: bool = false;
        if (abs(a) <= 1e-6 * max(c1.x * c1.x + c1.y * c1.y, dr * dr)) {
            if (b != 0.0) {
                t = c / (2.0 * b);
                found = r0 + t * dr >= 0.0;
            }
        }
        else {
            let discriminant = b * b - a * c;
            if (discriminant >= 0.0) {
                let root = sqrt(discriminant);
                let t1 = (b + root) / a;
                let t2 = (b - root) / a;
                // Of the circles through this point whose radius is not negative, the one with the
                // largest t counts.
                let high = max(t1, t2);
                let low = min(t1, t2);
                if (r0 + high * dr >= 0.0)
                {
                    t = high;
                    found = true;
                }
                else if (r0 + low * dr >= 0.0)
                {
                    t = low;
                    found = true;
                }
            }
        }
        if (!found) { return vec4f(0.0); }
    }
    else if (kind == SLUG_PAINT_SWEEP) {
        var angle = 0.0;
        if g.x != 0.0 || g.y != 0.0 { angle = atan2(g.y, g.x) * (0.5 / 3.14159265358979); }
        if (angle < 0.0) { angle += 1.0; }
        t = (angle - bitcast<f32>(blob(paint + 7))) * bitcast<f32>(blob(paint + 8));
    }
    if (abs(t) > 1e30) { return vec4f(0.0); }
    if (extend == SLUG_EXTEND_REPEAT) {
        t -= floor(t);
    }
    else if (extend == SLUG_EXTEND_REFLECT) {
        let period = t - floor(t * 0.5) * 2.0;
        t = select(period, 2.0 - period, period > 1.0);
    }

    var straight = vec3f(0.0);
    if foreground.a > 0.0 { straight = saturate(foreground.rgb / foreground.a); }
    let mask = blob(paint + 11);
    let stops = paint + SLUG_PAINT_HEADER_WORDS;
    var start: vec4f = slugStop(stops, 0u, mask, straight);
    var low: f32 = bitcast<f32>(blob(stops + 0));
    var color: vec4f = start;
    // The offsets ascend. No segment counts after one that starts beyond t.
    for (var index: u32 = 1u; index < count && t >= low; index++) {
        let stop = stops + index * SLUG_PAINT_STOP_WORDS;
        let high = bitcast<f32>(blob(stop + 0));
        let to = slugStop(stop, index, mask, straight);
        var fraction = 1.0;
        if high > low { fraction = saturate((t - low) / (high - low)); }
        color = start + (to - start) * fraction;
        start = to;
        low = high;
    }
    return saturate(color * foreground.a);
}
