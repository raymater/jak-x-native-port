#version 460
// The films of the game in high definition, where ffmpeg cannot treat them on the graphics card by itself: the steps of tools/film.glsl, one drawing each.
layout(location = 0) in vec2 uv;
layout(set = 0, binding = 0) uniform sampler2D image;
layout(set = 0, binding = 1) uniform sampler2D other;
// what: the step; steps: how many of the written values make one step of eight bits; unit: what one of them is worth
layout(push_constant) uniform P { float what, steps, unit; } p;
layout(location = 0) out vec4 result;
float near(int x, int y) { ivec2 top = textureSize(image, 0) - 1; return texelFetch(image, clamp(ivec2(gl_FragCoord.xy) + ivec2(x, y), ivec2(0), top), 0).r; }
float off(vec2 o) { return textureLod(image, uv + o / vec2(textureSize(image, 0)), 0).r; }
float noise(vec2 at) { return fract(52.9829189 * fract(dot(at, vec2(0.06711056, 0.00583715)))); }
// what is written in the end
vec4 told(vec2 v) { float d = p.steps > 1.0 ? 0.5 : noise(gl_FragCoord.xy); return vec4(floor(clamp(v, 0.0, 1.0) * 255.0 * p.steps + d) * p.unit, 0.0, 1.0); }
// wide, even shades lose their steps
vec4 even() {
    vec2 at = gl_FragCoord.xy, here = textureLod(image, uv, 0).rg; float far = 16.0 * noise(at), turn = 6.2831853 * noise(at.yx + vec2(37.0, 17.0)); vec2 d = far * vec2(cos(turn), sin(turn)) / vec2(textureSize(image, 0));
    vec2 mean = (textureLod(image, uv + d, 0).rg + textureLod(image, uv - d, 0).rg + textureLod(image, uv + vec2(d.x, -d.y), 0).rg + textureLod(image, uv + vec2(-d.x, d.y), 0).rg) * 0.25;
    return vec4(abs(here.x - mean.x) < 0.002 ? mean.x : here.x, abs(here.y - mean.y) < 0.002 ? mean.y : here.y, 0.0, 1.0);
}
// removes the traces of compression: each point is averaged with those around it whose surroundings look the same
vec4 clean() {
    float mine[25]; int n = 0; for (int j = -2; j <= 2; j++) { for (int i = -2; i <= 2; i++) { mine[n] = near(i, j); n++; } }
    float here = mine[12], sum = here, all = 1.0;
    for (int v = -4; v <= 4; v++) { for (int u = -4; u <= 4; u++) {
        if (u == 0 && v == 0) continue; float d = 0.0; n = 0;
        for (int j = -2; j <= 2; j++) { for (int i = -2; i <= 2; i++) { float e = near(u + i, v + j) - mine[n]; n++; d += e * e; } }
        float w = exp(-max(d / 25.0 - 0.00004, 0.0) / 0.00007); sum += w * near(u, v); all += w;
    } }
    return vec4(mix(sum / all, here, 0.15), 0.0, 0.0, 1.0);
}
// twice as large, along the edges: the shape of the filter is that of AMD FidelityFX Super Resolution 1.0 (algorithm published by AMD under the MIT licence)
void part(inout vec2 dir, inout float len, float w, float A, float B, float C, float D, float E) {
    float x = D - B, lx = max(abs(D - C), abs(C - B)); lx = lx > 0.0 ? clamp(abs(x) / lx, 0.0, 1.0) : 0.0; dir.x += x * w; len += lx * lx * w;
    float y = E - A, ly = max(abs(E - C), abs(C - A)); ly = ly > 0.0 ? clamp(abs(y) / ly, 0.0, 1.0) : 0.0; dir.y += y * w; len += ly * ly * w;
}
vec4 larger() {
    ivec2 size = textureSize(image, 0), top = size - 1; vec2 pp = uv * vec2(size) - 0.5, fp = floor(pp); pp -= fp; ivec2 o = ivec2(fp);
#define T(tx, ty) texelFetch(image, clamp(o + ivec2(tx, ty), ivec2(0), top), 0).r
    float b = T(0, -1), c = T(1, -1), e = T(-1, 0), f = T(0, 0), g = T(1, 0), h = T(2, 0), i = T(-1, 1), j = T(0, 1), k = T(1, 1), l = T(2, 1), n = T(0, 2), q = T(1, 2);
    vec2 dir = vec2(0.0); float len = 0.0; part(dir, len, (1.0 - pp.x) * (1.0 - pp.y), b, e, f, g, j); part(dir, len, pp.x * (1.0 - pp.y), c, f, g, h, k); part(dir, len, (1.0 - pp.x) * pp.y, f, i, j, k, n); part(dir, len, pp.x * pp.y, g, j, k, l, q);
    float r = dot(dir, dir); if (r < 1.0 / 32768.0) dir = vec2(1.0, 0.0); else dir /= sqrt(r);
    len *= 0.5; len *= len; float stretch = 1.0 / max(abs(dir.x), abs(dir.y)); vec2 len2 = vec2(1.0 + (stretch - 1.0) * len, 1.0 - 0.5 * len); float lob = 0.5 + (0.21 - 0.5) * len, clp = 1.0 / lob;
    float sum = 0.0, weight = 0.0;
#define TAP(tx, ty, col) { vec2 v = vec2(tx, ty) - pp; v = vec2(dot(v, dir), dot(v, vec2(-dir.y, dir.x))) * len2; float d = min(dot(v, v), clp), wb = 0.4 * d - 1.0, wa = lob * d - 1.0; wb = 1.5625 * wb * wb - 0.5625; float w = wb * wa * wa; sum += col * w; weight += w; }
    TAP(0, -1, b) TAP(1, -1, c) TAP(-1, 1, i) TAP(0, 1, j) TAP(0, 0, f) TAP(-1, 0, e) TAP(1, 1, k) TAP(2, 1, l) TAP(2, 0, h) TAP(1, 0, g) TAP(1, 2, q) TAP(0, 2, n)
    return vec4(clamp(sum / weight, min(min(f, g), min(j, k)), max(max(f, g), max(j, k))), 0.0, 0.0, 1.0);
}
// the slopes around each point, then their sum over a neighbourhood as wide as the steps of a slanted line: across, then down
vec4 slopes() { float x = near(2, 0) - near(-2, 0), y = near(0, 2) - near(0, -2); return vec4(x * x, y * y, x * y, 1.0); }
vec3 sum(ivec2 way) { ivec2 top = textureSize(image, 0) - 1; vec3 s = vec3(0.0); for (int i = -4; i <= 4; i++) s += texelFetch(image, clamp(ivec2(gl_FragCoord.xy) + way * (i * 3), ivec2(0), top), 0).rgb * exp(-float(i * i) / 10.0); return s; }
// the direction of the lines around each point, and how clear it is
vec4 lines() {
    vec3 s = sum(ivec2(0, 1)); float d = s.x - s.y, r = sqrt(d * d + 4.0 * s.z * s.z), all = s.x + s.y; if (all < 0.00001) return vec4(0.5, 0.5, 0.0, 1.0);
    float a = 0.5 * atan(2.0 * s.z, d) + 1.5707963; vec2 along = vec2(cos(a), sin(a)); return vec4(along * 0.5 + 0.5, smoothstep(0.72, 0.95, r / all) * smoothstep(0.004, 0.03, all), 1.0);
}
// evens out the lines along their own direction: no more steps nor waves
vec4 smoothed() {
    vec2 one = 1.0 / vec2(textureSize(image, 0)); vec4 w = textureLod(other, uv, 0); float here = textureLod(image, uv, 0).r; if (w.z <= 0.0) return vec4(here, 0.0, 0.0, 1.0); float sum = here, all = 1.0;
    for (int side = -1; side <= 1; side += 2) { // step by step, following the line where it bends, and stopping where it ends
        vec2 at = vec2(0.0), way = (w.xy * 2.0 - 1.0) * float(side); float go = 1.0;
        for (int i = 1; i <= 9; i++) {
            at += way * 1.8; vec4 n = textureLod(other, uv + at * one, 0); vec2 next = n.xy * 2.0 - 1.0; if (dot(next, way) < 0.0) next = -next; go *= n.z * smoothstep(0.90, 0.985, dot(next, way)); if (go < 0.02) break; way = normalize(next);
            float g = go * exp(-float(i * i) / 36.0); sum += g * textureLod(image, uv + at * one, 0).r; all += g;
        }
    }
    return vec4(mix(here, sum / all, w.z), 0.0, 0.0, 1.0);
}
// how strong the edge is
vec4 edge() {
    float a = off(vec2(-1.5, -1.5)), b = off(vec2(0.0, -1.5)), c = off(vec2(1.5, -1.5)), d = off(vec2(-1.5, 0.0)), f = off(vec2(1.5, 0.0)), g = off(vec2(-1.5, 1.5)), h = off(vec2(0.0, 1.5)), i = off(vec2(1.5, 1.5));
    float m = length(vec2(c + 2.0 * f + i - a - 2.0 * d - g, g + 2.0 * h + i - a - 2.0 * b - c)); return vec4(m / (m + 0.35), 0.0, 0.0, 1.0);
}
float strength(float x, float y) { return textureLod(other, uv + vec2(x, y) * 1.5 / vec2(textureSize(other, 0)), 0).r; }
// pulls both sides of an edge together: it gets thinner, without a halo
vec4 thinner() {
    float a = strength(-1.0, -1.0), b = strength(0.0, -1.0), c = strength(1.0, -1.0), d = strength(-1.0, 0.0), f = strength(1.0, 0.0), g = strength(-1.0, 1.0), h = strength(0.0, 1.0), i = strength(1.0, 1.0);
    vec2 move = -vec2(f * 2.0 + i + c - d * 2.0 - g - a, h * 2.0 + i + g - b * 2.0 - c - a); float l = length(move); if (l > 1.6) move *= 1.6 / l; return told(vec2(off(move), 0.0));
}
// the colours, four times as large: on the disc each lies between the two points it covers, as the console shows them; in the new film, on the left one
float weight(float x) { x = abs(x); if (x < 0.0001) return 1.0; if (x >= 3.0) return 0.0; float a = 3.1415927 * x; return 3.0 * sin(a) * sin(a / 3.0) / (a * a); }
vec4 colours() {
    ivec2 size = textureSize(image, 0), top = size - 1; vec2 at = vec2((gl_FragCoord.x - 0.5) / 4.0 - 0.4375, gl_FragCoord.y / 4.0 - 0.5), from = floor(at), part = at - from; vec2 sum = vec2(0.0); float all = 0.0;
    for (int j = -2; j <= 3; j++) { float wy = weight(float(j) - part.y); for (int i = -2; i <= 3; i++) { float w = wy * weight(float(i) - part.x); sum += w * texelFetch(image, clamp(ivec2(from) + ivec2(i, j), ivec2(0), top), 0).rg; all += w; } }
    return told(sum / all);
}
void main() {
    int w = int(p.what + 0.5);
    if (w == 0) result = even(); else if (w == 1) result = clean(); else if (w == 2) result = larger(); else if (w == 3) result = slopes(); else if (w == 4) result = vec4(sum(ivec2(1, 0)), 1.0);
    else if (w == 5) result = lines(); else if (w == 6) result = smoothed(); else if (w == 7) result = edge(); else if (w == 8) result = thinner(); else result = colours();
}
