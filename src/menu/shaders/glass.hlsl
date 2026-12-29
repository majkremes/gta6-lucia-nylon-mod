// The panel over the game's picture. Made with shaders.ps1; the DLL has the
// compiled ones.

#define ROOT "RootConstants(num32BitConstants=16, b0, visibility=SHADER_VISIBILITY_PIXEL)," \
    "DescriptorTable(SRV(t0, numDescriptors=3), visibility=SHADER_VISIBILITY_PIXEL)," \
    "StaticSampler(s0, filter=FILTER_MIN_MAG_LINEAR_MIP_POINT, addressU=TEXTURE_ADDRESS_CLAMP, addressV=TEXTURE_ADDRESS_CLAMP, addressW=TEXTURE_ADDRESS_CLAMP, visibility=SHADER_VISIBILITY_PIXEL)"

cbuffer Numbers : register(b0) {
    float4 region;  // the part of the window that was copied: x, y, w, h
    float4 panel;   // the panel in the window, in pixels
    float radius;
    float scale;
    float mode;     // 0: sRGB, 1: HDR10 (PQ, BT.2020), 2: linear, 1 = 80 nits
    float paper;    // nits of SDR white
    float2 across;  // one step of the blur, in texels
    float sigma;    // of the blur, in texels
    float factor;   // region pixels to a texel of `blurred`, or source texels to one here
};
Texture2D<float4> t0 : register(t0);
Texture2D<float4> blurred : register(t1);
Texture2D<float4> drawn : register(t2);
SamplerState smooth : register(s0);

float4 vertex(uint id : SV_VertexID) : SV_Position {
    return float4(id == 1 ? 3 : -1, id == 2 ? -3 : 1, 0, 1);
}

static const float3x3 TO_709 = { 1.660491, -0.587641, -0.072850, -0.124550, 1.132900, -0.008349, -0.018151, -0.100579, 1.118730 };
static const float3x3 TO_2020 = { 0.627404, 0.329283, 0.043313, 0.069097, 0.919540, 0.011362, 0.016391, 0.088013, 0.895595 };

float3 coded(float3 c) {
    c = max(c, 0);
    return c <= 0.0031308 ? c * 12.92 : 1.055 * pow(c, 1 / 2.4) - 0.055;
}
float3 light(float3 c) {
    c = max(c, 0);
    return c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4);
}
// What the window holds, as sRGB values where 1 is SDR white.
float3 read(float3 c) {
    if (mode == 1) {
        float3 p = pow(saturate(c), 1 / 78.84375);
        float3 nits = 10000 * pow(max(p - 0.8359375, 0) / (18.8515625 - 18.6875 * p), 1 / 0.1593017578125);
        return coded(mul(TO_709, nits / paper));
    }
    return mode == 2 ? coded(c * 80 / paper) : c;
}
float3 written(float3 c) {
    if (mode == 1) {
        float3 y = pow(saturate(max(mul(TO_2020, light(c)), 0) * paper / 10000), 0.1593017578125);
        return pow((0.8359375 + 18.8515625 * y) / (1 + 18.6875 * y), 78.84375);
    }
    return mode == 2 ? light(c) * paper / 80 : c;
}

float4 averaged(float2 at, float reach) {
    float2 size;
    t0.GetDimensions(size.x, size.y);
    float4 sum = 0;
    [unroll] for (int i = 0; i < 4; i++) {
        float2 to = float2(i & 1 ? reach : -reach, i & 2 ? reach : -reach);
        sum += t0.SampleLevel(smooth, (at * factor + to) / size, 0);
    }
    return sum / 4;
}
// A quarter of the size: each texel the mean of 4x4.
float4 first(float4 at : SV_Position) : SV_Target {
    return float4(saturate(read(averaged(at.xy, factor / 4).rgb)), 1);
}
float4 second(float4 at : SV_Position) : SV_Target {
    return averaged(at.xy, factor / 4);
}
float4 blur(float4 at : SV_Position) : SV_Target {
    float2 size;
    t0.GetDimensions(size.x, size.y);
    float3 sum = 0;
    float all = 0;
    int reach = min((int)ceil(sigma * 2.6), 24);
    [loop] for (int i = -reach; i <= reach; i++) {
        float w = exp(-0.5 * i * i / (sigma * sigma));
        sum += w * t0.SampleLevel(smooth, (at.xy + across * i) / size, 0).rgb;
        all += w;
    }
    return float4(sum / all, 1);
}

float erf(float x) {
    float t = 1 / (1 + 0.3275911 * abs(x));
    float y = 1 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * exp(-x * x);
    return x < 0 ? -y : y;
}

float4 compose(float4 at : SV_Position) : SV_Target {
    float3 own = t0.Load(int3(at.xy - region.xy, 0)).rgb;
    float2 half_ = panel.zw / 2;
    float2 q = abs(at.xy - panel.xy - half_) - half_ + radius;
    float d = length(max(q, 0)) + min(max(q.x, q.y), 0) - radius;
    float inside = saturate(0.5 - d);

    // 0 30px 80px, 45% black; none under the panel.
    float2 a = (at.xy - panel.xy - float2(0, 30) * scale) / (56.5685 * scale);
    float2 b = a - panel.zw / (56.5685 * scale);
    float shadow = 0.45 * 0.25 * (erf(a.x) - erf(b.x)) * (erf(a.y) - erf(b.y));
    // (Fades out before the copied part ends.)
    float2 rim = min(at.xy - panel.xy, panel.xy + panel.zw - at.xy) + 126 * scale;
    shadow *= saturate(min(rim.x, rim.y) / (24 * scale));
    if (inside <= 0 && shadow < 0.002) discard;

    float3 behind = read(own) * (1 - shadow);
    float2 size;
    blurred.GetDimensions(size.x, size.y);
    float3 glass = blurred.SampleLevel(smooth, (at.xy - region.xy) / factor / size, 0).rgb;
    glass = saturate(lerp(dot(glass, float3(0.2126, 0.7152, 0.0722)).xxx, glass, 1.4));
    float3 c = lerp(behind, glass, inside);
    float2 in_panel = at.xy - panel.xy;
    if (all(in_panel >= 0) && all(in_panel < panel.zw)) {
        float4 ui = drawn.Load(int3(in_panel, 0));
        c = c * (1 - ui.a) + ui.rgb;
    }
    // (Half a step of noise, the same in every frame: no bands in the glass.)
    c += (frac(52.9829189 * frac(dot(floor(at.xy), float2(0.06711056, 0.00583715)))) - 0.5) / 255 * (mode == 0 ? 1 : 0.5);
    return float4(written(max(c, 0)), 1);
}
