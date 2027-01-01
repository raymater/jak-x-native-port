//! Writes the shaders of src/video/shaders in Metal's own language, when the program is built for macOS: one source for every system, so
//! that the picture is the same everywhere. Each shader becomes a structure whose members are what it reads and writes; its
//! functions stay as they are. Understands what these shaders use, no more: anything else stops the build.
use std::fmt::Write;
pub const HEAD: &str = r#"#include <metal_stdlib>
using namespace metal;
constant int Samples [[function_constant(0)]];
struct sampler2D { texture2d<float> t; sampler s; };
template<class A, class B> inline auto g_min(A a, B b) -> decltype(a + b) { typedef decltype(a + b) T; return min(T(a), T(b)); }
template<class A, class B> inline auto g_max(A a, B b) -> decltype(a + b) { typedef decltype(a + b) T; return max(T(a), T(b)); }
template<class A, class B, class C> inline auto g_clamp(A a, B b, C c) -> decltype(a + b + c) { typedef decltype(a + b + c) T; return min(max(T(a), T(b)), T(c)); }
template<class A, class B, class C> inline auto g_mix(A a, B b, C c) -> decltype(a + b) { typedef decltype(a + b) T; return mix(T(a), T(b), T(c)); }
inline float3 g_mix(float3 a, float3 b, bool3 c) { return select(a, b, c); }
template<class A, class B, class C> inline auto g_smoothstep(A a, B b, C c) -> decltype(a + b + c) { typedef decltype(a + b + c) T; return smoothstep(T(a), T(b), T(c)); }
template<class A, class B> inline auto g_mod(A a, B b) -> decltype(a + b) { return a - b * floor(a / b); }
template<class A> inline bool3 g_greaterThan(A a, A b) { return a > b; }
inline float g_atan(float y, float x) { return atan2(y, x); }
inline uint g_floatBitsToUint(float v) { return as_type<uint>(v); }
inline float g_uintBitsToFloat(uint v) { return as_type<float>(v); }
inline uint g_packUnorm2x16(float2 v) { return pack_float_to_unorm2x16(v); }
inline float2 g_unpackUnorm2x16(uint v) { return unpack_unorm2x16_to_float(v); }
inline uint g_packUnorm4x8(float4 v) { return pack_float_to_unorm4x8(v); }
inline float4 g_unpackUnorm4x8(uint v) { return unpack_unorm4x8_to_float(v); }
inline uint g_packHalf2x16(float2 v) { return as_type<uint>(half2(v)); }
inline float2 g_unpackHalf2x16(uint v) { return float2(as_type<half2>(v)); }
inline float4 g_texture(sampler2D i, float2 at) { return i.t.sample(i.s, at); }
inline float4 g_textureLod(sampler2D i, float2 at, float l) { return i.t.sample(i.s, at, level(l)); }
inline float4 g_textureGrad(sampler2D i, float2 at, float2 dx, float2 dy) { return i.t.sample(i.s, at, gradient2d(dx, dy)); }
inline float4 g_texelFetch(sampler2D i, int2 at, int l) { return i.t.read(uint2(at), uint(l)); }
inline int2 g_textureSize(sampler2D i, int l) { return int2(int(i.t.get_width(uint(l))), int(i.t.get_height(uint(l)))); }
inline int g_textureQueryLevels(sampler2D i) { return int(i.t.get_num_mip_levels()); }
"#;
/// Two of the layer's own: the average of the several samples of each point, which Metal only makes for whole pictures.
pub const TAIL: &str = r#"
struct average_out { float4 color [[color(0)]]; };
fragment average_out average_frag(float4 at [[position]], texture2d_ms<float> image [[texture(0)]]) { uint n = image.get_num_samples(); float4 s = float4(0); for (uint i = 0; i < n; i++) s += image.read(uint2(at.xy), i); average_out o; o.color = s / float(n); return o; }
"#;
#[derive(Clone, PartialEq, Debug)]
struct Token { t: String, name: bool }
fn tokens(s: &str) -> Vec<Token> {
    let c: Vec<char> = s.chars().collect(); let mut v = vec![]; let mut i = 0;
    while i < c.len() {
        let from = i; if c[i].is_whitespace() { while i < c.len() && c[i].is_whitespace() { i += 1; } v.push(Token { t: if c[from..i].contains(&'\n') { "\n".into() } else { " ".into() }, name: false }); continue; }
        let word = |x: char| x.is_ascii_alphanumeric() || x == '_'; let number = c[i].is_ascii_digit() || c[i] == '.' && c.get(i + 1).is_some_and(|d| d.is_ascii_digit());
        if number { while i < c.len() && (word(c[i]) || c[i] == '.' || (c[i] == '-' && c[i - 1] == 'e' && c[from + 1] != 'x')) { i += 1; } } else if word(c[i]) { while i < c.len() && word(c[i]) { i += 1; } } else { i += 1; }
        let t: String = c[from..i].iter().collect(); v.push(Token { name: !number && word(c[from]), t });
    } v
}
fn kind(t: &str) -> &str { match t { "vec2" => "float2", "vec3" => "float3", "vec4" => "float4", "ivec2" => "int2", "ivec3" => "int3", "ivec4" => "int4", "uvec2" => "uint2", "uvec3" => "uint3", "mat3" => "float3x3", "mat4" => "float4x4", t => t } }
const TYPES: [&str; 12] = ["float", "int", "uint", "bool", "vec2", "vec3", "vec4", "ivec2", "uvec2", "uvec3", "mat3", "mat4"];
const RENAMED: [&str; 22] = ["atan", "floatBitsToUint", "uintBitsToFloat", "packUnorm2x16", "unpackUnorm2x16", "packUnorm4x8", "unpackUnorm4x8", "packHalf2x16", "unpackHalf2x16", "min", "max", "clamp", "mix", "smoothstep", "mod", "greaterThan", "texture", "textureLod", "textureGrad", "texelFetch", "textureSize", "textureQueryLevels"];
/// A piece of code; `head`: the brackets of a function's parameters.
fn code(t: &[Token], head: bool) -> String {
    let mut o = String::new(); let mut i = 0; let mut last = String::new(); let next = |mut i: usize| { while i < t.len() && t[i].t.trim().is_empty() { i += 1; } i }; let mut closing: Vec<(i32, bool)> = vec![]; let mut depth = 0;
    while i < t.len() {
        let w = &t[i]; if w.t.trim().is_empty() { o += &w.t; i += 1; continue; } let field = last == ".";
        if w.name && !field {
            let n = next(i + 1); let after = t.get(n).map_or("", |t| t.t.as_str());
            if w.t == "inout" { let (k, v) = (n, next(n + 1)); write!(o, "thread {} &{}", kind(&t[k].t), t[v].t).unwrap(); last = t[v].t.clone(); i = v + 1; continue; }
            if TYPES.contains(&w.t.as_str()) && after == "[" { let mut e = n; while t[e].t != "]" { e += 1; } let p = next(e + 1); if t[p].t != "(" { panic!("an array of {} out of place", w.t); } o.push('{'); closing.push((depth, true)); depth += 1; last = "(".into(); i = p + 1; continue; } // a list of values
            if head && TYPES.contains(&w.t.as_str()) { let v = n; let b = next(v + 1); if t.get(b).is_some_and(|t| t.t == "[") { let mut e = b; while t[e].t != "]" { e += 1; } write!(o, "thread {} *{}", kind(&w.t), t[v].t).unwrap(); last = t[v].t.clone(); i = e + 1; continue; } }
            let new = match w.t.as_str() { "discard" => "discard_fragment()", "dFdx" => "dfdx", "dFdy" => "dfdy", "gl_SampleMask" => { let mut e = n; while t[e].t != "]" { e += 1; } o += "SampleMask"; last = "]".into(); i = e + 1; continue; } "highp" | "mediump" => panic!("precision"), x if after == "(" && RENAMED.contains(&x) => { o += "g_"; x } x => kind(x) };
            if new.starts_with("gl_") { o += &new[3..]; } else { o += new; } last = w.t.clone(); i += 1; continue;
        }
        match w.t.as_str() { "(" => { closing.push((depth, false)); depth += 1; o.push('('); } ")" => { depth -= 1; let (d, list) = closing.pop().unwrap(); assert_eq!(d, depth); o.push(if list { '}' } else { ')' }); } x => o += x }
        last = w.t.clone(); i += 1;
    } o
}
#[derive(Default)]
struct Shader { constants: String, structs: String, body: String, inputs: Vec<(u32, String, String)>, outputs: Vec<(u32, u32, String, String)>, images: Vec<(u32, String)>, buffers: Vec<(u32, bool, String)>, push: Option<String>, own: String }
/// `name`: the function's, once in Metal; `t`: the source without its directives (glslangValidator -E).
pub fn shader(name: &str, t: &str) -> String {
    let t: String = t.lines().filter(|l| !l.trim_start().starts_with('#')).collect::<Vec<_>>().join("\n"); let all = tokens(&t); let mut s = Shader::default(); let mut i = 0; let (vertex, compute) = (name.ends_with("_vert"), name.ends_with("_comp"));
    while i < all.len() {
        if all[i].t.trim().is_empty() { i += 1; continue; } let from = i; let mut depth = 0; let mut braces = false; let mut e = i;
        loop { match all[e].t.as_str() { "{" => { depth += 1; braces = true; } "}" => { depth -= 1; if depth == 0 && all[from].t != "layout" && all[from].t != "const" { e += 1; break; } } ";" if depth == 0 => { e += 1; break; } _ => {} } e += 1; } i = e;
        let d = &all[from..e]; let words: Vec<&str> = d.iter().map(|t| t.t.as_str()).filter(|t| !t.trim().is_empty()).collect();
        if words[0] == "layout" {
            let end = words.iter().position(|w| *w == ")").unwrap(); let value = |n: &str| words[..end].iter().position(|w| *w == n).filter(|p| words[p + 1] == "=").map(|p| words[p + 2].parse::<u32>().unwrap()); let r = &words[end + 1..];
            match r[0] {
                "in" if compute => assert_eq!(value("local_size_x").zip(value("local_size_y")), Some((8, 8))),
                "in" => s.inputs.push((value("location").unwrap(), kind(r[1]).into(), r[2].into())), "out" => s.outputs.push((value("location").unwrap(), value("index").unwrap_or(0), kind(r[1]).into(), r[2].into())),
                "const" => assert_eq!((value("constant_id"), r[2]), (Some(0), "Samples")), "uniform" if r[1] == "sampler2D" => s.images.push((value("binding").unwrap(), r[2].into())),
                "uniform" => { let (a, b) = (d.iter().position(|t| t.t == "{").unwrap(), d.iter().rposition(|t| t.t == "}").unwrap()); write!(s.structs, "struct Push {{{}}};\n", code(&d[a + 1..b], false).replace('\n', " ")).unwrap(); s.push = Some(r[r.len() - 2].into()); }
                "buffer" | "readonly" => { let ro = r[0] == "readonly"; let at = r.iter().position(|w| *w == "{").unwrap(); assert_eq!(r[at + 1], "uint"); s.buffers.push((value("binding").unwrap(), ro, r[at + 2].into())); } x => panic!("{name}: {x}?"),
            }
        }
        else if words[0] == "const" { let t = code(&d[1..], false); writeln!(s.constants, "constant{t}").unwrap(); }
        else if braces {
            let open = d.iter().position(|t| t.t == "(").unwrap(); let close = d.iter().position(|t| t.t == ")").unwrap(); let text = code(&d[..open + 1], false) ; // its own name is never one of the renamed: said below
            let own = d[..open].iter().rev().find(|t| t.name).unwrap(); if RENAMED.contains(&own.t.as_str()) { panic!("{name}: a function called {}", own.t); }
            let mut inner = code_after(&d[close..]); if own.t == "main" { inner = inner.replacen(')', ")", 1); } let text = if own.t == "main" { "void run(".to_string() } else { text }; writeln!(s.body, "    {text}{}{inner}", code(&d[open + 1..close], true)).unwrap();
        }
        else { writeln!(s.own, "    {}", code(d, false)).unwrap(); }
    }
    write(name, s, vertex, compute)
}
fn code_after(d: &[Token]) -> String { format!("){}", code(&d[1..], false)) } // from the bracket that closes the parameters
fn write(name: &str, s: Shader, vertex: bool, compute: bool) -> String {
    let mut o = format!("namespace {name}_ {{\n{}{}struct Shader {{\n", s.constants, s.structs); let (mut give, mut args) = (vec![], vec![]);
    if let Some(p) = &s.push { writeln!(o, "    Push {p};").unwrap(); give.push("push".to_string()); args.push(format!("constant {name}_::Push &push [[buffer(8)]]")); }
    for (n, i) in &s.images { writeln!(o, "    sampler2D {i};").unwrap(); give.push(format!("sampler2D{{t{n}, s{n}}}")); args.push(format!("texture2d<float> t{n} [[texture({n})]], sampler s{n} [[sampler({n})]]")); }
    for (n, ro, b) in &s.buffers { let q = if *ro { "device const uint *" } else { "device uint *" }; writeln!(o, "    {q}{b};").unwrap(); give.push(format!("b{n}")); args.push(format!("{q}b{n} [[buffer({n})]]")); }
    for (_, k, n) in &s.inputs { writeln!(o, "    {k} {n};").unwrap(); give.push(format!("in.{n}")); }
    for (used, line, value, arg) in [("VertexIndex", "int", "int(index)", "uint index [[vertex_id]]"), ("GlobalInvocationID", "uint3", "place", "uint3 place [[thread_position_in_grid]]")] { if s.body.contains(used) { writeln!(o, "    {line} {used};").unwrap(); give.push(value.into()); args.push(arg.into()); } }
    if !vertex && !compute { o += "    float4 FragCoord;\n"; give.push("in.at".into()); }
    for (_, _, k, n) in &s.outputs { writeln!(o, "    {k} {n};").unwrap(); } if vertex { o += "    float4 Position;\n"; } let (mask, depth) = (s.body.contains("SampleMask"), s.body.contains("FragDepth")); if mask { o += "    uint SampleMask;\n"; } if depth { o += "    float FragDepth;\n"; }
    write!(o, "{}{}}};\n}}\n", s.own, s.body).unwrap(); let start = format!("{name}_::Shader v = {{{}}};{} v.run();", give.join(", "), if mask { " v.SampleMask = ~0u;" } else { "" });
    if compute { writeln!(o, "kernel void {name}({}) {{ {start} }}", args.join(", ")).unwrap(); return o; }
    let fields = |v: Vec<String>| v.iter().map(|f| format!(" {f};")).collect::<String>();
    if vertex {
        if !s.inputs.is_empty() { writeln!(o, "struct {name}_in {{{} }};", fields(s.inputs.iter().map(|(l, k, n)| format!("{k} {n} [[attribute({l})]]")).collect())).unwrap(); args.insert(0, format!("{name}_in in [[stage_in]]")); }
        writeln!(o, "struct {name}_out {{ float4 at [[position, invariant]];{} }};", fields(s.outputs.iter().map(|(l, _, k, n)| format!("{k} {n} [[user(l{l})]]")).collect())).unwrap();
        writeln!(o, "vertex {name}_out {name}({}) {{ {start} {name}_out o; o.at = float4(v.Position.x, -v.Position.y, v.Position.zw);{} return o; }}", args.join(", "), fields(s.outputs.iter().map(|x| format!("o.{0} = v.{0}", x.3)).collect())).unwrap(); // upwards there, downwards in Vulkan
    } else {
        writeln!(o, "struct {name}_in {{ float4 at [[position]];{} }};", fields(s.inputs.iter().map(|(l, k, n)| format!("{k} {n} [[user(l{l})]]")).collect())).unwrap(); args.insert(0, format!("{name}_in in [[stage_in]]")); let two = s.outputs.iter().any(|x| x.1 > 0);
        let mut f: Vec<String> = s.outputs.iter().map(|(l, i, k, n)| if two { format!("{k} {n} [[color({l}), index({i})]]") } else { format!("{k} {n} [[color({l})]]") }).collect(); let mut g: Vec<String> = s.outputs.iter().map(|x| format!("o.{0} = v.{0}", x.3)).collect();
        if mask { f.push("uint mask [[sample_mask]]".into()); g.push("o.mask = v.SampleMask".into()); } if depth { f.push("float depth [[depth(any)]]".into()); g.push("o.depth = v.FragDepth".into()); }
        writeln!(o, "struct {name}_out {{{} }};\nfragment {name}_out {name}({}) {{ {start} {name}_out o;{} return o; }}", fields(f), args.join(", "), fields(g)).unwrap();
    } o
}
