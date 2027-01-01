// Which parts of the picture are completely black? Protected video is captured like that.

float ps_probe(Pixel p) : SV_Target
{
    float most = 0.0;
    [unroll]
    for (int i = 0; i < 4; i++)
    {
        float2 d = (float2(i & 1, i >> 1) - 0.5) / float2(128.0, 72.0);
        float3 c = screen.SampleLevel(exact, turned(saturate(p.uv + d)), 0).rgb;
        most = max(most, max(c.r, max(c.g, c.b)));
    }
    return most > 0.0005 ? 1.0 : 0.0;
}
