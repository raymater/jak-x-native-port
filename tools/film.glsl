//!HOOK LUMA
//!BIND HOOKED
//!DESC removes the traces of compression: each point is averaged with those around it whose surroundings look the same
vec4 hook() {
    float mine[25]; int n = 0; for (int j = -2; j <= 2; j++) for (int i = -2; i <= 2; i++) mine[n++] = HOOKED_texOff(vec2(i, j)).r;
    float here = mine[12], sum = here, all = 1.0;
    for (int v = -4; v <= 4; v++) for (int u = -4; u <= 4; u++) {
        if (u == 0 && v == 0) continue; float d = 0.0; n = 0;
        for (int j = -2; j <= 2; j++) for (int i = -2; i <= 2; i++) { float e = HOOKED_texOff(vec2(u + i, v + j)).r - mine[n++]; d += e * e; }
        float w = exp(-max(d / 25.0 - 0.00004, 0.0) / 0.00007); sum += w * HOOKED_texOff(vec2(u, v)).r; all += w;
    }
    return vec4(mix(sum / all, here, 0.15), 0.0, 0.0, 1.0);
}
//!HOOK LUMA
//!BIND HOOKED
//!WIDTH HOOKED.w 2 *
//!HEIGHT HOOKED.h 2 *
//!DESC twice as large, along the edges
// The shape of the filter is that of AMD FidelityFX Super Resolution 1.0 (algorithm published by AMD under the MIT licence).
void part(inout vec2 dir, inout float len, float w, float A, float B, float C, float D, float E) {
    float x = D - B, lx = max(abs(D - C), abs(C - B)); lx = lx > 0.0 ? clamp(abs(x) / lx, 0.0, 1.0) : 0.0; dir.x += x * w; len += lx * lx * w;
    float y = E - A, ly = max(abs(E - C), abs(C - A)); ly = ly > 0.0 ? clamp(abs(y) / ly, 0.0, 1.0) : 0.0; dir.y += y * w; len += ly * ly * w;
}
vec4 hook() {
    vec2 pp = HOOKED_pos * HOOKED_size - 0.5, fp = floor(pp); pp -= fp;
#define T(tx, ty) HOOKED_tex((fp + vec2(tx, ty) + 0.5) * HOOKED_pt).x
    float b = T(0, -1), c = T(1, -1), e = T(-1, 0), f = T(0, 0), g = T(1, 0), h = T(2, 0), i = T(-1, 1), j = T(0, 1), k = T(1, 1), l = T(2, 1), n = T(0, 2), q = T(1, 2);
    vec2 dir = vec2(0.0); float len = 0.0; part(dir, len, (1.0 - pp.x) * (1.0 - pp.y), b, e, f, g, j); part(dir, len, pp.x * (1.0 - pp.y), c, f, g, h, k); part(dir, len, (1.0 - pp.x) * pp.y, f, i, j, k, n); part(dir, len, pp.x * pp.y, g, j, k, l, q);
    float r = dot(dir, dir); if (r < 1.0 / 32768.0) dir = vec2(1.0, 0.0); else dir /= sqrt(r);
    len *= 0.5; len *= len; float stretch = 1.0 / max(abs(dir.x), abs(dir.y)); vec2 len2 = vec2(1.0 + (stretch - 1.0) * len, 1.0 - 0.5 * len); float lob = 0.5 + (0.21 - 0.5) * len, clp = 1.0 / lob;
    float sum = 0.0, weight = 0.0;
#define TAP(tx, ty, col) { vec2 v = vec2(tx, ty) - pp; v = vec2(dot(v, dir), dot(v, vec2(-dir.y, dir.x))) * len2; float d = min(dot(v, v), clp), wb = 0.4 * d - 1.0, wa = lob * d - 1.0; wb = 1.5625 * wb * wb - 0.5625; float w = wb * wa * wa; sum += col * w; weight += w; }
    TAP(0, -1, b) TAP(1, -1, c) TAP(-1, 1, i) TAP(0, 1, j) TAP(0, 0, f) TAP(-1, 0, e) TAP(1, 1, k) TAP(2, 1, l) TAP(2, 0, h) TAP(1, 0, g) TAP(1, 2, q) TAP(0, 2, n)
    return vec4(clamp(sum / weight, min(min(f, g), min(j, k)), max(max(f, g), max(j, k))), 0.0, 0.0, 1.0);
}
//!HOOK LUMA
//!BIND HOOKED
//!WIDTH HOOKED.w 2 *
//!HEIGHT HOOKED.h 2 *
//!DESC twice as large, along the edges
// The shape of the filter is that of AMD FidelityFX Super Resolution 1.0 (algorithm published by AMD under the MIT licence).
void part(inout vec2 dir, inout float len, float w, float A, float B, float C, float D, float E) {
    float x = D - B, lx = max(abs(D - C), abs(C - B)); lx = lx > 0.0 ? clamp(abs(x) / lx, 0.0, 1.0) : 0.0; dir.x += x * w; len += lx * lx * w;
    float y = E - A, ly = max(abs(E - C), abs(C - A)); ly = ly > 0.0 ? clamp(abs(y) / ly, 0.0, 1.0) : 0.0; dir.y += y * w; len += ly * ly * w;
}
vec4 hook() {
    vec2 pp = HOOKED_pos * HOOKED_size - 0.5, fp = floor(pp); pp -= fp;
#define T(tx, ty) HOOKED_tex((fp + vec2(tx, ty) + 0.5) * HOOKED_pt).x
    float b = T(0, -1), c = T(1, -1), e = T(-1, 0), f = T(0, 0), g = T(1, 0), h = T(2, 0), i = T(-1, 1), j = T(0, 1), k = T(1, 1), l = T(2, 1), n = T(0, 2), q = T(1, 2);
    vec2 dir = vec2(0.0); float len = 0.0; part(dir, len, (1.0 - pp.x) * (1.0 - pp.y), b, e, f, g, j); part(dir, len, pp.x * (1.0 - pp.y), c, f, g, h, k); part(dir, len, (1.0 - pp.x) * pp.y, f, i, j, k, n); part(dir, len, pp.x * pp.y, g, j, k, l, q);
    float r = dot(dir, dir); if (r < 1.0 / 32768.0) dir = vec2(1.0, 0.0); else dir /= sqrt(r);
    len *= 0.5; len *= len; float stretch = 1.0 / max(abs(dir.x), abs(dir.y)); vec2 len2 = vec2(1.0 + (stretch - 1.0) * len, 1.0 - 0.5 * len); float lob = 0.5 + (0.21 - 0.5) * len, clp = 1.0 / lob;
    float sum = 0.0, weight = 0.0;
#define TAP(tx, ty, col) { vec2 v = vec2(tx, ty) - pp; v = vec2(dot(v, dir), dot(v, vec2(-dir.y, dir.x))) * len2; float d = min(dot(v, v), clp), wb = 0.4 * d - 1.0, wa = lob * d - 1.0; wb = 1.5625 * wb * wb - 0.5625; float w = wb * wa * wa; sum += col * w; weight += w; }
    TAP(0, -1, b) TAP(1, -1, c) TAP(-1, 1, i) TAP(0, 1, j) TAP(0, 0, f) TAP(-1, 0, e) TAP(1, 1, k) TAP(2, 1, l) TAP(2, 0, h) TAP(1, 0, g) TAP(1, 2, q) TAP(0, 2, n)
    return vec4(clamp(sum / weight, min(min(f, g), min(j, k)), max(max(f, g), max(j, k))), 0.0, 0.0, 1.0);
}
//!HOOK LUMA
//!BIND HOOKED
//!SAVE WAY
//!COMPONENTS 4
//!DESC the direction of the lines around each point, and how clear it is
vec4 hook() {
    vec3 s = vec3(0.0); // slopes over a neighbourhood as wide as the steps of a slanted line
    for (int j = -4; j <= 4; j++) for (int i = -4; i <= 4; i++) {
        vec2 o = vec2(i, j) * 3.0; float x = HOOKED_texOff(o + vec2(2.0, 0.0)).x - HOOKED_texOff(o - vec2(2.0, 0.0)).x, y = HOOKED_texOff(o + vec2(0.0, 2.0)).x - HOOKED_texOff(o - vec2(0.0, 2.0)).x;
        s += vec3(x * x, y * y, x * y) * exp(-dot(o, o) / 90.0);
    }
    float d = s.x - s.y, r = sqrt(d * d + 4.0 * s.z * s.z), sum = s.x + s.y; if (sum < 1e-5) return vec4(0.5, 0.5, 0.0, 1.0);
    float a = 0.5 * atan(2.0 * s.z, d) + 1.5707963; vec2 along = vec2(cos(a), sin(a)); float clear = r / sum;
    return vec4(along * 0.5 + 0.5, smoothstep(0.72, 0.95, clear) * smoothstep(0.004, 0.03, sum), 1.0);
}
//!HOOK LUMA
//!BIND HOOKED
//!BIND WAY
//!DESC evens out the lines along their own direction: no more steps nor waves
vec4 hook() {
    vec4 w = WAY_tex(WAY_pos); float here = HOOKED_tex(HOOKED_pos).x; if (w.z <= 0.0) return vec4(here, 0.0, 0.0, 1.0); float sum = here, all = 1.0;
    for (int side = -1; side <= 1; side += 2) { // step by step, following the line where it bends, and stopping where it ends
        vec2 at = vec2(0.0), way = (w.xy * 2.0 - 1.0) * float(side); float go = 1.0;
        for (int i = 1; i <= 9; i++) {
            at += way * 1.8; vec4 n = WAY_texOff(at); vec2 next = n.xy * 2.0 - 1.0; if (dot(next, way) < 0.0) next = -next; go *= n.z * smoothstep(0.90, 0.985, dot(next, way)); if (go < 0.02) break; way = normalize(next);
            float g = go * exp(-float(i * i) / 36.0); sum += g * HOOKED_texOff(at).x; all += g;
        }
    }
    return vec4(mix(here, sum / all, w.z), 0.0, 0.0, 1.0);
}
//!HOOK LUMA
//!BIND HOOKED
//!SAVE EDGE
//!COMPONENTS 1
//!DESC how strong the edge is
vec4 hook() {
#define S(tx, ty) HOOKED_texOff(vec2(tx, ty) * 1.5).x
    float a = S(-1, -1), b = S(0, -1), c = S(1, -1), d = S(-1, 0), f = S(1, 0), g = S(-1, 1), h = S(0, 1), i = S(1, 1);
    float m = length(vec2(c + 2.0 * f + i - a - 2.0 * d - g, g + 2.0 * h + i - a - 2.0 * b - c)); return vec4(m / (m + 0.35), 0.0, 0.0, 1.0);
}
//!HOOK LUMA
//!BIND HOOKED
//!BIND EDGE
//!DESC pulls both sides of an edge together: it gets thinner, without a halo
vec4 hook() {
#define M(tx, ty) EDGE_texOff(vec2(tx, ty) * 1.5).x
    vec2 up = vec2(M(1, 0) * 2.0 + M(1, 1) + M(1, -1) - M(-1, 0) * 2.0 - M(-1, 1) - M(-1, -1), M(0, 1) * 2.0 + M(1, 1) + M(-1, 1) - M(0, -1) * 2.0 - M(1, -1) - M(-1, -1)) / 4.0;
    vec2 move = -up * 4.0; float l = length(move); if (l > 1.6) move *= 1.6 / l; return HOOKED_texOff(move);
}
