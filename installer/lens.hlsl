// A drop of clear glass: the middle is a little larger, the edge bends what lies under it. Compiled by build.ps1.
sampler2D src : register(s0);
float4 k : register(c0);   // width, height, corner radius, strength
float4 main(float2 uv : TEXCOORD) : COLOR
{
    float2 p = (uv - 0.5) * k.xy, c = max(abs(p) - k.xy * 0.5 + k.z, 0);
    float l = length(c) + 0.001, t = saturate(1 + (l - k.z) / (k.z * 0.6));
    t = t * t * t * k.w;
    return tex2D(src, 0.5 + (p * (1 - 0.1 * k.w * (1 - t)) - sign(p) * c / l * t * k.z * 0.6) / k.xy);
}
