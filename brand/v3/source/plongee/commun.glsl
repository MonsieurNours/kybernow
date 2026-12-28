// Ce que partagent les programmes du bloc (bloc.glsl, images.glsl). Écrit dans
// la part commune à GLSL et à Metal : pas de `smoothstep` à bornes inversées ni
// de `mod` (docs/plongee.md, « Pièges »), chaque lecture donne son niveau.
//
// Les entrées, toutes dans N, remplies par kybernow_rules::block (`Uniforms`) :
#define R N[0].xy
#define C N[0].zw
#define S N[1].x
#define FEU N[1].y
#define OUV N[1].z
#define VIE N[1].w
#define FOND N[2].x
#define VOILE N[2].y
#define JOUR N[2].z
#define CALE N[2].w
#define PTR N[3].xy
#define PART N[3].z
#define FIXE N[3].w
#define TEINTE N[4].rgb
#define STELE N[4].w
#define ENCRE N[5].rgb
#define DENSITE N[5].w
#define CADRE N[6]
#define IMAGE N[7].x
#define BANDES N[7].y
#define TEXTURE N[7].z
#define GLACIER N[7].w
#define R2 .70710678

float adouci(float a,float b,float x){float t=clamp((x-a)/(b-a),0.,1.);return t*t*(3.-2.*t);}
float repli(float x){float y=x+1.;return abs(y-2.*floor(y*.5)-1.);}
// L'image de l'ordinateur au pixel px, grandie de z autour du centre, en miroir hors de son cadre.
vec3 image(vec2 px,float z,float l){vec2 u=((px-R*.5)/z+R*.5-CADRE.xy)/CADRE.zw;return LIT(im,vec2(repli(u.x),repli(u.y)),l).rgb;}
// Hors du cadre de l'image, le noir des bandes de la vidéo : il vient avec BANDES.
float dehors(vec2 px){vec2 d=abs(px-CADRE.xy-CADRE.zw*.5)-CADRE.zw*.5;return BANDES*clamp(max(d.x,d.y)+.5,0.,1.);}
