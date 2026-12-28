namespace NOM_{
struct Programme{
constant float4 *N;texture2d<float> im,cx,cy,gc,dc,lu,fa,de,so;
CORPS_
};
}
fragment float4 bloc_NOM_(Sommet s [[stage_in]],constant float4 *N [[buffer(0)]],
 texture2d<float> im [[texture(0)]],texture2d<float> cx [[texture(1)]],texture2d<float> cy [[texture(2)]],texture2d<float> gc [[texture(3)]],texture2d<float> dc [[texture(4)]],
 texture2d<float> lu [[texture(5)]],texture2d<float> fa [[texture(6)]],texture2d<float> de [[texture(7)]],texture2d<float> so [[texture(8)]]){
 NOM_::Programme p{N,im,cx,cy,gc,dc,lu,fa,de,so};return float4(p.peint(s.position.xy),1.)*N[8].x;}
// N[8].x : l'opacité de la surface, devant la vidéo.
