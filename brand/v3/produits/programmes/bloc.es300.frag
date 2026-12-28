#version 300 es
// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.
precision highp float;precision highp int;precision highp sampler2D;
in vec2 q;out vec4 o_;
uniform vec4 N[9];
uniform sampler2D im,cx,cy,gc,dc,lu,fa,de,so;
#define LIT(t,u,l) textureLod(t,u,l)
#define LIT_CARTE(t,u) texelFetch(t,ivec2((u)*vec2(textureSize(t,0))),0).rg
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
void main(){o_=vec4(peint(q*R),1.);}
