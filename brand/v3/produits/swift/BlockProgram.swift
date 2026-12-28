// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.

/// Le programme du bloc et de la plongée (docs/plongee.md), compilé par Metal au premier lancement, puis gardé par le système.
public enum BlockProgram {
    public static let source = #"""
// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.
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
namespace vivant{
struct Programme{
constant float4 *N;texture2d<float> im,cx,cy,gc,dc,lu,fa,de,so;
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
// Le bloc vivant et la plongée : le programme de la maquette (plongee.frag), à
// l'image près, plus ce que les apps demandent en plus d'elle : la vidéo qui ne
// remplit pas l'écran (CADRE, BANDES), l'installation (PART), et l'image seule,
// exacte, une fois l'ouverture finie.
vec3 img(vec2 px,float l){return image(px,1.+.10*(1.-max(0.,OUV)),l);}
vec3 lisse(vec2 px,float l){float e=exp2(l)*R.x/IMAGE*.75;return img(px,l)*.28+(img(px+vec2(e,e),l)+img(px+vec2(-e,e),l)+img(px+vec2(e,-e),l)+img(px-vec2(e,e),l))*.18;}
float carte(vec2 v){v*=255.;return ((v.x*256.+v.y)/65535.*2.-1.)*2.;}
float boite(vec2 p,float b,float r){vec2 d=abs(p)-vec2(b-r,b-r);return length(max(d,vec2(0.,0.)))+min(max(d.x,d.y),0.)-r;}
vec3 trait(float d,float w){return TEINTE*(exp(-abs(d)/(w*9.))*.55+exp(-abs(d)/(w*30.))*.20)+vec3(.96,.94,1.)*adouci(w*1.15,w*.35,abs(d));}
vec4 moities(vec2 px,float flou){
 float f=pow(OUV,1.55),k=1.+f*CALE,e=f*S*.62*(1.+CALE*.62);vec2 c=mix(C,R*.5,adouci(0.,1.,OUV)*.85);
 vec4 res=vec4(0.,0.,0.,0.);
 for(int i=0;i<2;i++){bool g=i==0;float sens=g?-R2:R2;vec2 dir=vec2(sens,sens);
  vec2 l=(px-c-dir*e)/(S*k)*.9;                              // le bloc occupe 90 % de ses textures
  l*=1.+dot(l,PTR*vec2(.10,.08));vec2 u=l+vec2(.5,.5);
  if(u.x<0.||u.y<0.||u.x>1.||u.y>1.)continue;
  vec4 b=g?LIT(gc,u,flou):LIT(dc,u,flou);if(b.a<.004)continue;
  vec3 L=LIT(lu,u,flou).rgb,col=b.rgb;
  float bord=adouci(.98,.42,L.b);                            // la lumière du décor mord sur les bords
  vec3 dec=lisse(px,4.5);
  if(g){vec3 amb=lisse(px,6.5);float jet=(.55+.45*VIE)*(1.+.12*JOUR);
   col*=mix(vec3(jet,jet,jet),amb*1.5+.22,.42*FOND*(1.-JOUR*.7));col+=TEINTE*L.r*FEU*.95;}
  else{
   // l'installation : le cristal s'allume depuis le bas gauche, jusqu'à PART
   float vie=VIE*adouci(PART*1.18,PART*1.18-.18,(u.x+1.-u.y)*.5);
   vec2 dp=vec2(carte(LIT_CARTE(cx,u)),-carte(LIT_CARTE(cy,u)))*(1.-adouci(0.,.55,OUV));dp+=PTR*.03;
   float l2=mix(2.2,.6,OUV)+flou;
   vec3 r=vec3(img(px+dp*S*1.80,l2).r,img(px+dp*S*1.90,l2).g,img(px+dp*S*2.02,l2).b);
   float fac=LIT(fa,u,flou).r,al2=adouci(0.,.5,OUV),lr=dot(r,vec3(.3,.6,.1));  // fac : la gemme elle-même, du sombre à l'éclat
   vec3 gem=mix(TEINTE*TEINTE*.10,TEINTE*.92,adouci(.05,.75,fac))+vec3(.80,.78,1.)*adouci(.72,1.,fac)*.42;
   vec3 dedans=r*(.30+1.25*fac)*mix(vec3(1.,1.,1.),TEINTE*1.55,.45)+TEINTE*lr*.16;
   vec3 vif=mix(gem*.62+dedans*.92,r*mix(vec3(1.,1.,1.),TEINTE*1.5,.30)*1.08+TEINTE*.05,al2);
   vec3 spec=min(b.rgb,vec3(.42,.42,.42))*mix(.34,.22,al2);vif*=mix(.86,1.,al2);
   vif=mix(vif,vif*vif*(3.-2.*min(vif,vec3(1.,1.,1.))),.45*(1.-al2));
   float mx=max(vif.r,max(vif.g,vif.b)),mk=mx>.72?.72+.26*(1.-exp(-(mx-.72)/.42)):mx;vif*=mk/max(mx,1e-4);vif=mix(vif,vec3(mk,mk,mk),adouci(1.,2.4,mx)*.45);
   col=mix(vec3(.010,.010,.020)+gem*.10+r*.05,vif,vie)+spec*(.4+.6*vie)+mix(TEINTE,vec3(1.,1.,1.),.25)*L.g*FEU*.50;}
  col=mix(col,dec*(g?1.05:1.2)*mix(1.,1.15,VIE)+TEINTE*.10*VIE,bord*.55*FOND*(1.-JOUR*.6));
  float a=b.a*adouci(1.,.86,OUV);res=vec4(mix(res.rgb,col,a),max(res.a,a));}
 return res;}
vec3 peint(vec2 px){
 // entré : l'image et rien d'autre, celle que la vidéo remplacera sans saut
 if(OUV>=1.)return mix(img(px,0.),vec3(0.,0.,0.),dehors(px));
 float f=pow(OUV,1.55),net=adouci(.15,1.,OUV);
 // le fond : la dernière image, dans la pénombre, d'autant plus nette et claire qu'on entre
 vec3 loin=lisse(px,mix(2.6,0.,net)),pres=img(px,0.);
 vec2 n=(px-C)/R.y;float vg=adouci(1.55,.10,length(n*vec2(.72,1.)));
 vec3 nuit=loin*mix(.50*VOILE*(.30+.70*vg),1.,net),clair=mix(vec3(.945,.957,.965),loin,.30*VOILE*(.3+.7*vg));clair=mix(clair,loin,net);
 vec3 c=mix(ENCRE,mix(nuit,clair,JOUR),FOND);
 // la lumière que le bloc jette autour de lui
 vec2 cc=mix(C,R*.5,adouci(0.,1.,OUV)*.85);float db=max(0.,boite(px-cc,S*.5,S*.09))/S;
 float halo=exp(-db*5.5)*.22+exp(-db*1.7)*.13;vec2 dg=(px-cc)/S;float cote=.35+.65*adouci(-.5,.6,dg.x+dg.y);
 c+=mix(1.,-.12,JOUR)*TEINTE*halo*cote*(.35+.65*VIE)*(.6+.7*FEU)*(1.-net);
 // le sol : ombre de contact et reflet flou
 float sol=C.y+S*.452;
 if(px.y>sol&&OUV<.5){float h=(px.y-sol)/S;vec4 r=moities(vec2(px.x,2.*sol-px.y),4.2+h*9.);float v=exp(-h*6.5)*.42*(1.-OUV*2.);
  c=mix(c,mix(c*.45,c*.80,JOUR),r.a*exp(-h*16.)*(1.-OUV*2.));c+=r.rgb*r.a*v*(1.-JOUR*.55);}
 // l'ouverture : l'image nette et pleine, entre les deux coupes
 float dn=dot(px-cc,vec2(R2,R2)),al=dot(px-cc,vec2(R2,-R2))/S,e=f*S*.62*(1.+CALE*.62);
 if(OUV>0.){float m=adouci(e+2.+40.*f,e-2.-10.*f,abs(dn)),bout=adouci(.70+f*7.,.46+f*1.6,abs(al));c=mix(c,pres*(1.+.18*(1.-net)),m*bout);}
 c=mix(c,vec3(0.,0.,0.),dehors(px));
 vec4 b=moities(px,0.);c=mix(c,b.rgb,b.a);
 // le trait
 float tete=mix(-.70,.70,FEU),w=max(1.05,S*.0026),ep=adouci(.665,.60,abs(al)),la=step(.001,FEU),pt=mix(-.80,.70,PART);
 float vu=adouci(tete+.02,tete-.10,al)*la,veille=.34*VIE*(1.-FEU)*adouci(pt+.10,pt,al);
 c+=trait(OUV>0.?abs(dn)-e:dn,w*(1.+2.*f))*ep*adouci(1.,.35,OUV)*max(vu,veille)*(JOUR>.5?.85:1.);
 c+=(TEINTE+.5)*exp(-length(vec2(dn,(al-tete)*S))/(S*.045))*.9*la*step(FEU,.999);
 c=attente(px,c);
 float gr=fract(sin(dot(px,vec2(12.9898,78.233)))*43758.5453)-.5;return c+gr/255.*1.5;}

};
}
fragment float4 bloc_vivant(Sommet s [[stage_in]],constant float4 *N [[buffer(0)]],
 texture2d<float> im [[texture(0)]],texture2d<float> cx [[texture(1)]],texture2d<float> cy [[texture(2)]],texture2d<float> gc [[texture(3)]],texture2d<float> dc [[texture(4)]],
 texture2d<float> lu [[texture(5)]],texture2d<float> fa [[texture(6)]],texture2d<float> de [[texture(7)]],texture2d<float> so [[texture(8)]]){
 vivant::Programme p{N,im,cx,cy,gc,dc,lu,fa,de,so};return float4(p.peint(s.position.xy),1.)*N[9].x;}
// N[9].x : l'opacité de la surface, devant la vidéo.
namespace images{
struct Programme{
constant float4 *N;texture2d<float> im,cx,cy,gc,dc,lu,fa,de,so;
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
// Le bloc en images, et la stèle des consoles : les images du bloc, posées
// comme la page le fait dans la maquette (`Bloc` de moteur.js, `Stele` de
// jeux.js). Pour les cartes graphiques trop lentes, OpenGL ES 2.0, les
// installateurs, la première image d'une app et toutes les consoles.
// Longueurs en points de la maquette, ramenées en pixels par DENSITE.
vec3 rvb(float r,float v,float b){return vec3(r,v,b)/255.;}
vec3 ecran(vec3 a,vec3 b){return a+b-a*b;}
// Une barre de la page : du haut `a`, haute de `h`, sur des pixels entiers comme les pose Chrome ; rend (milieu, demi-épaisseur).
vec2 calee(float a,float h){float x=floor(a+.5),y=max(x+1.,floor(a+h+.5));return vec2(x+y,y-x)*.5;}
// La lueur d'une barre de longueur l et de demi-épaisseur h, floue de `flou` (box-shadow).
float lueur(vec2 p,float l,float h,float flou){return bande(p.x,0.,l,flou*.5)*bande(p.y,-h,h,flou*.5);}
float barre(vec2 p,float l,float h){return clamp(min(p.x,l-p.x)+.5,0.,1.)*clamp(h-abs(p.y)+.5,0.,min(1.,2.*h));}
vec2 diagonale(vec2 d){return vec2(d.x-d.y,d.x+d.y)*R2;}     // (le long de la coupe, en travers)
float coin(vec2 a){return abs(a.x+a.y)*R2;}
vec3 cadree(vec2 px,float z){return image(px,z,0.);}
vec4 pose(vec4 t,vec2 u){return u.x<0.||u.y<0.||u.x>1.||u.y>1.?vec4(0.,0.,0.,0.):t;}

// Le fond flou d'une console : une courbe B cubique sur deux niveaux voisins de l'image, huit lectures.
vec3 bcube(vec2 u,float n){vec2 t=max(vec2(1.,1.),floor(vec2(IMAGE,IMAGE*CADRE.w/CADRE.z)/exp2(n)));vec2 p=u*t-vec2(.5,.5),i=floor(p),f=p-i,g=1.-f;
 vec2 w0=g*g*g/6.,w1=2./3.-.5*f*f*(2.-f),w3=f*f*f/6.,w2=1.-w0-w1-w3,s0=w0+w1,s1=w2+w3,a=(i-.5+w1/s0)/t,b=(i+1.5+w3/s1)/t;
 return (LIT(im,vec2(a.x,a.y),n).rgb*s0.x+LIT(im,vec2(b.x,a.y),n).rgb*s1.x)*s0.y+(LIT(im,vec2(a.x,b.y),n).rgb*s0.x+LIT(im,vec2(b.x,b.y),n).rgb*s1.x)*s1.y;}
vec3 flouFond(vec2 px,float z,float sigma){float n=max(0.,log2(1.5*sigma*IMAGE/(CADRE.z*z))),k=floor(n);vec2 u=((px-R*.5)/z+R*.5-CADRE.xy)/CADRE.zw;
 return mix(bcube(u,k),bcube(u,k+1.),n-k);}
// L'installation : le cristal s'allume depuis le bas gauche, jusqu'à PART.
float adouciPart(vec2 u){return clamp((PART*1.18-(u.x+1.-u.y)*.5)/.18,0.,1.);}
vec3 blocImages(vec2 px){
 float s=S/.965,d=DENSITE,f=pow(OUV,1.7),va=FIXE>.5?0.:pow(OUV,1.2);
 vec2 c=mix(C,R*.5,va),p=px-c;
 float wm=max(max(coin(c),coin(R-c)),max(coin(vec2(R.x-c.x,-c.y)),coin(vec2(-c.x,R.y-c.y))))+4.*d;
 float lm=max(max(abs(c.x-c.y),abs(R.x-c.x-R.y+c.y)),max(R.x-c.x+c.y,R.y-c.y+c.x))*R2+4.*d;
 float w=wm*f,k=FIXE>.5?1.+.45*f:1.+(max(1.45,lm/(s*.659))-1.)*f,L=s*.659*k;
 vec2 dg=diagonale(p);
 vec3 o=mix(ENCRE,image(px,1.,3.),.30*VOILE*FOND);
 o=mix(o,vec3(0.,0.,0.),dehors(px)*FOND);
 // le sol
 float vs=max(0.,1.-OUV*5.)*VIE*PART;
 if(vs>0.){vec2 u=(px-C-vec2(-.604,.484)*s)/(s*vec2(1.208,.21));
  if(JOUR>.5){vec2 q=(u-vec2(.5,.09))/vec2(.43,.23);float r=length(q),a=r<.6?mix(.34,.10,r/.6):.10*clamp((1.-r)/.4,0.,1.);o=mix(o,rvb(30.,40.,60.),a*vs);}
  else{vec4 t=pose(LIT(so,u,0.),u);o=mix(o,t.rgb,t.a*vs*(.5+.5*FEU));}}
 // l'image, dans la bande entre les deux coupes, et ses deux bords
 if(OUV>0.){float m=clamp(w+1.5-abs(dg.y),0.,1.)*clamp(L+.5-abs(dg.x),0.,1.);
  o=mix(o,mix(cadree(px,1.+.14*(1.-f)),vec3(0.,0.,0.),dehors(px)),m);
  float bo=min(1.,(1.-f)*1.6)*.95;
  for(int i=0;i<2;i++){vec2 q=vec2(dg.x+L,dg.y-(i==0?-w:w)-.25*d);float x=q.x/(2.*L),g=clamp(min(x,1.-x)/.18,0.,1.);
   o=mix(o,GLACIER>.5?rvb(92.,200.,232.):rvb(154.,140.,255.),lueur(q,2.*L,1.25*d,14.*d)*(GLACIER>.5?.6:.55)*bo);
   o=mix(o,rvb(244.,241.,255.),barre(q,2.*L,1.25*d)*g*bo);}}
 // les moitiés : le plâtre, puis le cristal
 float niv=max(0.,log2(TEXTURE/(s*k)));
 for(int i=0;i<2;i++){bool g=i==0;float n=g?-w:w;vec2 l=(p-vec2(n*R2,n*R2))/(s*k);
  l*=1.+dot(l,PTR*vec2(.10,.08));vec2 u=l+vec2(.5,.5);
  vec2 a=g?vec2(.033,.966):vec2(.038,.970),b=g?vec2(.963,.029):vec2(.966,.034),ab=b-a;
  // l'épaisseur du bloc, six couches dans la maquette : elle ferme la coupe sous le bord fondu des faces
  float joint=0.;
  {float le=dot(u-a,ab)/dot(ab,ab),tr=(ab.x*(u.y-a.y)-ab.y*(u.x-a.x))/length(ab)*s*k;if(!g)tr=-tr;
   float bouts=clamp(tr+.018*s*k,0.,1.)*clamp(min(le-.0038,.9962-le)*s*k+.5,0.,1.),m=clamp((OUV>0.?.8:g?1.:1.3)-tr,0.,1.)*bouts;joint=clamp(.7-tr,0.,1.)*bouts;
   vec3 vive=g?(JOUR>.5?mix(rvb(223.,228.,231.),rvb(180.,190.,196.),u.y):mix(rvb(174.,180.,187.),rvb(111.,118.,126.),u.y)):JOUR>.5?(GLACIER>.5?rvb(91.,185.,214.):rvb(143.,125.,250.)):(GLACIER>.5?rvb(12.,74.,99.):rvb(42.,26.,114.));
   vec3 morte=g?(JOUR>.5?rvb(163.,173.,179.):rvb(51.,55.,60.)):(JOUR>.5?rvb(60.,59.,72.):rvb(11.,10.,18.));
   o=mix(o,mix(morte,vive,VIE),m);}
  // la tranche de la coupe, sous la face, vers l'intérieur de la bande
  if(OUV>0.){float t=min(w*.42,s*.042)*R2/s;vec2 q=u-(g?vec2(t,t):vec2(-t,-t));
   float le=dot(q-a,ab)/dot(ab,ab),tr=(ab.x*(q.y-a.y)-ab.y*(q.x-a.x))/length(ab)*s*k,ep=2.*t*R2*s*k;if(!g)tr=-tr;
   float m=clamp(.5-tr*.6,0.,1.)*clamp((tr+ep)*.6+(g?.5:.4),0.,1.)*clamp(min(le,1.-le)*s*k+.5,0.,1.),x=(q.x+q.y)*.5;
   vec3 c0=GLACIER>.5?rvb(31.,156.,196.):rvb(109.,91.,255.),c1=GLACIER>.5?rvb(165.,230.,250.):rvb(185.,168.,255.),c2=GLACIER>.5?rvb(244.,252.,255.):rvb(244.,241.,255.),c3=GLACIER>.5?rvb(134.,220.,245.):rvb(168.,147.,255.);
   vec3 co=x<.49?mix(c0,c1,clamp((x-.30)/.19,0.,1.)):x<.50?mix(c1,c2,(x-.49)*100.):x<.51?mix(c2,c3,(x-.50)*100.):mix(c3,c0,clamp((x-.51)/.19,0.,1.));
   o=mix(o,co,m);}
  if(u.x<0.||u.y<0.||u.x>1.||u.y>1.)continue;
  if(g){vec4 t=LIT(gc,u,niv);vec3 co=t.rgb*mix(JOUR>.5?.80:.42,1.,VIE);o=mix(o,co,t.a);
   float x=(u.x+u.y)*.5,a;vec3 lu;       // la lueur du trait sur le plâtre
   if(GLACIER>.5){a=x<.42?mix(0.,.14,clamp((x-.36)/.06,0.,1.)):x<.486?mix(.14,.5,(x-.42)/.066):mix(.5,.86,clamp((x-.486)/.014,0.,1.));lu=x<.486?mix(rvb(40.,180.,225.),rvb(50.,190.,235.),clamp((x-.42)/.066,0.,1.)):mix(rvb(50.,190.,235.),rvb(170.,235.,255.),clamp((x-.486)/.014,0.,1.));}
   else if(JOUR>.5){a=x<.42?mix(0.,.16,clamp((x-.36)/.06,0.,1.)):x<.495?mix(.16,.62,(x-.42)/.075):mix(.62,.95,clamp((x-.495)/.005,0.,1.));lu=x<.495?mix(rvb(122.,88.,255.),rvb(140.,100.,255.),clamp((x-.42)/.075,0.,1.)):mix(rvb(140.,100.,255.),rvb(190.,165.,255.),clamp((x-.495)/.005,0.,1.));}
   else{a=x<.42?mix(0.,.13,clamp((x-.35)/.07,0.,1.)):x<.486?mix(.13,.5,(x-.42)/.066):mix(.5,.86,clamp((x-.486)/.014,0.,1.));lu=x<.486?mix(rvb(128.,92.,255.),rvb(140.,100.,255.),clamp((x-.42)/.066,0.,1.)):mix(rvb(140.,100.,255.),rvb(196.,172.,255.),clamp((x-.486)/.014,0.,1.));}
   a*=(.12+.88*FEU)*VIE*max(t.a,joint);o=JOUR>.5?mix(o,o*lu,a):mix(o,lu,a);}
  else{vec4 t=LIT(de,u,niv);o=mix(o,t.rgb,t.a);
   t=LIT(dc,u,niv);t.a*=VIE*adouciPart(u);o=mix(o,t.rgb,t.a);o=mix(o,ecran(o,t.rgb),t.a*FEU*(JOUR>.5?.30:.42));}}
 // le trait dans la coupe, bloc fermé
 if(OUV<=0.&&VIE>0.){float an=.7899532;vec2 q=p+vec2(.5,.5)*s-floor(vec2(.0365,.9677)*s+.5);q=vec2(q.x*cos(an)-q.y*sin(an),q.x*sin(an)+q.y*cos(an));float l=1.3096*s;
  vec3 g1=GLACIER>.5?rvb(92.,200.,232.):rvb(154.,140.,255.),g2=GLACIER>.5?rvb(31.,156.,196.):rvb(109.,91.,255.),co=GLACIER>.5?rvb(241.,251.,255.):rvb(244.,241.,255.);
  vec2 e=calee(-.0021*s,max(1.4*d,.0042*s)),E=calee(-.0047*s,max(2.*d,.0095*s));float h=e.y,H=E.y,lp=l*PART;vec2 a=q-vec2(0.,e.x),b=q-vec2(0.,E.x);
  if(lp>0.){o=mix(o,g1,lueur(a,lp,h,.006*s)*.92*VIE);o=mix(o,co,barre(a,lp,h)*.92*VIE);}
  float lf=l*FEU;if(lf>0.){o=mix(o,g2,lueur(b,lf,H,.06*s)*VIE);o=mix(o,g1,lueur(b,lf,H,.022*s)*VIE);o=mix(o,co,lueur(b,lf,H,.008*s)*VIE);o=mix(o,GLACIER>.5?rvb(246.,253.,255.):rvb(249.,247.,255.),barre(b,lf,H)*VIE);}}
 return o;}

// La stèle : p depuis le coin haut gauche, w × h, moitiés de w × H.
float arrondi(vec2 p,vec2 t,float rhg,float rhd,float rbd,float rbg){vec2 q=p-t*.5;float r=q.x<0.?(q.y<0.?rhg:rbg):(q.y<0.?rhd:rbd);vec2 a=abs(q)-t*.5+vec2(r,r);return length(max(a,vec2(0.,0.)))+min(max(a.x,a.y),0.)-r;}
float creux(vec2 p,vec2 t,vec2 o,float flou){return 1.-bande(p.x,o.x,t.x+o.x,flou*.5)*bande(p.y,o.y,t.y+o.y,flou*.5);}
vec3 teinteGris(vec3 c,float g){return mix(c,vec3(1.,1.,1.)*dot(c,vec3(.2126,.7152,.0722)),g);}
vec3 steleImages(vec2 px){
 float d=DENSITE,h=S,w=.6*h,H=.8*h,n=pow(OUV,1.7)*R.x*.92,k=1.+OUV*1.7;vec2 p=px-C+vec2(w,h)*.5;
 // le fond : l'image de la partie, floue de 11 points
 float z=max(R.x+48.*d,(R.y+48.*d)*CADRE.z/CADRE.w)/CADRE.z;vec3 im4=flouFond(px,z,11.*d);
 vec3 allume=JOUR>.5?teinteGris(im4*1.02,.2):teinteGris(im4*.46,.1),eteint=JOUR>.5?teinteGris(im4,.8)*1.1:teinteGris(im4,.7)*.26;
 vec3 o=mix(ENCRE,mix(eteint,allume,VIE),FOND*(JOUR>.5?mix(.2,.34,VIE):.92));
 // le sol
 if(OUV<=0.){vec2 q=(p-vec2(w*.5,h*1.015))/vec2(w*.66,h*.075);float a=clamp(1.-length(q),0.,1.);
  o=mix(o,mix(rvb(5.,7.,10.),JOUR>.5?rvb(30.,30.,50.):rvb(217.,73.,143.),VIE),a*mix(.5,JOUR>.5?.4:.34,VIE));}
 // l'image nette, entre les deux moitiés
 vec2 dg=diagonale(px-C);
 if(OUV>0.){float L=w*.71+pow(OUV,1.2)*R.x*1.3,m=OUV>=1.?1.:clamp(L-abs(dg.x)+.5,0.,1.)*clamp(n-abs(dg.y)+.5,0.,1.);o=mix(o,mix(cadree(px,1.),vec3(0.,0.,0.),dehors(px)),m);}
 if(OUV>=1.)return o;
 vec2 t=vec2(w,H);
 for(int i=0;i<2;i++){bool g=i==0;float m=g?-n:n,y0=g?0.:h-H;
  vec2 q=p-vec2(m*R2,m*R2)-vec2(0.,y0);q=(q-t*.5)/k+t*.5;q+=(q-t*.5)*dot((q-t*.5)/h,PTR*vec2(.10,.08));
  float a=g?arrondi(q,t,.075*h,.02*h,0.,0.):arrondi(q,t,0.,0.,.075*h,.02*h);
  a=clamp(.5-a*k,0.,1.)*clamp(.5-(g?q.x+q.y-H:w-q.x-q.y)*R2*k,0.,1.);if(a<=0.)continue;
  float I=g?1.07*H:1.05*H,niv=max(0.,log2(TEXTURE/(I*k)));vec2 u=g?(q+vec2(.02*w,.02*H))/I:(q-t-vec2(.015*w,.015*H))/I+vec2(1.,1.);
  vec3 co=ENCRE;float ca=0.;
  if(g){vec4 x=LIT(gc,u,niv);co=x.rgb*mix(JOUR>.5?.80:.42,1.,VIE);ca=x.a;}
  else{vec4 x=LIT(de,u,niv),y=LIT(dc,u,niv);co=mix(x.rgb,y.rgb,VIE);ca=mix(x.a,y.a,VIE);}
  o=mix(o,co,ca*a);
  float v=a*mix(.25,1.,VIE);   // les bords pris par la lumière
  if(g){o=mix(o,rvb(20.,26.,34.),creux(q,t,vec2(-5.,0.)*d,9.*d)*.22*v);o=mix(o,vec3(1.,1.,1.),creux(q,t,vec2(2.,2.)*d,3.*d)*.5*v);}
  else{o=mix(o,rvb(255.,190.,225.),creux(q,t,vec2(-2.,-2.)*d,5.*d)*.3*v);o=mix(o,vec3(1.,1.,1.),creux(q,t,vec2(2.,0.)*d,3.*d)*.34*v);}}
 // le trait
 float vt=OUV>0.?clamp(1.-OUV*6.,0.,1.):1.,l=1.4142*w;float bord=w*.5-l*.5,pas=floor(bord+.5)-bord;vec2 q=dg-diagonale(vec2(pas,0.))+vec2(l*.5,0.);   // calé comme la page
 if(vt>0.){vec3 g1=rvb(255.,241.,248.),g2=rvb(255.,143.,194.),g3=rvb(217.,73.,143.),y=o;
  y=mix(y,g2,lueur(q,l,d,5.*d)*VIE);y=mix(y,mix(rvb(5.,7.,10.),g1,VIE),barre(q,l,d));
  float lf=l*FEU;if(lf>0.){y=mix(y,g3,lueur(q,lf,2.*d,34.*d));y=mix(y,g2,lueur(q,lf,2.*d,14.*d));y=mix(y,g1,lueur(q,lf,2.*d,5.*d));y=mix(y,rvb(255.,250.,253.),barre(q,lf,2.*d));}
  o=mix(o,y,vt);}
 return o;}
vec3 peint(vec2 px){
 if(OUV>=1.)return mix(image(px,1.,0.),vec3(0.,0.,0.),dehors(px));
 vec3 o=attente(px,STELE>.5?steleImages(px):blocImages(px));
 float gr=fract(sin(dot(px,vec2(12.9898,78.233)))*43758.5453)-.5;return o+gr/255.;}

};
}
fragment float4 bloc_images(Sommet s [[stage_in]],constant float4 *N [[buffer(0)]],
 texture2d<float> im [[texture(0)]],texture2d<float> cx [[texture(1)]],texture2d<float> cy [[texture(2)]],texture2d<float> gc [[texture(3)]],texture2d<float> dc [[texture(4)]],
 texture2d<float> lu [[texture(5)]],texture2d<float> fa [[texture(6)]],texture2d<float> de [[texture(7)]],texture2d<float> so [[texture(8)]]){
 images::Programme p{N,im,cx,cy,gc,dc,lu,fa,de,so};return float4(p.peint(s.position.xy),1.)*N[9].x;}
// N[9].x : l'opacité de la surface, devant la vidéo.
// L'instantané de l'état d'avant, qui s'efface par-dessus le nouveau.
fragment float4 bloc_instantane(Sommet s [[stage_in]],constant float4 *N [[buffer(0)]],texture2d<float> avant [[texture(0)]]){
 return float4(avant.sample(lineaire,s.position.xy/N[0].xy,level(0.)).rgb*N[9].x,N[9].y);}
"""#
}
