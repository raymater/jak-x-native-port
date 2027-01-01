#version 460
// Edge-adaptive upscaling: the first half of AMD FidelityFX Super Resolution 1.0 (algorithm published by AMD under the MIT licence).
layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 color;
layout(set = 0, binding = 0) uniform sampler2D image;
layout(push_constant) uniform P { vec4 a, b, c; } p; // a.xy: source size
float luma(vec3 c) { return c.b * .5 + (c.r * .5 + c.g); }
void part(inout vec2 dir, inout float len, float w, float A, float B, float C, float D, float E) {
    float x = D - B, lx = max(abs(D - C), abs(C - B)); lx = lx > 0 ? clamp(abs(x) / lx, 0, 1) : 0; dir.x += x * w; len += lx * lx * w;
    float y = E - A, ly = max(abs(E - C), abs(C - A)); ly = ly > 0 ? clamp(abs(y) / ly, 0, 1) : 0; dir.y += y * w; len += ly * ly * w;
}
void main() {
    vec2 pp = uv * p.a.xy - .5, fp = floor(pp); pp -= fp; ivec2 o = ivec2(fp), top = ivec2(p.a.xy) - 1;
#define T(x, y) texelFetch(image, clamp(o + ivec2(x, y), ivec2(0), top), 0).rgb
    vec3 b = T(0, -1), c = T(1, -1), e = T(-1, 0), f = T(0, 0), g = T(1, 0), h = T(2, 0), i = T(-1, 1), j = T(0, 1), k = T(1, 1), l = T(2, 1), n = T(0, 2), q = T(1, 2);
    float B = luma(b), C = luma(c), E = luma(e), F = luma(f), G = luma(g), H = luma(h), I = luma(i), J = luma(j), K = luma(k), L = luma(l), N = luma(n), O = luma(q);
    vec2 dir = vec2(0); float len = 0; part(dir, len, (1 - pp.x) * (1 - pp.y), B, E, F, G, J); part(dir, len, pp.x * (1 - pp.y), C, F, G, H, K); part(dir, len, (1 - pp.x) * pp.y, F, I, J, K, N); part(dir, len, pp.x * pp.y, G, J, K, L, O);
    float r = dot(dir, dir); if (r < 1. / 32768.) dir = vec2(1, 0); else dir /= sqrt(r);
    len *= .5; len *= len; float stretch = 1 / max(abs(dir.x), abs(dir.y)); vec2 len2 = vec2(1 + (stretch - 1) * len, 1 - .5 * len); float lob = .5 + (.21 - .5) * len, clp = 1 / lob;
    vec3 sum = vec3(0); float weight = 0;
#define TAP(tx, ty, col) { vec2 v = vec2(tx, ty) - pp; v = vec2(dot(v, dir), dot(v, vec2(-dir.y, dir.x))) * len2; float d = min(dot(v, v), clp), wb = .4 * d - 1, wa = lob * d - 1; wb = 1.5625 * wb * wb - .5625; float w = wb * wa * wa; sum += col * w; weight += w; }
    TAP(0, -1, b) TAP(1, -1, c) TAP(-1, 1, i) TAP(0, 1, j) TAP(0, 0, f) TAP(-1, 0, e) TAP(1, 1, k) TAP(2, 1, l) TAP(2, 0, h) TAP(1, 0, g) TAP(1, 2, q) TAP(0, 2, n)
    color = vec4(clamp(sum / weight, min(min(f, g), min(j, k)), max(max(f, g), max(j, k))), 1);
}
