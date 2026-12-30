// Draws quads. `common.wgsl` comes before it, and `QuadInstance` in `encode/records.rs` describes what
// a quad is.

const QUAD_BORDER: u32 = 1;
const QUAD_TILED: u32 = 2;
const QUAD_LINEAR: u32 = 4;
const QUAD_RADIAL: u32 = 8;
const QUAD_FILE: u32 = 16;
const QUAD_PIXELATED: u32 = 32;
const STORAGE_GAME: u32 = 1;
const STORAGE_LINEAR: u32 = 2;
const STORAGE_STRAIGHT: u32 = 4;
const QUAD_SLICED: u32 = 64;
const QUAD_SHADOW: u32 = 128;
const QUAD_INSET: u32 = 256;
const QUAD_GROUP: u32 = 512;
const QUAD_UNCLIPPED: u32 = 4294967295;
const QUAD_UNTRANSFORMED: u32 = 4294967295;

@group(0) @binding(2) var clips: texture_2d<u32>;
@group(0) @binding(3) var transforms: texture_2d<u32>;
@group(0) @binding(4) var image: texture_2d<f32>;
@group(0) @binding(5) var filtering: sampler;
@group(0) @binding(6) var groups: texture_2d<f32>;

// The fields of `QuadInstance`, for the fragment shader.
struct Quad {
    @location(0) @interpolate(flat) rect: vec4f,
    @location(1) @interpolate(flat) radiiX: vec4f,
    @location(2) @interpolate(flat) radiiY: vec4f,
    @location(3) @interpolate(flat) color: vec4f,
    @location(4) @interpolate(flat) clip: u32,
    @location(5) @interpolate(flat) flags: u32,
    @location(6) @interpolate(flat) data: u32,
    @location(7) @interpolate(flat) transform: u32,
    @builtin(position) pos: vec4f,
}

// A `TransformRecord`. `forward` maps the space to the document, and `inverse` the document to the
// space.
struct Transform {
    forwardX: vec2f,
    forwardY: vec2f,
    forwardOrigin: vec2f,
    inverseX: vec2f,
    inverseY: vec2f,
    inverseOrigin: vec2f,
}

fn transformRow(i: u32) -> vec4f {
    return bitcast<vec4f>(textureLoad(transforms, coords(i,textureDimensions(transforms).x), 0));
}

fn mapping(i: u32) -> Transform {
    let a = transformRow(i*3u);
    let b = transformRow(i*3u+1u);
    let c = transformRow(i*3u+2u);
    return Transform(a.xy,a.zw,b.xy,b.zw,c.xy,c.zw);
}

// Whether all words of a quad are in the table. The words of one quad can go across the end of the
// largest table that the device can hold.
fn fits(flags: u32, start: u32) -> bool {
    if flags == 0u { return true; }
    if (flags & QUAD_BORDER) != 0u { return start <= params.capacity - 20u; }
    if (flags & QUAD_GROUP) != 0u { return start <= params.capacity - 2u; }
    if (flags & QUAD_SHADOW) != 0u { return start <= params.capacity - 18u; }
    if (flags & QUAD_SLICED) != 0u { return start <= params.capacity - 10u; }
    if (flags & (QUAD_LINEAR | QUAD_RADIAL)) == 0u { return start <= params.capacity - 6u; }
    if start > params.capacity - 12u { return false; }
    let stops = word(start + 10u);
    return stops <= params.capacity && word(start + 11u) <= (params.capacity - stops) / 2u;
}

@vertex
fn vertex(@builtin(vertex_index) index: u32,
          @location(0) rect: vec4f, @location(1) rx: vec4f, @location(2) ry: vec4f,
          @location(3) color: vec4f, @location(4) info: vec4u) -> Quad {
    if (info.w != QUAD_UNTRANSFORMED && info.w >= params.capacity / 12u)
        || (info.x != QUAD_UNCLIPPED && info.x >= params.capacity / 8u)
        || !fits(info.y, info.z) {
        var empty: Quad;
        empty.pos = vec4f(0.0, 0.0, 2.0, 1.0);
        return empty;
    }
    let corner = cornerOf(index);
    var pixel = mix(rect.xy - 1.0, rect.zw + 1.0, corner);
    if info.w != QUAD_UNTRANSFORMED {
        let map = mapping(info.w);
        let margin = abs(map.inverseX) + abs(map.inverseY);
        let local = mix(rect.xy - margin, rect.zw + margin, corner);
        pixel = map.forwardX * local.x + map.forwardY * local.y + map.forwardOrigin;
    }
    return Quad(rect,rx,ry,color,info.x,info.y,info.z,info.w,position(pixel));
}

// Where a pixel of the document is in the space of a transform.
fn placeOf(transform: u32, pixel: vec2f) -> Place {
    if transform == QUAD_UNTRANSFORMED { return uprightPlace(pixel); }
    let map = mapping(transform);
    return mappedPlace(map.inverseX, map.inverseY, map.inverseOrigin, pixel);
}

// The color of a border. `outer` is how much of the pixel the outer shape covers.
fn border(quad: Quad, place: Place, outer: f32) -> vec4f {
    let pixel = place.at;
    let widths = numbers(quad.data);
    let inner = quad.rect + vec4f(widths.w, widths.x, -widths.y, -widths.z);
    let innerX = max(quad.radiiX - widths.wyyw, vec4f(0.0));
    let innerY = max(quad.radiiY - widths.xxzz, vec4f(0.0));
    var covered: f32 = saturate(outer - placedCoverage(place, inner, innerX, innerY));

    let distances = vec4f(pixel.y - quad.rect.y, quad.rect.z - pixel.x, quad.rect.w - pixel.y, pixel.x - quad.rect.x);
    // A pixel belongs to the side that it is nearest to, relative to the width of the side.
    var side: u32 = 0u;
    var nearest: f32 = 1e30;
    for (var at: u32 = 0u; at < 4u; at++) {
        if (widths[at] > 0.0 && distances[at] / widths[at] < nearest) {
            nearest = distances[at] / widths[at];
            side = at;
        }
    }
    return numbers(quad.data + 4u + side * 4u) * (covered * quad.color.a);
}

// How much of a pixel at `at` is between 0 and `length`.
fn overlap(at: f32, length: f32) -> f32 {
    return saturate(min(at + 0.5, length) - max(at - 0.5, 0.0));
}

// The two places of a tile that a pixel mixes along one axis.
struct Taps {
    at: vec2f,
    // How much of each place the tile covers.
    covered: vec2f,
    // The weight of the second place. The first has the rest.
    weight: f32,
}

// The places for a tile of `length` that repeats after `distance`, or does not repeat if that is 0.
//
// Chromium draws a tile that repeats into a picture of whole pixels first. It then scales the picture
// to the distance, with linear filtering. This gives the same result.
fn taps(at: f32, length: f32, distance: f32) -> Taps {
    var out: Taps;
    out.weight = 0.0;
    if (distance <= 0.0) {
        out.at = vec2f(clamp(at, 0.0, length));
        out.covered = vec2f(overlap(at, length));
        return out;
    }
    let count = ceil(distance);
    let texel = distance / count;
    let place = (at - floor(at / distance) * distance) / texel - 0.5;
    let first = floor(place);
    out.weight = place - first;
    let index = vec2f(select(min(first, count - 1.0), count - 1.0, first < 0.0), select(0.0, first + 1.0, first + 1.0 < count));
    out.at = clamp((index + 0.5) * texel, vec2f(0.0), vec2f(length));
    out.covered = saturate(length / texel - index);
    return out;
}

// The color of a gradient at `offset`. `stops` is the index of the first word of its stops.
fn gradientColor(stops: u32, count: u32, offset: f32) -> vec4f {
    var low: u32 = 0u;
    var high: u32 = count;
    while (low < high) {
        let middle = (low + high) / 2u;
        if (number(stops + middle * 2u) > offset) { high = middle; }
        else { low = middle + 1u; }
    }
    let after = min(low, count - 1u);
    let before = select(low - 1u, 0u, low == 0u);
    var a: vec4f = unpack4x8unorm(word(stops + before * 2u + 1u));
    var b: vec4f = unpack4x8unorm(word(stops + after * 2u + 1u));
    a = vec4f(a.rgb * a.a, a.a);
    b = vec4f(b.rgb * b.a, b.a);
    if (before == after) { return a; }
    let start = number(stops + before * 2u);
    let to = number(stops + after * 2u);
    return mix(a, b, saturate((offset - start) / (to - start)));
}

// The place for tiles without gaps, of which the sampler blends the edges.
fn seamlessTaps(at: f32, distance: f32) -> Taps {
    var out: Taps;
    // A pixel exactly between two tiles shows the first of them, as in Chromium.
    let local = at - 0.001;
    out.at = vec2f(local - floor(local / distance) * distance);
    out.covered = vec2f(1.0);
    out.weight = 0.0;
    return out;
}

// A texel of an image, as a document stores colors. The image can store them in another form.
fn gameTexel(index: vec2f, texels: vec2f, level: u32) -> vec4f {
    let inside = vec2i(clamp(index, vec2f(0.0), texels - 1.0));
    let stored = textureLoad(image, inside, i32(level));
    // A NaN becomes 0, because every comparison with it is false.
    let color = select(vec4f(0.0), min(stored, vec4f(1.0)), stored > vec4f(0.0));
    var rgb = color.rgb;
    var straight = (params.encoding & STORAGE_STRAIGHT) != 0u;
    if !straight { rgb = min(rgb, vec3f(color.a)); }
    if (params.encoding & STORAGE_LINEAR) != 0u {
        if !straight && color.a > 0.0 { rgb = saturate(rgb / color.a); }
        rgb = srgbEncode(rgb);
        straight = true;
    }
    return vec4f(select(rgb, rgb * color.a, straight), color.a);
}

// The color of a game's texture at `uv`, blended from four texels. This cannot be left to the sampler:
// each texel has to be converted before they are blended. Otherwise the colors of transparent texels
// would show at the edges.
fn gameColor(uv: vec2f, repeats: vec2<bool>, level: u32) -> vec4f {
    let texels = vec2f(textureDimensions(image, level));
    let place = uv * texels - 0.5;
    let first = floor(place);
    let weight = place - first;
    var color = vec4f(0.0);
    for (var corner = 0u; corner < 4u; corner++) {
        let step = cornerOf(corner);
        let index = first + step;
        // Wraps by the center of the texel, because a GPU can compute `texels / texels` as a little
        // less than 1.
        let wrapped = select(index, index - floor((index + 0.5) / texels) * texels, repeats);
        let share = mix(1.0 - weight, weight, step);
        color += gameTexel(wrapped, texels, level) * share.x * share.y;
    }
    return color;
}

// The color of an image file at `uv`. The texture can also be one of a game, whose colors can be larger
// than their alpha.
fn fileTexel(uv: vec2f, level: f32) -> vec4f {
    let color = textureSampleLevel(image, filtering, uv, level);
    return vec4f(min(color.rgb, vec3f(color.a)), color.a);
}

// The color of an image at the place `at`. The image is drawn in the size `size`. `enlarged` is how
// many pixels of the document one pixel of the space is long. `repeats` says along which axes the
// image continues at its other end. `shown` is the part of the image that shows, as edges.
fn fileColor(pixelated: bool, at: vec2f, size: vec2f, enlarged: vec2f, repeats: vec2<bool>, shown: vec4f) -> vec4f {
    let pixels = vec2f(textureDimensions(image));
    let reduced = pixels / size;
    if pixelated {
        // A pixel exactly between two texels shows the first of them, as in Chromium.
        let texel = at * reduced - 0.001;
        if (params.encoding & STORAGE_GAME) != 0u { return gameTexel(floor(texel), pixels, 0u); }
        return fileTexel(texel / pixels, 0.0);
    }
    let shrunk = reduced / enlarged;
    let level = clamp(floor(log2(min(shrunk.x, shrunk.y))), 0.0, f32(params.levels - 1u));
    let first = floor(shown.xy * reduced + 0.01);
    let last = ceil(shown.zw * reduced - 0.01);
    // Half a texel inside of the part that shows, the sampler does not read a texel outside of it.
    let margin = min((last - first) * 0.5, vec2f(0.5 * exp2(level)));
    let within = clamp(at * reduced, first + margin, last - margin) / reduced;
    let uv = select(within, at, repeats) / size;
    if (params.encoding & STORAGE_GAME) != 0u { return gameColor(uv, repeats, u32(level)); }
    return fileTexel(uv, level);
}

// How much of a pixel a tile covers along one axis of a transformed space. Only an edge of the tile
// that is inside of the shape, which reaches from `first` to `last`, is smoothed.
fn tileCoverage(at: f32, slope: vec2f, length: f32, first: f32, last: f32) -> f32 {
    return bandCoverage(at, slope, select(-1e9, 0.0, first < 0.0), select(1e9, length, last > length));
}

// The color of the tiles of a quad.
fn tiles(quad: Quad, place: Place) -> vec4f {
    let pixel = place.at;
    let tile = numbers(quad.data);
    let file = (quad.flags & QUAD_FILE) != 0u;
    let local = pixel - tile.xy;
    let distance = vec2f(number(quad.data + 4u), number(quad.data + 5u));
    // With a gap along one axis, Chromium draws the tile into a picture. See `taps`.
    var seamless: vec2<bool> = distance == tile.zw;
    if (!file || any(distance > tile.zw)) { seamless = vec2<bool>(false); }
    var x = taps(local.x, tile.z, distance.x);
    if seamless.x { x = seamlessTaps(local.x, distance.x); }
    var y = taps(local.y, tile.w, distance.y);
    if seamless.y { y = seamlessTaps(local.y, distance.y); }
    if (quad.transform != QUAD_UNTRANSFORMED) {
        let shape = quad.rect - tile.xyxy;
        if (distance.x <= 0.0) { x.covered = vec2f(tileCoverage(local.x, vec2f(place.dx.x, place.dy.x), tile.z, shape.x, shape.z)); }
        if (distance.y <= 0.0) { y.covered = vec2f(tileCoverage(local.y, vec2f(place.dx.y, place.dy.y), tile.w, shape.y, shape.w)); }
    }
    // How many pixels of the document one pixel of the space is long.
    var enlarged: vec2f = vec2f(1.0);
    if (quad.transform != QUAD_UNTRANSFORMED) { enlarged = vec2f(length(mapping(quad.transform).forwardX), length(mapping(quad.transform).forwardY)); }
    var size: vec2f = tile.zw;
    var start: vec2f = vec2f(0.0);
    if ((quad.flags & QUAD_SLICED) != 0u) {
        let part = numbers(quad.data + 6u);
        let perPixel = tile.zw / part.zw;
        start = part.xy * perPixel;
        size = params.imageSize * perPixel;
        seamless = vec2<bool>(false);
    }
    var color: vec4f = vec4f(0.0);
    for (var corner: u32 = 0u; corner < 4u; corner++) {
        let column = corner & 1u;
        var row: u32 = corner >> 1u;
        var weight: f32 = select(x.weight, 1.0-x.weight, column == 0u) * select(y.weight, 1.0-y.weight, row == 0u);
        weight *= x.covered[column] * y.covered[row];
        if (weight <= 0.0) { continue; }
        let at = vec2f(x.at[column], y.at[row]);
        if (file) {
            let pixelated = (quad.flags & QUAD_PIXELATED) != 0u;
            var shown: vec4f = vec4f(max(quad.rect.xy - tile.xy, vec2f(0.0)), min(quad.rect.zw - tile.xy, tile.zw));
            if (any(distance > vec2f(0.0)) || (quad.flags & QUAD_SLICED) != 0u) { shown = vec4f(0.0, 0.0, tile.zw); }
            shown += start.xyxy;
            color += fileColor(pixelated, start + at, size, enlarged, seamless, shown) * weight;
            continue;
        }
        if ((quad.flags & (QUAD_LINEAR | QUAD_RADIAL)) == 0u) {
            color += quad.color * weight;
            continue;
        }
        let line = numbers(quad.data + 6u);
        let offset = select(length((at-line.xy)*line.zw),dot(at,line.xy)+line.z,(quad.flags & QUAD_LINEAR) != 0u);
        color += gradientColor(word(quad.data + 10u), word(quad.data + 11u), offset) * weight;
    }
    return color;
}

// How many standard deviations a blur reaches.
const BLUR_REACH: f32 = 3.0;

// How much of a blur is before the point that is `at` standard deviations from its center. Like
// Chromium for shadows, this uses a quadratic B-spline and not a Gaussian.
fn blurBefore(at: f32) -> f32 {
    var x: f32 = clamp(abs(at) * 0.5, 0.0, 1.5);
    let beyond = select(0.5 - x * (0.75 - x * x / 3.0), (1.5 - x) * (1.5 - x) * (1.5 - x) / 6.0, x > 0.5);
    return select(beyond,1.0-beyond,at>0.0);
}

// How far a round corner moves the side of a shape inward, on the row that is `at` from the top or
// bottom of the shape.
fn cornerInset(radii: vec2f, at: f32) -> f32 {
    if (at >= radii.y || radii.x <= 0.0 || radii.y <= 0.0) { return 0.0; }
    var y: f32 = 1.0 - max(at, 0.0) / radii.y;
    return radii.x * (1.0 - sqrt(max(1.0 - y * y, 0.0)));
}

// Into how many rows a blurred shape with round corners is cut.
const BLUR_ROWS: i32 = 24;

// How much of a blurred shape shows at a pixel. A shape with round corners is cut into rows. Each row is
// blurred exactly along x, and weighted by the blur along y.
fn blurred(quad: Quad, rect: vec4f, pixel: vec2f, sigma: vec2f) -> f32 {
    let reach = BLUR_REACH * sigma;
    let top = max(rect.y, pixel.y - reach.y);
    let bottom = min(rect.w, pixel.y + reach.y);
    if (top >= bottom || pixel.x <= rect.x - reach.x || pixel.x >= rect.z + reach.x) { return 0.0; }
    let across = blurBefore((rect.z - pixel.x) / sigma.x) - blurBefore((rect.x - pixel.x) / sigma.x);
    if (all(quad.radiiX <= vec4f(0.0))) { return across * (blurBefore((bottom - pixel.y) / sigma.y) - blurBefore((top - pixel.y) / sigma.y)); }
    let height = (bottom - top) / f32(BLUR_ROWS);
    var before: f32 = blurBefore((top - pixel.y) / sigma.y);
    var total: f32 = 0.0;
    for (var row: i32 = 0; row < BLUR_ROWS; row++) {
        var y: f32 = top + (f32(row) + 0.5) * height;
        let fromTop = y - rect.y;
        let fromBottom = rect.w - y;
        let left = rect.x + max(cornerInset(vec2f(quad.radiiX.x, quad.radiiY.x), fromTop), cornerInset(vec2f(quad.radiiX.w, quad.radiiY.w), fromBottom));
        let right = rect.z - max(cornerInset(vec2f(quad.radiiX.y, quad.radiiY.y), fromTop), cornerInset(vec2f(quad.radiiX.z, quad.radiiY.z), fromBottom));
        let after = blurBefore((top + f32(row + 1) * height - pixel.y) / sigma.y);
        total += (blurBefore((right - pixel.x) / sigma.x) - blurBefore((left - pixel.x) / sigma.x)) * (after - before);
        before = after;
    }
    return total;
}

// The color of a shadow. The box cuts out an outer shadow, and holds an inset one.
fn shadow(quad: Quad, place: Place) -> vec4f {
    let cut = placedCoverage(place, numbers(quad.data + 4u), numbers(quad.data + 8u), numbers(quad.data + 12u));
    let inset = (quad.flags & QUAD_INSET) != 0u;
    var shown: f32 = select(1.0-cut, cut, inset);
    if (shown <= 0.0) { return vec4f(0.0); }
    let rect = numbers(quad.data);
    let sigma = vec2f(number(quad.data + 16u), number(quad.data + 17u));
    var covered: f32;
    if all(sigma > vec2f(0.0)) { covered = blurred(quad, rect, place.at, sigma); }
    else { covered = placedCoverage(place, rect, quad.radiiX, quad.radiiY); }
    return quad.color * (shown * (select(covered,1.0-covered,inset)));
}

@fragment
fn fragment(quad: Quad) -> @location(0) vec4f {
    let pixel = quad.pos.xy + params.origin;
    if (quad.flags & QUAD_GROUP) != 0u {
        if any(pixel < quad.rect.xy) || any(pixel >= quad.rect.zw) { return vec4f(0.0); }
        let texel = vec2u(pixel - quad.rect.xy) + vec2u(word(quad.data), word(quad.data + 1u));
        if any(texel >= textureDimensions(groups)) { return vec4f(0.0); }
        return textureLoad(groups, texel, 0) * quad.color.a;
    }
    var clipped = 1.0;
    if quad.clip != QUAD_UNCLIPPED {
        let w = textureDimensions(clips).x;
        let rect = bitcast<vec4f>(textureLoad(clips, coords(quad.clip*2u,w),0));
        if any(pixel < rect.xy) || any(pixel >= rect.zw) { return vec4f(0.0); }
        let chain = textureLoad(clips, coords(quad.clip*2u+1u,w),0).x;
        clipped = clipCoverage(chain, pixel);
        if clipped <= 0.0 { return vec4f(0.0); }
    }
    let at = placeOf(quad.transform, pixel);
    if (quad.flags & QUAD_SHADOW) != 0u { return shadow(quad, at) * clipped; }
    let covered = placedCoverage(at, quad.rect, quad.radiiX, quad.radiiY);
    if (quad.flags & QUAD_BORDER) != 0u { return border(quad, at, covered) * clipped; }
    if (quad.flags & QUAD_TILED) != 0u {
        let colored = (quad.flags & (QUAD_LINEAR | QUAD_RADIAL | QUAD_FILE)) == 0u;
        return tiles(quad, at) * (covered * clipped * select(quad.color.a,1.0,colored));
    }
    return quad.color * (covered * clipped);
}
