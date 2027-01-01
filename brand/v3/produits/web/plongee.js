// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main. (source/web/plongee.mjs)
// Le bloc de cristal et la plongée pour les pages (Admin, client web, app
// Windows, installateurs, site) : docs/plongee.md.
//
//   const vue = new BlockView(element, { place: { x, y, side }, tint, dark, url: (nom) => adresse });
//   await vue.ready;
//   vue.picture(image)            la dernière image de l'ordinateur (adresse, <img>, ImageBitmap, <video>, ou null)
//   vue.block.step(2, 3)          l'étape 2 sur 3 d'une connexion est en cours (etapes.js dit laquelle)
//   vue.block.open()              entrer ; repart de là où en est le bloc
//   vue.block.videoReady()        la vidéo est à l'écran, sous la surface
//   vue.block.close(place)        sortir, ou annuler
//   vue.onphase = (phase) => …    rest, lighting, waiting, opening, inside, handing, gone, closing, dimming
//
// Deux parties. `Block` est le calcul : la même machine que
// kybernow_rules::block, éprouvée sur les mêmes scénarios, et sans accès au
// document. `BlockView` dessine en WebGL 2 avec le programme commun à toutes
// les plateformes ; rien ne tourne quand rien ne bouge.
import { STARTUP, STELE } from "./bloc.js";
import { light } from "./etapes.js";
import { V, curve } from "./mouvement.js";

/** La teinte dans le cristal ; celle des consoles n'est jamais vivante. */
const DIVE = {"spectre":[0.5,0.4,1],"glacier":[0.13,0.6,0.86],"rubis":[0,0,0]};
const GROUND = {"light":[0.94902,0.960784,0.964706],"dark":[0.019608,0.027451,0.039216]};
/** Les programmes de dessin, communs à toutes les plateformes (source/plongee). */
const PROGRAMS = { live: "#version 300 es\n// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.\nprecision highp float;precision highp int;precision highp sampler2D;\nin vec2 q;out vec4 o_;\nuniform vec4 N[9];\nuniform sampler2D im,cx,cy,gc,dc,lu,fa,de,so;\n#define LIT(t,u,l) textureLod(t,u,l)\n#define LIT_CARTE(t,u) texelFetch(t,ivec2((u)*vec2(textureSize(t,0))),0).rg\n// Ce que partagent les programmes du bloc (bloc.glsl, images.glsl). Écrit dans\n// la part commune à GLSL et à Metal : pas de `smoothstep` à bornes inversées ni\n// de `mod` (docs/plongee.md, « Pièges »), chaque lecture donne son niveau.\n//\n// Les entrées, toutes dans N, remplies par kybernow_rules::block (`Uniforms`) :\n#define R N[0].xy\n#define C N[0].zw\n#define S N[1].x\n#define FEU N[1].y\n#define OUV N[1].z\n#define VIE N[1].w\n#define FOND N[2].x\n#define VOILE N[2].y\n#define JOUR N[2].z\n#define CALE N[2].w\n#define PTR N[3].xy\n#define PART N[3].z\n#define FIXE N[3].w\n#define TEINTE N[4].rgb\n#define STELE N[4].w\n#define ENCRE N[5].rgb\n#define DENSITE N[5].w\n#define CADRE N[6]\n#define IMAGE N[7].x\n#define BANDES N[7].y\n#define TEXTURE N[7].z\n#define GLACIER N[7].w\n#define OU N[8].x\n#define ATTENTE N[8].y\n#define R2 .70710678\n\nfloat adouci(float a,float b,float x){float t=clamp((x-a)/(b-a),0.,1.);return t*t*(3.-2.*t);}\nfloat repli(float x){float y=x+1.;return abs(y-2.*floor(y*.5)-1.);}\n// L'image de l'ordinateur au pixel px, grandie de z autour du centre, en miroir hors de son cadre.\nvec3 image(vec2 px,float z,float l){vec2 u=((px-R*.5)/z+R*.5-CADRE.xy)/CADRE.zw;return LIT(im,vec2(repli(u.x),repli(u.y)),l).rgb;}\n// Hors du cadre de l'image, le noir des bandes de la vidéo : il vient avec BANDES.\nfloat dehors(vec2 px){vec2 d=abs(px-CADRE.xy-CADRE.zw*.5)-CADRE.zw*.5;return BANDES*clamp(max(d.x,d.y)+.5,0.,1.);}\n// Une intégrale de Gauss (erf), à un millième : les ombres et lueurs de la page.\nfloat gauss(float x){float a=abs(x),t=1.+a*(.278393+a*(.230389+a*(.000972+a*.078108)));float v=1.-1./(t*t*t*t);return x<0.?-v:v;}\nfloat bande(float p,float a,float b,float sigma){float q=1./(max(sigma,.01)*1.41421356);return .5*(gauss((p-a)*q)-gauss((p-b)*q));}\n// La lueur d'une connexion en cours, par-dessus le bloc fermé (`.cx-lu` de la\n// maquette) : une comète le long de la coupe, son halo, son cœur clair et son\n// filet. OU : où elle en est, de 0 à 1 ; ATTENTE : son opacité.\nvec4 sur(vec4 d,vec3 c,float a){return vec4(c,1.)*a+d*(1.-a);}\nvec3 attente(vec2 px,vec3 c){\n if(ATTENTE<=0.||OU>=1.)return c;\n float s=STELE>.5?S:S/.965,L=s*(STELE>.5?.816:1.27),H=s*.17,l=L*.44;   // la bande qui suit la coupe, puis la comète\n vec2 d=px-C;float x=(d.x-d.y)*R2/L+.5,y=(d.x+d.y)*R2;\n if(x<=0.||x>=1.||abs(y)>=H*.5)return c;\n float u=(x*L)/l+.78-3.04*OU,v=y/H;\n vec3 gaine=JOUR>.5?(STELE>.5?vec3(179.,40.,110.):GLACIER>.5?vec3(8.,119.,158.):vec3(83.,64.,230.)):STELE>.5?vec3(217.,73.,143.):GLACIER>.5?vec3(31.,156.,196.):vec3(109.,91.,255.);gaine/=255.;\n float r=length(vec2((u-.5)*2.,v*2.)),q=length(vec2((u-.78)/.11,v/.42)),h=max(.09*H,3.*DENSITE)*.5,a=.08*l,b=.96*l,k=(u-.08)/.88;\n vec4 o=vec4(gaine,1.)*(r<.46?mix(.92,.34,r/.46):.34*clamp((1.-r)/.54,0.,1.));\n o=sur(o,vec3(1.,1.,1.),q<.4?mix(1.,.55,q*2.5):.55*clamp((1.-q)/.6,0.,1.));\n float dedans=clamp(h-abs(y)+.5,0.,1.)*clamp(min(u*l-a,b-u*l)+.5,0.,1.);\n o=sur(o,gaine,bande(u*l,a,b,5.*DENSITE)*bande(y,-h,h,5.*DENSITE)*(1.-dedans));\n o=sur(o,vec3(1.,1.,1.),dedans*(k<.62?clamp(k/.62,0.,1.):clamp((1.-k)/.14,0.,1.)));\n o*=ATTENTE*clamp(min(x,1.-x)/.09,0.,1.);return c*(1.-o.a)+o.rgb;}\n// Le bloc vivant et la plongée : le programme de la maquette (plongee.frag), à\n// l'image près, plus ce que les apps demandent en plus d'elle : la vidéo qui ne\n// remplit pas l'écran (CADRE, BANDES), l'installation (PART), et l'image seule,\n// exacte, une fois l'ouverture finie.\nvec3 img(vec2 px,float l){return image(px,1.+.10*(1.-max(0.,OUV)),l);}\nvec3 lisse(vec2 px,float l){float e=exp2(l)*R.x/IMAGE*.75;return img(px,l)*.28+(img(px+vec2(e,e),l)+img(px+vec2(-e,e),l)+img(px+vec2(e,-e),l)+img(px-vec2(e,e),l))*.18;}\nfloat carte(vec2 v){v*=255.;return ((v.x*256.+v.y)/65535.*2.-1.)*2.;}\nfloat boite(vec2 p,float b,float r){vec2 d=abs(p)-vec2(b-r,b-r);return length(max(d,vec2(0.,0.)))+min(max(d.x,d.y),0.)-r;}\nvec3 trait(float d,float w){return TEINTE*(exp(-abs(d)/(w*9.))*.55+exp(-abs(d)/(w*30.))*.20)+vec3(.96,.94,1.)*adouci(w*1.15,w*.35,abs(d));}\nvec4 moities(vec2 px,float flou){\n float f=pow(OUV,1.55),k=1.+f*CALE,e=f*S*.62*(1.+CALE*.62);vec2 c=mix(C,R*.5,adouci(0.,1.,OUV)*.85);\n vec4 res=vec4(0.,0.,0.,0.);\n for(int i=0;i<2;i++){bool g=i==0;float sens=g?-R2:R2;vec2 dir=vec2(sens,sens);\n  vec2 l=(px-c-dir*e)/(S*k)*.9;                              // le bloc occupe 90 % de ses textures\n  l*=1.+dot(l,PTR*vec2(.10,.08));vec2 u=l+vec2(.5,.5);\n  if(u.x<0.||u.y<0.||u.x>1.||u.y>1.)continue;\n  vec4 b=g?LIT(gc,u,flou):LIT(dc,u,flou);if(b.a<.004)continue;\n  vec3 L=LIT(lu,u,flou).rgb,col=b.rgb;\n  float bord=adouci(.98,.42,L.b);                            // la lumière du décor mord sur les bords\n  vec3 dec=lisse(px,4.5);\n  if(g){vec3 amb=lisse(px,6.5);float jet=(.55+.45*VIE)*(1.+.12*JOUR);\n   col*=mix(vec3(jet,jet,jet),amb*1.5+.22,.42*FOND*(1.-JOUR*.7));col+=TEINTE*L.r*FEU*.95;}\n  else{\n   // l'installation : le cristal s'allume depuis le bas gauche, jusqu'à PART\n   float vie=VIE*adouci(PART*1.18,PART*1.18-.18,(u.x+1.-u.y)*.5);\n   vec2 dp=vec2(carte(LIT_CARTE(cx,u)),-carte(LIT_CARTE(cy,u)))*(1.-adouci(0.,.55,OUV));dp+=PTR*.03;\n   float l2=mix(2.2,.6,OUV)+flou;\n   vec3 r=vec3(img(px+dp*S*1.80,l2).r,img(px+dp*S*1.90,l2).g,img(px+dp*S*2.02,l2).b);\n   float fac=LIT(fa,u,flou).r,al2=adouci(0.,.5,OUV),lr=dot(r,vec3(.3,.6,.1));  // fac : la gemme elle-même, du sombre à l'éclat\n   vec3 gem=mix(TEINTE*TEINTE*.10,TEINTE*.92,adouci(.05,.75,fac))+vec3(.80,.78,1.)*adouci(.72,1.,fac)*.42;\n   vec3 dedans=r*(.30+1.25*fac)*mix(vec3(1.,1.,1.),TEINTE*1.55,.45)+TEINTE*lr*.16;\n   vec3 vif=mix(gem*.62+dedans*.92,r*mix(vec3(1.,1.,1.),TEINTE*1.5,.30)*1.08+TEINTE*.05,al2);\n   vec3 spec=min(b.rgb,vec3(.42,.42,.42))*mix(.34,.22,al2);vif*=mix(.86,1.,al2);\n   vif=mix(vif,vif*vif*(3.-2.*min(vif,vec3(1.,1.,1.))),.45*(1.-al2));\n   float mx=max(vif.r,max(vif.g,vif.b)),mk=mx>.72?.72+.26*(1.-exp(-(mx-.72)/.42)):mx;vif*=mk/max(mx,1e-4);vif=mix(vif,vec3(mk,mk,mk),adouci(1.,2.4,mx)*.45);\n   col=mix(vec3(.010,.010,.020)+gem*.10+r*.05,vif,vie)+spec*(.4+.6*vie)+mix(TEINTE,vec3(1.,1.,1.),.25)*L.g*FEU*.50;}\n  col=mix(col,dec*(g?1.05:1.2)*mix(1.,1.15,VIE)+TEINTE*.10*VIE,bord*.55*FOND*(1.-JOUR*.6));\n  float a=b.a*adouci(1.,.86,OUV);res=vec4(mix(res.rgb,col,a),max(res.a,a));}\n return res;}\nvec3 peint(vec2 px){\n // entré : l'image et rien d'autre, celle que la vidéo remplacera sans saut\n if(OUV>=1.)return mix(img(px,0.),vec3(0.,0.,0.),dehors(px));\n float f=pow(OUV,1.55),net=adouci(.15,1.,OUV);\n // le fond : la dernière image, dans la pénombre, d'autant plus nette et claire qu'on entre\n vec3 loin=lisse(px,mix(2.6,0.,net)),pres=img(px,0.);\n vec2 n=(px-C)/R.y;float vg=adouci(1.55,.10,length(n*vec2(.72,1.)));\n vec3 nuit=loin*mix(.50*VOILE*(.30+.70*vg),1.,net),clair=mix(vec3(.945,.957,.965),loin,.30*VOILE*(.3+.7*vg));clair=mix(clair,loin,net);\n vec3 c=mix(ENCRE,mix(nuit,clair,JOUR),FOND);\n // la lumière que le bloc jette autour de lui\n vec2 cc=mix(C,R*.5,adouci(0.,1.,OUV)*.85);float db=max(0.,boite(px-cc,S*.5,S*.09))/S;\n float halo=exp(-db*5.5)*.22+exp(-db*1.7)*.13;vec2 dg=(px-cc)/S;float cote=.35+.65*adouci(-.5,.6,dg.x+dg.y);\n c+=mix(1.,-.12,JOUR)*TEINTE*halo*cote*(.35+.65*VIE)*(.6+.7*FEU)*(1.-net);\n // le sol : ombre de contact et reflet flou\n float sol=C.y+S*.452;\n if(px.y>sol&&OUV<.5){float h=(px.y-sol)/S;vec4 r=moities(vec2(px.x,2.*sol-px.y),4.2+h*9.);float v=exp(-h*6.5)*.42*(1.-OUV*2.);\n  c=mix(c,mix(c*.45,c*.80,JOUR),r.a*exp(-h*16.)*(1.-OUV*2.));c+=r.rgb*r.a*v*(1.-JOUR*.55);}\n // l'ouverture : l'image nette et pleine, entre les deux coupes\n float dn=dot(px-cc,vec2(R2,R2)),al=dot(px-cc,vec2(R2,-R2))/S,e=f*S*.62*(1.+CALE*.62);\n if(OUV>0.){float m=adouci(e+2.+40.*f,e-2.-10.*f,abs(dn)),bout=adouci(.70+f*7.,.46+f*1.6,abs(al));c=mix(c,pres*(1.+.18*(1.-net)),m*bout);}\n c=mix(c,vec3(0.,0.,0.),dehors(px));\n vec4 b=moities(px,0.);c=mix(c,b.rgb,b.a);\n // le trait\n float tete=mix(-.70,.70,FEU),w=max(1.05,S*.0026),ep=adouci(.665,.60,abs(al)),la=step(.001,FEU),pt=mix(-.80,.70,PART);\n float vu=adouci(tete+.02,tete-.10,al)*la,veille=.34*VIE*(1.-FEU)*adouci(pt+.10,pt,al);\n c+=trait(OUV>0.?abs(dn)-e:dn,w*(1.+2.*f))*ep*adouci(1.,.35,OUV)*max(vu,veille)*(JOUR>.5?.85:1.);\n c+=(TEINTE+.5)*exp(-length(vec2(dn,(al-tete)*S))/(S*.045))*.9*la*step(FEU,.999);\n c=attente(px,c);\n float gr=fract(sin(dot(px,vec2(12.9898,78.233)))*43758.5453)-.5;return c+gr/255.*1.5;}\nvoid main(){o_=vec4(peint(q*R),1.);}\n", pictures: "#version 300 es\n// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.\nprecision highp float;precision highp int;precision highp sampler2D;\nin vec2 q;out vec4 o_;\nuniform vec4 N[9];\nuniform sampler2D im,cx,cy,gc,dc,lu,fa,de,so;\n#define LIT(t,u,l) textureLod(t,u,l)\n#define LIT_CARTE(t,u) texelFetch(t,ivec2((u)*vec2(textureSize(t,0))),0).rg\n// Ce que partagent les programmes du bloc (bloc.glsl, images.glsl). Écrit dans\n// la part commune à GLSL et à Metal : pas de `smoothstep` à bornes inversées ni\n// de `mod` (docs/plongee.md, « Pièges »), chaque lecture donne son niveau.\n//\n// Les entrées, toutes dans N, remplies par kybernow_rules::block (`Uniforms`) :\n#define R N[0].xy\n#define C N[0].zw\n#define S N[1].x\n#define FEU N[1].y\n#define OUV N[1].z\n#define VIE N[1].w\n#define FOND N[2].x\n#define VOILE N[2].y\n#define JOUR N[2].z\n#define CALE N[2].w\n#define PTR N[3].xy\n#define PART N[3].z\n#define FIXE N[3].w\n#define TEINTE N[4].rgb\n#define STELE N[4].w\n#define ENCRE N[5].rgb\n#define DENSITE N[5].w\n#define CADRE N[6]\n#define IMAGE N[7].x\n#define BANDES N[7].y\n#define TEXTURE N[7].z\n#define GLACIER N[7].w\n#define OU N[8].x\n#define ATTENTE N[8].y\n#define R2 .70710678\n\nfloat adouci(float a,float b,float x){float t=clamp((x-a)/(b-a),0.,1.);return t*t*(3.-2.*t);}\nfloat repli(float x){float y=x+1.;return abs(y-2.*floor(y*.5)-1.);}\n// L'image de l'ordinateur au pixel px, grandie de z autour du centre, en miroir hors de son cadre.\nvec3 image(vec2 px,float z,float l){vec2 u=((px-R*.5)/z+R*.5-CADRE.xy)/CADRE.zw;return LIT(im,vec2(repli(u.x),repli(u.y)),l).rgb;}\n// Hors du cadre de l'image, le noir des bandes de la vidéo : il vient avec BANDES.\nfloat dehors(vec2 px){vec2 d=abs(px-CADRE.xy-CADRE.zw*.5)-CADRE.zw*.5;return BANDES*clamp(max(d.x,d.y)+.5,0.,1.);}\n// Une intégrale de Gauss (erf), à un millième : les ombres et lueurs de la page.\nfloat gauss(float x){float a=abs(x),t=1.+a*(.278393+a*(.230389+a*(.000972+a*.078108)));float v=1.-1./(t*t*t*t);return x<0.?-v:v;}\nfloat bande(float p,float a,float b,float sigma){float q=1./(max(sigma,.01)*1.41421356);return .5*(gauss((p-a)*q)-gauss((p-b)*q));}\n// La lueur d'une connexion en cours, par-dessus le bloc fermé (`.cx-lu` de la\n// maquette) : une comète le long de la coupe, son halo, son cœur clair et son\n// filet. OU : où elle en est, de 0 à 1 ; ATTENTE : son opacité.\nvec4 sur(vec4 d,vec3 c,float a){return vec4(c,1.)*a+d*(1.-a);}\nvec3 attente(vec2 px,vec3 c){\n if(ATTENTE<=0.||OU>=1.)return c;\n float s=STELE>.5?S:S/.965,L=s*(STELE>.5?.816:1.27),H=s*.17,l=L*.44;   // la bande qui suit la coupe, puis la comète\n vec2 d=px-C;float x=(d.x-d.y)*R2/L+.5,y=(d.x+d.y)*R2;\n if(x<=0.||x>=1.||abs(y)>=H*.5)return c;\n float u=(x*L)/l+.78-3.04*OU,v=y/H;\n vec3 gaine=JOUR>.5?(STELE>.5?vec3(179.,40.,110.):GLACIER>.5?vec3(8.,119.,158.):vec3(83.,64.,230.)):STELE>.5?vec3(217.,73.,143.):GLACIER>.5?vec3(31.,156.,196.):vec3(109.,91.,255.);gaine/=255.;\n float r=length(vec2((u-.5)*2.,v*2.)),q=length(vec2((u-.78)/.11,v/.42)),h=max(.09*H,3.*DENSITE)*.5,a=.08*l,b=.96*l,k=(u-.08)/.88;\n vec4 o=vec4(gaine,1.)*(r<.46?mix(.92,.34,r/.46):.34*clamp((1.-r)/.54,0.,1.));\n o=sur(o,vec3(1.,1.,1.),q<.4?mix(1.,.55,q*2.5):.55*clamp((1.-q)/.6,0.,1.));\n float dedans=clamp(h-abs(y)+.5,0.,1.)*clamp(min(u*l-a,b-u*l)+.5,0.,1.);\n o=sur(o,gaine,bande(u*l,a,b,5.*DENSITE)*bande(y,-h,h,5.*DENSITE)*(1.-dedans));\n o=sur(o,vec3(1.,1.,1.),dedans*(k<.62?clamp(k/.62,0.,1.):clamp((1.-k)/.14,0.,1.)));\n o*=ATTENTE*clamp(min(x,1.-x)/.09,0.,1.);return c*(1.-o.a)+o.rgb;}\n// Le bloc en images, et la stèle des consoles : les images du bloc, posées\n// comme la page le fait dans la maquette (`Bloc` de moteur.js, `Stele` de\n// jeux.js). Pour les cartes graphiques trop lentes, OpenGL ES 2.0, les\n// installateurs, la première image d'une app et toutes les consoles.\n// Longueurs en points de la maquette, ramenées en pixels par DENSITE.\nvec3 rvb(float r,float v,float b){return vec3(r,v,b)/255.;}\nvec3 ecran(vec3 a,vec3 b){return a+b-a*b;}\n// Une barre de la page : du haut `a`, haute de `h`, sur des pixels entiers comme les pose Chrome ; rend (milieu, demi-épaisseur).\nvec2 calee(float a,float h){float x=floor(a+.5),y=max(x+1.,floor(a+h+.5));return vec2(x+y,y-x)*.5;}\n// La lueur d'une barre de longueur l et de demi-épaisseur h, floue de `flou` (box-shadow).\nfloat lueur(vec2 p,float l,float h,float flou){return bande(p.x,0.,l,flou*.5)*bande(p.y,-h,h,flou*.5);}\nfloat barre(vec2 p,float l,float h){return clamp(min(p.x,l-p.x)+.5,0.,1.)*clamp(h-abs(p.y)+.5,0.,min(1.,2.*h));}\nvec2 diagonale(vec2 d){return vec2(d.x-d.y,d.x+d.y)*R2;}     // (le long de la coupe, en travers)\nfloat coin(vec2 a){return abs(a.x+a.y)*R2;}\nvec3 cadree(vec2 px,float z){return image(px,z,0.);}\nvec4 pose(vec4 t,vec2 u){return u.x<0.||u.y<0.||u.x>1.||u.y>1.?vec4(0.,0.,0.,0.):t;}\n\n// Le fond flou d'une console : une courbe B cubique sur deux niveaux voisins de l'image, huit lectures.\nvec3 bcube(vec2 u,float n){vec2 t=max(vec2(1.,1.),floor(vec2(IMAGE,IMAGE*CADRE.w/CADRE.z)/exp2(n)));vec2 p=u*t-vec2(.5,.5),i=floor(p),f=p-i,g=1.-f;\n vec2 w0=g*g*g/6.,w1=2./3.-.5*f*f*(2.-f),w3=f*f*f/6.,w2=1.-w0-w1-w3,s0=w0+w1,s1=w2+w3,a=(i-.5+w1/s0)/t,b=(i+1.5+w3/s1)/t;\n return (LIT(im,vec2(a.x,a.y),n).rgb*s0.x+LIT(im,vec2(b.x,a.y),n).rgb*s1.x)*s0.y+(LIT(im,vec2(a.x,b.y),n).rgb*s0.x+LIT(im,vec2(b.x,b.y),n).rgb*s1.x)*s1.y;}\nvec3 flouFond(vec2 px,float z,float sigma){float n=max(0.,log2(1.5*sigma*IMAGE/(CADRE.z*z))),k=floor(n);vec2 u=((px-R*.5)/z+R*.5-CADRE.xy)/CADRE.zw;\n return mix(bcube(u,k),bcube(u,k+1.),n-k);}\n// L'installation : le cristal s'allume depuis le bas gauche, jusqu'à PART.\nfloat adouciPart(vec2 u){return clamp((PART*1.18-(u.x+1.-u.y)*.5)/.18,0.,1.);}\nvec3 blocImages(vec2 px){\n float s=S/.965,d=DENSITE,f=pow(OUV,1.7),va=FIXE>.5?0.:pow(OUV,1.2);\n vec2 c=mix(C,R*.5,va),p=px-c;\n float wm=max(max(coin(c),coin(R-c)),max(coin(vec2(R.x-c.x,-c.y)),coin(vec2(-c.x,R.y-c.y))))+4.*d;\n float lm=max(max(abs(c.x-c.y),abs(R.x-c.x-R.y+c.y)),max(R.x-c.x+c.y,R.y-c.y+c.x))*R2+4.*d;\n float w=wm*f,k=FIXE>.5?1.+.45*f:1.+(max(1.45,lm/(s*.659))-1.)*f,L=s*.659*k;\n vec2 dg=diagonale(p);\n vec3 o=mix(ENCRE,image(px,1.,3.),.30*VOILE*FOND);\n o=mix(o,vec3(0.,0.,0.),dehors(px)*FOND);\n // le sol\n float vs=max(0.,1.-OUV*5.)*VIE*PART;\n if(vs>0.){vec2 u=(px-C-vec2(-.604,.484)*s)/(s*vec2(1.208,.21));\n  if(JOUR>.5){vec2 q=(u-vec2(.5,.09))/vec2(.43,.23);float r=length(q),a=r<.6?mix(.34,.10,r/.6):.10*clamp((1.-r)/.4,0.,1.);o=mix(o,rvb(30.,40.,60.),a*vs);}\n  else{vec4 t=pose(LIT(so,u,0.),u);o=mix(o,t.rgb,t.a*vs*(.5+.5*FEU));}}\n // l'image, dans la bande entre les deux coupes, et ses deux bords\n if(OUV>0.){float m=clamp(w+1.5-abs(dg.y),0.,1.)*clamp(L+.5-abs(dg.x),0.,1.);\n  o=mix(o,mix(cadree(px,1.+.14*(1.-f)),vec3(0.,0.,0.),dehors(px)),m);\n  float bo=min(1.,(1.-f)*1.6)*.95;\n  for(int i=0;i<2;i++){vec2 q=vec2(dg.x+L,dg.y-(i==0?-w:w)-.25*d);float x=q.x/(2.*L),g=clamp(min(x,1.-x)/.18,0.,1.);\n   o=mix(o,GLACIER>.5?rvb(92.,200.,232.):rvb(154.,140.,255.),lueur(q,2.*L,1.25*d,14.*d)*(GLACIER>.5?.6:.55)*bo);\n   o=mix(o,rvb(244.,241.,255.),barre(q,2.*L,1.25*d)*g*bo);}}\n // les moitiés : le plâtre, puis le cristal\n float niv=max(0.,log2(TEXTURE/(s*k)));\n for(int i=0;i<2;i++){bool g=i==0;float n=g?-w:w;vec2 l=(p-vec2(n*R2,n*R2))/(s*k);\n  l*=1.+dot(l,PTR*vec2(.10,.08));vec2 u=l+vec2(.5,.5);\n  vec2 a=g?vec2(.033,.966):vec2(.038,.970),b=g?vec2(.963,.029):vec2(.966,.034),ab=b-a;\n  // l'épaisseur du bloc, six couches dans la maquette : elle ferme la coupe sous le bord fondu des faces\n  float joint=0.;\n  {float le=dot(u-a,ab)/dot(ab,ab),tr=(ab.x*(u.y-a.y)-ab.y*(u.x-a.x))/length(ab)*s*k;if(!g)tr=-tr;\n   float bouts=clamp(tr+.018*s*k,0.,1.)*clamp(min(le-.0038,.9962-le)*s*k+.5,0.,1.),m=clamp((OUV>0.?.8:g?1.:1.3)-tr,0.,1.)*bouts;joint=clamp(.7-tr,0.,1.)*bouts;\n   vec3 vive=g?(JOUR>.5?mix(rvb(223.,228.,231.),rvb(180.,190.,196.),u.y):mix(rvb(174.,180.,187.),rvb(111.,118.,126.),u.y)):JOUR>.5?(GLACIER>.5?rvb(91.,185.,214.):rvb(143.,125.,250.)):(GLACIER>.5?rvb(12.,74.,99.):rvb(42.,26.,114.));\n   vec3 morte=g?(JOUR>.5?rvb(163.,173.,179.):rvb(51.,55.,60.)):(JOUR>.5?rvb(60.,59.,72.):rvb(11.,10.,18.));\n   o=mix(o,mix(morte,vive,VIE),m);}\n  // la tranche de la coupe, sous la face, vers l'intérieur de la bande\n  if(OUV>0.){float t=min(w*.42,s*.042)*R2/s;vec2 q=u-(g?vec2(t,t):vec2(-t,-t));\n   float le=dot(q-a,ab)/dot(ab,ab),tr=(ab.x*(q.y-a.y)-ab.y*(q.x-a.x))/length(ab)*s*k,ep=2.*t*R2*s*k;if(!g)tr=-tr;\n   float m=clamp(.5-tr*.6,0.,1.)*clamp((tr+ep)*.6+(g?.5:.4),0.,1.)*clamp(min(le,1.-le)*s*k+.5,0.,1.),x=(q.x+q.y)*.5;\n   vec3 c0=GLACIER>.5?rvb(31.,156.,196.):rvb(109.,91.,255.),c1=GLACIER>.5?rvb(165.,230.,250.):rvb(185.,168.,255.),c2=GLACIER>.5?rvb(244.,252.,255.):rvb(244.,241.,255.),c3=GLACIER>.5?rvb(134.,220.,245.):rvb(168.,147.,255.);\n   vec3 co=x<.49?mix(c0,c1,clamp((x-.30)/.19,0.,1.)):x<.50?mix(c1,c2,(x-.49)*100.):x<.51?mix(c2,c3,(x-.50)*100.):mix(c3,c0,clamp((x-.51)/.19,0.,1.));\n   o=mix(o,co,m);}\n  if(u.x<0.||u.y<0.||u.x>1.||u.y>1.)continue;\n  if(g){vec4 t=LIT(gc,u,niv);vec3 co=t.rgb*mix(JOUR>.5?.80:.42,1.,VIE);o=mix(o,co,t.a);\n   float x=(u.x+u.y)*.5,a;vec3 lu;       // la lueur du trait sur le plâtre\n   if(GLACIER>.5){a=x<.42?mix(0.,.14,clamp((x-.36)/.06,0.,1.)):x<.486?mix(.14,.5,(x-.42)/.066):mix(.5,.86,clamp((x-.486)/.014,0.,1.));lu=x<.486?mix(rvb(40.,180.,225.),rvb(50.,190.,235.),clamp((x-.42)/.066,0.,1.)):mix(rvb(50.,190.,235.),rvb(170.,235.,255.),clamp((x-.486)/.014,0.,1.));}\n   else if(JOUR>.5){a=x<.42?mix(0.,.16,clamp((x-.36)/.06,0.,1.)):x<.495?mix(.16,.62,(x-.42)/.075):mix(.62,.95,clamp((x-.495)/.005,0.,1.));lu=x<.495?mix(rvb(122.,88.,255.),rvb(140.,100.,255.),clamp((x-.42)/.075,0.,1.)):mix(rvb(140.,100.,255.),rvb(190.,165.,255.),clamp((x-.495)/.005,0.,1.));}\n   else{a=x<.42?mix(0.,.13,clamp((x-.35)/.07,0.,1.)):x<.486?mix(.13,.5,(x-.42)/.066):mix(.5,.86,clamp((x-.486)/.014,0.,1.));lu=x<.486?mix(rvb(128.,92.,255.),rvb(140.,100.,255.),clamp((x-.42)/.066,0.,1.)):mix(rvb(140.,100.,255.),rvb(196.,172.,255.),clamp((x-.486)/.014,0.,1.));}\n   a*=(.12+.88*FEU)*VIE*max(t.a,joint);o=JOUR>.5?mix(o,o*lu,a):mix(o,lu,a);}\n  else{vec4 t=LIT(de,u,niv);o=mix(o,t.rgb,t.a);\n   t=LIT(dc,u,niv);t.a*=VIE*adouciPart(u);o=mix(o,t.rgb,t.a);o=mix(o,ecran(o,t.rgb),t.a*FEU*(JOUR>.5?.30:.42));}}\n // le trait dans la coupe, bloc fermé\n if(OUV<=0.&&VIE>0.){float an=.7899532;vec2 q=p+vec2(.5,.5)*s-floor(vec2(.0365,.9677)*s+.5);q=vec2(q.x*cos(an)-q.y*sin(an),q.x*sin(an)+q.y*cos(an));float l=1.3096*s;\n  vec3 g1=GLACIER>.5?rvb(92.,200.,232.):rvb(154.,140.,255.),g2=GLACIER>.5?rvb(31.,156.,196.):rvb(109.,91.,255.),co=GLACIER>.5?rvb(241.,251.,255.):rvb(244.,241.,255.);\n  vec2 e=calee(-.0021*s,max(1.4*d,.0042*s)),E=calee(-.0047*s,max(2.*d,.0095*s));float h=e.y,H=E.y,lp=l*PART;vec2 a=q-vec2(0.,e.x),b=q-vec2(0.,E.x);\n  if(lp>0.){o=mix(o,g1,lueur(a,lp,h,.006*s)*.92*VIE);o=mix(o,co,barre(a,lp,h)*.92*VIE);}\n  float lf=l*FEU;if(lf>0.){o=mix(o,g2,lueur(b,lf,H,.06*s)*VIE);o=mix(o,g1,lueur(b,lf,H,.022*s)*VIE);o=mix(o,co,lueur(b,lf,H,.008*s)*VIE);o=mix(o,GLACIER>.5?rvb(246.,253.,255.):rvb(249.,247.,255.),barre(b,lf,H)*VIE);}}\n return o;}\n\n// La stèle : p depuis le coin haut gauche, w × h, moitiés de w × H.\nfloat arrondi(vec2 p,vec2 t,float rhg,float rhd,float rbd,float rbg){vec2 q=p-t*.5;float r=q.x<0.?(q.y<0.?rhg:rbg):(q.y<0.?rhd:rbd);vec2 a=abs(q)-t*.5+vec2(r,r);return length(max(a,vec2(0.,0.)))+min(max(a.x,a.y),0.)-r;}\nfloat creux(vec2 p,vec2 t,vec2 o,float flou){return 1.-bande(p.x,o.x,t.x+o.x,flou*.5)*bande(p.y,o.y,t.y+o.y,flou*.5);}\nvec3 teinteGris(vec3 c,float g){return mix(c,vec3(1.,1.,1.)*dot(c,vec3(.2126,.7152,.0722)),g);}\nvec3 steleImages(vec2 px){\n float d=DENSITE,h=S,w=.6*h,H=.8*h,n=pow(OUV,1.7)*R.x*.92,k=1.+OUV*1.7;vec2 p=px-C+vec2(w,h)*.5;\n // le fond : l'image de la partie, floue de 11 points\n float z=max(R.x+48.*d,(R.y+48.*d)*CADRE.z/CADRE.w)/CADRE.z;vec3 im4=flouFond(px,z,11.*d);\n vec3 allume=JOUR>.5?teinteGris(im4*1.02,.2):teinteGris(im4*.46,.1),eteint=JOUR>.5?teinteGris(im4,.8)*1.1:teinteGris(im4,.7)*.26;\n vec3 o=mix(ENCRE,mix(eteint,allume,VIE),FOND*(JOUR>.5?mix(.2,.34,VIE):.92));\n // le sol\n if(OUV<=0.){vec2 q=(p-vec2(w*.5,h*1.015))/vec2(w*.66,h*.075);float a=clamp(1.-length(q),0.,1.);\n  o=mix(o,mix(rvb(5.,7.,10.),JOUR>.5?rvb(30.,30.,50.):rvb(217.,73.,143.),VIE),a*mix(.5,JOUR>.5?.4:.34,VIE));}\n // l'image nette, entre les deux moitiés\n vec2 dg=diagonale(px-C);\n if(OUV>0.){float L=w*.71+pow(OUV,1.2)*R.x*1.3,m=OUV>=1.?1.:clamp(L-abs(dg.x)+.5,0.,1.)*clamp(n-abs(dg.y)+.5,0.,1.);o=mix(o,mix(cadree(px,1.),vec3(0.,0.,0.),dehors(px)),m);}\n if(OUV>=1.)return o;\n vec2 t=vec2(w,H);\n for(int i=0;i<2;i++){bool g=i==0;float m=g?-n:n,y0=g?0.:h-H;\n  vec2 q=p-vec2(m*R2,m*R2)-vec2(0.,y0);q=(q-t*.5)/k+t*.5;q+=(q-t*.5)*dot((q-t*.5)/h,PTR*vec2(.10,.08));\n  float a=g?arrondi(q,t,.075*h,.02*h,0.,0.):arrondi(q,t,0.,0.,.075*h,.02*h);\n  a=clamp(.5-a*k,0.,1.)*clamp(.5-(g?q.x+q.y-H:w-q.x-q.y)*R2*k,0.,1.);if(a<=0.)continue;\n  float I=g?1.07*H:1.05*H,niv=max(0.,log2(TEXTURE/(I*k)));vec2 u=g?(q+vec2(.02*w,.02*H))/I:(q-t-vec2(.015*w,.015*H))/I+vec2(1.,1.);\n  vec3 co=ENCRE;float ca=0.;\n  if(g){vec4 x=LIT(gc,u,niv);co=x.rgb*mix(JOUR>.5?.80:.42,1.,VIE);ca=x.a;}\n  else{vec4 x=LIT(de,u,niv),y=LIT(dc,u,niv);co=mix(x.rgb,y.rgb,VIE);ca=mix(x.a,y.a,VIE);}\n  o=mix(o,co,ca*a);\n  float v=a*mix(.25,1.,VIE);   // les bords pris par la lumière\n  if(g){o=mix(o,rvb(20.,26.,34.),creux(q,t,vec2(-5.,0.)*d,9.*d)*.22*v);o=mix(o,vec3(1.,1.,1.),creux(q,t,vec2(2.,2.)*d,3.*d)*.5*v);}\n  else{o=mix(o,rvb(255.,190.,225.),creux(q,t,vec2(-2.,-2.)*d,5.*d)*.3*v);o=mix(o,vec3(1.,1.,1.),creux(q,t,vec2(2.,0.)*d,3.*d)*.34*v);}}\n // le trait\n float vt=OUV>0.?clamp(1.-OUV*6.,0.,1.):1.,l=1.4142*w;float bord=w*.5-l*.5,pas=floor(bord+.5)-bord;vec2 q=dg-diagonale(vec2(pas,0.))+vec2(l*.5,0.);   // calé comme la page\n if(vt>0.){vec3 g1=rvb(255.,241.,248.),g2=rvb(255.,143.,194.),g3=rvb(217.,73.,143.),y=o;\n  y=mix(y,g2,lueur(q,l,d,5.*d)*VIE);y=mix(y,mix(rvb(5.,7.,10.),g1,VIE),barre(q,l,d));\n  float lf=l*FEU;if(lf>0.){y=mix(y,g3,lueur(q,lf,2.*d,34.*d));y=mix(y,g2,lueur(q,lf,2.*d,14.*d));y=mix(y,g1,lueur(q,lf,2.*d,5.*d));y=mix(y,rvb(255.,250.,253.),barre(q,lf,2.*d));}\n  o=mix(o,y,vt);}\n return o;}\nvec3 peint(vec2 px){\n if(OUV>=1.)return mix(image(px,1.,0.),vec3(0.,0.,0.),dehors(px));\n vec3 o=attente(px,STELE>.5?steleImages(px):blocImages(px));\n float gr=fract(sin(dot(px,vec2(12.9898,78.233)))*43758.5453)-.5;return o+gr/255.;}\nvoid main(){o_=vec4(peint(q*R),1.);}\n" };

// ── Calcul ──────────────────────────────────────────────────────────────────

const DRAWN = 0.965, DENSITY_MAX = 1.5, WIDTH_MAX = 1920, FOLLOW = 0.12, STEP_MAX = 100, SLOW = 16, SLOW_RUN = 3, WARM_UP = 5, TIRED_MAX = 3;
/** Côté des vignettes, en points : jusque-là, toujours l'image fixe. */
export const THUMBNAIL = 96;
const LINEAR = [0, 0, 1, 1], EASE_OUT = [0, 0, 0.58, 1], { beam: BEAM, open: SPLIT, close: JOIN, beamOff: OUT } = V.block.curves, SYM = V.close.curve;
const clamp = (v, a, b) => Math.max(a, Math.min(b, v)), mix = (a, b, p) => a + (b - a) * p;
const smooth = (a, b, x) => { const t = clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };

class Value {
  constructor(v) { this.set(v); }
  set(v) { Object.assign(this, { now: v, from: v, to: v, clock: 0, duration: 0, curve: LINEAR }); }
  go(to, duration, c, delay = 0) {
    if ((duration <= 0 && delay <= 0) || this.now === to) this.set(to);
    else Object.assign(this, { from: this.now, to, clock: -delay, duration, curve: c });
  }
  get moving() { return this.now !== this.to; }
  tick(dt) {
    if (!this.moving) return;
    this.clock += dt;
    if (this.clock >= this.duration) this.set(this.to);
    else if (this.clock > 0) this.now = mix(this.from, this.to, curve(this.curve, this.clock / this.duration));
  }
}

/** Une image de proportions `ratio` au centre de `area` : elle la remplit (`fill`), ou y tient entière. */
function fitted(ratio, area, fill) {
  const wider = area.width / area.height > ratio, width = wider === fill ? area.width : area.height * ratio, height = wider === fill ? area.width / ratio : area.height;
  return { x: area.x + (area.width - width) / 2, y: area.y + (area.height - height) / 2, width, height };
}

/** L'opacité de l'accueil et sa descente restante, en points, à `ms` de la première image de l'app. */
export function homeAt(first, ms) {
  const [a, b] = STARTUP[first ? "first" : "normal"].home, p = curve(OUT, (ms - a) / (b - a));
  return { opacity: p, shift: STARTUP.normal.homeShift * (1 - p) };
}

/** Un écran en plus (docs/ecran-en-plus.md) : le bloc à cheval sur le bord par où l'image entre, et le temps d'y aller. */
export const EDGE_MOVE = V.block.beam;
export function edgePlace(edge, width, height) {
  return { x: edge === "left" ? 0 : width, y: height / 2, side: Math.min(width * 0.52, height * 0.62) };
}

/** L'état du bloc. Longueurs en points, temps en millisecondes. Un appel reprend toujours les valeurs du moment. */
export class Block {
  /** @param place { x, y, side } : centre et côté du bloc (hauteur, pour une stèle). */
  constructor({ shape = "block", tint = "spectre", dark = true, place }) {
    Object.assign(this, { shape, tint, dark, reduced: false, fixed: false, veil: 1, pictures: false, still: false, thumbnail: place.side <= THUMBNAIL, tired: false, tiredRuns: 0, slow: 0, warm: WARM_UP, dropping: false, told: false, width: 0, height: 0, scale: 1, density: 1,
      color: [...DIVE[tint]], leanNow: [0, 0], leanTo: [0, 0], size: null, stage: null, video: false, phase: "rest", landing: null, beamOffAt: null, connecting: false, retried: false, asked: null, launch: false, drawn: false, capture: false, last: null, stalled: false, veiled: false });
    const v = this.v = {};
    for (const [k, x] of Object.entries({ x: place.x, y: place.y, side: place.side, beam: 0, opening: 0, alive: 1, part: 1, behind: 1, fade: 0, cover: 1, glow: 0 })) v[k] = new Value(x);
  }
  get place() { return { x: this.v.x.now, y: this.v.y.now, side: this.v.side.now }; }

  // Décor
  setSurface(width, height, scale) { Object.assign(this, { width, height, scale, density: Math.min(scale, DENSITY_MAX, WIDTH_MAX / Math.max(width, 1)) }); }
  setReduced(on) { this.reduced = on; if (on) { this.leanNow = [0, 0]; this.leanTo = [0, 0]; } }
  setDark(dark) { if (dark !== this.dark) { this.dark = dark; this.#dissolve(V.block.crossfade, EASE_OUT); } }
  setLook(shape, tint) {
    if (shape === this.shape && tint === this.tint) return;
    if (shape !== this.shape || this.program === "pictures") { this.color = [...DIVE[tint]]; this.#dissolve(V.block.crossfade, EASE_OUT); }
    this.shape = shape; this.tint = tint;
  }
  setVeil(v) { this.veil = v; }
  /** Installateurs, test du profil Auto : le bloc reste à sa place en s'entrouvrant, en images ; la dernière image n'est qu'entre ses moitiés. */
  setFixed(on) { this.fixed = on; }
  setPictures(on) { if (on !== this.pictures) { this.#dissolve(V.block.crossfade, EASE_OUT); this.pictures = on; } }
  /** Rien ne peut être dessiné : les gestes deviennent des fondus, les phases avancent quand même. */
  setStill(on) { this.still = on; }
  /** De 0, fermé, à 1, entièrement ouvert. */
  get opening() { return this.v.opening.now; }
  get #calm() { return this.reduced || this.still || this.thumbnail; }
  /** Créé en vignette, ou à zéro avant la mise en page : vivant dès qu'on lui donne une vraie taille, et pour de bon. */
  #grow(side) { if (side > THUMBNAIL) this.thumbnail = false; }
  /** Où la session montre la vidéo, qui y tient entière : l'image de la plongée finit exactement là. */
  setStage(area) { this.stage = area ?? null; }
  /** Taille en pixels de l'image de l'ordinateur, [largeur, hauteur], ou null. */
  setPicture(size) {
    if (!["inside", "handing", "gone"].includes(this.phase) && (size || this.size)) this.#dissolve(V.block.crossfade, EASE_OUT);
    this.size = size ?? null;
  }

  // Au repos
  setPlace(p) { this.#grow(p.side); for (const k of ["x", "y", "side"]) this.v[k].set(p[k]); }
  moveTo(p, ms) { this.#grow(p.side); for (const k of ["x", "y", "side"]) this.v[k].go(p[k], this.#calm ? 0 : ms, OUT); }
  setAlive(on) { this.setLife(on ? 1 : 0, V.block.wake); }
  /** À demi éteint (pages d'attente et d'échec) : de 0, éteint, à 1, en ligne, en `ms`, par la courbe de setAlive. */
  setLife(life, ms) { const a = this.v.alive, to = clamp(life, 0, 1); if (!this.drawn) a.set(to); else if (a.to !== to) a.go(to, this.#calm ? 0 : ms, OUT); }
  /** Fixe (`setFixed`) : il s'entrouvre sur la dernière image sans quitter sa place, ou se referme (0). La plongée, elle, s'appelle `open`. */
  ajar(share, ms) { this.v.opening.go(clamp(share, 0, 1), this.#calm ? 0 : ms, OUT); }
  setPart(part, ms) { this.v.part.go(clamp(part, 0, 1), this.#calm ? 0 : ms, OUT); }
  /** Le pointeur sur la surface, ou null s'il en est sorti. Jamais au toucher. */
  pointer(x, y) {
    const c = (v) => clamp(v * 1.5, -1, 1), on = x != null && this.width > 0 && this.height > 0;
    return this.lean(on ? c((x - this.v.x.now) / this.width) : 0, on ? 0.7 * c((y - this.v.y.now) / this.height) : 0);
  }
  /** Faux : rien ne change, inutile de redessiner. */
  lean(x, y, now = false) { if (this.#calm || this.v.opening.now > 0 || (!now && this.leanTo[0] === x && this.leanTo[1] === y)) return false; this.leanTo = [x, y]; if (now) this.leanNow = [x, y]; return true; }

  // La plongée
  /**
   * L'étape `n` sur `of` d'une connexion est en cours, à partir de 1 : le trait s'allume d'une part par étape franchie, et une
   * lueur lente parcourt la coupe, à la même heure que les marques. Jusqu'à open(), qui finit le trait en 120 ms, ou close().
   */
  step(n, of) {
    if (this.phase === "closing") this.asked = [n, of];
    else if (this.phase === "rest" || this.phase === "dimming") {
      this.#retry(); this.phase = "rest";
      this.v.beam.go(Math.min(1, (Math.max(1, n) - 1) / Math.max(1, of)), this.#calm ? 0 : this.connecting ? V.steps.beam : V.steps.firstBeam, OUT); this.connecting = true;
    }
  }
  /** Le trait avance jusqu'à une part de la coupe, à vitesse égale, sans lueur. */
  beam(share, ms) { if (this.phase === "rest" || this.phase === "dimming") { this.#retry(); this.connecting = false; this.phase = "rest"; this.v.beam.go(clamp(share, 0, 1), this.#calm ? 0 : ms, LINEAR); } }
  open() {
    if (!["rest", "closing", "dimming"].includes(this.phase)) return;
    const { beam, opening } = this.v, left = 1 - beam.now;
    this.#retry(); this.leanTo = [0, 0]; this.phase = "lighting";
    // Au bout des étapes, l'image est là : ce qui reste du trait n'attend pas.
    beam.go(1, this.#calm ? V.block.reducedBeam * left : this.connecting || this.asked ? V.steps.end : this.#time("beam") * left, BEAM); this.connecting = false; this.asked = null;
    opening.set(opening.now); this.#advance();
  }
  /** Une connexion commence : le démarrage ne lui éteint plus son trait, et le bloc vivant a une nouvelle chance. */
  #retry() { this.beamOffAt = null; const again = this.retried; this.retried = true; if (!again && this.tired && this.tiredRuns < TIRED_MAX) { this.#dissolve(V.block.crossfade, EASE_OUT); this.tired = false; } }
  /** La vidéo est à l'écran, sous la surface : avant, pendant ou après l'ouverture, retenu jusqu'à close(). */
  videoReady() { this.video = true; this.#advance(); }
  close(to) {
    const v = this.v; this.beamOffAt = null; this.video = false; this.connecting = false; this.retried = false; this.asked = null;
    if (["rest", "closing", "dimming"].includes(this.phase) && v.beam.now === 0 && v.opening.now === 0) { this.phase = "rest"; v.beam.set(0); if (to) this.moveTo(to, V.block.beamOff); return; }
    const back = this.phase === "gone";
    if (this.phase === "handing") v.cover.go(1, V.reduced.close, LINEAR); else v.cover.set(1);
    this.veiled = false; v.behind.set(1); this.landing = to ?? null; v.beam.set(v.beam.now); this.phase = "closing";
    // Rien n'est dessiné pendant la session : la dernière image d'abord, puis son fondu vers le bloc.
    if (this.#calm && back) { v.opening.set(1); this.dropping = true; }
    else if (this.#calm) { if (v.opening.now > 0) this.#dissolve(V.block.reducedClose, JOIN); v.opening.set(0); }
    else v.opening.go(0, this.shape === "stele" ? STELE.motion.close : V.block.close * Math.max(v.opening.now, V.block.closeMinShare), JOIN);
    this.#advance();
  }
  /** Fige le trait et l'ouverture : essais, vitrine des captures. */
  pose(beam, opening) { this.v.beam.set(beam); this.v.opening.set(opening); this.v.cover.set(1); this.phase = opening >= 1 ? "inside" : "rest"; }
  /** Le démarrage : "normal", "first" ou "title". La première image est celle du système, à `from`. */
  startup(kind, from, to) {
    const v = this.v, S = STARTUP[kind];
    this.#grow(to.side); this.setPlace(from); v.alive.set(0); v.beam.set(0); this.veiled = kind === "title"; v.fade.set(0); this.capture = false;
    if (this.#calm) { this.setPlace(to); v.alive.set(kind === "first" ? 0 : 1); v.behind.set(1); return; }
    this.launch = true; v.behind.set(kind === "normal" ? 0 : 1);
    const step = (k, [a, b], x, c = OUT) => v[k].go(x, b - a, c, a), slide = () => { for (const k of ["x", "y", "side"]) step(k, S.move, to[k]); };
    if (kind === "first") slide();
    else if (kind === "title") step("alive", S.wake, 1);
    else { slide(); step("alive", S.wake, 1); step("beam", S.beam, 1, BEAM); step("behind", S.picture, 1); this.beamOffAt = S.home[1]; }
  }

  #time(k) { return this.shape === "stele" ? STELE.motion[k] : V.block[k]; }
  #hand() { this.v.cover.go(0, this.#calm ? V.block.reducedOpen : V.block.crossfade, EASE_OUT); return "handing"; }
  #advance() {
    const v = this.v;
    for (;;) {
      let next;
      if (this.phase === "lighting" && !v.beam.moving) next = "waiting";
      else if (this.phase === "waiting" && this.size) {
        if (this.#calm) { this.#dissolve(V.block.reducedOpen, SYM); v.opening.set(1); } else v.opening.go(1, this.#time("open") * (1 - v.opening.now), SPLIT);
        next = "opening";
      } else if ((this.phase === "waiting" || (this.phase === "inside" && this.told)) && this.video) next = this.#hand();
      else if (this.phase === "opening" && !v.opening.moving && !v.fade.moving) next = "inside";
      else if (this.phase === "handing" && !v.cover.moving) next = "gone";
      else if (this.phase === "closing" && !this.dropping && !v.opening.moving && !v.fade.moving) {
        const ms = this.#calm ? 0 : this.#time("beamOff");
        v.beam.go(0, ms, this.shape === "stele" ? SYM : OUT);
        if (this.landing) { this.moveTo(this.landing, ms); this.landing = null; }
        next = "dimming";
      } else if (this.phase === "dimming" && !v.beam.moving) next = "rest";
      else return;
      if (next === "inside") this.told = false;
      this.phase = next;
      if (next === "dimming" && this.asked) { const a = this.asked; this.asked = null; this.step(...a); }
    }
  }
  #dissolve(ms, c) { if (!this.drawn || (this.#calm && ms === V.block.crossfade)) return; this.capture = true; this.v.fade.set(1); this.v.fade.go(0, ms, c); }

  // Rendu
  get program() { return this.still || this.thumbnail ? "still" : this.pictures || this.tired || this.fixed || this.launch || this.shape === "stele" ? "pictures" : "live"; }
  /** La durée d'un rendu sur la carte, jamais l'écart entre deux images. Trois de suite au-dessus de 16 ms : le bloc passe aux images jusqu'à la prochaine connexion ; vrai quand il vient de le faire. */
  rendered(ms) {
    if (this.warm > 0) { this.warm--; return false; }
    this.slow = ms > SLOW ? this.slow + 1 : 0;
    if (this.slow < SLOW_RUN || this.program !== "live") return false;
    this.#dissolve(V.block.crossfade, EASE_OUT); this.tired = true; this.tiredRuns++; return true;
  }
  /** Les programmes qui serviront sous peu : leurs textures se lisent d'avance. */
  get wanted() {
    const l = this.program === "still" ? [] : [this.program];
    if (this.shape === "block" && l.length && !this.pictures && !this.fixed && (!this.tired || this.tiredRuns < TIRED_MAX)) l.push("live");
    if (this.launch || this.slow > 0) l.push("pictures");
    return [...new Set(l)];
  }
  /** Avance jusqu'à `now` ; rend l'image à dessiner. */
  tick(now) {
    // Un figement isolé ne fait pas sauter le geste ; deux de suite, c'est un appareil lent, et le geste suit l'heure.
    const v = this.v, gap = this.last === null ? 0 : Math.max(0, now - this.last), dt = this.stalled ? gap : Math.min(gap, STEP_MAX); this.stalled = gap > STEP_MAX;
    if (this.last === null) { this.warm = WARM_UP; this.slow = 0; }
    if (this.dropping && dt > 0) { this.dropping = false; this.#dissolve(V.block.reducedClose, JOIN); v.opening.set(0); }
    if (this.launch && dt > 0) { this.launch = false; if (this.program === "live") this.#dissolve(STARTUP.normal.wake[1] - STARTUP.normal.wake[0], OUT); }
    // La lueur vient et s'en va avec la connexion ; jamais en mouvement réduit.
    const glow = +(this.connecting && !this.#calm); if (this.#calm) v.glow.set(0); else if (v.glow.to !== glow) v.glow.go(glow, V.steps.end, LINEAR);
    for (const k in v) if (k !== "fade" || !this.capture) v[k].tick(dt);
    if (this.beamOffAt !== null) {
      const left = this.beamOffAt - dt;
      this.beamOffAt = left > 0 && this.phase === "rest" ? left : null;
      if (left <= 0 && this.phase === "rest") v.beam.go(0, V.block.beamOff, OUT);
    }
    const share = 1 - (1 - FOLLOW) ** (dt * 0.06), follow = (a, to, near) => {
      let left = 0;
      a.forEach((x, i) => { a[i] = x + (to[i] - x) * share; left += Math.abs(to[i] - a[i]); });
      if (left <= near) to.forEach((x, i) => { a[i] = x; });
      return left > near;
    };
    const leaning = follow(this.leanNow, this.leanTo, 0.002), tinting = follow(this.color, DIVE[this.tint], 0.004);
    this.#advance();
    const moving = leaning || tinting || this.launch || this.capture || this.dropping || (this.phase === "inside" && this.video) || this.beamOffAt !== null || v.glow.to > 0 || Object.values(v).some((x) => x.moving), capture = this.capture;
    this.told = true;   // « dedans » est annoncé au moins une image, même si la vidéo est déjà là
    this.last = moving ? now : null; this.drawn = true; this.capture = false;
    return this.#frame(now, capture, moving, this.launch ? this.scale : this.density);
  }
  #frame(now, capture, moving, d) {
    const v = this.v, w = Math.max(1, Math.round(this.width * d)), h = Math.max(1, Math.round(this.height * d)), sx = w / Math.max(this.width, 1), sy = h / Math.max(this.height, 1);
    const stele = this.shape === "stele", side = v.side.now * (stele ? 1 : DRAWN) * sy, o = v.opening.now, [iw, ih] = this.size ?? [16, 9];
    let at = fitted(iw / ih, { x: 0, y: 0, width: w, height: h }, true), bands = 0;
    if (this.stage) {
      const s = this.stage, a = at, b = fitted(iw / ih, { x: s.x * sx, y: s.y * sy, width: s.width * sx, height: s.height * sy }, false);
      bands = smooth(0.15, 1, o); at = Object.fromEntries(Object.keys(a).map((k) => [k, mix(a[k], b[k], bands)]));
    }
    const n = [w, h, v.x.now * sx, v.y.now * sy, side, v.beam.now, o, v.alive.now, this.size && !this.veiled && !this.fixed ? v.behind.now : 0, this.veil, +!this.dark, Math.hypot(w, h) / Math.max(side, 1) * 1.25,
      this.leanNow[0] * (1 - o), this.leanNow[1] * (1 - o), v.part.now, +this.fixed, ...this.color, +stele, ...GROUND[this.dark ? "dark" : "light"], sy, at.x, at.y, at.width, at.height, iw, bands, 0, +(this.tint === "glacier"), light(now), v.glow.now, 0, 0];
    return { n: new Float32Array(n), width: w, height: h, fade: v.fade.now, cover: v.cover.now, program: this.program, phase: this.phase, capture, moving };
  }
}

// ── Dessin ──────────────────────────────────────────────────────────────────

const VERTEX = "#version 300 es\nin vec2 p;out vec2 q;void main(){q=vec2(p.x*.5+.5,.5-p.y*.5);gl_Position=vec4(p,0.,1.);}";
const VEIL = "#version 300 es\nprecision highp float;in vec2 q;out vec4 o;uniform sampler2D im;uniform float a;void main(){o=vec4(texture(im,vec2(q.x,1.-q.y)).rgb,a);}";
/** Unité de chaque texture. */
const UNITS = { im: 0, cx: 1, cy: 2, gc: 3, dc: 4, lu: 5, fa: 6, de: 7, so: 8 };
const LIVE = { cx: "textures/carte-x", cy: "textures/carte-y", gc: "textures/g-cle", dc: "textures/d-cle", lu: "textures/lumiere", fa: "textures/facettes" };
/** Les fichiers que lit un programme pour un bloc, par leur nom dans `produits`, sans extension. */
export function textureNames(program, { shape, tint, dark }) {
  if (program === "live") return LIVE;
  const t = dark ? "nuit" : "jour";
  return { gc: `images/g-${t}`, dc: shape === "stele" ? `stele/d-rubis-${t}` : `images/d-${tint}-${t}`, de: `images/d-eteint-${t}`, so: `images/sol-${shape === "stele" ? "spectre" : tint}` };
}
/** L'image fixe d'une vignette : listes, cartes, jusqu'à 96 points. Les listes n'emploient qu'elle. */
export function thumbnail(url, { shape = "block", tint = "spectre", dark = true, alive = true } = {}) {
  const i = new Image(), t = dark ? "nuit" : "jour"; i.alt = ""; i.draggable = false;
  i.src = url(shape === "stele" ? `stele/petite-${alive ? "allumee" : "eteinte"}-${t}` : `images/p-${alive ? tint : "eteint"}-${t}`); return i;
}

/** Le moteur WebGL 2 : un contexte, ses programmes et ses textures, pour tous les blocs de la page. Il ne sait rien des gestes. */
export class BlockEngine {
  constructor() {
    const c = this.canvas = document.createElement("canvas"), g = this.g = c.getContext("webgl2", { alpha: false, antialias: false, depth: false, powerPreference: "high-performance" });
    if (!g) throw new Error("WebGL 2 absent");
    c.width = c.height = 1; this.views = new Set();
    c.addEventListener("webglcontextlost", (e) => { e.preventDefault(); for (const v of this.views) v.lost(); });
    c.addEventListener("webglcontextrestored", () => { try { this.#build(); for (const v of this.views) v.found(); } catch (e) { console.warn(e); } });
    this.#build();
  }
  #build() {
    const g = this.g, shader = (t, s) => { const x = g.createShader(t); g.shaderSource(x, s); g.compileShader(x); return x; }, vs = shader(g.VERTEX_SHADER, VERTEX);
    this.build = (src) => {
      const p = g.createProgram(), fs = shader(g.FRAGMENT_SHADER, src);
      g.attachShader(p, vs); g.attachShader(p, fs); g.bindAttribLocation(p, 0, "p"); g.linkProgram(p);
      if (!g.getProgramParameter(p, g.LINK_STATUS)) throw new Error(g.getShaderInfoLog(fs) || g.getProgramInfoLog(p) || "contexte perdu");
      g.useProgram(p);
      for (const [n, u] of Object.entries(UNITS)) { const l = g.getUniformLocation(p, n); if (l) g.uniform1i(l, u); }
      return { p, n: g.getUniformLocation(p, "N"), a: g.getUniformLocation(p, "a") };
    };
    this.programs = {}; this.textures = new Map(); this.loading = new Map(); this.veil = this.build(VEIL);
    g.bindBuffer(g.ARRAY_BUFFER, g.createBuffer()); g.bufferData(g.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), g.STATIC_DRAW);
    g.enableVertexAttribArray(0); g.vertexAttribPointer(0, 2, g.FLOAT, false, 0, 0);
    this.black = this.texture(new Uint8Array([0, 0, 0, 255]), true);
  }
  /** Une texture, avec ses niveaux sauf pour les cartes de déplacement, lues au texel près. */
  texture(source, mips) {
    const g = this.g, t = g.createTexture(); g.activeTexture(g.TEXTURE15); g.bindTexture(g.TEXTURE_2D, t);
    g.pixelStorei(g.UNPACK_COLORSPACE_CONVERSION_WEBGL, g.NONE); g.pixelStorei(g.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    if (source instanceof Uint8Array) g.texImage2D(g.TEXTURE_2D, 0, g.RGBA8, 1, 1, 0, g.RGBA, g.UNSIGNED_BYTE, source); else g.texImage2D(g.TEXTURE_2D, 0, g.RGBA8, g.RGBA, g.UNSIGNED_BYTE, source);
    for (const k of [g.TEXTURE_WRAP_S, g.TEXTURE_WRAP_T]) g.texParameteri(g.TEXTURE_2D, k, g.CLAMP_TO_EDGE);
    g.texParameteri(g.TEXTURE_2D, g.TEXTURE_MIN_FILTER, mips ? g.LINEAR_MIPMAP_LINEAR : g.NEAREST); g.texParameteri(g.TEXTURE_2D, g.TEXTURE_MAG_FILTER, mips ? g.LINEAR : g.NEAREST);
    if (mips) g.generateMipmap(g.TEXTURE_2D);
    return { t, width: source.naturalWidth || source.videoWidth || source.width || 1 };
  }
  drop(t) { if (t && t !== this.black) this.g.deleteTexture(t.t); }
  /** Une image des produits, déjà lue. */
  add(name, image) { this.drop(this.textures.get(name)); this.textures.set(name, this.texture(image, !/carte-[xy]$/.test(name))); }
  has(names) { return Object.values(names).every((n) => this.textures.has(n)); }
  /** Lit ce qui manque, une seule fois pour tous les blocs. */
  load(names, url) {
    return Promise.all(Object.values(names).filter((n) => !this.textures.has(n)).map((n) => {
      const g = this.g, l = this.loading; if (!l.has(n)) l.set(n, load(url(n)).then((i) => { if (l === this.loading && g === this.g) this.add(n, i); }).finally(() => l.delete(n))); return l.get(n);
    }));
  }
  /** Mémoire comptée : rend les textures du bloc, relues au besoin. */
  trim() { for (const t of this.textures.values()) this.drop(t); this.textures.clear(); }
  destroy() { this.g.getExtension("WEBGL_lose_context")?.loseContext(); }
}

/** Ce qu'un bloc a à lui dans le moteur : l'image de l'ordinateur et l'instantané. */
export class BlockScreen {
  constructor(engine) { this.engine = engine; this.image = this.snap = this.before = null; }
  /** L'image de l'ordinateur, ou null. */
  setImage(source) { const E = this.engine, old = this.image; this.image = source ? E.texture(source, true) : null; E.drop(old); }
  #paint(f, names, target) {
    const E = this.engine, g = E.g, P = E.programs[f.program] ??= E.build(PROGRAMS[f.program]);
    g.bindFramebuffer(g.FRAMEBUFFER, target); g.viewport(0, 0, f.width, f.height); g.disable(g.BLEND); g.useProgram(P.p);
    for (const [k, u] of Object.entries(UNITS)) { g.activeTexture(g.TEXTURE0 + u); g.bindTexture(g.TEXTURE_2D, (k === "im" ? this.image ?? E.black : E.textures.get(names[k]) ?? E.black).t); }
    f.n[30] = E.textures.get(names.gc)?.width ?? 1; g.uniform4fv(P.n, f.n); g.drawArrays(g.TRIANGLES, 0, 3);
    if (f.fade > 0 && this.snap) {
      g.useProgram(E.veil.p); g.uniform1f(E.veil.a, f.fade); g.activeTexture(g.TEXTURE0); g.bindTexture(g.TEXTURE_2D, this.snap.t);
      g.enable(g.BLEND); g.blendFunc(g.SRC_ALPHA, g.ONE_MINUS_SRC_ALPHA); g.drawArrays(g.TRIANGLES, 0, 3); g.disable(g.BLEND);
    }
  }
  /** Garde l'image précédente, telle qu'elle était. À appeler avant de changer celle de l'ordinateur. */
  capture() {
    if (!this.before) return;
    const E = this.engine, g = E.g, [f, names] = this.before, t = g.createTexture(), b = g.createFramebuffer(); g.activeTexture(g.TEXTURE15); g.bindTexture(g.TEXTURE_2D, t); g.texStorage2D(g.TEXTURE_2D, 1, g.RGBA8, f.width, f.height);
    for (const k of [g.TEXTURE_WRAP_S, g.TEXTURE_WRAP_T]) g.texParameteri(g.TEXTURE_2D, k, g.CLAMP_TO_EDGE);
    g.texParameteri(g.TEXTURE_2D, g.TEXTURE_MIN_FILTER, g.LINEAR);
    g.bindFramebuffer(g.FRAMEBUFFER, b); g.framebufferTexture2D(g.FRAMEBUFFER, g.COLOR_ATTACHMENT0, g.TEXTURE_2D, t, 0);
    this.#paint(f, names, b); g.bindFramebuffer(g.FRAMEBUFFER, null); g.deleteFramebuffer(b); E.drop(this.snap); this.snap = { t };
  }
  /** Dessine dans le coin bas gauche du canvas du moteur, puis dans `to` (contexte 2D). `judged(ms)` : ce que la carte y a mis, au moins. */
  draw(f, names, to, judged) {
    const E = this.engine, g = E.g, c = E.canvas;
    if (c.width < f.width || c.height < f.height) { c.width = Math.max(c.width, f.width); c.height = Math.max(c.height, f.height); }
    const from = performance.now(); this.#paint(f, names, null);
    if (judged) {
      // Une barrière, relue plus tard : seul compte ce que la carte n'a pas fini. Une page figée entre deux lectures n'y change rien.
      const s = g.fenceSync(g.SYNC_GPU_COMMANDS_COMPLETE, 0); g.flush(); let seen = from;
      const look = () => { if (g.isContextLost()) return; if (g.getSyncParameter(s, g.SYNC_STATUS) === g.SIGNALED) judged(seen - from); else if ((seen = performance.now()) - from > SLOW) judged(seen - from); else return void setTimeout(look, 1); g.deleteSync(s); };
      setTimeout(look, 0);
    }
    if (to) { if (to.canvas.width !== f.width || to.canvas.height !== f.height) { to.canvas.width = f.width; to.canvas.height = f.height; } to.drawImage(c, 0, c.height - f.height, f.width, f.height, 0, 0, f.width, f.height); }
    this.before = [f, names]; if (f.fade <= 0 && this.snap) { E.drop(this.snap); this.snap = null; }
  }
  /** La session couvre l'écran : rend l'image et l'instantané ; les textures du bloc restent, pour revenir sans attendre. */
  rest() { this.setImage(null); this.engine.drop(this.snap); this.snap = this.before = null; }
}

/** Charge une image sans la dessiner. */
async function load(src) { if (typeof src !== "string") return src; const i = new Image(); i.decoding = "async"; i.crossOrigin = "anonymous"; i.src = src; await i.decode(); return i; }
/** L'image de l'ordinateur ne dépasse pas 1920 pixels de large. */
async function limited(i) { const w = i.naturalWidth || i.videoWidth || i.width, h = i.naturalHeight || i.videoHeight || i.height; return w <= WIDTH_MAX ? [i, w, h] : [await createImageBitmap(i, { resizeWidth: WIDTH_MAX, resizeHeight: Math.round((h * WIDTH_MAX) / w), resizeQuality: "high" }), WIDTH_MAX, Math.round((h * WIDTH_MAX) / w)]; }

/** Le moteur de la page, tant qu'un bloc s'en sert. */
let shared = null;
/** Attentes au plus, en ms : les textures avant d'avancer sans dessiner, l'image de l'ordinateur avant les gestes qui la suivent. */
const PATIENCE = 1500, PICTURE_WAIT = 500;

/** Le bloc dans une page : il remplit `el`, dont il est le premier enfant, et se dessine seul. Décoratif : l'état est écrit à côté.
 *  Quoi qu'il arrive au dessin, les phases avancent et `onphase` est appelé : une connexion ne l'attend jamais. */
export class BlockView {
  /** @param o ceux de Block, plus `url(nom)` : l'adresse d'un fichier de produits (« textures/g-cle », « images/g-nuit », « stele/d-rubis-nuit »), `veil`, `fixed`, `pictures` (le bloc en images : lui seul se lit), `still` (jamais de WebGL). */
  constructor(el, o) {
    this.el = el; this.url = o.url; this.raw = new Block(o); this.raw.setVeil(o.veil ?? 1); this.raw.setFixed(!!o.fixed); this.raw.setPictures(!!o.pictures);
    this.off = new AbortController(); this.source = null; this.pending = undefined; this.visible = true; this.queue = null; this.born = performance.now(); this.phase = "rest"; this.failed = !!o.still;
    const c = this.canvas = document.createElement("canvas"), b = this.raw; c.setAttribute("aria-hidden", "true"); c.style.cssText = "position:absolute;inset:0;width:100%;height:100%;pointer-events:none"; this.to = c.getContext("2d", { alpha: false }); el.prepend(c);
    this.#engine();
    // Chaque appel redemande une image ; derrière une image de l'ordinateur en cours de lecture, il attend son tour.
    this.block = new Proxy(b, { get: (t, k) => { const f = Reflect.get(t, k, t); return typeof f !== "function" || k === "tick" ? (typeof f === "function" ? f.bind(t) : f) : (...a) => this.#call(k, a); }, set: (t, k, x) => { t[k] = x; this.draw(); return true; } });
    const calm = matchMedia("(prefers-reduced-motion: reduce)"), on = { signal: this.off.signal };
    b.setReduced(calm.matches); calm.addEventListener("change", () => this.block.setReduced(calm.matches), on);
    document.addEventListener("visibilitychange", () => this.draw(), on);
    this.resize = new ResizeObserver(() => this.measure()); this.resize.observe(el);
    this.seen = new IntersectionObserver((e) => { this.visible = e.at(-1).isIntersecting; this.draw(); }); this.seen.observe(el);
    this.#still(this.failed);
    this.measure(); this.ready = this.#assets().then(() => this.draw());
  }
  #call(k, a) { if (this.queue) { this.queue.push(() => this.#call(k, a)); return true; } const r = this.raw[k](...a); if (this.fixed && !this.failed && !this.rising && this.raw.program !== "still") this.#rise(); if (r !== false) this.draw(); return r; }
  /** La vignette a grandi : son moteur, ses textures, puis le dessin prend la place de l'image fixe, qui reste jusque-là. */
  #rise() { this.rising = true; this.#engine(); this.#assets().then(() => { if (this.dead || this.failed) return; this.pending = this.source; this.#still(false); }); }
  measure() { const w = this.el.clientWidth, h = this.el.clientHeight; if (w && h) { this.raw.setSurface(w, h, devicePixelRatio || 1); this.draw(); } }

  /** Le moteur de la page, au premier bloc qui n'est pas une vignette. */
  #engine() {
    if (this.failed || this.screen || this.raw.program === "still") return;
    try { shared ??= new BlockEngine(); shared.views.add(this); this.screen = new BlockScreen(shared); } catch (e) { console.warn(e); this.failed = true; this.raw.setStill(true); }
  }
  // Le niveau fixe prend la place du dessin, et la lui rend si le contexte revient ou si la vignette grandit.
  #still(on) {
    this.failed = on; this.raw.setStill(on); const fixed = this.raw.program === "still"; this.canvas.style.display = fixed ? "none" : "";
    if (fixed) { this.fixed ??= new Still(this); this.fixed.picture(this.source); } else { this.fixed?.el.remove(); this.fixed = null; }
    this.draw();
  }
  lost() { this.#still(true); }
  found() { this.screen = new BlockScreen(shared); this.pending = this.source; this.#still(false); this.#assets(); }

  /** Lit d'avance les textures de ce qui servira sous peu. Un échec : le niveau fixe. */
  async #assets() {
    if (this.failed || !this.screen) return;
    try { await Promise.all(this.raw.wanted.map((p) => this.screen.engine.load(textureNames(p, this.raw), this.url))); } catch (e) { if (!this.dead && !this.failed) { console.warn("bloc : textures illisibles", e); this.#still(true); } }
  }

  /** La dernière image de l'ordinateur (adresse, <img>, ImageBitmap, <video>, ou null). Les appels faits ensuite prennent effet après elle. Promesse tenue quand elle est posée. */
  picture(src) {
    if (this.queue) return new Promise((ok) => this.queue.push(() => this.picture(src).then(ok)));
    const n = this.order = (this.order ?? 0) + 1;
    const lay = (i, w, h) => { if (n !== this.order || this.dead) return; this.source = this.pending = i; this.fixed?.picture(i); this.raw.setPicture(i ? [w, h] : null); this.draw(); };
    if (!src) { lay(null); return Promise.resolve(); }
    this.queue = [];
    let wait; const flush = () => { clearTimeout(wait); if (n !== this.order || !this.queue) return; const q = this.queue; this.queue = null; while (q.length) { q.shift()(); if (this.queue) { this.queue.push(...q); break; } } };
    wait = setTimeout(flush, PICTURE_WAIT);
    return load(src).then(limited).then((r) => lay(...r), (e) => console.warn("bloc : image de l'ordinateur illisible", e)).then(flush);
  }
  /** Le bloc suit le pointeur sur `el`. */
  follow(el = this.el) {
    this.followed?.abort(); this.followed = new AbortController(); this.block.pointer(null);
    const on = { signal: this.followed.signal, passive: true };
    el.addEventListener("pointermove", (e) => { if (e.pointerType === "touch") return; const r = this.el.getBoundingClientRect(), z = r.width / this.el.clientWidth || 1; this.block.pointer((e.clientX - r.left) / z, (e.clientY - r.top) / z); }, on);
    el.addEventListener("pointerleave", () => this.block.pointer(null), on); return this;
  }
  /** Demande une image ; sans effet si une est déjà demandée. Onglet caché : l'état avance sur une minuterie. */
  draw() {
    if (this.dead) return;
    if (document.hidden) { cancelAnimationFrame(this.frame); this.frame = undefined; this.timer ??= setTimeout(() => { this.timer = undefined; this.#paint(performance.now()); }, 50); }
    else this.frame ??= requestAnimationFrame((t) => { this.frame = undefined; this.#paint(t); });
  }
  #paint(t) {
    const b = this.raw, S = this.screen; if (this.dead) return;
    const fixed = !!this.fixed, need = fixed ? [] : [...new Set([b.program, ...b.wanted])], all = !fixed && need.every((p) => S.engine.has(textureNames(p, b)));
    // Les textures arrivent : la première image les attend un peu, une connexion jamais longtemps.
    // La minuterie peut sonner un rien trop tôt : elle se repose alors, sinon plus rien ne redemanderait d'image.
    if (!fixed && !all) { this.#assets().then(() => this.#again()); const left = PATIENCE - (performance.now() - this.born); if (!S.before && (left > 0 || b.phase === "rest")) { b.last = null; if (left > 0) this.late ??= setTimeout(() => { this.late = undefined; this.draw(); }, Math.ceil(left)); return; } }
    clearTimeout(this.late); this.late = undefined;   // plus rien à attendre : pas d'image de trop à son terme
    const f = b.tick(t);
    if (fixed) this.fixed.paint(f);
    else if (f.phase === "gone") { if (S.before) { S.rest(); this.pending = this.source; } this.canvas.style.display = "none"; }
    else if (S.engine.has(textureNames(f.program, b)) && b.width && this.visible && !document.hidden) {
      if (f.capture) S.capture();
      if (this.pending !== undefined) { S.setImage(this.pending); this.pending = undefined; }
      this.canvas.style.opacity = f.cover; this.canvas.style.display = "";
      S.draw(f, textureNames(f.program, b), this.to, f.moving && f.program === "live" ? (ms) => { if (b.rendered(ms)) this.#again(); } : null);
    }
    if (f.phase !== this.phase) { this.phase = f.phase; this.onphase?.(f.phase); }
    this.onframe?.(f);
    if (f.moving) this.#again();
  }
  /** Une image de plus. Hors de vue et sans geste en cours (une lueur qui passe) : rien à calculer ; le retour à la vue en redemande une. */
  #again() { if (this.raw.phase !== "rest" || (this.visible && !document.hidden)) this.draw(); }
  destroy() {
    this.dead = true; this.off.abort(); this.followed?.abort(); this.resize.disconnect(); this.seen.disconnect(); cancelAnimationFrame(this.frame); clearTimeout(this.timer); clearTimeout(this.late); this.fixed?.el.remove(); this.canvas.remove();
    if (this.screen) { this.screen.rest(); shared?.views.delete(this); if (shared && !shared.views.size) { shared.destroy(); shared = null; } }
  }
}

/** Le niveau fixe : le bloc fermé en images, puis un fondu vers la dernière image. */
class Still {
  constructor(view) {
    this.view = view; const e = this.el = document.createElement("div"); e.setAttribute("aria-hidden", "true"); e.style.cssText = "position:absolute;inset:0;overflow:hidden;pointer-events:none";
    e.innerHTML = '<img alt=""><div><img alt=""><img alt=""><img alt=""></div><img alt="">'; view.el.prepend(e); const [back, box, top] = e.children; Object.assign(this, { back, box, top });
    for (const i of [back, top]) { i.style.cssText = "position:absolute;inset:0;width:100%;height:100%;object-fit:cover"; i.hidden = true; } for (const i of box.children) i.style.cssText = "position:absolute;inset:0;width:100%;height:100%"; box.style.position = "absolute"; top.style.opacity = 0;
  }
  picture(s) { let src = s?.src ?? ""; if (s && !src) { const c = document.createElement("canvas"); c.width = s.videoWidth || s.width; c.height = s.videoHeight || s.height; c.getContext("2d").drawImage(s, 0, 0); src = c.toDataURL("image/jpeg", 0.9); } for (const i of [this.back, this.top]) { if (src) i.src = src; i.hidden = !src; } }
  paint(f) {
    const b = this.view.raw, p = textureNames("pictures", b), [g, off, d] = this.box.children, { x, y, side } = b.place, gone = f.phase === "gone", k = b.shape === "stele" ? 0.8 : 1;
    for (const [i, n] of [[g, p.gc], [off, p.de], [d, p.dc]]) if (i.dataset.n !== n) { i.dataset.n = n; i.src = this.view.url(n); }
    this.el.style.display = gone ? "none" : ""; this.el.style.background = b.dark ? "#05070A" : "#F2F5F6"; this.el.style.opacity = f.cover; this.back.style.opacity = 0.3 * b.veil;
    Object.assign(this.box.style, { left: `${x - (side * k) / 2}px`, top: `${y - (side * k) / 2}px`, width: `${side * k}px`, height: `${side * k}px` });
    g.style.filter = f.n[7] < 0.5 ? `brightness(${b.dark ? 0.42 : 0.8})` : ""; d.style.opacity = f.n[7];
    Object.assign(this.top.style, { objectFit: b.stage ? "contain" : "cover", background: b.stage ? "#000" : "", opacity: f.n[6] >= 1 ? 1 - f.fade : f.fade });
  }
}
