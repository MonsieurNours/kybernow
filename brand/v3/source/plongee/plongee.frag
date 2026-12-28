#version 300 es
precision highp float;in vec2 q;out vec4 o;
uniform vec2 R,C,ptr,ir;uniform float S,feu,ouv,vie,fond,voile,jour,t,fx,cale;uniform vec3 teinte,encre;
uniform sampler2D im,cx,cy,gc,dc,lu,fa;
const float R2=.70710678;
vec2 cadre(vec2 px){float a=R.x/R.y,b=ir.x/ir.y;vec2 u=px/R;if(a>b)u.y=(u.y-.5)*b/a+.5;else u.x=(u.x-.5)*a/b+.5;return u;}
vec3 img(vec2 px,float l){float z=1.+.10*(1.-fx);vec2 u=cadre((px-R*.5)/z+R*.5);u=abs(mod(u+1.,2.)-1.);return textureLod(im,1.-abs(1.-u),l).rgb;}
vec3 lisse(vec2 px,float l){float e=exp2(l)*R.x/ir.x*.75;return img(px,l)*.28+(img(px+vec2(e,e),l)+img(px+vec2(-e,e),l)+img(px+vec2(e,-e),l)+img(px-e,l))*.18;}
float cr(sampler2D s,vec2 u){vec2 v=texelFetch(s,ivec2(u*vec2(textureSize(s,0))),0).rg*255.;return((v.x*256.+v.y)/65535.*2.-1.)*2.;}
float bx(vec2 p,float b,float r){vec2 d=abs(p)-b+r;return length(max(d,0.))+min(max(d.x,d.y),0.)-r;}
// une moitié, dans le repère du bloc (0..1) ; f : flou des bords
vec4 moitie(vec2 u,bool g,float l){if(any(lessThan(u,vec2(0)))||any(greaterThan(u,vec2(1))))return vec4(0);return g?textureLod(gc,u,l):textureLod(dc,u,l);}
vec3 trait(float d,float w){return teinte*(exp(-abs(d)/(w*9.))*.55+exp(-abs(d)/(w*30.))*.20)+vec3(.96,.94,1.)*smoothstep(w*1.15,w*.35,abs(d));}
vec4 bloc(vec2 px,float flou,bool reflet){
 float f=pow(ouv,1.55),k=1.+f*cale,e=f*S*.62*(1.+cale*.62);vec2 c=mix(C,R*.5,smoothstep(0.,1.,ouv)*.85);
 vec4 res=vec4(0);
 for(int i=0;i<2;i++){bool g=i==0;vec2 dir=vec2(R2)*(g?-1.:1.);
  vec2 l=(px-c-dir*e)/(S*k)*.9;                                    // .9 : le bloc occupe 90 % de sa texture
  float pv=1.+dot(l,ptr*vec2(.10,.08));l*=pv;vec2 u=l+.5;
  vec4 b=moitie(u,g,flou);if(b.a<.004)continue;vec3 L=textureLod(lu,u,flou).rgb;vec3 col=b.rgb;
  float bord=smoothstep(.98,.42,L.b);                                // lumière du décor qui mord sur les bords
  vec3 amb=lisse(px,6.5),dec=lisse(px,4.5);
  if(g){float lum=dot(amb,vec3(.3,.6,.1));col*=mix(vec3((.55+.45*vie)*(1.+.12*jour)),amb*1.5+.22,.42*fond*(1.-jour*.7));col+=teinte*L.r*feu*.95;}
  else{vec2 dp=vec2(cr(cx,u),-cr(cy,u))*(1.-smoothstep(0.,.55,ouv));dp+=ptr*.03;float len=texture(cx,u).b*1.5;
   vec2 s=px+dp*S*1.90;float l2=mix(2.2,.6,ouv)+flou;
   vec3 r=vec3(img(px+dp*S*1.80,l2).r,img(s,l2).g,img(px+dp*S*2.02,l2).b);
   float fac=textureLod(fa,u,flou).r,al2=smoothstep(0.,.5,ouv),lr=dot(r,vec3(.3,.6,.1));   // fac : la gemme elle-même, du sombre à l'éclat
   vec3 gem=mix(teinte*teinte*.10,teinte*.92,smoothstep(.05,.75,fac))+vec3(.80,.78,1.)*smoothstep(.72,1.,fac)*.42;
   vec3 dedans=r*(.30+1.25*fac)*mix(vec3(1),teinte*1.55,.45)+teinte*lr*.16;
   vec3 vif=mix(gem*.62+dedans*.92,r*mix(vec3(1),teinte*1.5,.30)*1.08+teinte*.05,al2);
   vec3 spec=min(b.rgb,vec3(.42))*mix(.34,.22,al2);vif*=mix(.86,1.,al2);vif=mix(vif,vif*vif*(3.-2.*min(vif,vec3(1.))),.45*(1.-al2));float mx=max(vif.r,max(vif.g,vif.b)),mk=mx>.72?.72+.26*(1.-exp(-(mx-.72)/.42)):mx;vif*=mk/max(mx,1e-4);vif=mix(vif,vec3(mk),smoothstep(1.,2.4,mx)*.45);
   col=mix(vec3(.010,.010,.020)+gem*.10+r*.05,vif,vie)+spec*(.4+.6*vie)+mix(teinte,vec3(1),.25)*L.g*feu*.50;}
  col=mix(col,dec*(g?1.05:1.2)*mix(1.,1.15,vie)+teinte*.10*vie,bord*.55*fond*(1.-jour*.6));
  // couture : le bord de coupe s'illumine quand le trait passe
  float dc_=dot(l,dir)+0.;col+=trait(max(0.,dot(l,dir*-1.)*-1.+0.0)*S*k,1.)*0.;
  float a=b.a*smoothstep(1.,.86,ouv);res=vec4(mix(res.rgb,col,a),max(res.a,a));}
 return res;}
void main(){vec2 px=q*R;float f=pow(ouv,1.55);
 // fond : la dernière image, dans la pénombre, d'autant plus nette et claire qu'on entre
 float net=smoothstep(.15,1.,ouv);vec3 loin=lisse(px,mix(2.6,0.,net)),pres=img(px,0.);
 vec2 n=(px-C)/R.y;float vg=smoothstep(1.55,.10,length(n*vec2(.72,1.)));
 vec3 nuit=loin*mix(.50*voile*(.30+.70*vg),1.,net),clair=mix(vec3(.945,.957,.965),loin,.30*voile*(.3+.7*vg));clair=mix(clair,loin,net);
 vec3 c=mix(encre,mix(nuit,clair,jour),fond);
 // lumière que le bloc jette autour de lui
 vec2 cc=mix(C,R*.5,smoothstep(0.,1.,ouv)*.85);float db=max(0.,bx(px-cc,S*.5,S*.09))/S;
 float halo=exp(-db*5.5)*.22+exp(-db*1.7)*.13;vec2 dg=(px-cc)/S;float cote=.35+.65*smoothstep(-.5,.6,dg.x+dg.y);
 c+=mix(1.,-.12,jour)*teinte*halo*cote*(.35+.65*vie)*(.6+.7*feu)*(1.-net);
 // sol : ombre de contact et reflet flou
 float sol=C.y+S*.452;if(px.y>sol&&ouv<.5){float h=(px.y-sol)/S;vec4 r=bloc(vec2(px.x,2.*sol-px.y),4.2+h*9.,true);float v=exp(-h*6.5)*.42*(1.-ouv*2.);
  c=mix(c,mix(c*.45,c*.80,jour),r.a*exp(-h*16.)*(1.-ouv*2.));c+=r.rgb*r.a*v*(1.-jour*.55);}
 // l'ouverture : l'image nette et pleine, entre les deux coupes
 float dn=dot(px-cc,vec2(R2)),e=f*S*.62*(1.+cale*.62);
 if(ouv>0.){float m=smoothstep(e+2.+40.*f,e-2.-10.*f,abs(dn)),lg=abs(dot(px-cc,vec2(R2,-R2)))/S;float bout=smoothstep(.70+f*7.,.46+f*1.6,lg);c=mix(c,pres*(1.+.18*(1.-net)),m*bout);}
 vec4 b=bloc(px,0.,false);c=mix(c,b.rgb,b.a);
 // le trait
 float al=dot(px-cc,vec2(R2,-R2))/S,tete=mix(-.70,.70,feu),w=max(1.05,S*.0026),ep=smoothstep(.665,.60,abs(al));
 float vu=smoothstep(tete+.02,tete-.10,al)*step(.001,feu);
 float veille=.34*vie*(1.-feu);float part=smoothstep(1.,.35,ouv);
 vec3 T=trait(ouv>0.?abs(dn)-e:dn,w*(1.+2.*f));
 c+=T*ep*part*max(vu,veille)*(jour>.5?.85:1.);
 c+=(teinte+.5)*exp(-length(vec2(dn,(al-tete)*S))/(S*.045))*.9*step(.001,feu)*step(feu,.999);
 float gr=fract(sin(dot(px,vec2(12.9898,78.233)))*43758.5453)-.5;o=vec4(c+gr/255.*1.5,1);}
