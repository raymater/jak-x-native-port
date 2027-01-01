#version 460
// One console pixel: texture, texture function, fog, alpha test. Values are kept on the console's 0-255 scale.
layout(location = 0) in vec3 stq;
layout(location = 1) in vec4 color;
layout(location = 2) in float fog;
layout(push_constant) uniform P { vec4 place, tex, region, fogColor; int flags; float aref, fix, strength; } p;
layout(set = 0, binding = 0) uniform sampler2D image;
layout(constant_id = 0) const int Samples = 1; // per pixel
#ifdef MOTION // how far to where this was (gs_motion.vert), instead of a colour
layout(location = 3) in vec3 was;
layout(location = 4) in vec2 is;
vec4 factor;
layout(location = 0) out vec2 way;
#else
layout(location = 0, index = 0) out vec4 result;
layout(location = 0, index = 1) out vec4 factor;
#endif
const int Texture = 1, UseAlpha = 2, Fog = 4, RegionX = 8, RegionY = 16, ForceAlpha = 32, KeepFailed = 64, Smooth = 128, RepeatX = 256, RepeatY = 512, Box = 1024, NoAlpha = 2048, Enter = 16384, Leave = 32768, Shade = 1 << 24, Point = 1 << 26, Film = 1 << 27, Crisp = 1 << 28, Letters = 1 << 29, Whole = 1 << 30; // bits 12-13 function, 16-18 test, 20-22 output
vec2 wrap(vec2 uv) {
    int f = p.flags;
    if ((f & RepeatX) != 0) uv.x = p.region.x + mod(uv.x - p.region.x, p.region.z - p.region.x); else if ((f & RegionX) != 0) uv.x = clamp(uv.x, p.region.x, p.region.z);
    if ((f & RepeatY) != 0) uv.y = p.region.y + mod(uv.y - p.region.y, p.region.w - p.region.y); else if ((f & RegionY) != 0) uv.y = clamp(uv.y, p.region.y, p.region.w);
    return uv;
}
// Close to the border of the piece a wrapping mode confines the texture to, the GPU's filter would mix in what lies beyond:
// there, every texel is fetched where the console would, with as many samples along the slope as the filter would take.
vec4 fetchIn(ivec2 t, vec2 size) {
    ivec2 lo = ivec2(floor(p.region.xy * size + 0.01)), hi = ivec2(floor(p.region.zw * size + 0.01)), n = ivec2(size); int f = p.flags; // hi: just past the end when repeating, the last texel when clamping
    t.x = (f & RepeatX) != 0 ? lo.x + int(mod(float(t.x - lo.x), float(hi.x - lo.x))) : (f & RegionX) != 0 ? clamp(t.x, lo.x, hi.x) : t.x;
    t.y = (f & RepeatY) != 0 ? lo.y + int(mod(float(t.y - lo.y), float(hi.y - lo.y))) : (f & RegionY) != 0 ? clamp(t.y, lo.y, hi.y) : t.y;
    return texelFetch(image, clamp(t, ivec2(0), n - 1), 0);
}
bool border(vec2 uv, vec2 dx, vec2 dy) {
    vec2 e = 0.5 * (abs(dx) + abs(dy)) + 1.0 / vec2(textureSize(image, 0)); vec2 a = uv - e, b = uv + e; int f = p.flags;
    return ((f & (RepeatX | RegionX)) != 0 && (a.x < p.region.x || b.x > p.region.z)) || ((f & (RepeatY | RegionY)) != 0 && (a.y < p.region.y || b.y > p.region.w));
}
vec4 confined(vec2 uv, vec2 dx, vec2 dy) {
    vec2 size = vec2(textureSize(image, 0)); float a = length(dx * size), b = length(dy * size); vec2 way = a > b ? dx : dy;
    int n = int(clamp(ceil(max(a, b) / max(min(a, b), 1)), 1, 16)); vec4 s = vec4(0);
    for (int i = 0; i < n; i++) {
        vec2 q = (uv + way * ((float(i) + 0.5) / float(n) - 0.5)) * size - 0.5, w = fract(q); ivec2 t = ivec2(floor(q));
        s += mix(mix(fetchIn(t, size), fetchIn(t + ivec2(1, 0), size), w.x), mix(fetchIn(t + ivec2(0, 1), size), fetchIn(t + ivec2(1, 1), size), w.x), w.y);
    }
    return s / float(n);
}
// The mean of a whole piece of the picture, at once: as many samples as the console takes. All those of a row are asked for together.
vec4 whole(vec2 uv, vec2 dx, vec2 dy) {
    vec4 t = vec4(0); dx /= 16; dy /= 16; uv -= (dx + dy) * 7.5;
    #define ONE(i) textureLod(image, uv + dx * float(i), 0)
    for (int j = 0; j < 16; j++) { t += ONE(0) + ONE(1) + ONE(2) + ONE(3) + ONE(4) + ONE(5) + ONE(6) + ONE(7) + ONE(8) + ONE(9) + ONE(10) + ONE(11) + ONE(12) + ONE(13) + ONE(14) + ONE(15); uv += dy; }
    return t / 256;
}
vec4 soft(vec2 uv) { // cubic B-spline: enlarges small effect buffers without showing their pixels
    vec2 size = vec2(textureSize(image, 0)), q = uv * size - 0.5, f = fract(q); q -= f;
    vec2 a = (1 - f) * (1 - f) * (1 - f) / 6, b = (4 - 6 * f * f + 3 * f * f * f) / 6, d = f * f * f / 6, c = 1 - a - b - d;
    vec2 g0 = a + b, g1 = c + d, h0 = (q - 0.5 + b / g0) / size, h1 = (q + 1.5 + d / g1) / size;
    return g0.y * (g0.x * textureLod(image, vec2(h0.x, h0.y), 0) + g1.x * textureLod(image, vec2(h1.x, h0.y), 0)) + g1.y * (g0.x * textureLod(image, vec2(h0.x, h1.y), 0) + g1.x * textureLod(image, vec2(h1.x, h1.y), 0));
}
// ---- enlarging: the edge-adaptive filter of FidelityFX Super Resolution 1.0 (algorithm published by AMD, MIT licence), working on the
// texture itself. It follows the edges instead of blurring across them, and never leaves the range of the four texels around.
void edge(inout vec2 dir, inout float len, float w, float A, float B, float C, float D, float E) {
    float x = D - B, lx = max(abs(D - C), abs(C - B)); lx = lx > 0 ? clamp(abs(x) / lx, 0, 1) : 0; dir.x += x * w; len += lx * lx * w;
    float y = E - A, ly = max(abs(E - C), abs(C - A)); ly = ly > 0 ? clamp(abs(y) / ly, 0, 1) : 0; dir.y += y * w; len += ly * ly * w;
}
const ivec2 Tap[12] = ivec2[](ivec2(0, -1), ivec2(1, -1), ivec2(-1, 0), ivec2(0, 0), ivec2(1, 0), ivec2(2, 0), ivec2(-1, 1), ivec2(0, 1), ivec2(1, 1), ivec2(2, 1), ivec2(0, 2), ivec2(1, 2));
vec4 enlarge(vec4 t[12], float l[12], vec2 pp) {
    vec2 dir = vec2(0); float len = 0;
    edge(dir, len, (1 - pp.x) * (1 - pp.y), l[0], l[2], l[3], l[4], l[7]); edge(dir, len, pp.x * (1 - pp.y), l[1], l[3], l[4], l[5], l[8]);
    edge(dir, len, (1 - pp.x) * pp.y, l[3], l[6], l[7], l[8], l[10]); edge(dir, len, pp.x * pp.y, l[4], l[7], l[8], l[9], l[11]);
    float r = dot(dir, dir); if (r < 1. / 32768.) dir = vec2(1, 0); else dir /= sqrt(r);
    len *= .5; len *= len; float stretch = 1 / max(abs(dir.x), abs(dir.y)); vec2 len2 = vec2(1 + (stretch - 1) * len, 1 - .5 * len); float lob = .5 + (.21 - .5) * len, clp = 1 / lob; vec4 sum = vec4(0); float weight = 0;
    for (int i = 0; i < 12; i++) { vec2 v = vec2(Tap[i]) - pp; v = vec2(dot(v, dir), dot(v, vec2(-dir.y, dir.x))) * len2; float d = min(dot(v, v), clp), wb = .4 * d - 1, wa = lob * d - 1; wb = 1.5625 * wb * wb - .5625; float w = wb * wa * wa; sum += t[i] * w; weight += w; }
    return clamp(sum / weight, min(min(t[3], t[4]), min(t[7], t[8])), max(max(t[3], t[4]), max(t[7], t[8])));
}
float bright(vec3 c) { return c.g + .5 * (c.r + c.b); }
vec4 texel(ivec2 t, vec2 size) { return (p.flags & (RepeatX | RepeatY | RegionX | RegionY)) != 0 ? fetchIn(t, size) : textureLod(image, (vec2(t) + 0.5) / size, 0); } // through the sampler: it wraps as the console would
vec4 crisp(vec2 uv, vec4 plain) {
    vec2 size = vec2(textureSize(image, 0)), q = uv * size - 0.5, f = floor(q); vec4 t[12]; float l[12]; const int near[4] = int[](3, 4, 7, 8), far[8] = int[](0, 1, 2, 5, 6, 9, 10, 11);
    #define READ(i) t[i] = texel(ivec2(f) + Tap[i], size); { float a = (p.flags & UseAlpha) != 0 ? min(t[i].a * 255 / 128, 1) : 1; l[i] = bright(t[i].rgb) * a * .5 + a; } // what shows: colour where there is some, and the outline
    for (int j = 0; j < 4; j++) { int i = near[j]; READ(i) }
    vec4 d = max(max(t[3], t[4]), max(t[7], t[8])) - min(min(t[3], t[4]), min(t[7], t[8])); if (max(max(d.r, d.g), max(d.b, d.a)) < 0.02) return plain; // nothing to follow here
    for (int j = 0; j < 8; j++) { int i = far[j]; READ(i) }
    return enlarge(t, l, q - f);
}
// Letters, figures and signs laid flat over the picture: their outline is where the texture is half opaque. Followed smoothly between
// texels, it is drawn as sharp as the screen allows instead of as wide as a texel. Shapes without a frank outline stay as they are.
float outline(vec2 uv, vec2 dx, vec2 dy, float plain) {
    vec2 size = vec2(textureSize(image, 0)), q = uv * size - 0.5, f = floor(q), w = q - f, a = w * w, b = a * w; float v = 0, lo = 1, hi = 0; vec2 slope = vec2(0);
    vec2 k[4] = vec2[]((1 - 9 * w + 15 * a - 7 * b) / 18, (16 - 36 * a + 21 * b) / 18, (1 + 9 * w + 27 * a - 21 * b) / 18, (7 * b - 6 * a) / 18), d[4] = vec2[]((-9 + 30 * w - 21 * a) / 18, (-72 * w + 63 * a) / 18, (9 + 54 * w - 63 * a) / 18, (21 * a - 12 * w) / 18); // Mitchell's cubic, and its slope
    for (int j = 0; j < 4; j++) for (int i = 0; i < 4; i++) {
        float o = min(texel(ivec2(f) + ivec2(i, j) - 1, size).a * 255 / 128, 1); v += k[i].x * k[j].y * o; slope += vec2(d[i].x * k[j].y, k[i].x * d[j].y) * o; lo = min(lo, o); hi = max(hi, o);
    }
    float frank = smoothstep(.55, .9, hi - lo); if (frank == 0) return plain;
    float width = length(vec2(dot(slope, dx * size), dot(slope, dy * size))); return mix(plain, clamp((v - .5) / max(width * 1.1, .02) + .5, 0, 1) * 128 / 255, frank); // width: how much it changes from one pixel to the next
}
// Letters drawn afresh from their outlines (fonts.rs): how far this place is from the outline, compared with a pixel, says how much of the
// pixel the letter covers. Letters much smaller than the original read smaller sizes of the sheet, which tell it at once.
float far(vec2 uv) { return (textureLod(image, uv, 0).r * 255 - 128) / 127 * 2; } // in points of the original
float letter(vec2 uv, vec2 dx, vec2 dy) {
    vec2 size = vec2(textureSize(image, 0)) / 4, e = .25 / size; float small = max(length(dx * size), length(dy * size)), a = 0, b = 0;
    if (small < 3) for (int i = 0; i < 4; i++) { // each quarter of the pixel, by the slope of the outline there
        vec2 q = uv + dx * (float(i & 1) - .5) / 2 + dy * (float(i >> 1) - .5) / 2, g = vec2(far(q + vec2(e.x, 0)) - far(q - vec2(e.x, 0)), far(q + vec2(0, e.y)) - far(q - vec2(0, e.y))) * 2; float l = length(g); g = l > .2 ? g / l : vec2(.7071);
        a += clamp(far(q) / max(length(vec2(dot(g, dx * size), dot(g, dy * size))) / 2, .02) + .5, 0, 1) * textureLod(image, q, 0).g / 4;
    }
    if (small > 2) b = textureLod(image, uv, max(log2(small * 4) - .5, 1)).r;
    return mix(a, b, smoothstep(2, 3, small));
}
// A video picture: brightness and colour were compressed apart, the latter at half the size, and the console merely doubled it. Here
// brightness is enlarged along its edges, and colour smoothly between its own samples.
const mat3 ToYcc = mat3(vec3(.299, -.168736, .5), vec3(.587, -.331264, -.418688), vec3(.114, .5, -.081312)), ToRgb = mat3(vec3(1, 1, 1), vec3(0, -.344136, 1.772), vec3(1.402, -.714136, 0));
vec3 film(vec2 uv) {
    vec2 size = vec2(textureSize(image, 0)), q = uv * size - 0.5, f = floor(q); ivec2 lo = ivec2(0), hi = ivec2(size) - 1; vec4 t[12]; float l[12];
    #define PIXEL(at) (ToYcc * texelFetch(image, clamp(at, lo, hi), 0).rgb)
    for (int i = 0; i < 12; i++) { float y = PIXEL(ivec2(f) + Tap[i]).x; t[i] = vec4(y); l[i] = y * 2; } float y = enlarge(t, l, q - f).x;
    vec2 c = vec2(q.x / 2, (q.y - .5) / 2), n = floor(c), w = c - n; vec2 sum = vec2(0); // across, colour samples lie on every other pixel; down, between two lines
    vec2 a = w * w, b = a * w; vec2 k[4] = vec2[](-.5 * b + a - .5 * w, 1.5 * b - 2.5 * a + 1, -1.5 * b + 2 * a + .5 * w, .5 * b - .5 * a);
    for (int j = 0; j < 4; j++) for (int i = 0; i < 4; i++) { ivec2 at = (ivec2(n) + ivec2(i, j) - 1) * 2; sum += k[i].x * k[j].y * PIXEL(at + ivec2(0, 0)).yz; }
    return clamp(ToRgb * vec3(y, sum), 0, 1);
}
// The same film made again in high definition (src/films): enlarged with a cubic curve, or reduced over the whole surface of a pixel. It
// has finer shades than the screen's: a fine noise, invisible, keeps them from turning into bands.
vec3 again(vec2 uv, vec2 dx, vec2 dy) {
    vec2 size = vec2(textureSize(image, 0)); vec3 c = vec3(0); float wide = max(length(dx * size), length(dy * size));
    if (wide > 1.02) { for (int i = 0; i < 9; i++) c += textureLod(image, uv + dx * (float(i % 3) - 1) / 3 + dy * (float(i / 3) - 1) / 3, 0).rgb; c /= 9; }
    else {
        vec2 q = uv * size - 0.5, n = floor(q), w = q - n, a = w * w, b = a * w; vec2 k[4] = vec2[](-.5 * b + a - .5 * w, 1.5 * b - 2.5 * a + 1, -1.5 * b + 2 * a + .5 * w, .5 * b - .5 * a);
        for (int j = 0; j < 4; j++) for (int i = 0; i < 4; i++) c += k[i].x * k[j].y * texelFetch(image, clamp(ivec2(n) + ivec2(i, j) - 1, ivec2(0), ivec2(size) - 1), 0).rgb;
    }
    return clamp(c + (fract(52.9829189 * fract(dot(floor(gl_FragCoord.xy), vec2(0.06711056, 0.00583715)))) - 0.5) / 255, 0, 1);
}
// The game's shadows are volumes counted in the picture's alpha, then a darkening wherever the count is not back to its start.
vec4 shade(vec4 c) {
    vec2 size = vec2(textureSize(image, 0)), at = stq.xy / (stq.z == 0 ? 1 : stq.z) * p.tex.xy + p.tex.zw, r = p.region.xy * 0.5; float n = 0;
    float turn = fract(52.9829189 * fract(dot(floor(gl_FragCoord.xy), vec2(0.06711056, 0.00583715)))) * 6.2831853;
    if (r.x <= 0) n = abs(texelFetch(image, ivec2(at * size), 0).a * 255 - p.aref) > 0.4 ? 1 : 0;
    else { int many = int(p.region.z); for (int i = 0; i < many; i++) { float a = turn + float(i) * 2.3999632, l = sqrt((float(i) + 0.5) / many); ivec2 q = clamp(ivec2(at * size + vec2(cos(a), sin(a)) * l * r * 2), ivec2(0), ivec2(size) - 1); n += abs(texelFetch(image, q, 0).a * 255 - p.aref) > 0.4 ? 1 : 0; } n /= many; } // softened edge: the share of the surroundings that is in shadow
    if (n == 0) discard;
    vec4 t = texelFetch(image, ivec2(at * size), 0); return vec4(t.rgb * mix(vec3(1), min(c.rgb / 128, vec3(1)), n), t.a);
}
void main() {
    vec4 c = color; int f = p.flags; factor = vec4(0);
#if !defined(SOLID) && !defined(MOTION)
    if (Samples > 1) gl_SampleMask[0] = -1;
    if ((f & (Enter | Leave)) != 0) { if ((f & Enter) != 0 ? c.a < 128.5 : c.a > 127.5) discard; result = vec4(0, 0, 0, 1.0 / 255); return; }
    if ((f & Shade) != 0) { result = shade(c); return; }
#endif
    if ((f & Texture) != 0) {
        vec2 uv = stq.xy / (stq.z == 0 ? 1 : stq.z) * p.tex.xy + p.tex.zw, dx = dFdx(uv), dy = dFdy(uv); vec4 t;
        bool plain = (f & Point) == 0 && textureQueryLevels(image) == 1, inner = (f & (Box | Crisp)) == (Box | Crisp);
        if ((f & Letters) != 0) { float a = letter(uv, dx, dy); t = vec4(1, 1, 1, a * 128 / 255); }
        else if ((f & Whole) != 0) t = whole(uv, dx, dy);
        else if (inner && border(wrap(uv), dx, dy)) t = confined(uv, dx, dy);
        else if ((f & Box) != 0) { t = vec4(0); for (int i = 0; i < 16; i++) t += textureLod(image, wrap(uv + dx * (float(i & 3) - 1.5) / 4 + dy * (float(i >> 2) - 1.5) / 4), 0); t /= 16; } // reduces a sharper picture: its whole surface counts
        else if ((f & Smooth) != 0) t = soft(wrap(uv)); else if (plain && border(wrap(uv), dx, dy)) t = confined(uv, dx, dy); else t = textureGrad(image, wrap(uv), dx, dy);
        if ((f & Film) != 0) t.rgb = textureSize(image, 0).x > 1024 ? again(uv, dx, dy) : film(uv);
        else if ((f & Crisp) != 0) { vec2 size = vec2(textureSize(image, 0)); float step_ = max(length(dx * size), length(dy * size)); if (step_ < .77) t = mix(t, crisp(uv, t), smoothstep(.23, .45, 1 - step_));
            if (step_ < 1 && (f & UseAlpha) != 0 && abs(stq.z - 1) < 1e-5 && gl_FragCoord.z > .999) t.a = mix(t.a, outline(uv, dx, dy, t.a), smoothstep(0, .15, 1 - step_)); } // texels larger than the screen's pixels
        t *= 255; if ((f & NoAlpha) != 0) t.a = 128; int fn = f >> 12 & 3; float ca = c.a;
        c.rgb = fn == 1 ? t.rgb : min(t.rgb * c.rgb / 128 + (fn >= 2 ? ca : 0), 255);
        if ((f & UseAlpha) != 0) c.a = fn == 0 ? min(t.a * ca / 128, 255) : fn == 2 ? min(t.a + ca, 255) : t.a;
    }
    if ((f & Fog) != 0) c.rgb = mix(p.fogColor.rgb, c.rgb, fog / 256);
    int test = f >> 16 & 7; float a = floor(c.a + 0.002); // the console works on whole numbers
    bool ok = test == 0 ? false : test == 1 ? true : test == 2 ? a < p.aref : test == 3 ? a <= p.aref : test == 4 ? a == p.aref : test == 5 ? a >= p.aref : test == 6 ? a > p.aref : a != p.aref;
#if !defined(SOLID) && !defined(MOTION)
    // Leaves, railings, clouds: their outline is where the texture's alpha crosses the limit. With several samples per pixel, it
    // covers a share of them, as the edge of a polygon does, instead of the whole pixel or nothing.
    if (Samples > 1) {
        float real = c.a + 0.002, w = fwidth(real);
        if ((test == 5 || test == 6) && (f & (KeepFailed | Texture)) == Texture && w > 0) {
            float share = clamp((real - (test == 5 ? p.aref : p.aref + 1)) / w + 0.5, 0, 1); int n = int(share * float(Samples) + 0.5); if (n == 0) discard;
            gl_SampleMask[0] = (1 << n) - 1; ok = true;
        }
    }
#endif
#ifndef SOLID // where every point is kept, the depth test can come before all this work
    if (ok == ((f & KeepFailed) != 0)) discard;
#endif
#ifdef MOTION
    if (p.fogColor.w != 0 && c.a < 48) discard; // hardly there
    way = was.z > .02 ? (was.xy / was.z - is) * p.fogColor.yz : vec2(0);
#else
    if ((f & ForceAlpha) != 0) c.a = max(c.a, 128);
    float k = p.fix < 0 ? c.a / 128 : p.fix; int o = f >> 20 & 7; vec3 s = c.rgb / 255; // what the blending unit receives
    result = vec4(o == 1 ? s * k : o == 2 ? s * (1 + k) : o == 3 ? s * (1 - k) : o == 4 ? vec3(k) : s * p.strength, floor(c.a + .5) / 255); // alpha in whole numbers, as the console: shadows are counted there
    factor = vec4(k);
#endif
}
