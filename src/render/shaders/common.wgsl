// What the shaders for quads and for glyphs share: the parameters, reading the words, and how much of
// a pixel a shape covers. It is put in front of both.
//
// The edges of all shapes are smoothed. A pixel takes as much of the color as the shape covers of it.

// The parameters of a draw call, which `gpu/params.rs` fills in.
struct Params {
    // The size of the document in pixels.
    viewport: vec2f,
    // What to add to a pixel of the target to get the pixel of the document.
    origin: vec2f,
    // The size of the target in pixels.
    extent: vec2f,
    // The number of mip levels of the image. WebGL2 cannot ask a texture for it.
    levels: u32,
    // How the image stores its colors, as bits of STORAGE_GAME and the others in `ui.wgsl`.
    encoding: u32,
    // The size of the image in pixels. The texture can be smaller.
    imageSize: vec2f,
    // How many words the largest table holds. What an index beyond it names was left out.
    capacity: u32,
    // How many words of glyphs are on the GPU.
    glyphLimit: u32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var data: texture_2d<u32>;

// The clip space position of a pixel of the document.
fn position(pixel: vec2f) -> vec4f {
    let clip = (pixel - params.origin) / params.extent * 2.0 - 1.0;
    return vec4f(clip.x, -clip.y, 0.0, 1.0);
}

// The corner of the unit square that a vertex is at.
fn cornerOf(index: u32) -> vec2f {
    return vec2f(f32(index & 1u), f32(index >> 1u));
}

fn srgbEncode(rgb: vec3f) -> vec3f {
    return select(1.055 * pow(rgb, vec3f(1.0 / 2.4)) - 0.055, rgb * 12.92, rgb <= vec3f(0.0031308));
}

// Where the texel with this index is in a table that is `width` texels wide.
fn coords(index: u32, width: u32) -> vec2u {
    return vec2u(index % width, index / width);
}

// A word of the table that `encode/data.rs` describes.
fn word(i: u32) -> u32 {
    return textureLoad(data, coords(i / 4u, textureDimensions(data).x), 0)[i % 4u];
}

fn number(i: u32) -> f32 {
    return bitcast<f32>(word(i));
}

fn numbers(i: u32) -> vec4f {
    return vec4f(number(i), number(i+1u), number(i+2u), number(i+3u));
}

// How much of a pixel is inside of a straight edge. The edge is `distance` pixels from the center of
// the pixel, and the distance is negative if the center is inside. `normal` is the absolute value of
// the unit normal of the edge.
fn edgeCoverage(distance: f32, normal: vec2f) -> f32 {
    let a = max(normal.x, normal.y);
    let b = min(normal.x, normal.y);
    let u = (a + b) * 0.5 - distance;
    if (u <= 0.0) { return 0.0; }
    if (u >= a + b) { return 1.0; }
    if (b < 1e-4) { return saturate(u / a); }
    if (u < b) { return u * u / (2.0 * a * b); }
    if (u <= a) { return (u - b * 0.5) / a; }
    let rest = a + b - u;
    return 1.0 - rest * rest / (2.0 * a * b);
}

// A curve with a small radius bends within one pixel. So a pixel is measured in this many parts along
// each side, and each part takes the curve as straight.
const CORNER_PARTS: i32 = 4;

// How much of a pixel is inside of a round corner. `local` is the center of the pixel, measured from
// the center of the ellipse toward the corner.
fn cornerCoverage(local: vec2f, radii: vec2f) -> f32 {
    // A zero radius would divide 0 by 0 below.
    if (radii.x <= 0.0 || radii.y <= 0.0) { return 1.0; }
    let farthest = (local + 0.5) / radii;
    if (farthest.x <= 0.0 || farthest.y <= 0.0 || dot(farthest, farthest) <= 1.0) { return 1.0; }
    let nearest = max(local - 0.5, vec2f(0.0)) / radii;
    if (dot(nearest, nearest) >= 1.0) { return 0.0; }
    var covered: f32 = 0.0;
    for (var row: i32 = 0; row < CORNER_PARTS; row++) {
        for (var column: i32 = 0; column < CORNER_PARTS; column++) {
            let part = local + (vec2f(f32(column), f32(row)) + 0.5) / f32(CORNER_PARTS) - 0.5;
            if (part.x <= 0.0 || part.y <= 0.0) {
                covered += 1.0;
                continue;
            }
            let scaled = part / radii;
            let gradient = scaled / radii;
            let k1 = length(scaled);
            let k2 = length(gradient);
            covered += edgeCoverage(k1 * (k1 - 1.0) / k2 * f32(CORNER_PARTS), gradient / k2);
        }
    }
    return covered / f32(CORNER_PARTS * CORNER_PARTS);
}

// How much of a pixel is inside of a rounded rectangle.
fn coverage(pixel: vec2f, rect: vec4f, radiiX: vec4f, radiiY: vec4f) -> f32 {
    let overlap = saturate(min(pixel + 0.5, rect.zw) - max(pixel - 0.5, rect.xy));
    var covered: f32 = overlap.x * overlap.y;
    covered = min(covered, cornerCoverage(vec2f(rect.x + radiiX.x - pixel.x, rect.y + radiiY.x - pixel.y), vec2f(radiiX.x, radiiY.x)));
    covered = min(covered, cornerCoverage(vec2f(pixel.x - (rect.z - radiiX.y), rect.y + radiiY.y - pixel.y), vec2f(radiiX.y, radiiY.y)));
    covered = min(covered, cornerCoverage(vec2f(pixel.x - (rect.z - radiiX.z), pixel.y - (rect.w - radiiY.z)), vec2f(radiiX.z, radiiY.z)));
    covered = min(covered, cornerCoverage(vec2f(rect.x + radiiX.w - pixel.x, pixel.y - (rect.w - radiiY.w)), vec2f(radiiX.w, radiiY.w)));
    return covered;
}

// Where a pixel is in the space of a quad or a clip.
struct Place {
    at: vec2f,
    // How far the place of the next pixel along x and along y is from this one.
    dx: vec2f,
    dy: vec2f,
    // Whether the space is not scaled or turned.
    upright: bool,
}

fn uprightPlace(pixel: vec2f) -> Place {
    var out: Place;
    out.at = pixel;
    out.dx = vec2f(1.0, 0.0);
    out.dy = vec2f(0.0, 1.0);
    out.upright = true;
    return out;
}

// The place of a pixel in a space whose map from the document has the columns `x` and `y`, and moves
// by `origin`.
fn mappedPlace(x: vec2f, y: vec2f, origin: vec2f, pixel: vec2f) -> Place {
    var out: Place;
    out.at = x * pixel.x + y * pixel.y + origin;
    out.dx = x;
    out.dy = y;
    out.upright = all(x == vec2f(1.0, 0.0)) && all(y == vec2f(0.0, 1.0));
    return out;
}

// How much of a pixel is between two parallel edges, at `low` and at `high` along one axis of the
// space. `slope` is how much the coordinate changes to the next pixel along x and along y.
fn bandCoverage(at: f32, slope: vec2f, low: f32, high: f32) -> f32 {
    let steepness = length(slope);
    let normal = abs(slope) / steepness;
    let below = edgeCoverage((low - at) / steepness, normal);
    let above = edgeCoverage((at - high) / steepness, normal);
    return saturate(below + above - 1.0);
}

// `cornerCoverage` for a space that is scaled or turned. `dx` and `dy` are those of the place.
fn turnedCornerCoverage(local: vec2f, dx: vec2f, dy: vec2f, radii: vec2f) -> f32 {
    if (radii.x <= 0.0 || radii.y <= 0.0) { return 1.0; }
    let reach = (abs(dx) + abs(dy)) * 0.5;
    let farthest = (local + reach) / radii;
    if (farthest.x <= 0.0 || farthest.y <= 0.0 || dot(farthest, farthest) <= 1.0) { return 1.0; }
    let nearest = max(local - reach, vec2f(0.0)) / radii;
    if (dot(nearest, nearest) >= 1.0) { return 0.0; }
    var covered: f32 = 0.0;
    for (var row: i32 = 0; row < CORNER_PARTS; row++) {
        for (var column: i32 = 0; column < CORNER_PARTS; column++) {
            let offset = (vec2f(f32(column), f32(row)) + 0.5) / f32(CORNER_PARTS) - 0.5;
            let part = local + dx * offset.x + dy * offset.y;
            if (part.x <= 0.0 || part.y <= 0.0) {
                covered += 1.0;
                continue;
            }
            let scaled = part / radii;
            let gradient = scaled / radii;
            let k1 = length(scaled);
            let slope = vec2f(dot(gradient, dx), dot(gradient, dy));
            let k2 = length(slope);
            covered += edgeCoverage(k1 * (k1 - 1.0) / k2 * f32(CORNER_PARTS), abs(slope) / k2);
        }
    }
    return covered / f32(CORNER_PARTS * CORNER_PARTS);
}

// `coverage` for a pixel in any space.
fn placedCoverage(place: Place, rect: vec4f, radiiX: vec4f, radiiY: vec4f) -> f32 {
    if (place.upright) { return coverage(place.at, rect, radiiX, radiiY); }
    if (any(rect.xy >= rect.zw)) { return 0.0; }
    let at = place.at;
    let dx = place.dx;
    let dy = place.dy;
    var covered: f32 = bandCoverage(at.x, vec2f(dx.x, dy.x), rect.x, rect.z) * bandCoverage(at.y, vec2f(dx.y, dy.y), rect.y, rect.w);
    for (var corner: u32 = 0u; corner < 4u; corner++) {
        let radii = vec2f(radiiX[corner], radiiY[corner]);
        let right = corner == 1u || corner == 2u;
        let bottom = corner >= 2u;
        let center = vec2f(select(rect.x + radii.x, rect.z - radii.x, right), select(rect.y + radii.y, rect.w - radii.y, bottom));
        let outward = vec2f(select(-1.0, 1.0, right), select(-1.0, 1.0, bottom));
        covered = min(covered, turnedCornerCoverage((at - center) * outward, dx * outward, dy * outward, radii));
    }
    return covered;
}

// How much of a pixel a chain of clips lets through. `first` is one more than the index of the first
// word of the first link, or 0 for no chain.
fn clipCoverage(first: u32, pixel: vec2f) -> f32 {
    var chain = first;
    var covered = 1.0;
    while chain != 0u && covered > 0.0 {
        let link = chain - 1u;
        if link > params.capacity - 19u { return 0.0; }
        let map = numbers(link + 12u);
        let origin = vec2f(number(link + 16u), number(link + 17u));
        let p = mappedPlace(map.xy, map.zw, origin, pixel);
        covered *= placedCoverage(p, numbers(link), numbers(link + 4u), numbers(link + 8u));
        chain = word(link + 18u);
    }
    return covered;
}
