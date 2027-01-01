#version 460
// Vertices arrive in console pixels; w = 1 keeps every attribute linear on screen, as on the console.
layout(location = 0) in vec3 pos;
layout(location = 1) in vec3 stq;
layout(location = 2) in vec4 color;
layout(location = 3) in float fog;
layout(push_constant) uniform P { vec4 place, tex, region, fogColor; int flags; float aref, fix, strength; } p;
layout(location = 0) out vec3 oStq;
layout(location = 1) out vec4 oColor;
layout(location = 2) out float oFog;
void main() { gl_Position = vec4(pos.xy * p.place.xy + p.place.zw, (p.flags & (1 << 25)) != 0 ? 16777215.0 / 16777216.0 - pos.z : pos.z, 1); oStq = stq; oColor = color * 255; oFog = fog; }
