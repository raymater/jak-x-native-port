#version 460
// Last step: size of the window, colours of the original television converted to sRGB, optional light cathode-ray look.
layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 color;
layout(set = 0, binding = 0) uniform sampler2D image;
layout(push_constant) uniform P { vec4 a, b, c; } p; // a: source size, size on screen; b.x: colours (0 as stored, 1 NTSC, 2 PAL); b.y: cathode-ray strength; b.z: lines of the console's picture; b.w: vibrance; c.x: for an HDR screen, how many times brighter than white the brightest lights become, 0 for an ordinary screen
vec3 toSrgb(vec3 l) { return mix(l * 12.92, 1.055 * pow(max(l, 0.0031308), vec3(1 / 2.4)) - .055, greaterThan(l, vec3(.0031308))); }
void main() {
    vec2 ratio = p.a.xy / p.a.zw; vec3 c;
    if (max(ratio.x, ratio.y) > 1.01) { c = vec3(0); for (int y = 0; y < 4; y++) for (int x = 0; x < 4; x++) c += textureLod(image, uv + (vec2(x, y) - 1.5) / 4 / p.a.zw, 0).rgb; c /= 16; } else c = textureLod(image, uv, 0).rgb;
    if (p.b.x > 0 || p.b.y > 0) {
        vec3 l = mix(c / 12.92, pow((max(c, 0) + .055) / 1.055, vec3(2.4)), greaterThan(c, vec3(.04045))); // same curve in and out: the brightness the artists chose stays
        if (p.b.y > 0) { // each line glows, wider when brighter; the average light stays the same
            float s = (fract(uv.y * p.b.z) - .5) * 2; vec3 wide = mix(vec3(5), vec3(1.6), sqrt(l)); vec3 beam = exp(-s * s * wide) ; vec3 mean = .886227 * vec3(1) / sqrt(wide) * (1 - exp(-1.8 * sqrt(wide)) * .6);
            int m = int(gl_FragCoord.x) % 3; vec3 mask = vec3(m == 0, m == 1, m == 2) * .45 + .85; l *= mix(vec3(1), min(beam / mean, 1.8) * mask, p.b.y * .6);
        }
        if (p.b.x == 1) l = vec3(dot(l, vec3(.939542, .050181, .010277)), dot(l, vec3(.017772, .965793, .016435)), dot(l, vec3(-.001622, -.004370, 1.005991))); // SMPTE C primaries
        else if (p.b.x == 2) l = vec3(dot(l, vec3(1.044043, -.044043, 0)), l.g, dot(l, vec3(0, .011793, .988207))); // EBU primaries
        c = toSrgb(clamp(l, 0, 1));
        if (p.b.w > 0) { // dull colours gain more than vivid ones, skin less than the rest; the brightness stays
            float y = dot(c, vec3(.2126, .7152, .0722)), hi = max(c.r, max(c.g, c.b)), lo = min(c.r, min(c.g, c.b)); float s = hi > 0 ? (hi - lo) / hi : 0; float skin = c.r > c.g && c.g > c.b ? smoothstep(.1, .3, s) * (1 - smoothstep(.55, .75, s)) : 0;
            vec3 d = (c - y) * p.b.w * (1 - s) * (1 - .6 * skin) + c - y; float k = 1; for (int i = 0; i < 3; i++) { if (y + d[i] > 1) k = min(k, (1 - y) / d[i]); if (y + d[i] < 0) k = min(k, -y / d[i]); } c = y + d * k;
        }
        if (p.c.x > 0) { // only the lights change: up to three quarters of the way to white everything stays as on an ordinary screen, then it grows, all three colours alike, so that neither hue nor saturation moves
            vec3 l = pow(c, vec3(2.2)); float m = .5 * (dot(l, vec3(.2126, .7152, .0722)) + max(l.r, max(l.g, l.b))), t = max(m - .5, 0) * 2; color = vec4(c * pow(1 + (p.c.x - 1) * t * t * t / max(m, .5), 1 / 2.2), 1); return;
        }
        c += (fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(.06711056, .00583715)))) - .5) / 255; // hides steps between dark shades
    }
    color = vec4(c, 1);
}
