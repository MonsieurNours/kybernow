/* Compare une capture d'app à sa référence, élément par élément puis partout ailleurs.
   Tout est mesuré dans les images : aucune app n'a besoin de décrire ce qu'elle affiche.
   Mesures en points logiques. Ce qui est toléré, et seulement cela : 1 point de position ou de taille,
   1 niveau sur 255 de couleur (arrondi des conversions), 4 à travers un verre (le flou varie d'un système à l'autre), et le lissage des lettres, compté à part. */
export const TOLERANCES={position:1,taille:1,couleur:1,verre:4,graisse:.07,zone:14,peint:36,cherche:9};
const GRAVITE={taille:0,absent:1,texte:1,coupe:1,entrop:1,decalage:2,dimension:2,couleur:2,graisse:2,coin:2,ombre:2,zone:2,lissage:3};
const a1=v=>Math.round(v*10)/10,hex=c=>'#'+c.map(x=>Math.round(x).toString(16).padStart(2,'0')).join('').toUpperCase(),med=l=>{l.sort((a,b)=>a-b);return l[l.length>>1]??0},signe=v=>(v>0?'+':'')+String(a1(v)).replace('.',',');

export function compare(ref,app,releve,{tol={},masques=[]}={}){releve={...releve,elements:releve.elements.filter(e=>!e.couvert)};const T={...TOLERANCES,...tol},d=releve.densite,mg=releve.marge||0,E=[],mesures={textes:0,lissage:0,facteurEncre:1,ignores:masques.length+(releve.masques||[]).length};
 const dit=(type,e,message,plus={})=>E.push({type,gravite:GRAVITE[type],element:nommeE(e),chemin:e?.n,r:plus.r||e?.r||[0,0,...releve.taille],message:type==='ombre'?message:message.replace(/(\d)\.(\d)/g,'$1,$2'),...plus});
 if(ref.l!==app.l||ref.h!==app.h){const k=[app.l/ref.l,app.h/ref.h];dit('taille',null,`l’image fait ${app.l} × ${app.h} pixels au lieu de ${ref.l} × ${ref.h}`+(Math.abs(k[0]-k[1])<.01?` : même forme, densité ${a1(d*k[0])} au lieu de ${d} ?`:''));if(ref.l!==app.l)return{ecarts:E,mesures,conforme:false};
  // une page plus courte ou plus longue : on compare quand même le début commun
  const h=Math.min(ref.h,app.h),c=im=>({l:im.l,h,d:im.d.subarray(0,im.l*h*4)});ref=c(ref);app=c(app);releve={...releve,elements:releve.elements.filter(e=>(e.r[1]+e.r[3]+(releve.marge||0))*d<=h)}}
 const W=ref.l,H=ref.h,A=ref.d,B=app.d,N=W*H,ign=new Uint8Array(N),px=v=>Math.round((v+mg)*d);
 const rect=(r,m=0)=>{const x0=Math.max(0,px(r[0]-m)),y0=Math.max(0,px(r[1]-m)),x1=Math.min(W,px(r[0]+r[2]+m)),y1=Math.min(H,px(r[1]+r[3]+m));return[x0,y0,x1,y1]};
 for(const m of[...(releve.masques||[]),...masques]){const[x0,y0,x1,y1]=rect(m.r);for(let y=y0;y<y1;y++)ign.fill(1,y*W+x0,y*W+x1)}
 // écart brut, pixel par pixel : le plus fort des trois canaux
 const D=new Uint8Array(N);let bruts=0;for(let i=0,k=0;i<N;i++,k+=4){if(ign[i])continue;const a=Math.abs(A[k]-B[k]),b=Math.abs(A[k+1]-B[k+1]),c=Math.abs(A[k+2]-B[k+2]),m=a>b?a>c?a:c:b>c?b:c;D[i]=m;if(m>T.couleur)bruts++}
 mesures.pixelsDifferents=bruts/N;if(!bruts)return{ecarts:E,mesures,conforme:!E.length,D};
 /* Le verre : dans les maquettes, Chrome laisse le flou dépasser des coins coupés. La forme du coin compte, pas ce que l'on voit au-delà :
    un pixel hors du panneau des deux côtés est ignoré. Le bord du verre, lissé autrement partout, n'est jugé que par sa position. */
 const aire=e=>e.r[2]*e.r[3],lisiere=new Uint8Array(N);for(const e of releve.elements)if(e.verre){const[x0,y0,x1,y1]=rect(e.r),s=Math.min(Math.round(30*d),(x1-x0)>>1,(y1-y0)>>1),b=Math.max(1,Math.round(1.5*d));
  const moy=(I,x,y)=>{const l=[[],[],[]];for(let v=0;v<6;v++)for(let u=0;u<6;u++){const k=(Math.min(H-1,Math.max(0,y+v))*W+Math.min(W-1,Math.max(0,x+u)))*4;for(let c=0;c<3;c++)l[c].push(I[k+c])}return l.map(z=>z.sort((p,q)=>p-q)[18])},loin=(I,k,c)=>Math.max(Math.abs(I[k]-c[0]),Math.abs(I[k+1]-c[1]),Math.abs(I[k+2]-c[2]))>30;
  if(s>8)for(const[cx,cy]of[[0,0],[1,0],[1,1],[0,1]]){const X=cx?x1-s:x0,Y=cy?y1-s:y0,ix=cx?x1-s-6:x0+s,iy=cy?y1-s-6:y0+s,a=moy(A,ix,iy),z=moy(B,ix,iy);for(let y=Y;y<Y+s;y++)for(let x=X;x<X+s;x++){const i=y*W+x,k=i*4;if((cx?x1-x:x-x0)+(cy?y1-y:y-y0)<s&&loin(A,k,a)&&loin(B,k,z))D[i]=0}}
  for(let y=Math.max(0,y0-b);y<Math.min(H,y1+b);y++)for(let x=Math.max(0,x0-b);x<Math.min(W,x1+b);x++)if(y<y0+b||y>=y1-b||x<x0+b||x>=x1-b||e.decoupe&&aire(e)<12e3)lisiere[y*W+x]=1}
 const touche=(x0,y0,x1,y1,s=T.couleur)=>{let n=0;for(let y=y0;y<y1;y++)for(let i=y*W+x0,f=y*W+x1;i<f;i++)if(D[i]>s)n++;return n},masque=(x0,y0,x1,y1)=>{let n=0;for(let y=y0;y<y1;y+=2)for(let x=x0;x<x1;x+=2)n+=ign[y*W+x];return n*4>(x1-x0)*(y1-y0)*.4};
 const C=(I,x,y)=>{const k=(y*W+x)*4;return[I[k],I[k+1],I[k+2]]};
 const fondDe=(I,x0,y0,x1,y1)=>{const l=[[],[],[]];const p=(x,y)=>{if(x<0||y<0||x>=W||y>=H)return;const c=C(I,x,y);l[0].push(c[0]);l[1].push(c[1]);l[2].push(c[2])};const sx=Math.max(1,(x1-x0)>>6),sy=Math.max(1,(y1-y0)>>5);for(let x=x0;x<x1;x+=sx){p(x,y0);p(x,y1-1)}for(let y=y0;y<y1;y+=sy){p(x0,y);p(x1-1,y)}return l.map(med)};
 // couleur la plus fréquente parmi les pixels vraiment plats de la référence, et ce que l'app montre au même endroit
 const aplat=(x0,y0,x1,y1,dx=0,dy=0,vise)=>{const f=new Map;let n=0;const pas=(x1-x0)*(y1-y0)>40000?2:1;for(let y=y0+1;y<y1-1;y+=pas)for(let x=x0+1;x<x1-1;x+=pas){const k=(y*W+x)*4;if(ign[y*W+x])continue;n++;const v=A[k]<<16|A[k+1]<<8|A[k+2],g=k-4,u=k-W*4;if((A[g]<<16|A[g+1]<<8|A[g+2])===v&&(A[u]<<16|A[u+1]<<8|A[u+2])===v)f.set(v,(f.get(v)||0)+1)}
  let m=-1,q=0;for(const[v,k]of f)if(k>q){m=v;q=k}if(vise!==undefined&&f.get(vise)>q*.15){m=vise;q=f.get(vise)}if(q<Math.max(12,n*.04))return null;
  const l=[[],[],[]];for(let y=y0+1;y<y1-1;y+=pas)for(let x=x0+1;x<x1-1;x+=pas){const k=(y*W+x)*4;if((A[k]<<16|A[k+1]<<8|A[k+2])!==m)continue;const X=x+dx,Y=y+dy;if(X<0||Y<0||X>=W||Y>=H)continue;const j=(Y*W+X)*4;l[0].push(B[j]);l[1].push(B[j+1]);l[2].push(B[j+2])}
  const r=[m>>16,m>>8&255,m&255],b=l.map(med);return{ref:r,app:b,part:q/n,ecart:Math.max(...r.map((v,i)=>Math.abs(v-b[i])))}};
 const lum=(I,k)=>.299*I[k]+.587*I[k+1]+.114*I[k+2];

 /* --- les textes : encre, position, longueur, graisse, couleur --- */
 const encre=(I,x0,y0,x1,y1,fg,bg)=>{const w=x1-x0,h=y1-y0,m=new Float32Array(Math.max(0,w*h)),v=fg.map((c,i)=>c-bg[i]),n=v[0]*v[0]+v[1]*v[1]+v[2]*v[2]||1;for(let y=0;y<h;y++)for(let x=0;x<w;x++){const X=x+x0,Y=y+y0;if(X<0||Y<0||X>=W||Y>=H)continue;const k=(Y*W+X)*4,a=((I[k]-bg[0])*v[0]+(I[k+1]-bg[1])*v[1]+(I[k+2]-bg[2])*v[2])/n;m[y*w+x]=a<.12?0:a>1?1:a}return{m,w,h}};
 const cadre=(e,s=.45)=>{let l=1e9,t=1e9,r=-1,b=-1,q=0;for(let y=0;y<e.h;y++)for(let x=0;x<e.w;x++){const a=e.m[y*e.w+x];q+=a;if(a>s){if(x<l)l=x;if(x>r)r=x;if(y<t)t=y;if(y>b)b=y}}return{l,t,r,b,q}};
 const couleurTexte=(e,x0,y0,x1,y1,bg)=>{const m=/^#([0-9A-F]{6})(?:\/([\d.]+))?$/.exec(e.couleur||'');if(!m)return null;const a=(m[2]?+m[2]:1)*(e.opacite||1),c=[0,2,4].map(i=>parseInt(m[1].slice(i,i+2),16));return c.map((v,i)=>v*a+bg[i]*(1-a))};
 // un élément recouvert par un voile garde sa forme : sa couleur vraie est relue dans la référence
 const plusLoin=(x0,y0,x1,y1,bg)=>{let q=0,c=null;for(let y=y0;y<y1;y++)for(let x=x0;x<x1;x++){const p=C(A,x,y),z=Math.abs(p[0]-bg[0])+Math.abs(p[1]-bg[1])+Math.abs(p[2]-bg[2]);if(z>q){q=z;c=p}}return c};
 const textes=[],dejaVu=new Set;
 for(const e of releve.elements){if(!e.texte||e.r[2]<2||e.r[3]<4)continue;mesures.textes++;const s=T.cherche,[x0,y0,x1,y1]=rect(e.r,1),z=[[e.r[0]-1.6*s,e.r[1],e.r[2]+3.2*s,e.r[3]]].map(q=>rect(q,s))[0];if(x1-x0<3||masque(x0,y0,x1,y1)||!touche(...rect(e.r,2)))continue;
  const bg=fondDe(A,x0,y0,x1,y1),loin=plusLoin(x0,y0,x1,y1,bg);if(!loin)continue;let fg=couleurTexte(e,x0,y0,x1,y1,bg);const ct=(a,b)=>Math.max(...a.map((v,i)=>Math.abs(v-b[i])));if(!fg||ct(fg,bg)<24||ct(fg,loin)>70)fg=loin;if(ct(fg,bg)<24)continue;
  const mr=encre(A,x0,y0,x1,y1,fg,bg),cr=cadre(mr);if(cr.q<6||cr.r<0)continue;const ma=encre(B,z[0],z[1],z[2],z[3],fg,bg);
  // meilleur décalage : recouvrement de l'encre, d'abord à grands pas, puis au pixel
  const ox=x0-z[0],oy=y0-z[1],S=Math.round(s*d);let nr=0;for(const a of mr.m)nr+=a;
  const note=(dx,dy,pas)=>{let i=0,u=0;for(let y=0;y<mr.h;y+=pas){const Y=y+oy+dy;for(let x=0;x<mr.w;x+=pas){const a=mr.m[y*mr.w+x],X=x+ox+dx,b=X<0||Y<0||X>=ma.w||Y>=ma.h?0:ma.m[Y*ma.w+X];i+=a<b?a:b;u+=a>b?a:b}}return u?i/u:0};
  let mx={n:note(0,0,1),x:0,y:0};const zero=mx.n;if(zero<.97){const g=Math.max(1,Math.round(d)),pas=mr.w*mr.h>9000?2:1;let c={n:0};for(let dy=-S;dy<=S;dy+=g)for(let dx=-S;dx<=S;dx+=g){const n=note(dx,dy,pas);if(n>c.n)c={n,x:dx,y:dy}}
   if(c.n)for(let dy=c.y-g;dy<=c.y+g;dy++)for(let dx=c.x-g;dx<=c.x+g;dx++){const n=note(dx,dy,1);if(n>mx.n+(Math.abs(dx)+Math.abs(dy))*.0008)mx={n,x:dx,y:dy}}}
  textes.push({e,x0,y0,x1,y1,z,bg,fg,mr,ma,cr,zero,mx,ox,oy,S})}
 // le lissage propre à l'app : combien d'encre elle met, en général, pour les mêmes lettres
 const rap=[];for(const t of textes)if(t.mx.n>.5){const c=cadre({...t.ma});t.ca=c;const l=t.cr.l+t.ox+t.mx.x,r=t.cr.r+t.ox+t.mx.x,h=t.cr.t+t.oy+t.mx.y,b=t.cr.b+t.oy+t.mx.y;let q=0;for(let y=Math.max(0,h);y<=Math.min(t.ma.h-1,b);y++)for(let x=Math.max(0,l-1);x<=Math.min(t.ma.w-1,r+1);x++)q+=t.ma.m[y*t.ma.w+x];let q0=0;for(let y=t.cr.t;y<=t.cr.b;y++)for(let x=Math.max(0,t.cr.l-1);x<=Math.min(t.mr.w-1,t.cr.r+1);x++)q0+=t.mr.m[y*t.mr.w+x];t.rapport=q/(q0||1);if(q0>40)rap.push(t.rapport)}
 const f=rap.length>=4?Math.min(1.14,Math.max(.88,med([...rap]))):1;mesures.facteurEncre=Math.round(f*1000)/1000;
 for(const t of textes){const{e,cr,mr,ma,mx}=t,k=E.length;
  // ce que l'app montre est-il un bout de ce qui est attendu ?
  if(mx.n<.42){const bout=debut(t);if(bout){dit('coupe',e,`texte coupé : il s’arrête ${a1(bout)} points trop tôt`);dejaVu.add(e);continue}
   let v=0,w=0;for(let y=t.y0;y<t.y1;y++)for(let x=t.x0+1;x<t.x1;x++){const i=(y*W+x)*4;w+=Math.abs(lum(A,i)-lum(A,i-4));v+=Math.abs(lum(B,i)-lum(B,i-4))}
   const c=couleurAilleurs(t);if(c)dit('couleur',e,`texte ${hex(c.app)} au lieu de ${hex(c.ref)}`,c);else if(v<w*.4)dit('absent',e,'texte absent');else{dit('texte',e,'autre texte, autre police, ou même texte à plus de '+T.cherche+' points de sa place')}dejaVu.add(e);continue}
  const c=couleurDe(t);if(c)dit('couleur',e,`texte ${hex(c.app)} au lieu de ${hex(c.ref)}`,c);
  // la longueur : où l'encre s'arrête, sur la même ligne ; puis si le début, lui, tombe juste
  let large=0;if((e.lignes?.length||1)===1&&!c){const encreEn=(m,w,x,y0,y1)=>{let q=0;for(let y=y0;y<=y1;y++)q=Math.max(q,m[y*w+x]);return q>.45},der=(m,w,y0,y1,de,a,p)=>{for(let x=de;p>0?x<=a:x>=a;x+=p)if(encreEn(m,w,x,y0,y1))return x;return null},g=Math.round(1.5*d),x1=Math.min(ma.w-1,cr.r+t.ox+mx.x+g),x0=Math.max(0,cr.l+t.ox+mx.x-g),L=[];
   // mesurée deux fois, avec et sans les rangées du haut et du bas (barre d'un T, soulignement voisin) : le plus petit écart fait foi
   for(const mg of[0,Math.round((cr.b-cr.t)*.16)]){const h=Math.max(0,cr.t+mg+t.oy+mx.y),b=Math.min(ma.h-1,cr.b-mg+t.oy+mx.y);
    // de l'encre jusqu'au bord de la fenêtre de mesure : c'est le fond qui a changé, pas le texte
    if(encreEn(ma.m,ma.w,x1,h,b)||encreEn(ma.m,ma.w,x0,h,b)){L.push(0);continue}const fin=der(ma.m,ma.w,h,b,x1,0,-1),deb=der(ma.m,ma.w,h,b,x0,ma.w-1,1),fr=der(mr.m,mr.w,cr.t+mg,cr.b-mg,mr.w-1,0,-1),dr=der(mr.m,mr.w,cr.t+mg,cr.b-mg,0,mr.w-1,1);L.push(fin!==null&&deb!==null&&fr!==null&&dr!==null?((fin-deb)-(fr-dr))/d:0)}
   large=Math.abs(L[0])<Math.abs(L[1])?L[0]:L[1];const bout=large<-(T.taille+.7)?debut(t):0;
   if(bout)dit('coupe',e,`texte coupé : il s’arrête ${a1(-large)} points trop tôt`);else if(Math.abs(large)>T.taille+1.2)dit('graisse',e,`texte plus ${large<0?'étroit':'large'} de ${a1(Math.abs(large))} points : graisse, largeur ou taille de police différentes (${attendu(e)})`)}
  const dx=mx.x/d,dy=mx.y/d;if(E.length===k&&Math.max(Math.abs(dx),Math.abs(dy))>T.position+.26)dit('decalage',e,`décalé de ${signe(dx)} ; ${signe(dy)}`,{dx:a1(dx),dy:a1(dy)});
  if(E.length===k&&cr.q>30&&t.rapport!==undefined&&mx.n<.985){const g=t.rapport/f-1;if(Math.abs(g)>T.graisse)dit('graisse',e,`lettres ${g>0?'plus grasses':'plus maigres'} : ${signe(g*100)} % d’encre (${attendu(e)})`)}
  if(E.length>k)dejaVu.add(e);else{mesures.lissage++;}}
 function attendu(e){return e.police?`${e.police.f} ${e.police.g}, ${String(e.police.t).replace('.',',')} points attendus`:'police attendue différente'}
 // le premier tiers tombe-t-il juste, alors que la fin manque ? Rend la longueur manquante.
 function debut(t){const{mr,ma,cr,ox,oy}=t,l=cr.l,r=cr.r,col=(M,w,h,x)=>{let q=0;for(let y=0;y<h;y++)q=Math.max(q,M[y*w+x]);return q};
  for(const part of[.34,.2]){const w=Math.min(r-l,Math.max(2*(cr.b-cr.t),Math.round((r-l)*part))),g=Math.round(1.6*d),gx=Math.round(2.4*T.cherche*d);let m={n:0};for(let dy=-g;dy<=g;dy++)for(let dx=-gx;dx<=gx;dx++){let i=0,u=0;for(let y=0;y<mr.h;y++)for(let x=l;x<l+w;x++){const a=mr.m[y*mr.w+x],X=x+ox+dx,Y=y+oy+dy,b=X<0||Y<0||X>=ma.w||Y>=ma.h?0:ma.m[Y*ma.w+X];i+=a<b?a:b;u+=a>b?a:b}if(u&&i/u>m.n)m={n:i/u,dx,dy}}
   if(m.n<.72)continue;let fin=l+w;for(let x=l+w;x<=r;x++){const X=x+ox+m.dx;let i=0,u=0;for(let y=0;y<mr.h;y++){const Y=y+oy+m.dy,b=X<0||Y<0||X>=ma.w||Y>=ma.h?0:ma.m[Y*ma.w+X];i+=Math.min(mr.m[y*mr.w+x],b);u+=Math.max(mr.m[y*mr.w+x],b)}if(u<.5||i/u>.4)fin=x;else if(x-fin>5*d)break}const manque=(r-fin)/d;if(manque<=Math.max(T.taille+.7,.35*(t.e.police?.t||0)))continue;let qa=0,qr=0;for(let x=fin+Math.round(1.5*d);x<=r;x++)for(let y=0;y<mr.h;y++){const X=x+ox+m.dx,Y=y+oy+m.dy;qr+=mr.m[y*mr.w+x];if(X>=0&&Y>=0&&X<ma.w&&Y<ma.h)qa+=ma.m[Y*ma.w+X]}if(qa<qr*.45)return manque}return 0}
 function couleurDe(t){const l=[[],[],[]],r=[[],[],[]];for(let y=1;y<t.mr.h-1;y++)for(let x=1;x<t.mr.w-1;x++){const i=y*t.mr.w+x;if(t.mr.m[i]<.97||t.mr.m[i-1]<.93||t.mr.m[i+1]<.93)continue;const X=x+t.x0+t.mx.x,Y=y+t.y0+t.mx.y;if(X<0||Y<0||X>=W||Y>=H)continue;const p=C(A,x+t.x0,y+t.y0),q=C(B,X,Y);for(let c=0;c<3;c++){r[c].push(p[c]);l[c].push(q[c])}}if(l[0].length<14*d)return null;const b=l.map(z=>med([...z])),a=r.map(med),m=Math.max(...a.map((v,i)=>Math.abs(v-b[i])));let u=0;for(let i=0;i<l[0].length;i++)u+=Math.max(Math.abs(l[0][i]-b[0]),Math.abs(l[1][i]-b[1]),Math.abs(l[2][i]-b[2]))<10;return m>Math.max(T.couleur,6)&&u>l[0].length*.55?{ref:a,app:b,ecart:m}:null}
 function couleurAilleurs(t){let s=0,n=0;const l=[[],[],[]];for(let y=0;y<t.mr.h;y++)for(let x=0;x<t.mr.w;x++)if(t.mr.m[y*t.mr.w+x]>.9){const q=C(B,x+t.x0,y+t.y0);n++;for(let c=0;c<3;c++)l[c].push(q[c])}if(n<20)return null;const m=l.map(med);for(let i=0;i<l[0].length;i++)s+=Math.max(Math.abs(l[0][i]-m[0]),Math.abs(l[1][i]-m[1]),Math.abs(l[2][i]-m[2]))<22;const loin=Math.max(...m.map((v,i)=>Math.abs(v-t.bg[i])));return s/n>.7&&loin>24?{ref:t.fg.map(Math.round),app:m,ecart:Math.max(...m.map((v,i)=>Math.abs(v-t.fg[i])))}:null}

 const r=Math.max(1,Math.round(d*T.position)),// écart au voisinage : nul si la couleur se place entre celles d'à côté (un bord lissé autrement), sinon la distance à la plus proche
 proche=(I,J,x,y,s)=>{const k=(y*W+x)*4,a=I[k],b=I[k+1],c=I[k+2];let m=255,a0=255,a1=0,b0=255,b1=0,c0=255,c1=0;for(let v=Math.max(0,y-r);v<=Math.min(H-1,y+r);v++)for(let u=Math.max(0,x-r);u<=Math.min(W-1,x+r);u++){const j=(v*W+u)*4,A=J[j],B=J[j+1],C=J[j+2],e=Math.max(Math.abs(a-A),Math.abs(b-B),Math.abs(c-C));if(e<m){m=e;if(m<=s)return m}if(A<a0)a0=A;if(A>a1)a1=A;if(B<b0)b0=B;if(B>b1)b1=B;if(C<c0)c0=C;if(C>c1)c1=C}
  return Math.min(m,Math.max(a0-a,a-a1,b0-b,b-b1,c0-c,c-c1,0))};
 /* --- les boîtes : bords, couleur, coins, ombre --- */
 const profil=(I,x0,y0,x1,y1,cote,s)=>{ // le long d'un bord, moyenne de chaque rangée parallèle
  const v=cote==='g'||cote==='d',a=v?y0+(y1-y0)*.25:x0+(x1-x0)*.25,b=v?y1-(y1-y0)*.25:x1-(x1-x0)*.25,c={g:x0,d:x1,h:y0,b:y1}[cote],P=[];for(let k=-s;k<s;k++){const p=c+k;const m=[0,0,0];let n=0;for(let q=Math.round(a);q<b;q+=1){const x=v?p:q,y=v?q:p;if(x<0||y<0||x>=W||y>=H)continue;const i=(y*W+x)*4;m[0]+=I[i];m[1]+=I[i+1];m[2]+=I[i+2];n++}P.push(n?m.map(z=>z/n):null)}return P};
 const glisse=(x0,y0,x1,y1,cote)=>{const s=Math.round(T.cherche*d),p=profil(A,x0,y0,x1,y1,cote,s),q=profil(B,x0,y0,x1,y1,cote,s);const net=Math.max(1,Math.round(d));let saut=0;for(let k=s-net;k<=s+net;k++)if(p[k]&&p[k-1])saut=Math.max(saut,...p[k].map((v,i)=>Math.abs(v-p[k-1][i])));if(saut<5)return null;
  const m=Math.round(s*.62),err=o=>{let e=0,n=0;for(let k=s-m;k<s+m;k++){const j=k+o;if(p[k]&&q[j]){for(let i=0;i<3;i++)e+=Math.abs(p[k][i]-q[j][i]);n+=3}}return n>m*3?e/n:1e9};let z={e:err(0),o:0};const e0=z.e;for(let o=-(s-m);o<=s-m;o++){const e=err(o)+Math.abs(o)*.02;if(e<z.e)z={e,o}}return{o:z.o/d,sur:e0-z.e>Math.max(1.2,e0*.35)}};
 const verres=releve.elements.filter(e=>e.verre),sousVerre=e=>verres.some(v=>dans(e.r,v.r,1));
 const boites=releve.elements.filter(e=>!e.entier&&(e.fond||e.bord||e.motif||e.ombre||/svg|img/.test(e.genre||''))&&e.r[2]>=8&&e.r[3]>=8);
 for(const e of boites){const[x0,y0,x1,y1]=rect(e.r),aire=(x1-x0)*(y1-y0);if(aire<16||masque(x0,y0,x1,y1))continue;const plein=aire>W*H*.9,n=touche(x0,y0,x1,y1),k=E.length;
  if(n>aire*.004||e.ombre){let S=null;
   if(!plein&&!e.genre&&n){S={};for(const c of'gdhb')S[c]=glisse(x0,y0,x1,y1,c);const o=c=>S[c]?.sur?S[c].o:0,su=c=>S[c]?.sur;const dx=su('g')&&su('d')?(o('g')+o('d'))/2:0,dy=su('h')&&su('b')?(o('h')+o('b'))/2:0,dl=(S.g&&S.d)?o('d')-o('g'):0,dh=(S.h&&S.b)?o('b')-o('h'):0;
    if(Math.max(Math.abs(dl),Math.abs(dh))>T.taille+.26&&(su('g')||su('d')||su('h')||su('b')))dit('dimension',e,`${Math.abs(dl)>T.taille+.26?`largeur ${signe(dl)}`:''}${Math.abs(dl)>T.taille+.26&&Math.abs(dh)>T.taille+.26?', ':''}${Math.abs(dh)>T.taille+.26?`hauteur ${signe(dh)}`:''} (${a1(e.r[2])} × ${a1(e.r[3])} attendus)`);
    else if(Math.max(Math.abs(dx),Math.abs(dy))>T.position+.26)dit('decalage',e,`décalé de ${signe(dx)} ; ${signe(dy)}`,{dx:a1(dx),dy:a1(dy)})}
   if(e.genre&&!plein&&n>aire*.02&&aire<W*H*.25){const g=forme(e,x0,y0,x1,y1);if(g){dit(...g);}}
   if(E.length===k&&!e.genre&&(e.fond||e.bord||e.motif)){const m=/^#([0-9A-F]{6})$/.exec(e.fond||''),c=aplat(x0,y0,x1,y1,0,0,m?parseInt(m[1],16):undefined);if(c&&c.ecart>(e.verre||e.fond?.includes('/')||sousVerre(e)?T.verre:T.couleur)&&(!plein||c.part>.2))dit('couleur',e,`fond ${hex(c.app)} au lieu de ${hex(c.ref)}`,c);
    if(E.length===k&&e.bord&&!plein){const t=Math.max(1,Math.round(Math.max(...e.bord)*d)),l=[[],[],[]],r=[[],[],[]],y=e.bord[0]?y0+(t>>1):e.bord[2]?y1-1-(t>>1):-1;if(y>=0)for(let x=x0+Math.round((x1-x0)*.25);x<x1-(x1-x0)*.25;x++)if(!ign[y*W+x])for(let c=0;c<3;c++){r[c].push(A[(y*W+x)*4+c]);l[c].push(B[(y*W+x)*4+c])}const a=r.map(med),b=l.map(med),m=Math.max(...a.map((v,i)=>Math.abs(v-b[i])));if(r[0].length&&m>Math.max(3,T.couleur))dit('couleur',e,`bord ${hex(b)} au lieu de ${hex(a)}`,{ref:a,app:b,ecart:m})}}
   if(E.length===k&&!plein&&!e.genre&&(e.rayon||e.decoupe||e.fond)){const c=coins(e,x0,y0,x1,y1);if(c)dit('coin',e,c)}
   if(E.length===k&&e.ombre&&!plein){const o=ombre(e,x0,y0,x1,y1);if(o)dit('ombre',e,o)}}
  if(E.length>k)dejaVu.add(e)}
 function forme(e,x0,y0,x1,y1){const S=Math.round(T.cherche*d),w=x1-x0,h=y1-y0,pas=Math.max(1,Math.round(Math.sqrt(w*h/2500))),err=(dx,dy)=>{let s=0,n=0;for(let y=0;y<h;y+=pas)for(let x=0;x<w;x+=pas){const X=x0+x+dx,Y=y0+y+dy;if(X<0||Y<0||X>=W||Y>=H)continue;const i=((y0+y)*W+x0+x)*4,j=(Y*W+X)*4;s+=Math.abs(A[i]-B[j])+Math.abs(A[i+1]-B[j+1])+Math.abs(A[i+2]-B[j+2]);n+=3}return n?s/n:1e9};
  const e0=err(0,0);if(e0<2)return null;let m={e:e0,x:0,y:0};const g=Math.max(1,Math.round(d));for(let y=-S;y<=S;y+=g)for(let x=-S;x<=S;x+=g){const v=err(x,y);if(v<m.e)m={e:v,x,y}}const c=m;for(let y=c.y-g;y<=c.y+g;y++)for(let x=c.x-g;x<=c.x+g;x++){const v=err(x,y);if(v<m.e)m={e:v,x,y}}
  if(m.e<e0*.6&&Math.max(Math.abs(m.x),Math.abs(m.y))/d>T.position+.26)return['decalage',e,`décalé de ${signe(m.x/d)} ; ${signe(m.y/d)}`,{dx:a1(m.x/d),dy:a1(m.y/d)}];
  let v=0,q=0;for(let y=y0;y<y1;y++)for(let x=x0+1;x<x1;x++){const i=(y*W+x)*4;q+=Math.abs(lum(A,i)-lum(A,i-4));v+=Math.abs(lum(B,i)-lum(B,i-4))}if(q>w*h*.6&&v<q*.3&&m.e>4)return['absent',e,e.genre==='svg'?'dessin absent':'image absente'];return null}
 function coins(e,x0,y0,x1,y1){const s=Math.min(Math.round((x1-x0)/3),Math.round((y1-y0)/3),Math.max(Math.round(6*d),Math.round((Array.isArray(e.rayon)?Math.max(...e.rayon):e.rayon||0)*d*1.1)));if(s<3)return null;const nom=['haut gauche','haut droit','bas droit','bas gauche'],L=[[x0,y0],[x1-s,y0],[x1-s,y1-s],[x0,y1-s]].map(([x,y],i)=>{let m=0;for(let v=0;v<s;v++)for(let u=0;u<s;u++)if(v+u<s*1.05){const X=i===0||i===3?x+u:x+s-1-u,Y=i<2?y+v:y+s-1-v;if(D[Y*W+X]>40&&(proche(A,B,X,Y,34)>34||proche(B,A,X,Y,34)>34))m++}return m>Math.max(3,.9*d*d)?nom[i]:null}).filter(Boolean);return L.length?`coin ${L.join(', ')} : rayon ou coupe différents (${e.decoupe?'coin coupé attendu':`rayon ${String(Array.isArray(e.rayon)?e.rayon.join('/'):e.rayon||0).replace('.',',')} attendu`})`:null}
 // l'ombre se lit dans l'anneau autour de la boîte, là où rien d'autre ne change
 function ombre(e,x0,y0,x1,y1){const dehors=e.ombre.replace(/(rgba?|color|oklab)\([^)]*\)/g,'').split(',').filter(z=>!z.includes('inset')).join(',');const l=[...dehors.matchAll(/(-?[\d.]+)px (-?[\d.]+)px ([\d.]+)px/g)],flou=Math.max(0,...l.map(z=>+z[3])),oy=l.reduce((a,z)=>Math.abs(+z[2])>Math.abs(a)?+z[2]:a,0);if(flou<2)return null;const g=Math.round(Math.min(26,flou*.6)*d),s=Math.round(Math.max(2,Math.min(flou*.25+Math.abs(oy)*.4,14))*d);
  // chaque côté à part : une ombre portée vers le bas ne se voit presque pas en haut
  let m2=null;const lis=(X0,Y0,X1,Y1)=>{let q=0,n=0,t=0;for(let y=Math.max(0,Y0);y<Math.min(H,Y1);y+=2)for(let x=Math.max(0,X0);x<Math.min(W,X1);x+=2){const i=y*W+x;if(ign[i])continue;const k=i*4;t+=lum(B,k)-lum(A,k);q+=D[i]>0?1:0;n++}if(n>=30&&q/n>.55&&Math.abs(t/n)>Math.abs(m2||0))m2=t/n};const b=Math.round(Math.max(2,Array.isArray(e.rayon)?Math.max(...e.rayon):e.rayon||0)*d),u=Math.round(d);lis(x0+b,y1+u,x1-b,y1+u+s+(oy>0?g>>1:0));lis(x0-s,y0+b,x0-u,y1-b);lis(x1+u,y0+b,x1+s,y1-b);lis(x0+b,y0-s,x1-b,y0-u);
  return m2===null||Math.abs(m2)<1.2?null:`ombre ${m2>0?'absente ou trop légère':'trop forte'} : ${signe(m2)} niveaux de clarté autour (${e.ombre.slice(0,80)})`}

 /* --- le reste : tout pixel qui diffère sans explication, à un point près --- */
 const P=Math.max(4,Math.round(8*d)),gw=Math.ceil(W/P),gh=Math.ceil(H/P),G=new Float32Array(gw*gh),FA=new Float32Array(gw*gh);
 const texte=new Uint8Array(N);for(const e of releve.elements){if(!e.texte)continue;const[x0,y0,x1,y1]=rect(e.r,1);for(let y=y0;y<y1;y++)texte.fill(1,y*W+x0,y*W+x1)}
 // le bloc en relief et les images peintes par un moteur graphique varient d'une carte à l'autre : plus de marge, jamais d'oubli
 const peint=new Uint8Array(N);for(const e of releve.elements)if(e.genre==='canvas'||e.genre==='bloc'){const[x0,y0,x1,y1]=rect(e.r);for(let y=y0;y<y1;y++)peint.fill(1,y*W+x0,y*W+x1)}
 const pris=new Uint8Array(N);for(const x of E){const[x0,y0,x1,y1]=rect(x.r,x.type==='ombre'?40:x.type==='absent'||x.type==='decalage'||x.type==='dimension'?T.cherche+2:2);if((x1-x0)*(y1-y0)>N*.5&&x.type!=='couleur')continue;for(let y=y0;y<y1;y++)pris.fill(1,y*W+x0,y*W+x1)}
 for(let y=0;y<H;y++)for(let x=0;x<W;x++){const i=y*W+x;if(D[i]<=T.couleur+1||pris[i]||lisiere[i])continue;const g=(y/P|0)*gw+(x/P|0);if(texte[i]){continue}if(!(x&1)&&!(y&1)&&proche(A,B,x,y,3)>3)FA[g]+=4;const zs=peint[i]?T.peint:T.zone;if(D[i]<zs)continue;if(proche(A,B,x,y,zs)>zs||proche(B,A,x,y,zs)>zs)G[g]++}
 const vu=new Uint8Array(gw*gh),amas=(M,seuil,mini,f)=>{vu.fill(0);for(let s=0;s<gw*gh;s++){if(vu[s]||M[s]<seuil)continue;const p=[s];vu[s]=1;let x0=1e9,y0=1e9,x1=0,y1=0,n=0,t=0;while(p.length){const g=p.pop(),x=g%gw,y=g/gw|0;n+=M[g];t++;x0=Math.min(x0,x);x1=Math.max(x1,x);y0=Math.min(y0,y);y1=Math.max(y1,y);for(const[a,b]of[[1,0],[-1,0],[0,1],[0,-1],[1,1],[-1,1],[1,-1],[-1,-1]]){const u=x+a,v=y+b,h=v*gw+u;if(u>=0&&v>=0&&u<gw&&v<gh&&!vu[h]&&M[h]>=seuil*.5){vu[h]=1;p.push(h)}}}
   if(n>=mini)f([x0*P/d-mg,y0*P/d-mg,(x1-x0+1)*P/d,(y1-y0+1)*P/d].map(a1),n,t)}};
 const nomme=z=>{let m=null,q=1e18;for(const e of releve.elements){const[x,y,w,h]=e.r;if(x<=z[0]+z[2]/2&&y<=z[1]+z[3]/2&&x+w>=z[0]+z[2]/2&&y+h>=z[1]+z[3]/2&&w*h<q&&w*h>=z[2]*z[3]*.3){m=e;q=w*h}}return m};
 amas(G,Math.max(2,d*d*.8),5*d*d,(z,n)=>dit('zone',nomme(z),`zone différente de ${z[2]} × ${z[3]} points (${Math.round(n/d/d)} points carrés)`,{r:z,poids:n/d/d}));
 // écarts faibles mais étendus : voile, ombre ou dégradé qui ne sont pas les bons
 amas(FA,P*P*.7,P*P*6,(z,n,t)=>{if(E.some(x=>x.type==='zone'&&recouvre(x.r,z)>.5))return;const[x0,y0,x1,y1]=rect(z);let s=0,k=0;for(let y=y0;y<y1;y+=2)for(let x=x0;x<x1;x+=2){const i=y*W+x;if(D[i]>T.couleur+1&&!texte[i]&&!pris[i]){s+=proche(A,B,x,y,1);k++}}s/=k||1;const n1=nomme(z);if(s>(n1&&(n1.verre||sousVerre(n1))?T.verre+1:3))dit('zone',n1,`teinte différente sur ${z[2]} × ${z[3]} points : ${a1(s)} niveaux en moyenne`,{r:z,poids:n/d/d})});

 // un conteneur décalé entraîne ce qu'il contient : une seule ligne le dit
 // du plus grave au moins grave ; les décalages de haut en bas, car le premier explique souvent les suivants
 const L=E.sort((a,b)=>a.gravite-b.gravite||(a.type==='decalage'&&b.type==='decalage'?a.r[1]-b.r[1]:0)||b.r[2]*b.r[3]-a.r[2]*a.r[3]),garde=[];
 for(const x of L){const p=garde.find(y=>y.type===x.type&&(x.type==='decalage'?Math.abs(y.dx-x.dx)<=.6&&Math.abs(y.dy-x.dy)<=.6:x.type==='couleur'?y.ref+''===x.ref+''&&y.app+''===x.app+'':x.type==='absent')&&dans(x.r,y.r,x.type==='decalage'?T.cherche:2));if(p){p.dedans=(p.dedans||0)+1;continue}const cle=x.type+(x.chemin||'').replace(/\[[^\]]*\]|\.[\w-]+(?=>|$)/g,'')+x.message.replace(/[+-]?[\d,.]+/g,n=>x.type==='ombre'?'':n),q=x.chemin&&garde.find(y=>y.cle===cle);if(q){(q.pareils??=[]).push(x.r);continue}x.cle=cle;garde.push(x)}
 for(const x of garde)delete x.cle;mesures.lissageMoyen=lissageMoyen();return{ecarts:garde,mesures,conforme:!garde.length,D};
 function lissageMoyen(){let s=0,n=0;for(let i=0;i<N;i+=3)if(texte[i]&&!pris[i]){s+=D[i];n++}return n?Math.round(s/n*100)/100:0}}
const dans=(a,b,m)=>a[0]>=b[0]-m&&a[1]>=b[1]-m&&a[0]+a[2]<=b[0]+b[2]+m&&a[1]+a[3]<=b[1]+b[3]+m;
const recouvre=(a,b)=>{const w=Math.min(a[0]+a[2],b[0]+b[2])-Math.max(a[0],b[0]),h=Math.min(a[1]+a[3],b[1]+b[3])-Math.max(a[1],b[1]);return w>0&&h>0?w*h/(b[2]*b[3]):0};
const ROLES={button:'bouton',link:'lien',radio:'choix',img:'image',dialog:'dialogue',alertdialog:'dialogue',menu:'menu',textbox:'champ',slider:'curseur',switch:'interrupteur',listitem:'ligne',radiogroup:'groupe'};
const nommeE=e=>!e?'écran':e.texte?`texte « ${e.texte.slice(0,60)} »`:(ROLES[e.role]||e.genre||e.role||'')+(e.nom?` « ${e.nom.slice(0,60)} »`:' '+e.n.split('>').slice(-2).join('>'));
