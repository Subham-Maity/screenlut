// One triangle that covers everything

Pixel vs_main(uint id : SV_VertexID)
{
    Pixel p;
    p.uv = float2((id << 1) & 2, id & 2);
    p.at = float4(p.uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    return p;
}
