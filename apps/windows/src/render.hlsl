// Shaders du rendu de l'app Windows (`render.rs`), compilés au lancement
// par D3DCompile. Les courbes HDR recopient celles du cœur
// (`kybernow_core::rules::hdr`) : l'essai `shader_comme_le_coeur` de
// `hdr.rs` les vérifie sur le Mac.
struct VSOut { float4 pos : SV_Position; float2 uv : TEXCOORD0; };
VSOut vs(uint id : SV_VertexID) {
    VSOut o;
    float2 uv = float2((id << 1) & 2, id & 2);
    o.uv = uv;
    o.pos = float4(uv * float2(2, -2) + float2(-1, 1), 0, 1);
    return o;
}
Texture2D t0 : register(t0);
Texture2D t1 : register(t1);
Texture2D t2 : register(t2);
SamplerState smp : register(s0);
cbuffer Params : register(b0) {
    float4 m0; float4 m1; float4 m2;
    uint mode; float2 hint_px; float pad;
    // Sortie (hdr.rs, `Tone`) : 0 SDR telle quelle, 1 PQ vers un écran HDR,
    // 2 PQ ramenée au SDR ; EETF de BT.2390 (sortie 1) de src_pq vers
    // l'écran, de dst_lo_pq (son noir) à dst_pq (sa crête).
    uint out_mode; uint tone; float src_pq; float dst_pq;
    float sdr_white; float hint_level; float dst_lo_pq; float pad2;
    // Verre (`ps_glass`) : sa place dans la fenêtre (x, y) et la taille de la fenêtre ; ses quatre rayons
    // (haut gauche, haut droit, bas droit, bas gauche). `pad` : son coin coupé.
    float4 area; float4 corners;
};
static const float PQ_M1 = 0.1593017578125;
static const float PQ_M2 = 78.84375;
static const float PQ_C1 = 0.8359375;
static const float PQ_C2 = 18.8515625;
static const float PQ_C3 = 18.6875;
// PQ → linéaire (1 = 10 000 nits), et retour.
float3 pq_eotf(float3 e) {
    float3 p = pow(saturate(e), 1.0 / PQ_M2);
    return pow(max(p - PQ_C1, 0.0) / (PQ_C2 - PQ_C3 * p), 1.0 / PQ_M1);
}
float3 pq_oetf(float3 y) {
    float3 p = pow(saturate(y), PQ_M1);
    return pow((PQ_C1 + PQ_C2 * p) / (1.0 + PQ_C3 * p), PQ_M2);
}
// EETF de BT.2390 sur une valeur PQ (`rules::hdr::eetf` du cœur) : genou
// de Hermite, puis relèvement du noir dst_lo·(1−E)⁴.
float eetf(float e) {
    float e1 = saturate(e / src_pq);
    float maxl = min(dst_pq / src_pq, 1.0);
    float minl = saturate(dst_lo_pq / src_pq);
    float ks = max(1.5 * maxl - 0.5, 0.0);
    float e2 = e1;
    if (e1 >= ks && ks < 1.0) {
        float t = (e1 - ks) / (1.0 - ks);
        float t2 = t * t;
        float t3 = t2 * t;
        e2 = (2.0 * t3 - 3.0 * t2 + 1.0) * ks + (t3 - 2.0 * t2 + t) * (1.0 - ks) + (-2.0 * t3 + 3.0 * t2) * maxl;
    }
    float b = 1.0 - e2;
    return (e2 + minl * b * b * b * b) * src_pq;
}
// Vers le SDR, relatif au blanc du bureau (`rules::hdr::sdr_curve`, la
// courbe de la Station) : rien sous le genou (0,75), puis pente 1 au genou et
// 4 fois le blanc ramené à 1 (`SDR_SLOPE`).
float sdr_curve(float m) {
    if (m <= 0.75) return m;
    float x = m - 0.75;
    return min(0.75 + x / (1.0 + 3.6923077 * x), 1.0);
}
static const float3x3 BT2020_TO_709 = {
     1.660491, -0.587641, -0.072850,
    -0.124550,  1.132900, -0.008349,
    -0.018151, -0.100579,  1.118730
};
float4 ps(VSOut i) : SV_Target {
    float3 yuv;
    if (mode == 0) { yuv = float3(t0.Sample(smp, i.uv).r, t1.Sample(smp, i.uv).rg); }
    else if (mode == 1) { yuv = float3(t0.Sample(smp, i.uv).r, t1.Sample(smp, i.uv).r, t2.Sample(smp, i.uv).r); }
    else { float4 a = t0.Sample(smp, i.uv); yuv = float3(a.b, a.g, a.r); }
    float4 v = float4(yuv, 1);
    float3 rgb = saturate(float3(dot(m0, v), dot(m1, v), dot(m2, v)));
    if (out_mode == 1) {
        if (tone != 0) {
            // Sur le maximum des trois composantes : la teinte reste.
            float m = max(max(rgb.r, rgb.g), rgb.b);
            float lm = pq_eotf(m.xxx).x;
            float k = lm > 0.0 ? pq_eotf(eetf(m).xxx).x / lm : 1.0;
            rgb = pq_oetf(pq_eotf(rgb) * k);
        }
        return float4(rgb, 1);
    }
    if (out_mode == 2) {
        float3 lin = max(mul(BT2020_TO_709, pq_eotf(rgb) * (10000.0 / sdr_white)), 0.0);
        float m = max(max(lin.r, lin.g), lin.b);
        if (m > 0.75) lin *= sdr_curve(m) / m;
        return float4(pow(saturate(lin), 1.0 / 2.2), 1);
    }
    return float4(rgb, 1);
}
// Trait du bord haut (maquettes 0.90) : 220 × 3 points de lumière, cernés d'un filet sombre pour se
// lire sur une image claire. Sur un écran HDR, son blanc est celui du bureau (`hint_level`, en PQ).
float4 ps_hint(VSOut i) : SV_Target {
    float2 p = i.uv * hint_px;
    // Le filet : un point à gauche, à droite et dessous (`pad` : un point en pixels).
    bool ring = p.x < pad || p.x > hint_px.x - pad || p.y > hint_px.y - pad;
    float3 light = float3(0.957, 0.945, 1.0) * hint_level;
    return ring ? float4(0.02, 0.027, 0.039, 0.5) : float4(light, 1);
}
static const float3x3 BT709_TO_2020 = {
    0.627404, 0.329283, 0.043313,
    0.069097, 0.919540, 0.011362,
    0.016391, 0.088013, 0.895595
};
// Une image de l'app posée sur celle de l'ordinateur : couleurs sRGB déjà multipliées par leur opacité,
// au blanc du bureau sur un écran HDR.
float4 ps_layer(VSOut i) : SV_Target {
    float4 c = t0.Sample(smp, i.uv);
    if (out_mode != 1 || c.a <= 0.0) return c;
    float3 lin = mul(BT709_TO_2020, pow(saturate(c.rgb / c.a), 2.2)) * (sdr_white / 10000.0);
    return float4(pq_oetf(lin) * c.a, c.a);
}
// Le flou du verre, une direction à la fois (`hint_px` : le pas), sur l'image réduite : écart type de 6,5
// points de l'image réduite, 25 lectures entre les points.
float4 ps_blur(VSOut i) : SV_Target {
    float3 sum = 0;
    float total = 0;
    [unroll] for (int k = -12; k <= 12; k++) {
        float x = k * 1.3333;
        float w = exp(-x * x / 84.5);
        sum += t0.SampleLevel(smp, i.uv + hint_px * x, 0).rgb * w;
        total += w;
    }
    return float4(sum / total, 1);
}
// Une surface de verre : l'image floutée, un peu plus vive (saturate(1.25)), à la forme de la surface.
float4 ps_glass(VSOut i) : SV_Target {
    float2 p = i.uv * hint_px;
    float2 half_px = hint_px * 0.5;
    float2 q = p - half_px;
    float r = q.y < 0 ? (q.x < 0 ? corners.x : corners.y) : (q.x < 0 ? corners.w : corners.z);
    float2 d = abs(q) - half_px + r;
    float edge = length(max(d, 0)) + min(max(d.x, d.y), 0) - r;
    float cut = (p.x + p.y - (hint_px.x + hint_px.y - pad)) * 0.70710678;
    float a = saturate(0.5 - max(edge, pad > 0 ? cut : edge));
    float3 c = t0.SampleLevel(smp, (area.xy + p) / area.zw, 0).rgb;
    float grey = dot(c, float3(0.213, 0.715, 0.072));
    c = saturate(lerp(grey.xxx, c, 1.25));
    return float4(c * a, a);
}
