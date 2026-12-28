#include <metal_stdlib>
using namespace metal;
// Le programme commun, écrit pour GLSL : ses types prennent leur nom de Metal,
// et ses fonctions sont les membres d'une structure qui porte les entrées.
#define vec2 float2
#define vec3 float3
#define vec4 float4
#define LIT(t,u,l) t.sample(lineaire,u,level(l))
#define LIT_CARTE(t,u) t.read(uint2((u)*float2(t.get_width(),t.get_height()))).rg
constexpr sampler lineaire(coord::normalized,address::clamp_to_edge,filter::linear,mip_filter::linear);
struct Sommet{float4 position [[position]];};
vertex Sommet bloc_sommets(uint i [[vertex_id]]){return {float4(i==1?3.:-1.,i==2?3.:-1.,0.,1.)};}
