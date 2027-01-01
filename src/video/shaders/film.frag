#version 460
// A decoded film picture, brightness and colour apart in ten or eight bits (BT.601, limited range), to red, green and blue.
layout(location = 0) in vec2 uv;
layout(set = 0, binding = 0) uniform sampler2D light;
layout(set = 0, binding = 1) uniform sampler2D tint;
// steps: what the brightest value stands for, in steps of eight bits
layout(push_constant) uniform P { float steps; } p;
layout(location = 0) out vec4 result;
void main() {
    float y = (texelFetch(light, ivec2(gl_FragCoord.xy), 0).r * p.steps - 16) / 219;
    vec2 c = (textureLod(tint, uv + vec2(0.5 / vec2(textureSize(light, 0)).x, 0), 0).rg * p.steps - 128) / 224; // a colour sample lies on the left one of the two points it covers
    result = vec4(clamp(vec3(y + 1.402 * c.y, y - 0.344136 * c.x - 0.714136 * c.y, y + 1.772 * c.x), 0, 1), 1);
}
