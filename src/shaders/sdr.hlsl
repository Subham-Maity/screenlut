// SDR: the tables are made for encoded values, so nothing is made linear here.

float4 ps_sdr(Pixel p) : SV_Target
{
    float3 plain = screen.SampleLevel(exact, turned(p.uv), 0).rgb;
    if (p.uv.x < split)
        return float4(plain, 1.0);

    float3 c = look_up(plain);
    float y = dot(plain, EYE);
    if (clarity != 0.0)
    {
        float detail = y - soft.SampleLevel(smooth, p.uv, 0);
        c += clarity * 0.8 * detail * 4.0 * y * (1.0 - y);
    }
    c *= 1.0 - 0.6 * vignette * corner(p.uv);
    if (grain > 0.0)
    {
        float n = noise(p.at.xy, seed) + noise(p.at.xy + 71.0, seed) - 1.0;
        c += n * grain * 0.13 * sqrt(saturate(y * (1.0 - y)));
    }
    c = lerp(plain, c, strength);

    // Half a step of noise hides bands, and values that fit exactly stay exact
    float3 d = float3(noise(p.at.xy, 0.11), noise(p.at.xy, 0.37), noise(p.at.xy, 0.73)) - 0.5;
    return float4(c + d * 0.98 / 255.0, 1.0);
}
