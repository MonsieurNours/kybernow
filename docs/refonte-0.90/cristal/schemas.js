/* Petits schémas vivants, 132 × 84. Même grammaire partout : l'ordinateur à gauche, vous à droite,
   plein et clair = allumé, creux = éteint, teinte = ce qui bouge. */
const SC={
 // écran posé : x,y = coin, contenu dessiné dedans
 ec(x,y,w,h,on=1,c='',pied=1){return`<g transform="translate(${x} ${y})"><path class="s-c" d="M0 0h${w}v${h}H0z"/><path class="${on?'s-l':'s-n'}" d="M2.500 2.500h${w-5}v${h-5}H2.500z"/>${c}${pied?`<path class="s-c" d="M${w/2-3} ${h}h6v5h6v2.500h-18v-2.500h6z"/>`:''}</g>`},
 pc(on=1,c=''){return SC.ec(8,20,46,32,on,c)},
 ap(on=1,c=''){return SC.ec(80,24,44,27,on,c)},
 img(x,y,w,h,k='s-ap'){return`<g class="${k}"><path class="s-i" d="M${x} ${y}h${w}v${h}h-${w}z"/><path class="s-m" d="M${x} ${y+h}l${w*.32} -${h*.5}l${w*.2} ${h*.28}l${w*.18} -${h*.22}l${w*.3} ${h*.44}z"/><path class="s-so" d="M${x+w*.7} ${y+h*.18}h${h*.18}v${h*.18}h-${h*.18}z"/></g>`},
 onde(x,y,d=1,k=''){return[0,1,2].map(i=>`<path class="s-o ${k}" style="--i:${i}" d="M${x+d*i*6} ${y-4-i*3}q${d*(4+i*2)} ${4+i*3} 0 ${8+i*6}"/>`).join('')},
 lien(k=''){return`<path class="s-f ${k}" d="M58 40h18"/>`},
 croix(x,y){return`<path class="s-x" d="M${x-5} ${y-5}l10 10M${x+5} ${y-5}l-10 10"/>`},
 lune(x,y,k=''){return`<path class="s-lu ${k}" d="M${x+7} ${y+3}a7.500 7.500 0 1 1-7-10a6 6 0 0 0 7 10z"/>`},
 app(x,y,w,h,on=1,k=''){return`<g class="${k}"><path class="${on?'s-b':'s-v'}" d="M${x} ${y}h${w}v${h}h-${w}z"/></g>`},
 qui(x,y,k='s-p'){return`<g class="${k}"><circle cx="${x}" cy="${y}" r="4.600"/><path d="M${x-8} ${y+17}v-4a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v4z"/></g>`},
 cle(x,y,k=''){return`<g class="s-k ${k}"><circle cx="${x}" cy="${y}" r="4"/><path d="M${x+4} ${y}h11v4M${x+11} ${y}v3"/></g>`}
};
const SCHEMAS={
 displays:{
  virtual:v=>SC.pc(v===2,v===2?SC.img(2.5,2.5,41,27,''):'')+(v<2?`<path class="s-p1 s-ap" d="M17 57h38v24H17z" transform="translate(-4 2) scale(1 .9)"/>`:'')+(v===1?SC.ec(82,6,40,25,1,SC.img(2.5,2.5,35,20))+SC.ec(90,48,24,26,1,SC.img(2.5,2.5,19,21),0):SC.ap(1,v===2?SC.img(8,2.5,28,22):SC.img(2.5,2.5,39,22)))+SC.lien('m'),
  screens:v=>SC.pc(1,SC.img(2.5,2.5,41,27,''))+(v===1?SC.ec(82,28,40,26,1,SC.img(2.5,2.5,35,21))+SC.ec(76,8,24,16,0,'',0)+SC.ec(104,8,24,16,0,'',0):v===2?SC.ec(82,28,40,26,1,SC.img(2.5,2.5,35,21))+SC.ec(76,8,24,16,1,SC.img(2.5,2.5,19,11),0)+SC.ec(104,8,24,16,1,SC.img(2.5,2.5,19,11),0):SC.ec(82,28,40,26,1,SC.img(2.5,2.5,35,21))+SC.ec(90,8,24,16,1,SC.img(2.5,2.5,19,11),0)),
  hdr:v=>SC.ec(22,8,88,58,1,`<path class="s-i" d="M2.500 2.500h83v53H2.500z"/>${[0,1,2,3,4,5,6].map(i=>`<path class="s-h s-gr" style="--i:${i};opacity:${v?.45:1}" d="M${9+i*10.500} 50v-${v?[14,17,19,20,19,17,14][i]:[12,20,29,42,30,21,11][i]}h7v${v?[14,17,19,20,19,17,14][i]:[12,20,29,42,30,21,11][i]}z"/>`).join('')}`),
  resolution:v=>SC.pc(1,`<g class="s-pt">${SC.img(8,5,30,22,'')}</g>`)+SC.ap(1,v?SC.img(2.5,2.5,39,22,''):`<g class="s-pt">${SC.img(8,2.5,28,22,'')}</g>`)+SC.lien('m')},
 sound:{
  send:v=>SC.pc(1)+SC.ap(1)+(v===2?SC.onde(26,38,1):SC.croix(31,36)+SC.onde(98,37,1))+(v===1?`<path class="s-c" d="M84 60h36v14H84z"/><path class="s-l" d="M86.500 62.500h31v9h-31z"/>`:''),
  channels:v=>{const n=[4,2,6,8,0][v],p=[[52,16],[92,16],[72,10],[34,38],[110,38],[72,78],[44,68],[100,68]];return(v===4?SC.pc(1)+SC.onde(26,38,1):`<path class="s-c" d="M52 6h40v3H52z"/>`)+(v===4?'':`<path class="s-v" d="M56 40h32v14H56z"/><path class="s-c" d="M53 40h4v17H53zM87 40h4v17h-4zM56 52h32v5H56z"/>`+p.slice(0,n).map(([x,y],i)=>`<g class="s-pl" style="--i:${i}"><path class="s-so" d="M${x-4} ${y-4}h8v8h-8z"/></g>`).join(''))},
  mic:v=>SC.pc(1)+SC.ap(1)+`<path class="${v?'s-v':'s-so'}" d="M98 58h8v11h-8z"/><path class="s-t" d="M94 66a8 8 0 0 0 16 0M102 74v5"/>`+(v?SC.croix(68,40):`<path class="s-f g" d="M90 66H31v-6"/>`)},
 power:{
  wake:v=>SC.pc(0,v?'':'<path class="s-l s-rv" d="M2.500 2.500h41v27h-41z"/>')+(v?SC.lune(31,37):'')+SC.ap(1)+(v?SC.croix(67,40):'<path class="s-f g" d="M78 40H58"/>'),
  awake:v=>SC.pc(1,v?'<path class="s-n s-ds" d="M2.500 2.500h41v27h-41z"/>':SC.img(2.5,2.5,41,27,''))+(v?SC.lune(31,37,'s-dl'):'')+`<circle class="s-t" cx="100" cy="38" r="19"/><path class="s-t s-ai" d="M100 38V25"/><path class="s-t" d="M100 38h8"/>`,
  startup:v=>SC.ec(30,14,72,46,1,`<g transform="translate(25 13) scale(.42)" class="${v?'s-fd':'s-ap'}"><path class="s-m1" d="${S_MG}"/><path class="s-m2" d="${S_BD}"/></g>`)},
 apps:{
  launch:v=>SC.ec(26,10,80,54,1,v===0?`${[0,1,2].map(i=>`<path class="s-v" d="M8 ${9+i*13}h8v8H8z"/>`).join('')}`:v===1?`<g class="s-ou"><path class="s-i" d="M2.500 2.500h75v49h-75z"/>${[0,1,2,3].map(i=>`<path class="${i?'s-b':'s-so'}" d="M${8+i*17} 16h13v20H${8+i*17}z"/>`).join('')}</g>`:v===2?`<g class="s-ou"><path class="s-i" d="M2.500 2.500h75v49h-75z"/><path class="s-b" d="M7 8h18v38H7z"/>${[0,1,2,3,4,5].map(i=>`<path class="${i?'s-v':'s-so'}" d="M${30+i%3*15} ${9+(i>2)*19}h11v15h-11z"/>`).join('')}</g>`:`<path class="s-p1" d="M24 13h32v28H24z"/><path class="s-t" d="M40 20v14M33 27h14"/>`),
  close:v=>SC.ec(26,10,80,54,1,`<path class="s-v" d="M8 9h8v8H8zM8 22h8v8H8z"/><g class="${v?'':'s-fe'}"><path class="s-i" d="M20 9h50v34H20z"/><path class="s-so" d="M62 12h5v5h-5z"/></g>`),
  desktop:v=>SC.ec(26,10,80,54,1,v?`<g class="s-ou"><path class="s-i" d="M2.500 2.500h75v49h-75z"/>${[0,1,2,3].map(i=>`<path class="${i?'s-b':'s-so'}" d="M${8+i*17} 16h13v20H${8+i*17}z"/>`).join('')}</g>`:`${[0,1,2].map(i=>`<path class="s-v" d="M8 ${8+i*13}h8v8H8z"/>`).join('')}<path class="s-b" d="M26 12h34v26H26z"/><path class="s-t" d="M31 19h22M31 25h22M31 31h14"/>`)},
 guests:{
  allow:v=>`<path class="s-c" d="M50 8h34v62H50z"/><path class="${v?'s-n':'s-l'}" d="M54 12h26v58H54z"/><path class="s-po ${v?'':'ou'}" d="M54 12h26v58H54z"/>`+(v?SC.qui(108,40,'s-p off'):SC.qui(108,40,'s-p s-en'))+`<path class="s-t" d="M8 70h116"/>`,
  talk:v=>SC.pc(1)+SC.qui(108,40,'s-p')+(v?SC.croix(78,42):SC.onde(92,42,-1))},
 lend:{
  allow:v=>SC.pc(1,v?'':'')+SC.qui(108,34)+SC.cle(v?24:70,v?34:38,v?'':'s-pr'),
  duration:v=>{const a=[30,60,120,359.9][v],r=26,x=66+r*Math.sin(a*Math.PI/180),y=42-r*Math.cos(a*Math.PI/180);return`<circle class="s-cd" cx="66" cy="42" r="34"/><path class="s-so s-ap" d="M66 42V16A${r} ${r} 0 ${a>180?1:0} 1 ${x.toFixed(1)} ${y.toFixed(1)}Z"/>${[0,1,2,3,4,5,6,7,8,9,10,11].map(i=>`<path class="s-t" d="M66 11v3" transform="rotate(${i*30} 66 42)"/>`).join('')}`},
  apps:v=>[0,1,2,3,4,5].map(i=>`<g transform="translate(${24+i%3*30} ${10+(i>2)*34})"><path class="${i<(v===2?3:2)?'s-so':'s-v'}" d="M0 0h24v26H0z"/>${i<(v===2?3:2)?'':'<path class="s-t" d="M7.500 12h9v8h-9zM9.500 12V9a2.500 2.500 0 0 1 5 0v3"/>'}</g>`).join(''),
  steam:v=>SC.pc(1,`<circle class="${v?'s-c':'s-so'}" cx="23" cy="16" r="8"/>`)+SC.qui(108,34)+(v?SC.qui(70,34,'s-p off'):'')+(v?'':'<path class="s-f g" d="M96 40H58"/>'),
  friends:()=>[0,1,2,3,4,5,6].map(i=>`<path class="s-v" d="M${14+i*15.500} 14h12v54H${14+i*15.500}z"/>`).join('')+'<path class="s-so s-pl" style="--i:1" d="M45 38h12v16H45z"/>'},
 recordings:{
  allow:v=>SC.ec(26,10,80,54,1,SC.img(2.5,2.5,75,49,'')+(v?'':'<circle class="s-rec" cx="69" cy="11" r="4"/>')),
  keep:v=>`<path class="s-c" d="M10 66h112v5H10z"/>`+Array.from({length:12},(_,i)=>`<path class="${i>=12-[3,6,9,12][v]?i===11?'s-so':'s-b':'s-v'} s-pl" style="--i:${11-i}" d="M${14+i*9} ${24+i%3*4}h7v${42-i%3*4}h-7z"/>`).join(''),
  folder:()=>`<path class="s-c" d="M14 20h40l6 8h58v42H14z"/><path class="s-n" d="M22 48h88v12H22z"/><path class="s-so s-gr2" d="M22 48h34v12H22z"/>`},
 update:{
  version:v=>`<g transform="translate(43 16) scale(.98)" class="${v?'s-maj':''}"><path class="s-m1" d="${S_MG}"/><path class="s-m2" d="${S_BD}"/></g>`,
  channel:v=>`<path class="s-t" d="M10 30h112M10 58h112"/>${[0,1,2,3,4].map(i=>`<path class="${v?'s-b':'s-v'}" d="M${20+i*21} 25h9v10h-9z"/>`).join('')}${[0,2].map(i=>`<path class="${v?'s-v':'s-b'}" d="M${41+i*21} 53h9v10h-9z"/>`).join('')}<path class="s-so s-gl" d="M108 ${v?25:53}h10v10h-10z"/>`,
  restart:()=>`<path class="s-t s-to" d="M88 42a22 22 0 1 1-6.500-15.500M88 18v11H77"/>`}
};
const schema=(sec,id,v)=>`<svg class="schema" viewBox="0 0 132 84" aria-hidden="true">${SCHEMAS[sec]?.[id]?.(v)??''}</svg>`;

/* ---- Grands schémas des réglages, 922 × 176, un par rubrique ----
   Toujours la même coupe à 45° : à gauche l'ordinateur, à droite vous. Ce qui traverse le trait est ce qui passe de l'un à l'autre. */
Object.assign(P,{etoile:'M12 4l2.500 5.200 5.700.8-4.100 4 1 5.700-5.100-2.700-5.100 2.700 1-5.700-4.100-4 5.700-.8z',oeil:'M2.500 12C5 7.800 8.300 6 12 6s7 1.800 9.500 6c-2.500 4.200-5.800 6-9.500 6s-7-1.800-9.500-6zM12 14.800a2.800 2.800 0 1 0 0-5.600 2.800 2.800 0 0 0 0 5.600z',oeilnon:'M2.500 12C5 7.800 8.300 6 12 6s7 1.800 9.500 6c-2.500 4.200-5.800 6-9.500 6s-7-1.800-9.500-6zM5 19L19 5',clavier:'M2.500 6.500h19v11h-19zM5.500 10h1.500M9 10h1.500M12.500 10h1.500M16 10h2.500M7.500 14h9',curseur:'M6 3.500l12.500 10H12l-3.500 6z',loupe:'M10.500 17a6.500 6.500 0 1 0 0-13 6.500 6.500 0 0 0 0 13zM15.200 15.200L20.500 20.500',image:'M3 5h18v14H3zM3 19L14.500 7.500M14.500 5v3',info:'M12 20.500a8.500 8.500 0 1 0 0-17 8.500 8.500 0 0 0 0 17zM12 11v5.500M12 7.300v1.700',nuage:'M7 18.500h10.500a3.700 3.700 0 0 0 .6-7.300 6 6 0 0 0-11.700-1A4.200 4.200 0 0 0 7 18.500z'});
const pic=(n,x,y,s=1,c='s-t')=>`<path class="c-pic ${c}" transform="translate(${x} ${y}) scale(${s})" style="stroke-width:${(1.6/s).toFixed(2)}" d="${P[n]}"/>`;
const mot=(x,y,s,c='',a='start')=>`<text class="c-t ${c}" x="${x}" y="${y}" text-anchor="${a}">${ech(s)}</text>`;
const fil=(a,b,y,c='')=>`<path class="c-f ${c}" d="M${a} ${y}H${b}"/>`;
const SCN={
 son:(v,x)=>{const n=[2,2,6,8,0][v.voies],loin=v.voies===4,h=[[772,22],[884,22],[828,10],[764,60],[892,60],[828,128],[778,118],[878,118]];
  return SC.ec(84,40,104,66,1,SC.img(2.5,2.5,99,61,''))+(loin?SC.onde(204,72,1):SC.croix(210,72))+mot(136,142,loin?x.s.son:x.s.muet,'d','middle')
  +SC.ec(776,34,104,66,1,SC.img(2.5,2.5,99,61))+h.slice(0,n).map(([a,b],i)=>`<g class="s-pl" style="--i:${i}"><path class="s-so" d="M${a-4} ${b-4}h8v8h-8z"/></g>`).join('')
  +(loin?'':fil(236,744,50)+mot(566,42,x.s.son+' '+x.t.v.voies[v.voies]))+fil(744,236,92,v.micro?'r':'off')+mot(566,84,v.micro?x.s.micro:x.s.micOff,v.micro?'':'d')+fil(744,236,134,'off')+mot(566,126,x.s.camera+' '+x.t.v.camera[v.camera]+', '+x.s.camEt,'d')},
 commandes:(v,x)=>['souris','stylet','immersif','manette'].map((k,i)=>{const y=44+i*32,ic=['curseur','stylet','clavier','pad'][i];return pic(ic,862,y-13,1.08,'on')+mot(850,y+5,x.s.vous[k],'','end')+fil(728,304,y,'r')+mot(286,y+5,x.s.recus[k][v[k]],'g','end')}).join(''),
 connexion:(v,x)=>{const d=[.6,2.1,.3,2.4,1.3,2.2];let a=247;return d.map((m,i)=>{const w=m*50,y=20+i*27,g=`<path class="c-b ${i===3?'mi':i>3?'dr':''} s-pl" style="--i:${i}" d="M${a} ${y-6}h${w}v12h-${w}z"/>`+(i<3?mot(a-12,y+5,x.s.etapes[i],'g','end')+mot(a+w+10,y+5,x.nb(m)+' ms','m'):mot(a+w+12,y+5,x.s.etapes[i],'g')+mot(a+w+104,y+5,x.nb(m)+' ms','m'));a+=w;return g}).join('')},
 ecrans:(v,x)=>{const nu=v.virtuel===2;return SC.ec(56,46,84,54,nu,nu?SC.img(2.5,2.5,79,49,''):'')+SC.ec(150,46,84,54,nu,nu?SC.img(2.5,2.5,79,49,''):'')+(nu?'':`<path class="s-c s-ap" d="M262 40h104v66H262z"/>`+SC.img(264.5,42.5,99,61)+mot(314,132,x.s.cree,'g','middle'))+mot(145,132,nu?'':x.s.eteints,'d','middle')
  +fil(nu?248:382,742,64)+SC.ec(776,34,104,66,1,SC.img(2.5,2.5,99,61))+(v.sonpc===2?SC.onde(242,72,1)+'':fil(nu?248:382,742,96,'fin')+mot(566,88,x.s.son)+SC.onde(890,68,1))},
 // Trois places quand l'ordinateur dort : lui, celui qui peut l'appeler (sur la couture), et vous.
 veille:(v,x)=>x.hors?(()=>{const e=x.rv,p=e==='envoi'||e==='attente';return SC.ec(70,44,112,72,e==='ligne',e==='ligne'?SC.img(2.500,2.500,107,67):'')+(e==='ligne'?'':SC.lune(126,82))+mot(126,148,e==='ligne'?x.t.rev.ligne.replace('{c}',x.nom):x.s.veille,e==='ligne'?'g':'d','middle')
  +(x.par?SC.ec(413,48,104,64,1,'<path class="s-so" d="M34 24h36v16H34z"/>')+mot(465,148,x.par,'g','middle')+fil(396,204,80,p?'':e==='ligne'?'fin':'off')+(e==='rien'?SC.croix(300,80):''):'')+(x.par?fil(746,534,80,p||e==='ligne'?'fin':'off'):'')+SC.ec(764,44,112,72,1,SC.img(2.500,2.500,107,67,''))})()
  :SC.ec(120,40,124,78,v.eveille,v.eveille?SC.img(2.5,2.5,119,73):'')+(v.eveille?'':SC.lune(182,80))+mot(182,150,v.eveille?'':x.s.veille,'d','middle')+fil(700,268,78,'r')+mot(566,68,x.s.reveil)+SC.ec(776,42,104,66,1,`<path class="s-so" d="M36 26h32v14H36z"/>`),
 apps:(v,x)=>{const a=x.app;return SC.ec(136,20,176,112,1,a===0?`${[0,1,2].map(i=>`<path class="s-v" d="M10 ${11+i*20}h12v12H10z"/>`).join('')}<path class="s-b" d="M4 101h168v6H4z"/>`:a===1?`<g class="s-ou"><path class="s-i" d="M2.500 2.500h171v107H2.500z"/>${[0,1,2,3].map(i=>`<path class="${i?'s-b':'s-so'}" d="M${14+i*39} 34h31v46H${14+i*39}z"/>`).join('')}</g>`:a===2?`<g class="s-ou"><path class="s-i" d="M2.500 2.500h171v107H2.500z"/><path class="s-b" d="M10 12h36v88H10z"/>${[0,1,2,3,4,5,6,7].map(i=>`<path class="${i?'s-v':'s-so'}" d="M${56+i%4*28} ${14+(i>3)*44}h21v34h-21z"/>`).join('')}</g>`:`<path class="s-p1" d="M58 26h60v56H58z"/><path class="s-t" d="M88 40v28M74 54h28"/>`)
  +mot(224,158,a?x.t.apps.liste[a]:x.s.rien,'g','middle')+fil(720,330,76,'r')+pic(x.kind,772,34,3.4,'on')+mot(812,146,x.dev,'g','middle')},
 invites:(v,x)=>SC.ec(120,40,124,78,1,SC.img(2.5,2.5,119,73))+(v.partage?x.gens.map((g,i)=>{const X=640+i*96;return`<g transform="translate(${X} 62) scale(1.7)">${SC.qui(0,0,'s-p')}</g>`+mot(X,122,g[0],'g','middle')+mot(X,142,x.t.inv.roles[g[1]],'d','middle')}).join('')+(x.gens.length?fil(268,596,78):fil(268,500,78,'off')+mot(640,83,x.t.inv.personne,'d')):SC.croix(510,78)),
 pret:(v,x)=>{const a=[30,60,120,359.9][v.duree],r=36,X=812+r*Math.sin(a*Math.PI/180),Y=80-r*Math.cos(a*Math.PI/180);return SC.ec(120,40,124,78,v.pretok,x.prete?SC.img(2.5,2.5,119,73):'')+`<g transform="translate(182 76) scale(1.7)">${x.prete||!v.pretok?'':SC.cle(-8,0)}</g>`+(v.pretok?fil(268,600,78,x.prete?'':'off'):SC.croix(510,78))+`<g transform="translate(646 58) scale(1.8)">${SC.qui(0,0,x.prete?'s-p':'s-p off')}</g>`+mot(646,128,x.prete?'Sam':'','g','middle')+`<circle class="s-cd" cx="812" cy="80" r="46"/><path class="s-so s-ap" d="M812 80V44A36 36 0 ${a>180?1:0} 1 ${X.toFixed(1)} ${Y.toFixed(1)}Z"/>`+mot(812,152,x.t.v.duree[v.duree],'g','middle')},
 videos:(v,x)=>{const n=[3,6,9,14][v.gardervid];return Array.from({length:14},(_,i)=>`<path class="${i>=14-n?i===13?'s-so':'s-b':'s-v'} s-pl" style="--i:${13-i}" d="M${50+i*24} ${54+i%3*9}h16V118h-16z"/>`).join('')+`<path class="s-t" d="M46 126h340"/>`+mot(386,150,x.s.jours,'d','end')+mot(50,150,x.t.v.gardervid[v.gardervid],'g')+fil(400,720,86,'fin')+SC.ec(752,34,128,82,1,SC.img(2.5,2.5,123,77)+(v.enreg?'<circle class="s-rec" cx="114" cy="13" r="4.500"/>':'')+`<path class="c-lire" d="M52 27v28l24-14z"/>`,0)},
 maj:(v,x)=>`<g transform="translate(150 34) scale(2)">${facettes('h',x.teinte)}<path class="s-pla" d="${S_BD}"/></g>`+mot(198,158,'Station '+x.ver,'g','middle')+`<g transform="translate(720 34) scale(2)"><path class="s-pla" d="${S_MG}"/>${facettes('b',x.teinte)}</g>`+mot(768,158,'Link 0.90','g','middle')+fil(272,694,82,x.cours?'r':'fin')
};
const grandSchema=(id,v,x,nom,moi)=>`<div class="rg-scene" data-sc="${id}"><i class="rg-pl"></i><i class="rg-cr"></i><svg viewBox="0 0 922 176" aria-hidden="true"><path class="c-tr" d="M553 0L377 176"/>${SCN[id](v,x)}</svg><span class="rg-g">${ech(nom)}</span><span class="rg-d">${ech(moi)}</span></div>`;
