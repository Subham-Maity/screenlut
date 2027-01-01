// Shared by every shader. The build script puts this in front of each file.

cbuffer Params : register(b0)
{
    float4 turn_x;      // where a pixel of the output is in the captured picture
    float4 turn_y;
    float2 size;        // of the output, in pixels
    float strength;     // 0 to 1
    float clarity;      // -1 to 1
    float vignette;     // 0 to 1
    float grain;        // 0 to 1
    float seed;         // changes with every new picture
    float split;        // left of this the picture stays as it is
    float anchor;       // nits that count as white in HDR, 0 in SDR
    float peak;         // the brightest the display can show, in nits
    float2 blur_step;
};

Texture2D<float4> screen : register(t0);
Texture3D<float4> table : register(t1);
Texture2D<float> soft : register(t2);
SamplerState exact : register(s0);
SamplerState smooth : register(s1);

struct Pixel
{
    float4 at : SV_Position;
    float2 uv : TEXCOORD0;
};

static const float3 EYE = float3(0.2126, 0.7152, 0.0722);

float2 turned(float2 uv)
{
    float3 p = float3(uv, 1.0);
    return float2(dot(turn_x.xyz, p), dot(turn_y.xyz, p));
}

float3 encode(float3 c)
{
    return c <= 0.0031308 ? c * 12.92 : 1.055 * pow(max(c, 0.0031308), 1.0 / 2.4) - 0.055;
}

float3 decode(float3 c)
{
    return c <= 0.04045 ? c / 12.92 : pow(max(c + 0.055, 0.0) / 1.055, 2.4);
}

// Four of the eight points around a colour are enough, and greys stay grey.
float3 look_up(float3 c)
{
    float3 p = saturate(c) * 32.0;
    float3 low = min(floor(p), 31.0);
    float3 f = p - low;
    float3 g = step(f.yzx, f.xyz);
    float3 l = 1.0 - g;
    float3 one = min(g, l.zxy);
    float3 two = max(g, l.zxy);
    float top = max(f.x, max(f.y, f.z));
    float bottom = min(f.x, min(f.y, f.z));
    float mid = f.x + f.y + f.z - top - bottom;
    return table.Load(int4(low, 0)).rgb * (1.0 - top)
         + table.Load(int4(low + one, 0)).rgb * (top - mid)
         + table.Load(int4(low + two, 0)).rgb * (mid - bottom)
         + table.Load(int4(low + 1.0, 0)).rgb * bottom;
}

// Even noise from 0 to 1
float noise(float2 p, float s)
{
    float3 q = frac(float3(p.xyx) * float3(0.1031, 0.1030, 0.0973) + s);
    q += dot(q, q.yzx + 33.33);
    return frac((q.x + q.y) * q.z);
}

// How dark the corners get, from 0 in the middle to 1
float corner(float2 uv)
{
    float2 d = (uv - 0.5) * float2(1.0, 0.86);
    return smoothstep(0.28, 0.72, length(d));
}

// Nothing changes up to the knee. Above it, highlights approach 1.
float shoulder(float m)
{
    const float knee = 0.8;
    return m <= knee ? m : knee + (1.0 - knee) * (1.0 - exp((knee - m) / (1.0 - knee)));
}

// Splits an HDR colour for an SDR table: the part inside 0 to 1, what is outside of the
// colour range, and the one factor that brings highlights into range.
void fit_range(float3 c, out float3 inside, out float3 outside, out float scale)
{
    float3 x = c * 80.0 / anchor;
    float3 base = max(x, 0.0);
    outside = x - base;
    float m = max(base.r, max(base.g, base.b));
    scale = m > 0.0001 ? shoulder(m) / m : 1.0;
    inside = encode(base * scale);
}
