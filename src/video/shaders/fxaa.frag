#version 460
// Edge smoothing on the finished picture, after the method of FXAA 3.11 (T. Lottes): finds the direction and the ends of each edge.
layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 color;
layout(set = 0, binding = 0) uniform sampler2D image;
layout(push_constant) uniform P { vec4 a, b, c; } p; // a.zw: one pixel
float luma(vec3 c) { return dot(c, vec3(.299, .587, .114)); }
vec3 at(vec2 q) { return textureLod(image, q, 0).rgb; }
void main() {
    vec2 px = p.a.zw; vec3 m = at(uv); float M = luma(m), N = luma(at(uv - vec2(0, px.y))), S = luma(at(uv + vec2(0, px.y))), W = luma(at(uv - vec2(px.x, 0))), E = luma(at(uv + vec2(px.x, 0)));
    float hi = max(M, max(max(N, S), max(W, E))), lo = min(M, min(min(N, S), min(W, E))), range = hi - lo;
    if (range < max(.0312, hi * .125)) { color = vec4(m, 1); return; }
    float NW = luma(at(uv - px)), SE = luma(at(uv + px)), NE = luma(at(uv + vec2(px.x, -px.y))), SW = luma(at(uv + vec2(-px.x, px.y)));
    float horz = abs(NW + SW - 2 * W) + 2 * abs(N + S - 2 * M) + abs(NE + SE - 2 * E), vert = abs(NW + NE - 2 * N) + 2 * abs(W + E - 2 * M) + abs(SW + SE - 2 * S);
    bool h = horz >= vert; float a = h ? N : W, b = h ? S : E, ga = abs(a - M), gb = abs(b - M); float side = h ? px.y : px.x; bool first = ga >= gb; if (first) side = -side;
    float mean = .5 * (M + (first ? a : b)), grad = .25 * max(ga, gb); vec2 q = uv + (h ? vec2(0, side * .5) : vec2(side * .5, 0)), step_ = h ? vec2(px.x, 0) : vec2(0, px.y);
    const float far[10] = float[](1, 1.5, 2, 2, 2, 2, 2, 4, 8, 8); vec2 q0 = q, q1 = q; float e0 = 0, e1 = 0; bool d0 = false, d1 = false;
    for (int i = 0; i < 10 && !(d0 && d1); i++) {
        if (!d0) { q0 -= step_ * far[i]; e0 = luma(at(q0)) - mean; d0 = abs(e0) >= grad; }
        if (!d1) { q1 += step_ * far[i]; e1 = luma(at(q1)) - mean; d1 = abs(e1) >= grad; }
    }
    float l0 = h ? uv.x - q0.x : uv.y - q0.y, l1 = h ? q1.x - uv.x : q1.y - uv.y; bool near0 = l0 < l1; bool good = ((near0 ? e0 : e1) < 0) != (M - mean < 0);
    float move = good ? .5 - min(l0, l1) / (l0 + l1) : 0; float avg = (2 * (N + S + W + E) + NW + NE + SW + SE) / 12, sub = clamp(abs(avg - M) / range, 0, 1); sub = (3 - 2 * sub) * sub * sub; move = max(move, sub * sub * p.b.x);
    color = vec4(at(uv + (h ? vec2(0, side * move) : vec2(side * move, 0))), 1);
}
