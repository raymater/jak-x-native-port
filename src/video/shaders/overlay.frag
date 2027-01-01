#version 460
layout(push_constant) uniform P { vec4 at, uv, color, more; } p;
layout(set = 0, binding = 0) uniform sampler2D letters;
layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 color;
void main() {
    float in_, dark = 0;
    if (p.more.x == 2) { color = texture(letters, uv) * p.color.a; return; } // one of our own drawings
    if (p.more.x == 1) { // distance to the letter's outline, in pixels of the screen; a dark edge keeps it readable on anything
        float d = (texture(letters, uv).r - .5) * 12 * p.more.y; in_ = clamp(d + .5, 0, 1); dark = clamp(d + .5 + p.more.z, 0, 1) * .85;
    } else { vec2 size = p.more.zw, q = abs(uv * size - size / 2) - size / 2 + p.more.y; float d = length(max(q, 0)) + min(max(q.x, q.y), 0) - p.more.y; in_ = clamp(.5 - d, 0, 1); if (p.more.x == 3) in_ *= clamp(d + size.y * .09 + .5, 0, 1); }
    float a = in_ * p.color.a; vec3 c = min(p.color.rgb * (p.more.x == 1 ? 1 : 1.08 - .16 * uv.y), vec3(1)); color = vec4(c * a, a + (1 - in_) * dark * p.color.a); // the colour never goes beyond white: an HDR screen would show it
}
