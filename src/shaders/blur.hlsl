// A small, soft picture of the brightness, for clarity

float bright(float2 uv)
{
    float3 c = screen.SampleLevel(smooth, turned(uv), 0).rgb;
    if (anchor > 0.0)
    {
        float3 inside, outside;
        float scale;
        fit_range(c, inside, outside, scale);
        c = inside;
    }
    return dot(c, EYE);
}

float ps_shrink(Pixel p) : SV_Target
{
    float2 d = 1.0 / size;
    return 0.25 * (bright(p.uv - d) + bright(p.uv + d)
                 + bright(p.uv + float2(d.x, -d.y)) + bright(p.uv + float2(-d.x, d.y)));
}

float ps_blur(Pixel p) : SV_Target
{
    static const float weights[7] = { 0.1445, 0.1365, 0.1152, 0.0869, 0.0585, 0.0352, 0.0189 };
    float sum = soft.SampleLevel(smooth, p.uv, 0) * weights[0];
    float total = weights[0];
    [unroll]
    for (int i = 1; i < 7; i++)
    {
        float2 d = blur_step * (i * 2.0 - 0.5);
        sum += weights[i] * (soft.SampleLevel(smooth, p.uv + d, 0) + soft.SampleLevel(smooth, p.uv - d, 0));
        total += 2.0 * weights[i];
    }
    return sum / total;
}
