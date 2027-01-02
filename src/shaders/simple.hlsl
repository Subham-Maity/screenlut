// SDR in the light quality. The graphics card mixes the table by itself, which is its fastest way.

float4 ps_simple(Pixel p) : SV_Target
{
    float3 plain = screen.SampleLevel(exact, turned(p.uv), 0).rgb;
    if (p.uv.x < split)
        return float4(plain, 1.0);

    float3 c = table.SampleLevel(smooth, plain * (32.0 / 33.0) + 0.5 / 33.0, 0).rgb;
    c *= 1.0 - 0.6 * vignette * corner(p.uv);
    c = lerp(plain, c, strength);
    return float4(c + (noise(p.at.xy, 0.37) - 0.5) * 0.98 / 255.0, 1.0);
}
