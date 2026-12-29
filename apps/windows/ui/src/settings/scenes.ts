// Les grands schémas des réglages, 922 × 176, un par rubrique, dessinés comme dans les maquettes
// (docs/refonte-0.90/cristal/schemas.js). Toujours la même coupe : à gauche l'ordinateur, à droite vous ; ce qui
// traverse le trait est ce qui passe de l'un à l'autre. Du SVG en texte : rien d'autre n'y entre que des noms, échappés.
/* eslint-disable */
import { ICONS } from '../../../../../brand/v3/produits/web/symboles.js'

const ech = (s: unknown) => String(s ?? '').replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`)
export const HALF_TOP = 'M7 0L42.275 0A1.2 1.2 0 0 1 43.123 2.049L2.049 43.123A1.2 1.2 0 0 1 0 42.275L0 7A7 7 0 0 1 7 0Z'
export const HALF_BOTTOM = 'M48 5.725L48 41A7 7 0 0 1 41 48L5.725 48A1.2 1.2 0 0 1 4.877 45.951L45.951 4.877A1.2 1.2 0 0 1 48 5.725Z'
const P = { ...(ICONS as Record<string, string>), curseur: 'M6 3.5l12.5 10H12l-3.5 6z' }
export const pic = (n: string, x: number, y: number, s = 1, c = 's-t') => `<path class="c-pic ${c}" transform="translate(${x} ${y}) scale(${s})" style="stroke-width:${(1.6 / s).toFixed(2)}" d="${(P as Record<string, string>)[n]}"/>`
export const mot = (x: number, y: number, s: unknown, c = '', a = 'start') => `<text class="c-t ${c}" x="${x}" y="${y}" text-anchor="${a}">${ech(s)}</text>`
const SC = {
 // écran posé : x,y = coin, contenu dessiné dedans
 ec(x: any, y: any, w: any, h: any, on: any = 1, c: any = '', pied: any = 1): string {return`<g transform="translate(${x} ${y})"><path class="s-c" d="M0 0h${w}v${h}H0z"/><path class="${on?'s-l':'s-n'}" d="M2.500 2.500h${w-5}v${h-5}H2.500z"/>${c}${pied?`<path class="s-c" d="M${w/2-3} ${h}h6v5h6v2.500h-18v-2.500h6z"/>`:''}</g>`},
 pc(on: any = 1, c: any = ''): string {return SC.ec(8,20,46,32,on,c)},
 ap(on: any = 1, c: any = ''): string {return SC.ec(80,24,44,27,on,c)},
 img(x: any, y: any, w: any, h: any, k: any = 's-ap'): string {return`<g class="${k}"><path class="s-i" d="M${x} ${y}h${w}v${h}h-${w}z"/><path class="s-m" d="M${x} ${y+h}l${w*.32} -${h*.5}l${w*.2} ${h*.28}l${w*.18} -${h*.22}l${w*.3} ${h*.44}z"/><path class="s-so" d="M${x+w*.7} ${y+h*.18}h${h*.18}v${h*.18}h-${h*.18}z"/></g>`},
 onde(x: any, y: any, d: any = 1, k: any = ''): string {return[0,1,2].map(i=>`<path class="s-o ${k}" style="--i:${i}" d="M${x+d*i*6} ${y-4-i*3}q${d*(4+i*2)} ${4+i*3} 0 ${8+i*6}"/>`).join('')},
 lien(k: any = ''): string {return`<path class="s-f ${k}" d="M58 40h18"/>`},
 croix(x: any, y: any): string {return`<path class="s-x" d="M${x-5} ${y-5}l10 10M${x+5} ${y-5}l-10 10"/>`},
 lune(x: any, y: any, k: any = ''): string {return`<path class="s-lu ${k}" d="M${x+7} ${y+3}a7.500 7.500 0 1 1-7-10a6 6 0 0 0 7 10z"/>`},
 app(x: any, y: any, w: any, h: any, on: any = 1, k: any = ''): string {return`<g class="${k}"><path class="${on?'s-b':'s-v'}" d="M${x} ${y}h${w}v${h}h-${w}z"/></g>`},
 qui(x: any, y: any, k: any = 's-p'): string {return`<g class="${k}"><circle cx="${x}" cy="${y}" r="4.600"/><path d="M${x-8} ${y+17}v-4a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v4z"/></g>`},
 cle(x: any, y: any, k: any = ''): string {return`<g class="s-k ${k}"><circle cx="${x}" cy="${y}" r="4"/><path d="M${x+4} ${y}h11v4M${x+11} ${y}v3"/></g>`}
};
const fil = (a: number, b: number, y: number, c = '') => `<path class="c-f ${c}" d="M${a} ${y}H${b}"/>`;
export const SCENES: Record<string, (v: any, x: any) => string> = {
 son:(v,x)=>{const n=[2,2,6,8,0][v.voies],loin=v.voies===4,h=[[772,22],[884,22],[828,10],[764,60],[892,60],[828,128],[778,118],[878,118]];
  return SC.ec(84,40,104,66,1,SC.img(2.5,2.5,99,61,''))+(loin?SC.onde(204,72,1):SC.croix(210,72))+mot(136,142,loin?x.s.son:x.s.muet,'d','middle')
  +SC.ec(776,34,104,66,1,SC.img(2.5,2.5,99,61))+h.slice(0,n).map(([a,b],i)=>`<g class="s-pl" style="--i:${i}"><path class="s-so" d="M${a-4} ${b-4}h8v8h-8z"/></g>`).join('')
  +(loin?'':fil(236,744,50)+mot(566,42,x.s.son+' '+x.t.v.voies[v.voies]))+fil(744,236,92,v.micro?'r':'off')+mot(566,84,v.micro?x.s.micro:x.s.micOff,v.micro?'':'d')+fil(744,236,134,'off')+mot(566,126,x.s.camera+' '+x.t.v.camera[v.camera]+', '+x.s.camEt,'d')},
 commandes:(v,x)=>['souris','stylet','immersif','manette'].map((k,i)=>{const y=44+i*32,ic=['curseur','stylet','clavier','pad'][i];return pic(ic,862,y-13,1.08,'on')+mot(850,y+5,x.s.vous[k],'','end')+fil(728,304,y,'r')+mot(286,y+5,x.s.recus[k][v[k]],'g','end')}).join(''),
 connexion:(v,x)=>{const d: number[]=x.stages,k=Math.min(50,445/d.reduce((a,b)=>a+b,0));let a=247;return d.map((m,i)=>{const w=Math.max(2,m*k),y=20+i*27,g=`<path class="c-b ${i===3?'mi':i>3?'dr':''} s-pl" style="--i:${i}" d="M${a} ${y-6}h${w}v12h-${w}z"/>`+(i<3?mot(a-12,y+5,x.s.etapes[i],'g','end')+mot(a+w+10,y+5,x.nb(m)+' ms','m'):mot(a+w+12,y+5,x.s.etapes[i],'g')+mot(a+w+104,y+5,x.nb(m)+' ms','m'));a+=w;return g}).join('')},
 ecrans:(v,x)=>{const nu=v.virtuel===2;return SC.ec(56,46,84,54,nu,nu?SC.img(2.5,2.5,79,49,''):'')+SC.ec(150,46,84,54,nu,nu?SC.img(2.5,2.5,79,49,''):'')+(nu?'':`<path class="s-c s-ap" d="M262 40h104v66H262z"/>`+SC.img(264.5,42.5,99,61)+mot(314,132,x.s.cree,'g','middle'))+mot(145,132,nu?'':x.s.eteints,'d','middle')
  +fil(nu?248:382,742,64)+SC.ec(776,34,104,66,1,SC.img(2.5,2.5,99,61))+(v.sonpc===2?SC.onde(242,72,1)+'':fil(nu?248:382,742,96,'fin')+mot(566,88,x.s.son)+SC.onde(890,68,1))},
 // Trois places quand l'ordinateur dort : lui, celui qui peut l'appeler (sur la couture), et vous.
 veille:(v,x)=>x.hors?(()=>{const e=x.rv,p=e==='envoi'||e==='attente';return SC.ec(70,44,112,72,e==='ligne',e==='ligne'?SC.img(2.500,2.500,107,67):'')+(e==='ligne'?'':SC.lune(126,82))+mot(126,148,e==='ligne'?x.t.rev.ligne.replace('{c}',x.nom):x.s.veille,e==='ligne'?'g':'d','middle')
  +(x.par?SC.ec(413,48,104,64,1,'<path class="s-so" d="M34 24h36v16H34z"/>')+mot(465,148,x.par,'g','middle')+fil(396,204,80,p?'':e==='ligne'?'fin':'off')+(e==='rien'?SC.croix(300,80):''):'')+(x.par?fil(746,534,80,p||e==='ligne'?'fin':'off'):'')+SC.ec(764,44,112,72,1,SC.img(2.500,2.500,107,67,''))})()
  :SC.ec(120,40,124,78,v.eveille,v.eveille?SC.img(2.5,2.5,119,73):'')+(v.eveille?'':SC.lune(182,80))+mot(182,150,v.eveille?'':x.s.veille,'d','middle')+fil(700,268,78,'r')+mot(566,68,x.s.reveil)+SC.ec(776,42,104,66,1,`<path class="s-so" d="M36 26h32v14H36z"/>`),
 apps:(v,x)=>{const a=x.app;return SC.ec(136,20,176,112,1,a===0?`${[0,1,2].map(i=>`<path class="s-v" d="M10 ${11+i*20}h12v12H10z"/>`).join('')}<path class="s-b" d="M4 101h168v6H4z"/>`:a===1?`<g class="s-ou"><path class="s-i" d="M2.500 2.500h171v107H2.500z"/>${[0,1,2,3].map(i=>`<path class="${i?'s-b':'s-so'}" d="M${14+i*39} 34h31v46H${14+i*39}z"/>`).join('')}</g>`:a===2?`<g class="s-ou"><path class="s-i" d="M2.500 2.500h171v107H2.500z"/><path class="s-b" d="M10 12h36v88H10z"/>${[0,1,2,3,4,5,6,7].map(i=>`<path class="${i?'s-v':'s-so'}" d="M${56+i%4*28} ${14+(i>3?44:0)}h21v34h-21z"/>`).join('')}</g>`:`<path class="s-p1" d="M58 26h60v56H58z"/><path class="s-t" d="M88 40v28M74 54h28"/>`)
  +mot(224,158,a?x.t.apps.liste[a]:x.s.rien,'g','middle')+fil(720,330,76,'r')+pic(x.kind,772,34,3.4,'on')+mot(812,146,x.dev,'g','middle')},
 invites:(v,x)=>SC.ec(120,40,124,78,1,SC.img(2.5,2.5,119,73))+(v.partage?x.gens.map((g: any,i: number)=>{const X=640+i*96;return`<g transform="translate(${X} 62) scale(1.7)">${SC.qui(0,0,'s-p')}</g>`+mot(X,122,g[0],'g','middle')+mot(X,142,x.t.inv.roles[g[1]],'d','middle')}).join('')+(x.gens.length?fil(268,596,78):fil(268,500,78,'off')+mot(640,83,x.t.inv.personne,'d')):SC.croix(510,78)),
 pret:(v,x)=>{const a=[30,60,120,359.9][v.duree],r=36,X=812+r*Math.sin(a*Math.PI/180),Y=80-r*Math.cos(a*Math.PI/180);return SC.ec(120,40,124,78,v.pretok,x.prete?SC.img(2.5,2.5,119,73):'')+`<g transform="translate(182 76) scale(1.7)">${x.prete||!v.pretok?'':SC.cle(-8,0)}</g>`+(v.pretok?fil(268,600,78,x.prete?'':'off'):SC.croix(510,78))+`<g transform="translate(646 58) scale(1.8)">${SC.qui(0,0,x.prete?'s-p':'s-p off')}</g>`+mot(646,128,x.prete?x.ami:'','g','middle')+`<circle class="s-cd" cx="812" cy="80" r="46"/><path class="s-so s-ap" d="M812 80V44A36 36 0 ${a>180?1:0} 1 ${X.toFixed(1)} ${Y.toFixed(1)}Z"/>`+mot(812,152,x.t.v.duree[v.duree],'g','middle')},
 videos:(v,x)=>{const n=[3,6,9,14][v.gardervid];return Array.from({length:14},(_,i)=>`<path class="${i>=14-n?i===13?'s-so':'s-b':'s-v'} s-pl" style="--i:${13-i}" d="M${50+i*24} ${54+i%3*9}h16V118h-16z"/>`).join('')+`<path class="s-t" d="M46 126h340"/>`+mot(386,150,x.s.jours,'d','end')+mot(50,150,x.t.v.gardervid[v.gardervid],'g')+fil(400,720,86,'fin')+SC.ec(752,34,128,82,1,SC.img(2.5,2.5,123,77)+(v.enreg?'<circle class="s-rec" cx="114" cy="13" r="4.500"/>':'')+`<path class="c-lire" d="M52 27v28l24-14z"/>`,0)},
 maj:(v,x)=>x.marks[0]+mot(198,158,'Station '+x.ver,'g','middle')+x.marks[1]+mot(768,158,'Link '+x.link,'g','middle')+fil(272,694,82,x.cours?'r':'fin')
};

export const WINDOWS = [['<path class="s-l" d="M5 5h74v44H5z"/><path class="s-v" d="M14 11h40v26H14z"/><path class="s-i" d="M14 11h54v32H14z"/><path class="s-f" d="M14 11h54v32H14zM68 37v6h-6"/>'],['<path class="s-l" d="M5 5h74v44H5z"/><path class="s-i" d="M14 11h54v32H14z"/><path class="s-c" d="M24 18h36v19H24z"/><path class="s-so" d="M43 28h12v5H43z"/><path class="s-t" d="M29 23h20"/>'],['<path class="s-l" d="M5 5h74v44H5z"/><path class="s-i" d="M5 5h74v44H5z"/><path class="s-f" d="M12 20v-8h8M72 34v8h-8"/>']].map(([d]) => `<svg viewBox="0 0 84 54" aria-hidden="true">${d}</svg>`)
