// Draws only the pixels that are not the same in two pictures. The graphics card counts them.

Texture2D<float4> before : register(t3);

float4 ps_differs(Pixel p) : SV_Target
{
    int3 at = int3(p.at.xy, 0);
    if (all(screen.Load(at) == before.Load(at)))
        discard;
    return 1.0;
}
