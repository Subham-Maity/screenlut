// HDR: scRGB, where 1.0 is 80 nits. Highlights are brought into the range of the table with one
// factor for all three channels and get their brightness back afterwards.

float4 ps_hdr(Pixel p) : SV_Target
{
    float3 plain = screen.SampleLevel(exact, turned(p.uv), 0).rgb;
    if (p.uv.x < split)
        return float4(plain, 1.0);

    float3 inside, outside;
    float scale;
    fit_range(plain, inside, outside, scale);
    float3 c = decode(look_up(inside)) / scale + outside;

    float y = dot(inside, EYE);
    if (clarity != 0.0)
    {
        float detail = y - soft.SampleLevel(smooth, p.uv, 0);
        c *= max(0.0, 1.0 + clarity * 1.8 * detail * 4.0 * y * (1.0 - y));
    }
    float shade = 1.0 - 0.6 * vignette * corner(p.uv);
    c *= shade * shade;
    if (grain > 0.0)
    {
        float n = noise(p.at.xy, seed) + noise(p.at.xy + 71.0, seed) - 1.0;
        c *= 1.0 + n * grain * 0.3 * saturate(1.0 - y);
    }
    c = lerp(plain, c * anchor / 80.0, strength);

    // Never brighter than the display can show, unless the picture already was
    float most = max(c.r, max(c.g, c.b));
    float limit = max(peak / 80.0, max(plain.r, max(plain.g, plain.b)));
    return float4(most > limit ? c * limit / most : c, 1.0);
}
