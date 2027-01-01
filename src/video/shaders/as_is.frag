#version 460
layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 color;
layout(set = 0, binding = 0) uniform sampler2D image;
layout(push_constant) uniform P { vec4 area; } p; // part of the source to copy, as a colour or as a depth
void main() { color = textureLod(image, p.area.xy + uv * p.area.zw, 0); gl_FragDepth = color.r; }
