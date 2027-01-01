#version 460
// How far each point of the scene was in the picture before, if it belongs to the still world: from how the camera moved, and from the depth (between.rs).
layout(location = 0) in vec2 uv;
layout(location = 0) out vec2 way;
layout(set = 0, binding = 0) uniform sampler2D image;
layout(push_constant) uniform P { vec4 a, b, c, grid; vec4 left; } p; // a, b, c: the camera's movement, line by line; grid: points per console pixel, by how much the scene was moved; left: where this piece of the screen begins
void main() {
    vec2 at = (floor(gl_FragCoord.xy) + 0.5 - p.grid.zw) / p.grid.xy - vec2(p.left.x, 0); float w = .99901 / (texelFetch(image, ivec2(gl_FragCoord.xy), 0).r + 1.9e-5); vec4 v = vec4(at * w, w, 1);
    vec3 o = vec3(dot(p.a, v), dot(p.b, v), dot(p.c, v)); way = o.z > 0.25 ? (o.xy / o.z - at) * p.grid.xy : vec2(0);
}
