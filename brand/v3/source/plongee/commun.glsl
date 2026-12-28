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
#define OU N[8].x
#define ATTENTE N[8].y
#define R2 .70710678

float adouci(float a,float b,float x){float t=clamp((x-a)/(b-a),0.,1.);return t*t*(3.-2.*t);}
float repli(float x){float y=x+1.;return abs(y-2.*floor(y*.5)-1.);}
// L'image de l'ordinateur au pixel px, grandie de z autour du centre, en miroir hors de son cadre.
vec3 image(vec2 px,float z,float l){vec2 u=((px-R*.5)/z+R*.5-CADRE.xy)/CADRE.zw;return LIT(im,vec2(repli(u.x),repli(u.y)),l).rgb;}
// Hors du cadre de l'image, le noir des bandes de la vidéo : il vient avec BANDES.
float dehors(vec2 px){vec2 d=abs(px-CADRE.xy-CADRE.zw*.5)-CADRE.zw*.5;return BANDES*clamp(max(d.x,d.y)+.5,0.,1.);}
// Une intégrale de Gauss (erf), à un millième : les ombres et lueurs de la page.
float gauss(float x){float a=abs(x),t=1.+a*(.278393+a*(.230389+a*(.000972+a*.078108)));float v=1.-1./(t*t*t*t);return x<0.?-v:v;}
float bande(float p,float a,float b,float sigma){float q=1./(max(sigma,.01)*1.41421356);return .5*(gauss((p-a)*q)-gauss((p-b)*q));}
// La lueur d'une connexion en cours, par-dessus le bloc fermé (`.cx-lu` de la
// maquette) : une comète le long de la coupe, son halo, son cœur clair et son
// filet. OU : où elle en est, de 0 à 1 ; ATTENTE : son opacité.
vec4 sur(vec4 d,vec3 c,float a){return vec4(c,1.)*a+d*(1.-a);}
vec3 attente(vec2 px,vec3 c){
 if(ATTENTE<=0.||OU>=1.)return c;
 float s=STELE>.5?S:S/.965,L=s*(STELE>.5?.816:1.27),H=s*.17,l=L*.44;   // la bande qui suit la coupe, puis la comète
 vec2 d=px-C;float x=(d.x-d.y)*R2/L+.5,y=(d.x+d.y)*R2;
 if(x<=0.||x>=1.||abs(y)>=H*.5)return c;
 float u=(x*L)/l+.78-3.04*OU,v=y/H;
 vec3 gaine=JOUR>.5?(STELE>.5?vec3(179.,40.,110.):GLACIER>.5?vec3(8.,119.,158.):vec3(83.,64.,230.)):STELE>.5?vec3(217.,73.,143.):GLACIER>.5?vec3(31.,156.,196.):vec3(109.,91.,255.);gaine/=255.;
 float r=length(vec2((u-.5)*2.,v*2.)),q=length(vec2((u-.78)/.11,v/.42)),h=max(.09*H,3.*DENSITE)*.5,a=.08*l,b=.96*l,k=(u-.08)/.88;
 vec4 o=vec4(gaine,1.)*(r<.46?mix(.92,.34,r/.46):.34*clamp((1.-r)/.54,0.,1.));
 o=sur(o,vec3(1.,1.,1.),q<.4?mix(1.,.55,q*2.5):.55*clamp((1.-q)/.6,0.,1.));
 float dedans=clamp(h-abs(y)+.5,0.,1.)*clamp(min(u*l-a,b-u*l)+.5,0.,1.);
 o=sur(o,gaine,bande(u*l,a,b,5.*DENSITE)*bande(y,-h,h,5.*DENSITE)*(1.-dedans));
 o=sur(o,vec3(1.,1.,1.),dedans*(k<.62?clamp(k/.62,0.,1.):clamp((1.-k)/.14,0.,1.)));
 o*=ATTENTE*clamp(min(x,1.-x)/.09,0.,1.);return c*(1.-o.a)+o.rgb;}
