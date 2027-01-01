#version 460
// The portable mode's own way of rebuilding a large picture from small ones: each is drawn a little aside from the one before, and what they show together is
// gathered here. What was gathered so far follows the movement of each point, and is held within what the small picture shows around it.
layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 color; // a: how much has been gathered there
layout(set = 0, binding = 0) uniform sampler2D small;
layout(set = 0, binding = 1) uniform sampler2D depth;
layout(set = 0, binding = 2) uniform sampler2D way;
layout(set = 0, binding = 3) uniform sampler2D before;
layout(push_constant) uniform P { vec4 size; vec4 how; } p; // size: small, large; how: by how much the scene was moved, 1 if there is nothing before, the most that is gathered
vec3 tones(vec3 c) { return vec3(dot(c, vec3(.25, .5, .25)), dot(c, vec3(.5, 0, -.5)), dot(c, vec3(-.25, .5, -.25))); }
vec3 back(vec3 c) { return vec3(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z); }
vec4 smoothly(vec2 at) { // Catmull and Rom's cubic, in five reads: stays sharp however often it is read again
    vec2 q = at * p.size.zw, n = floor(q - .5) + .5, f = q - n, a = f * (-.5 + f * (1 - .5 * f)), b = 1 + f * f * (-2.5 + 1.5 * f), c = f * (.5 + f * (2 - 1.5 * f)), d = f * f * (-.5 + .5 * f), m = b + c;
    vec2 x = (n - 1) / p.size.zw, y = (n + c / m) / p.size.zw, z = (n + 2) / p.size.zw; float k0 = m.x * a.y, k1 = a.x * m.y, k2 = m.x * m.y, k3 = d.x * m.y, k4 = m.x * d.y;
    return (textureLod(before, vec2(y.x, x.y), 0) * k0 + textureLod(before, vec2(x.x, y.y), 0) * k1 + textureLod(before, y, 0) * k2 + textureLod(before, vec2(z.x, y.y), 0) * k3 + textureLod(before, vec2(y.x, z.y), 0) * k4) / (k0 + k1 + k2 + k3 + k4);
}
void main() {
    vec2 at = uv * p.size.xy + p.how.xy, grow = p.size.zw / p.size.xy; ivec2 mid = ivec2(floor(at)), last = ivec2(p.size.xy) - 1, near = mid; float front = -1, total = 0, best = 0; vec3 sum = vec3(0), mean = vec3(0), square = vec3(0), lo = vec3(9), hi = vec3(-9);
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
        ivec2 t = clamp(mid + ivec2(x, y), ivec2(0), last); vec3 c = tones(texelFetch(small, t, 0).rgb); vec2 d = vec2(mid + ivec2(x, y)) + .5 - at; float w = exp(-2.2 * dot(d, d)), here = exp(-1.6 * dot(d * grow, d * grow));
        sum += c * w; total += w; best = max(best, here); mean += c; square += c * c; if (x == 0 || y == 0) { lo = min(lo, c); hi = max(hi, c); } float z = texelFetch(depth, t, 0).r; if (z > front) { front = z; near = t; }
    }
    vec3 now = clamp(sum / total, lo, hi); vec2 move = texelFetch(way, near, 0).rg / p.size.xy, was = uv + move; bool lost = p.how.z != 0 || any(lessThan(was, vec2(0))) || any(greaterThan(was, vec2(1)));
    if (lost) { color = vec4(back(now), best / p.how.w); return; }
    vec4 old = smoothly(was); vec3 o = tones(max(old.rgb, 0)); mean /= 9; vec3 wide = sqrt(max(square / 9 - mean * mean, 0)); float speed = length(move * p.size.zw);
    wide = wide * mix(1.5, 1, clamp(speed / 24, 0, 1)) + .004; vec3 off = (o - mean) / wide; float far = max(max(abs(off.x), abs(off.y)), abs(off.z)); if (far > 1) o = mean + (o - mean) / far; // what does not fit any more is brought back
    float kept = clamp(old.a, 0, 1) * p.how.w; if (far > 1) kept = min(kept, mix(kept, 2, clamp((far - 1) * .5, 0, 1))); float all = min(kept + best, p.how.w); color = vec4(max(back(mix(o, now, clamp(best / max(all, .001), .02, 1))), 0), all / p.how.w);
}
