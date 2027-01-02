// Agrandir l'image aux pixels de l'écran, puis la rendre plus nette
// (docs/agrandissement.md) : EASU et RCAS de FidelityFX Super Resolution 1.0,
// récrits. Un seul texte pour OpenGL ES (`src/enlarge_gl.rs`) et pour Vulkan
// (`pyrowave/shaders/easu.frag`, `rcas.frag`), qui définissent d'abord `img`,
// `FROM`, `TO` et `SHARPNESS`.
//
// Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved.
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
// THE SOFTWARE.

vec3 at(vec2 p) { return texelFetch(img, ivec2(clamp(p, vec2(0.0), FROM - 1.0)), 0).rgb; }

float luma(vec3 c) { return c.g + 0.5 * (c.r + c.b); }

void toward(inout vec2 dir, inout float len, float w, float a, float b, float c, float d, float e) {
    float dc = d - c;
    float cb = c - b;
    float x = d - b;
    float lx = clamp(abs(x) / max(max(abs(dc), abs(cb)), 1e-5), 0.0, 1.0);
    float ec = e - c;
    float ca = c - a;
    float y = e - a;
    float ly = clamp(abs(y) / max(max(abs(ec), abs(ca)), 1e-5), 0.0, 1.0);
    dir += vec2(x, y) * w;
    len += (lx * lx + ly * ly) * w;
}

void tap(inout vec3 sum, inout float total, vec2 off, vec2 dir, vec2 len, float lob, float clp, vec3 c) {
    vec2 v = vec2(dot(off, dir), dot(off, vec2(-dir.y, dir.x))) * len;
    float d2 = min(dot(v, v), clp);
    float wb = 0.4 * d2 - 1.0;
    float wa = lob * d2 - 1.0;
    wb *= wb;
    wa *= wa;
    float w = (1.5625 * wb - 0.5625) * wa;
    sum += c * w;
    total += w;
}

// `p` : le pixel à l'arrivée, ligne 0 en haut. Les douze voisins :
//   b c
// e f g h
// i j k l
//   n o
vec3 easu(vec2 p) {
    vec2 pp = (p + 0.5) * FROM / TO - 0.5;
    vec2 s = floor(pp);
    pp -= s;
    vec3 b = at(s + vec2(0.0, -1.0)); vec3 c = at(s + vec2(1.0, -1.0));
    vec3 e = at(s + vec2(-1.0, 0.0)); vec3 f = at(s); vec3 g = at(s + vec2(1.0, 0.0)); vec3 h = at(s + vec2(2.0, 0.0));
    vec3 i = at(s + vec2(-1.0, 1.0)); vec3 j = at(s + vec2(0.0, 1.0)); vec3 k = at(s + vec2(1.0, 1.0)); vec3 l = at(s + vec2(2.0, 1.0));
    vec3 n = at(s + vec2(0.0, 2.0)); vec3 o = at(s + vec2(1.0, 2.0));
    float bl = luma(b); float cl = luma(c); float el = luma(e); float fl = luma(f); float gl = luma(g); float hl = luma(h);
    float il = luma(i); float jl = luma(j); float kl = luma(k); float ll = luma(l); float nl = luma(n); float ol = luma(o);
    vec2 dir = vec2(0.0);
    float len = 0.0;
    toward(dir, len, (1.0 - pp.x) * (1.0 - pp.y), bl, el, fl, gl, jl);
    toward(dir, len, pp.x * (1.0 - pp.y), cl, fl, gl, hl, kl);
    toward(dir, len, (1.0 - pp.x) * pp.y, fl, il, jl, kl, nl);
    toward(dir, len, pp.x * pp.y, gl, jl, kl, ll, ol);
    float d2 = dot(dir, dir);
    dir = d2 < 1.0 / 32768.0 ? vec2(1.0, 0.0) : dir / sqrt(max(d2, 1e-9));
    len *= 0.5;
    len *= len;
    float stretch = dot(dir, dir) / max(abs(dir.x), abs(dir.y));
    vec2 len2 = vec2(1.0 + (stretch - 1.0) * len, 1.0 - 0.5 * len);
    float lob = 0.5 - 0.29 * len;
    float clp = 1.0 / lob;
    vec3 sum = vec3(0.0);
    float total = 0.0;
    tap(sum, total, vec2(0.0, -1.0) - pp, dir, len2, lob, clp, b);
    tap(sum, total, vec2(1.0, -1.0) - pp, dir, len2, lob, clp, c);
    tap(sum, total, vec2(-1.0, 0.0) - pp, dir, len2, lob, clp, e);
    tap(sum, total, -pp, dir, len2, lob, clp, f);
    tap(sum, total, vec2(1.0, 0.0) - pp, dir, len2, lob, clp, g);
    tap(sum, total, vec2(2.0, 0.0) - pp, dir, len2, lob, clp, h);
    tap(sum, total, vec2(-1.0, 1.0) - pp, dir, len2, lob, clp, i);
    tap(sum, total, vec2(0.0, 1.0) - pp, dir, len2, lob, clp, j);
    tap(sum, total, vec2(1.0, 1.0) - pp, dir, len2, lob, clp, k);
    tap(sum, total, vec2(2.0, 1.0) - pp, dir, len2, lob, clp, l);
    tap(sum, total, vec2(0.0, 2.0) - pp, dir, len2, lob, clp, n);
    tap(sum, total, vec2(1.0, 2.0) - pp, dir, len2, lob, clp, o);
    // Jamais plus clair ni plus sombre que les quatre pixels autour.
    vec3 lo = min(min(f, g), min(j, k));
    vec3 hi = max(max(f, g), max(j, k));
    return clamp(sum / total, lo, hi);
}

// La même netteté, à la même échelle, que l'app Mac (`Upscaler.swift`).
vec3 rcas(vec2 p) {
    vec3 e = at(p);
    vec3 b = at(p + vec2(0.0, -1.0)); vec3 d = at(p + vec2(-1.0, 0.0));
    vec3 f = at(p + vec2(1.0, 0.0)); vec3 h = at(p + vec2(0.0, 1.0));
    vec3 lo = min(min(b, d), min(f, h));
    vec3 hi = max(max(b, d), max(f, h));
    vec3 hitMin = lo / (4.0 * hi + 1e-5);
    vec3 hitMax = (1.0 - hi) / (4.0 * lo - 4.0 - 1e-5);
    vec3 lobes = max(-hitMin, hitMax);
    float lobe = max(-0.1875, min(max(max(lobes.r, lobes.g), lobes.b), 0.0)) * SHARPNESS;
    return clamp((lobe * (b + d + f + h) + e) / (4.0 * lobe + 1.0), 0.0, 1.0);
}
