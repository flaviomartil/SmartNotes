// One shader for everything on screen. Each instance is a shape described by
// its distance field, so edges stay sharp at every zoom.
struct View { offset: vec2f, size: vec2f, scale: f32, p0: f32, p1: f32, p2: f32 };
@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var atlas: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct In {
  @location(0) a: vec4f,
  @location(1) b: vec4f,
  @location(2) fill: vec4f,
  @location(3) edge: vec4f,
  @location(4) kind: u32,
};
struct Out {
  @builtin(position) pos: vec4f,
  @location(0) p: vec2f,
  @location(1) uv: vec2f,
  @location(2) @interpolate(flat) a: vec4f,
  @location(3) @interpolate(flat) b: vec4f,
  @location(4) @interpolate(flat) fill: vec4f,
  @location(5) @interpolate(flat) edge: vec4f,
  @location(6) @interpolate(flat) kind: u32,
};

@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Out {
  let c = vec2f(f32(i & 1u), f32(i >> 1u));
  let pad = vec2f(1.0 / view.scale);
  var lo = v.a.xy - pad;
  var hi = v.a.xy + v.a.zw + pad;
  if (v.kind == 1u || v.kind == 5u) {
    let r = max(v.b.x, v.b.y) + pad;
    lo = min(v.a.xy, v.a.zw) - r;
    hi = max(v.a.xy, v.a.zw) + r;
  } else if (v.kind == 2u) {
    lo = v.a.xy;
    hi = v.a.xy + v.a.zw;
  } else if (v.kind == 3u) {
    let q = v.a.xy; let u = v.a.zw; let w = v.b.xy;
    lo = q + min(min(u, w), min(u + w, vec2f(0.0))) - pad;
    hi = q + max(max(u, w), max(u + w, vec2f(0.0))) + pad;
  } else if (v.kind == 6u) {
    lo = lo - v.b.y;
    hi = hi + v.b.y;
  }
  var o: Out;
  o.p = mix(lo, hi, c);
  o.uv = mix(v.b.xy, v.b.zw, c);
  let px = o.p * view.scale + view.offset;
  o.pos = vec4f(px.x / view.size.x * 2.0 - 1.0, 1.0 - px.y / view.size.y * 2.0, 0.0, 1.0);
  o.a = v.a; o.b = v.b; o.fill = v.fill; o.edge = v.edge; o.kind = v.kind;
  return o;
}

fn cross2(a: vec2f, b: vec2f) -> f32 { return a.x * b.y - a.y * b.x; }

fn hash(p: vec2f) -> f32 {
  var q = fract(vec3f(p.xyx) * 0.1031);
  q = q + dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}
fn noise(p: vec2f) -> f32 {
  let i = floor(p); let f = fract(p);
  return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), f.x), mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0)), f.x), f.y);
}

fn shade(v: Out) -> vec4f {
  var d = 0.0;
  var border = 0.0;
  if (v.kind == 0u || v.kind >= 6u) {
    let h = v.a.zw * 0.5;
    let q = abs(v.p - v.a.xy - h) - (h - v.b.x);
    d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - v.b.x;
    if (v.kind == 6u) {
      let k = smoothstep(v.b.y, -v.b.y, d);
      return vec4f(v.fill.rgb, 1.0) * v.fill.a * k;
    }
    if (v.kind == 7u) {
      // The corners: in the box, but outside its rounding.
      let o = abs(v.p - v.a.xy - h) - h;
      d = max(-d, max(o.x, o.y));
    } else {
      border = v.b.y;
    }
  } else if (v.kind == 1u || v.kind == 5u) {
    let ab = v.a.zw - v.a.xy;
    let t = clamp(dot(v.p - v.a.xy, ab) / max(dot(ab, ab), 1e-6), 0.0, 1.0);
    d = length(v.p - v.a.xy - ab * t) - mix(v.b.x, v.b.y, t);
  } else if (v.kind == 2u) {
    let a = textureSampleLevel(atlas, samp, v.uv, 0.0).r * v.fill.a;
    return vec4f(v.fill.rgb * a, a);
  } else if (v.kind == 3u) {
    let u = v.a.zw; let w = v.b.xy; let q = v.p - v.a.xy;
    let det = cross2(u, w);
    let s = cross2(q, w) / det;
    let t = cross2(u, q) / det;
    d = -min(min(s, 1.0 - s) * abs(det) / length(w), min(t, 1.0 - t) * abs(det) / length(u));
    border = v.b.z;
  } else {
    let q = abs(fract((v.p - v.a.xy) / v.b.x) - 0.5) * v.b.x;
    if (v.b.z < 0.5) { d = length(q) - v.b.y; }
    else if (v.b.z < 1.5) { d = q.y - v.b.y; }
    else { d = min(q.x, q.y) - v.b.y; }
    // The quad is padded; the pattern is not.
    let h = v.a.zw * 0.5;
    let o = abs(v.p - v.a.xy - h) - h;
    d = max(d, max(o.x, o.y));
  }
  var cov = clamp(0.5 - d * view.scale, 0.0, 1.0);
  if (v.kind == 5u) { cov = cov * mix(0.12, 1.0, smoothstep(0.34, 0.5, noise(v.p * 1.5))); }
  var col = v.fill;
  if (border > 0.0) {
    col = mix(v.edge, v.fill, clamp(0.5 - (d + border) * view.scale, 0.0, 1.0));
  }
  let a = col.a * cov;
  return vec4f(col.rgb * a, a);
}

@fragment fn fs(v: Out) -> @location(0) vec4f { return shade(v); }

// Highlighter: the darker of paper and marker wins, so overlaps never build up.
@fragment fn fs_marker(v: Out) -> @location(0) vec4f {
  let c = shade(v);
  return vec4f(c.rgb + vec3f(1.0 - c.a), 1.0);
}

// The same on dark paper, where the lighter one wins.
@fragment fn fs_marker_night(v: Out) -> @location(0) vec4f {
  let c = shade(v);
  return vec4f(c.rgb * 0.42, 1.0);
}

@fragment fn fs_picture(v: Out) -> @location(0) vec4f {
  let c = textureSample(atlas, samp, v.uv);
  return vec4f(c.rgb * c.a, c.a);
}
