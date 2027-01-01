// Agrandir l'image aux pixels de l'écran, puis la rendre plus nette
// (docs/agrandissement.md) : EASU et RCAS de FidelityFX Super Resolution 1.0,
// récrits pour des nuanceurs de pixels de niveau 10. Compilés au premier
// agrandissement (`upscaler.rs`), avec `vs` de `render.hlsl`.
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
struct VSOut { float4 pos : SV_Position; float2 uv : TEXCOORD0; };
Texture2D img : register(t0);
cbuffer Enlarge : register(b0) {
    // Taille de l'image lue ; taille à remplir.
    float2 from; float2 to;
    // Coin de l'image dans la fenêtre (RCAS), et sa netteté, de 0 à 1.
    float2 origin; float sharpness; float unused;
};
float3 at(int2 p) { return img.Load(int3(clamp(p, int2(0, 0), int2(from) - 1), 0)).rgb; }

// EASU : douze voisins, pondérés le long du contour qui passe là.
float luma(float3 c) { return c.g + 0.5 * (c.r + c.b); }
void toward(inout float2 dir, inout float len, float w, float a, float b, float c, float d, float e) {
    float dc = d - c;
    float cb = c - b;
    float x = d - b;
    float lx = saturate(abs(x) / max(max(abs(dc), abs(cb)), 1e-5));
    float ec = e - c;
    float ca = c - a;
    float y = e - a;
    float ly = saturate(abs(y) / max(max(abs(ec), abs(ca)), 1e-5));
    dir += float2(x, y) * w;
    len += (lx * lx + ly * ly) * w;
}
void tap(inout float3 sum, inout float total, float2 off, float2 dir, float2 len, float lob, float clp, float3 c) {
    float2 v = float2(dot(off, dir), dot(off, float2(-dir.y, dir.x))) * len;
    float d2 = min(dot(v, v), clp);
    float wb = 0.4 * d2 - 1.0;
    float wa = lob * d2 - 1.0;
    wb *= wb;
    wa *= wa;
    float w = (1.5625 * wb - 0.5625) * wa;
    sum += c * w;
    total += w;
}
float4 ps_easu(VSOut i) : SV_Target {
    float2 pp = i.pos.xy * from / to - 0.5;
    float2 fp = floor(pp);
    pp -= fp;
    int2 o = int2(fp);
    //      b c
    //    e f g h
    //    i j k l
    //      n o
    float3 b = at(o + int2(0, -1)), c = at(o + int2(1, -1));
    float3 e = at(o + int2(-1, 0)), f = at(o), g = at(o + int2(1, 0)), h = at(o + int2(2, 0));
    float3 ii = at(o + int2(-1, 1)), j = at(o + int2(0, 1)), k = at(o + int2(1, 1)), l = at(o + int2(2, 1));
    float3 n = at(o + int2(0, 2)), oo = at(o + int2(1, 2));
    float bl = luma(b), cl = luma(c), el = luma(e), fl = luma(f), gl = luma(g), hl = luma(h);
    float il = luma(ii), jl = luma(j), kl = luma(k), ll = luma(l), nl = luma(n), ol = luma(oo);
    float2 dir = 0;
    float len = 0;
    toward(dir, len, (1 - pp.x) * (1 - pp.y), bl, el, fl, gl, jl);
    toward(dir, len, pp.x * (1 - pp.y), cl, fl, gl, hl, kl);
    toward(dir, len, (1 - pp.x) * pp.y, fl, il, jl, kl, nl);
    toward(dir, len, pp.x * pp.y, gl, jl, kl, ll, ol);
    float d2 = dot(dir, dir);
    dir = d2 < 1.0 / 32768.0 ? float2(1, 0) : dir / sqrt(max(d2, 1e-9));
    len = len * 0.5;
    len *= len;
    float stretch = dot(dir, dir) / max(abs(dir.x), abs(dir.y));
    float2 len2 = float2(1.0 + (stretch - 1.0) * len, 1.0 - 0.5 * len);
    float lob = 0.5 + (0.25 - 0.04 - 0.5) * len;
    float clp = 1.0 / lob;
    float3 sum = 0;
    float total = 0;
    tap(sum, total, float2(0, -1) - pp, dir, len2, lob, clp, b);
    tap(sum, total, float2(1, -1) - pp, dir, len2, lob, clp, c);
    tap(sum, total, float2(-1, 0) - pp, dir, len2, lob, clp, e);
    tap(sum, total, float2(0, 0) - pp, dir, len2, lob, clp, f);
    tap(sum, total, float2(1, 0) - pp, dir, len2, lob, clp, g);
    tap(sum, total, float2(2, 0) - pp, dir, len2, lob, clp, h);
    tap(sum, total, float2(-1, 1) - pp, dir, len2, lob, clp, ii);
    tap(sum, total, float2(0, 1) - pp, dir, len2, lob, clp, j);
    tap(sum, total, float2(1, 1) - pp, dir, len2, lob, clp, k);
    tap(sum, total, float2(2, 1) - pp, dir, len2, lob, clp, l);
    tap(sum, total, float2(0, 2) - pp, dir, len2, lob, clp, n);
    tap(sum, total, float2(1, 2) - pp, dir, len2, lob, clp, oo);
    // Jamais plus clair ni plus sombre que les quatre pixels autour.
    float3 lo = min(min(f, g), min(j, k));
    float3 hi = max(max(f, g), max(j, k));
    return float4(clamp(sum / total, lo, hi), 1);
}

// RCAS : la même netteté, à la même échelle, que l'app Mac (`Upscaler.swift`).
float4 ps_rcas(VSOut i) : SV_Target {
    int2 p = int2(i.pos.xy - origin);
    float3 e = at(p);
    if (sharpness <= 0.0) return float4(e, 1);
    float3 b = at(p + int2(0, -1)), d = at(p + int2(-1, 0)), f = at(p + int2(1, 0)), h = at(p + int2(0, 1));
    float3 lo = min(min(b, d), min(f, h));
    float3 hi = max(max(b, d), max(f, h));
    float3 hitMin = lo / (4.0 * hi + 1e-5);
    float3 hitMax = (1.0 - hi) / (4.0 * lo - 4.0 - 1e-5);
    float3 lobes = max(-hitMin, hitMax);
    float lobe = max(-0.1875, min(max(max(lobes.r, lobes.g), lobes.b), 0.0)) * sharpness;
    return float4(saturate((lobe * (b + d + f + h) + e) / (4.0 * lobe + 1.0)), 1);
}
