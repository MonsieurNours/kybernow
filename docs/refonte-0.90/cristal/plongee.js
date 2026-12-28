/* La plongée : la dernière image de l'ordinateur vit derrière le bloc et dans le cristal, qui la réfracte vraiment
   (carte calculée rayon par rayon, blender/carte.py). À la connexion, le trait s'allume, les moitiés s'écartent,
   les facettes se réalignent, l'image devient nette et on entre dedans, sans coupure.
   new Plongee(element,{image,teinte,x,y,s}) ; .place({x,y,s}) .image(src) .teinte(t) .allumer() .ouvrir() .fermer() .set({...}) */
(()=>{
const V=`#version 300 es
in vec2 p;out vec2 q;void main(){q=p*.5+.5;q.y=1.-q.y;gl_Position=vec4(p,0,1);}`;
const F=`#version 300 es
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
 float gr=fract(sin(dot(px,vec2(12.9898,78.233)))*43758.5453)-.5;o=vec4(c+gr/255.*1.5,1);}`;
const COUL={spectre:[.50,.40,1.0],glacier:[.13,.60,.86]},charge=s=>new Promise((r,j)=>{const i=new Image();i.onload=()=>r(i);i.onerror=j;i.src=s});
const bez=(a,b,c,d)=>x=>{if(x<=0)return 0;if(x>=1)return 1;let t=x;for(let i=0;i<8;i++){const u=1-t,X=3*u*u*t*a+3*u*t*t*c+t*t*t-x,D=3*u*u*a+6*u*t*(c-a)+3*t*t*(1-c);if(Math.abs(X)<1e-5||!D)break;t-=X/D}return 3*(1-t)*(1-t)*t*b+3*(1-t)*t*t*d+t*t*t};
const TRAIT=bez(.3,0,.5,1),OUV=bez(.55,.02,.28,1),FERME=bez(.35,0,.2,1),DOUX=bez(.4,0,.2,1);
class Plongee{
 constructor(el,o={}){this.el=el;this.c=document.createElement('canvas');this.c.className='plongee';this.c.setAttribute('aria-hidden','true');el.prepend(this.c);
  this.v={x:.5,y:.45,s:.5,feu:0,ouv:0,vie:1,fond:1,voile:1,...o};this.co=[...COUL[o.teinte||'spectre']];this.but=this.co;this.pt=[0,0];this.pv=[0,0];this.base=o.base||'plongee/';this.jour=!!o.jour;this.j=0;
  const g=this.g=this.c.getContext('webgl2',{alpha:false,antialias:false,powerPreference:'high-performance'});if(!g){this.sans=true;this.pret=Promise.resolve(false);return}
  const sh=(t,s)=>{const x=g.createShader(t);g.shaderSource(x,s);g.compileShader(x);if(!g.getShaderParameter(x,g.COMPILE_STATUS))throw Error(g.getShaderInfoLog(x));return x},P=this.p=g.createProgram();
  g.attachShader(P,sh(g.VERTEX_SHADER,V));g.attachShader(P,sh(g.FRAGMENT_SHADER,F));g.linkProgram(P);g.useProgram(P);
  g.bindBuffer(g.ARRAY_BUFFER,g.createBuffer());g.bufferData(g.ARRAY_BUFFER,new Float32Array([-1,-1,3,-1,-1,3]),g.STATIC_DRAW);const l=g.getAttribLocation(P,'p');g.enableVertexAttribArray(l);g.vertexAttribPointer(l,2,g.FLOAT,false,0,0);
  this.u=n=>(this._u??={})[n]??=g.getUniformLocation(P,n);['im','cx','cy','gc','dc','lu','fa'].forEach((n,i)=>g.uniform1i(this.u(n),i));this.ir=[16,9];
  this.pret=Promise.all([o.image?this.image(o.image):0,...[['carte-x',1,0],['carte-y',2,0],['g-cle',3,1],['d-cle',4,1],['lumiere',5,1],['facettes',6,1]].map(async([n,i,m])=>this.tex(i,await charge(this.base+n+'.webp'),m))]).then(()=>{this.ok=true;this.taille();this.c.classList.add('la');return true});
  if(!o.muet)this.ecoute();
  this.ro=new ResizeObserver(()=>this.taille());this.ro.observe(el)}
 ecoute(){const el=this.el;el.addEventListener('pointermove',e=>{if(e.pointerType==='touch')return;const r=el.getBoundingClientRect();this.pt=[(e.clientX-r.left)/r.width*2-1,(e.clientY-r.top)/r.height*2-1];this.vit()});el.addEventListener('pointerleave',()=>{this.pt=[0,0];this.vit()})}
 tex(i,im,mip){const g=this.g;g.activeTexture(g.TEXTURE0+i);const t=g.createTexture();if(!i)this.t0=t;g.bindTexture(g.TEXTURE_2D,t);g.pixelStorei(g.UNPACK_COLORSPACE_CONVERSION_WEBGL,g.NONE);g.pixelStorei(g.UNPACK_PREMULTIPLY_ALPHA_WEBGL,false);g.texImage2D(g.TEXTURE_2D,0,g.RGBA8,g.RGBA,g.UNSIGNED_BYTE,im);
  for(const k of[g.TEXTURE_WRAP_S,g.TEXTURE_WRAP_T])g.texParameteri(g.TEXTURE_2D,k,g.CLAMP_TO_EDGE);if(mip)g.generateMipmap(g.TEXTURE_2D);g.texParameteri(g.TEXTURE_2D,g.TEXTURE_MIN_FILTER,mip?g.LINEAR_MIPMAP_LINEAR:g.NEAREST);g.texParameteri(g.TEXTURE_2D,g.TEXTURE_MAG_FILTER,mip?g.LINEAR:g.NEAREST)}
 async image(src){if(this.sans)return;const i=typeof src==='string'?await charge(src):src;if(this.t0)this.g.deleteTexture(this.t0);this.ir=[i.naturalWidth||i.videoWidth||i.width,i.naturalHeight||i.videoHeight||i.height];this.tex(0,i,1);this.demande()}
 teinte(t){this.but=COUL[t];this.vit();return this}
 set(o){Object.assign(this.v,o);this.demande();return this}
 taille(){const w=this.el.clientWidth,h=this.el.clientHeight;if(!w||this.sans)return;const z=this.el.getBoundingClientRect().width/w||1,d=Math.min((devicePixelRatio||1)*z,1.5,1920/w);this.d=d;this.c.width=Math.round(w*d);this.c.height=Math.round(h*d);this.dessine()}
 demande(){if(this.att||this.sans)return;this.att=requestAnimationFrame(()=>{this.att=0;this.dessine()})}
 vit(){if(this.vi)return;const pas=()=>{let e=0;for(let i=0;i<2;i++){const d=this.pt[i]-this.pv[i];this.pv[i]+=d*.09;e+=Math.abs(d)}this.co=this.co.map((c,i)=>{const d=this.but[i]-c;e+=Math.abs(d);return c+d*.12});this.dessine();this.vi=e>.004?requestAnimationFrame(pas):0};this.vi=requestAnimationFrame(pas)}
 vers(but,ms,e=DOUX){const j=++this.j,a={};for(const k in but)a[k]=this.v[k];return new Promise(r=>{let t0;const pas=t=>{if(j!==this.j)return r(false);t0??=t;const p=ms?Math.min(1,(t-t0)/ms):1;for(const k in but)this.v[k]=a[k]+(but[k]-a[k])*e(p);this.dessine();p<1?requestAnimationFrame(pas):r(true)};requestAnimationFrame(pas)})}
 get calme(){return matchMedia('(prefers-reduced-motion: reduce)').matches}
 async ouvrir(){if(this.calme){this.v.feu=1;return this.vers({ouv:1},200)}if(this.v.feu<1&&!await this.vers({feu:1},360*(1-this.v.feu),TRAIT))return false;return this.vers({ouv:1},820*(1-this.v.ouv),OUV)}
 async fermer(){if(!await this.vers({ouv:0},this.calme?200:680*Math.max(.3,this.v.ouv),FERME))return false;return this.vers({feu:0},320)}
 dessine(){const g=this.g,v=this.v,W=this.c.width,H=this.c.height;if(!this.ok||!W)return;g.viewport(0,0,W,H);const s=v.s*H,x=v.x*W,y=v.y*H,U=(n,...a)=>g['uniform'+a.length+'f'](this.u(n),...a);
  U('R',W,H);U('C',x,y);U('S',s);U('ir',...this.ir);U('ptr',...(this.calme?[0,0]:this.pv.map(p=>p*(1-v.ouv))));U('feu',v.feu);U('ouv',v.ouv);U('fx',Math.max(0,v.ouv));U('vie',v.vie);U('fond',v.fond);U('voile',v.voile);U('jour',this.jour?1:0);U('cale',Math.hypot(W,H)/s*1.25);U('teinte',...this.co);U('encre',...(this.jour?[.949,.961,.965]:[.0196,.0275,.0392]));g.drawArrays(g.TRIANGLES,0,3)}
 detruire(){this.j++;this.ro?.disconnect();this.c.remove()}}
window.Plongee=Plongee})();
