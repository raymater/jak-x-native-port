#version 460
// The port's own menu and counter: one rectangle, placed in pixels of the picture.
layout(push_constant) uniform P { vec4 at, uv, color, more; } p; // at: corner and size, from -1 to 1; more: kind (0 box, 1 letter), corner radius, size in pixels
layout(location = 0) out vec2 uv;
void main() { vec2 q = vec2(gl_VertexIndex & 1, gl_VertexIndex >> 1 & 1); const vec2 last[3] = vec2[](vec2(1, 1), vec2(1, 0), vec2(0, 1)); if (gl_VertexIndex > 2) q = last[gl_VertexIndex - 3]; uv = p.uv.xy + q * p.uv.zw; gl_Position = vec4(p.at.xy + q * p.at.zw, 0, 1); }
