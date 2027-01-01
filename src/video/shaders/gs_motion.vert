#version 460
// Where each point of the scene was in the picture shown before: for DLSS. The console's depth says how far a point is (between.rs).
layout(location = 0) in vec3 now;
layout(location = 1) in vec3 stq;
layout(location = 2) in vec4 color;
layout(location = 3) in float fog;
layout(location = 4) in vec3 mid; // halfway back to the game's picture before
layout(push_constant) uniform P { vec4 place, tex, region, how; int flags; float aref, fix, strength; } p; // how: which picture this is
layout(location = 0) out vec3 oStq;
layout(location = 1) out vec4 oColor;
layout(location = 2) out float oFog;
layout(location = 3) out vec3 oWas;
layout(location = 4) out vec2 oIs;
vec3 space(vec3 v) { float w = .99901 / (v.z + 1.9e-5); return vec3(v.xy * w, w); }
void main() {
    bool flat_ = now.z >= .9; vec3 n = flat_ ? vec3(now.xy, 1) : space(now), m = flat_ ? vec3(mid.xy, 1) : space(mid);
    vec3 is = p.how.x == 0 ? mid : now, was = p.how.x == 1 ? m : 2 * m - n; float w = p.how.x == 0 ? m.z : n.z; // 0: the one in between; 1: the game's, after one in between; 2: the game's alone
    gl_Position = vec4(is.xy * p.place.xy + p.place.zw, min(is.z * 1.00003, 1), 1); oStq = stq; oColor = color * 255; oFog = fog; oWas = was / w; oIs = is.xy;
}
