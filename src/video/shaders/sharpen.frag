#version 460
// Contrast-aware sharpening: RCAS (second half of FidelityFX Super Resolution 1.0) or FidelityFX CAS (algorithms published by AMD, MIT licence).
layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 color;
layout(set = 0, binding = 0) uniform sampler2D image;
layout(push_constant) uniform P { vec4 a, b, c; } p; // a.xy: size; b.x: strength 0-1; b.y: 0 RCAS, 1 CAS
float max3(vec3 v) { return max(v.x, max(v.y, v.z)); }
void main() {
    ivec2 o = ivec2(uv * p.a.xy), top = ivec2(p.a.xy) - 1;
#define T(x, y) texelFetch(image, clamp(o + ivec2(x, y), ivec2(0), top), 0).rgb
    vec3 b = T(0, -1), d = T(-1, 0), e = T(0, 0), f = T(1, 0), h = T(0, 1);
    if (p.b.y == 0) {
        vec3 mn = min(min(b, d), min(f, h)), mx = max(max(b, d), max(f, h)), lo = min(mn, e) / max(4 * mx, 1e-5), hi = (1 - max(mx, e)) / min(4 * mn - 4, -1e-5);
        float lobe = max(-.1875, min(max3(max(-lo, hi)), 0)) * exp2(-2 * (1 - p.b.x)); color = vec4((lobe * (b + d + f + h) + e) / (4 * lobe + 1), 1); return;
    }
    vec3 a = T(-1, -1), c = T(1, -1), g = T(-1, 1), i = T(1, 1); a *= a; b *= b; c *= c; d *= d; e *= e; f *= f; g *= g; h *= h; i *= i; // close to linear light
    vec3 mn = min(min(min(d, e), min(f, b)), h), mx = max(max(max(d, e), max(f, b)), h); mn += min(mn, min(min(a, c), min(g, i))); mx += max(mx, max(max(a, c), max(g, i)));
    vec3 w = sqrt(clamp(min(mn, 2 - mx) / max(mx, 1e-5), 0, 1)) * (-1 / mix(8., 5., p.b.x)); color = vec4(sqrt(clamp((w * (b + d + f + h) + e) / (1 + 4 * w), 0, 1)), 1);
}
