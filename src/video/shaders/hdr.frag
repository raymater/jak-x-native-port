#version 460
// The finished picture, menus included, to an HDR screen: brightness in candelas per square metre along the curve of HDR10 (SMPTE ST 2084), in the colours of
// BT.2020; or, for macOS, in proportion to the white of ordinary programs.
layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 color;
layout(set = 0, binding = 0) uniform sampler2D image; // as an ordinary screen would receive it (gamma 2.2), but brighter than white here and there
layout(push_constant) uniform P { vec4 a, b, c; } p; // a.xy: size; a.z: brightness of white; a.w: 1 for macOS
void main() {
    vec3 l = pow(max(texelFetch(image, ivec2(uv * p.a.xy), 0).rgb, 0), vec3(2.2)); if (p.a.w > 0) { color = vec4(l, 1); return; }
    l = vec3(dot(l, vec3(.627404, .329283, .043313)), dot(l, vec3(.069097, .919540, .011362)), dot(l, vec3(.016391, .088013, .895595))) * p.a.z / 10000;
    vec3 m = pow(l, vec3(.1593017578125)); vec3 c = pow((.8359375 + 18.8515625 * m) / (1 + 18.6875 * m), vec3(78.84375)); c.r = l.r > 0 ? c.r : 0; c.g = l.g > 0 ? c.g : 0; c.b = l.b > 0 ? c.b : 0;
    color = vec4(c + mix(vec3(0), vec3(fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(.06711056, .00583715)))) - .5) / 1023, greaterThan(l, vec3(0))), 1); // hides the steps
}
