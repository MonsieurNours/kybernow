#!/usr/bin/env node
// La planche : ce que brand/v3 produit, comparé aux maquettes dans le même
// Chrome, aplats, tracés et instants d'animation compris. Écrit
// brand/v3/planche/ : une page (index.html), ses images et releve.json.
//
//   node brand/v3/tools/planche.mjs
//
// Chaque groupe est dessiné deux fois au même endroit, par les fonctions des
// maquettes (cristal/*.js) puis avec les fichiers produits ; l'écart est
// mesuré pixel par pixel. Seuil : 8 niveaux sur 255, au-delà du bruit de
// lissage de Chrome entre un SVG posé dans la page et la même image chargée.
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { chrome, servir } from "./chrome.mjs";
import { ETATS, ETATS_EN, TAILLES } from "./icones-systeme.mjs";
import { J, RACINE, T, TEINTES, TOUTES_TEINTES, V3, entrees, kebab, logo } from "./source.mjs";

const OUT = join(V3, "planche"), P = "/brand/v3/produits/", THEMES = ["dark", "light"], FOND = J.colors.background;
const zone = (theme, teinte = "spectre") => ({ m: `class="${theme === "dark" ? "nuit" : ""}" data-teinte="${teinte}"`, p: `data-theme="${theme}" data-tint="${teinte}"` });

/** Un groupe : { titre, note, densite, l, h, cases: [{ x, y, l, h, m, p }] } ; m et p : le HTML de la maquette et le nôtre. */
function grille(cases, colonnes, l, h) {
  return { l: colonnes * l, h: Math.ceil(cases.length / colonnes) * h, cases: cases.map((c, i) => ({ ...c, x: (i % colonnes) * l, y: Math.floor(i / colonnes) * h, l, h })) };
}
const fond = (theme, contenu, attr = "") => `<div ${attr} style="position:absolute;inset:0;background:${FOND[theme]}">${contenu}</div>`;
const a = (x, y, contenu, plus = "") => `<div style="position:absolute;left:${x}px;top:${y}px;line-height:0;${plus}">${contenu}</div>`;

/** Une image à une position fractionnaire : dans un SVG, Chrome ne la cale pas au pixel. */
const image = (l, h, x, y, w, H, src) => `<svg style="position:absolute;left:0;top:0" width="${l}" height="${h}"><image href="${P}${src}" x="${x}" y="${y}" width="${w}" height="${H}"/></svg>`;

const GROUPES = {
  couleurs: { titre: "Couleurs", note: "Chaque variable de la maquette à côté de celle de web/kybernow.css, en sombre puis en clair : Spectre, Glacier, Rubis.", densite: 1,
    ...grille(THEMES.flatMap((th) => TOUTES_TEINTES.flatMap((t) => [...entrees(J.colors), ...entrees(J.tints[t])].filter(([, v]) => v.css).map(([k, v]) => { const z = zone(th, t); return {
      nom: `${k} ${t} ${th}`, m: `<div ${z.m} style="position:absolute;inset:0"><i style="position:absolute;inset:0;background:var(--${v.css})"></i></div>`, p: `<div ${z.p} style="position:absolute;inset:0"><i style="position:absolute;inset:0;background:var(--kn-${kebab(k)})"></i></div>` }; }))), 20, 46, 46) },
  symboles: { titre: "Symboles", note: "Station, Link, Share et Admin, à 96 points. Celui d'Admin est comparé dans un logo, où la maquette l'assombrit.", densite: 2,
    ...grille(THEMES.flatMap((th) => TEINTES.flatMap((t) => ["station", "link", "share", "admin"].map((p) => { const z = zone(th, t), c = 96; return { nom: `${p} ${t} ${th}`,
      m: fond(th, a(12, 12, `@{${p === "admin" ? `logo('admin','${t}').replace(/<span aria-hidden[\\s\\S]*$/,'</span>').replace('class="logo','style="font-size:${c / J.logo.mark}px;gap:0" class="logo')` : `symbole('${p}','${t}')`}}`, p === "admin" ? `margin:${-J.logo.markInset * c}px 0 0 ${-J.logo.markInset * c}px` : `font-size:${c}px`), z.m),
      p: fond(th, a(12, 12, `<img src="${P}svg/symboles/${p}-${t}-${th}.svg" width="${c}" height="${c}">`)) }; }))), 8, 120, 120) },
  logos: { titre: "Logos", note: "Nom de 40 points, puis de 20 points, où l'étiquette reste à 9. Le texte de la maquette est écrit par Chrome, le nôtre est en contours : restent le lissage des lettres et le calage de la maquette au pixel, moins d'un demi-point.", densite: 2,
    ...grille([40, 20].flatMap((corps) => THEMES.flatMap((th) => TEINTES.flatMap((t) => ["station", "link", "share", "admin"].map((p) => { const z = zone(th, t), v = logo(p, corps).vue; return { nom: `${p} ${t} ${th} ${corps}`,
      m: fond(th, a(14, 14, `@{logo('${p}','${t}').replace('class="logo','style="font-size:${corps}px" class="logo')}`, `color:${J.colors.text[th]};line-height:1`), z.m),
      p: fond(th, image(330, 84, 14 + v[0], 14 + v[1], v[2], v[3], `svg/logos/${p}-${t}-${th}${corps === 20 ? "-petit" : ""}.svg`)) }; })))), 4, 330, 84) },
  icones: { titre: "Icônes d'app", note: "La tuile de la maquette (yApp) contre l'icône vectorielle à 200 points, puis contre les PNG à leur taille réelle. À ces tailles-là, Chrome cale le symbole de la maquette au pixel entier : le nôtre est à sa place exacte, à moins d'un demi-pixel.", densite: 1,
    ...grille(["station", "link"].flatMap((p) => [200, 128, 64, 48, 32, 16].map((n) => n === 200 ? { nom: `${p} ${n}`, m: fond("light", a(8, 8, `@{yApp('${p}',200)}`)), p: fond("light", image(216, 216, 8, 8, 200, 200, `svg/icones-app/${p}.svg`)) } : ({ nom: `${p} ${n}`, m: fond("light", a(8, 8, `@{yApp('${p}',${n})}`)), p: fond("light", a(8, 8, `<img src="${P}icones-app/png/${p}-${n}.png" width="${n}" height="${n}">`)) }))), 6, 216, 216) },
  systeme: { titre: "Icônes près de l'horloge", note: "Les 70 tracés à leur taille réelle, un pixel pour un pixel : Station puis Link, sept états, cinq tailles.", densite: 1,
    ...grille(["station", "link"].flatMap((p) => TAILLES.flatMap((n) => ETATS.map((e) => ({ nom: `${p} ${ETATS_EN[e]} ${n}`, m: fond("dark", a(4, 4, `@{Yic.svg(${n},'${p}','${e}')}`, "color:#fff")), p: fond("dark", a(4, 4, `<img src="${P}icones-systeme/rust/masques/${p}-${ETATS_EN[e]}-${n}.png" width="${n}" height="${n}">`)) })))), 14, 40, 40) },
  pictos: { titre: "Pictos", note: "Les pictos des maquettes, y compris ceux du panneau près de l'horloge et de la session, à 24 points.", densite: 2,
    ...grille(Object.keys(T.pictos.traces).map((k) => { const de = (o) => Object.entries(o).find(([, v]) => v === k)?.[0] ?? "", s = de(T.pictosSession), y = de(T.pictosMenu); return { nom: k,
      m: fond("light", a(8, 8, `@{(()=>{const d=P['${k}']||YP_['${y}']||SP_['${s}'];return '<svg class="pic" viewBox="0 0 24 24"><path d="'+d+'"/></svg>'})()}`, `font-size:${24 / 1.32}px;color:#000`)), p: fond("light", a(8, 8, `<img src="${P}svg/pictos/${k}.svg" width="24" height="24">`)) }; }), 20, 40, 40) },
  stele: { titre: "Stèle des consoles", note: "La petite stèle, allumée puis éteinte, en sombre puis en clair, à 250 points.", densite: 2,
    ...grille(THEMES.flatMap((th) => [true, false].map((on) => ({ nom: `${on ? "allumée" : "éteinte"} ${th}`, m: fond(th, a(15, 15, `@{stelePetite_(${on})}`, "font-size:250px"), zone(th).m), p: fond(th, a(15, 15, `<img src="${P}stele/petite-${on ? "allumee" : "eteinte"}-${th === "dark" ? "nuit" : "jour"}.webp" width="150" height="250">`)) }))), 4, 180, 280) },
  demarrage: { titre: "Image fixe du démarrage", note: "Le bloc éteint de la maquette (Bloc) et l'image produite : iPhone en clair et en sombre, iPad en clair et en sombre.", densite: 2, bloc: true,
    ...grille([["iphone", "light"], ["iphone", "dark"], ["ipad", "light"], ["ipad", "dark"]].map(([d, th]) => { const c = J.startup.images[d].block; return { nom: `${d} ${th}`, m: `<div class="b_ ${th === "dark" ? "nuit" : ""}" data-c="${c}" data-n="${th}" style="position:absolute;inset:0;background:${FOND[th]}"></div>`, p: fond(th, a((240 - c) / 2, (240 - c) / 2, `<img src="${P}demarrage/apple/Launch.xcassets/LaunchBlock.imageset/${d}-${th === "dark" ? "sombre" : "clair"}@2x.png" width="${c}" height="${c}">`)) }; }), 4, 240, 240) },
  mouvement: { titre: "Mouvement", note: "Un panneau de 300 × 200 qui s'ouvre, à 10, 25, 50 et 75 % du temps, depuis une commande au-dessus puis depuis une commande en bas à droite ; puis sa fermeture. La maquette et web/mouvement.js.", densite: 2,
    ...grille([["haut", "ouvre"], ["bas", "ouvre"], ["haut", "ferme"]].flatMap(([de, g]) => [0.1, 0.25, 0.5, 0.75].map((t) => ({ nom: `${g} ${de} ${t}`, geste: { de, g, t } }))), 4, 332, 232) },
};

/** La surface d'essai du groupe « mouvement », dessinée pareil des deux côtés. */
const PANNEAU = `<div style="position:absolute;inset:0;background:#05070A"></div><div class="essai" style="position:absolute;left:16px;top:16px;width:300px;height:200px;background:#0E141A;border-radius:14px">${[[16, 16, 160, 18], [16, 50, 268, 40], [16, 98, 268, 40], [16, 150, 120, 34]].map(([x, y, l, h]) => `<i style="position:absolute;left:${x}px;top:${y}px;width:${l}px;height:${h}px;border-radius:6px;background:#2B3742"></i>`).join("")}</div>`;

const pct = (v) => String(v).replace(".", ",") + " %";
const page = (r) => `<!doctype html>
<html lang="fr" data-theme="dark" data-tint="spectre">
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>KyberNow 0.90 · socle comparé aux maquettes</title>
<link rel="stylesheet" href="../produits/web/kybernow.css">
<style>@font-face{font-family:Archivo;src:url(../fonts/web/Archivo-wdth-wght.woff2);font-weight:100 900;font-stretch:62% 125%}@font-face{font-family:'Martian Mono';src:url(../fonts/web/MartianMono-wdth-wght.woff2);font-weight:100 800;font-stretch:75% 112.5%}
body{margin:0;padding:48px 40px 64px;background:var(--kn-background);color:var(--kn-text);font:400 16px/1.45 var(--kn-font-text)}h1,h2{margin:0;font-weight:640;font-stretch:125%;letter-spacing:-.018em;line-height:1.06}h1{font-size:40px;margin:28px 0 12px}h2{font-size:24px}p{margin:8px 0 0;max-width:72ch;color:var(--kn-text-second)}
section{margin-top:48px;padding-top:28px;border-top:1px solid var(--kn-line)}.m{font:400 13px/1.5 var(--kn-font-mono);color:var(--kn-muted)}.t{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:20px;margin-top:20px}figure{margin:0}img{display:block;max-width:100%;height:auto}.t img{width:100%;border-radius:10px;outline:1px solid var(--kn-line)}figcaption{margin-top:10px;font-weight:600;font-size:14px}</style>
<img src="../produits/svg/logos/kybernow-spectre-dark.svg" style="height:40px" alt="KyberNow">
<h1>Le socle, à côté des maquettes</h1>
<p>À gauche, ce que dessinent les maquettes validées ; au milieu, les fichiers produits par brand/v3 ; à droite, l'écart, multiplié par quatre. Tout est tracé par le même Chrome. « Hors seuil » : part des pixels de la case la plus éloignée qui diffèrent de plus de 8 niveaux sur 255.</p>
${Object.entries(GROUPES).map(([id, g]) => `<section><h2>${g.titre}</h2><p>${g.note}</p><p class="m">${r[id].cases} cases · écart le plus grand ${r[id].max} / 255 · hors seuil ${pct(r[id].horsSeuil)}</p>
<div class="t">${[["maquette", "Maquette"], ["produit", "Produit"], ["ecart", "Écart"]].map(([f, n]) => `<figure><a href="${id}-${f}.png"><img src="${id}-${f}.png" alt="${g.titre}, ${n.toLowerCase()}"></a><figcaption>${n}</figcaption></figure>`).join("")}</div></section>`).join("\n")}
</html>
`;

rmSync(OUT, { recursive: true, force: true }); mkdirSync(OUT, { recursive: true });
// Tracé par le processeur : la couverture exacte de chaque pixel. Le tracé par la carte graphique l'arrondit au quart et
// ferait passer cet arrondi pour un écart.
const s = await servir(RACINE), c = await chrome(["--disable-gpu-rasterization"]);
try {
  const p = await c.page(1400, 1200);
  await p.va(s.url + "/docs/refonte-0.90/cristal/index.html");
  // Les polices du dépôt à la place de celles du réseau : mêmes mesures (contours.json), et la planche marche hors ligne.
  await p.js(`(async()=>{document.querySelectorAll('link[href*=googleapis],link[href*=gstatic]').forEach(l=>l.remove());const st=document.createElement('style');
    st.textContent="@font-face{font-family:Archivo;src:url(/brand/v3/fonts/Archivo-wdth-wght.ttf);font-weight:100 900;font-stretch:62% 125%}@font-face{font-family:'Martian Mono';src:url(/brand/v3/fonts/MartianMono-wdth-wght.ttf);font-weight:100 800;font-stretch:75% 112.5%}#zone{position:absolute;left:0;top:0;z-index:99999;background:#888}#zone>div{position:absolute;overflow:hidden}";
    document.head.append(st);document.documentElement.classList.remove('sombre');document.documentElement.removeAttribute('data-theme');for(const e of document.querySelectorAll('.scene,#coque'))e.style.display='none';
    const l=document.createElement('link');l.rel='stylesheet';l.href='${P}web/kybernow.css';document.head.append(l);await new Promise(r=>l.onload=r);document.documentElement.setAttribute('data-theme','light');
    const src=await(await fetch('/docs/refonte-0.90/cristal/barre.js')).text(),ses=await(await fetch('/docs/refonte-0.90/cristal/session.js')).text();
    window.stelePetite_=on=>\`<i class="g-ps \${on?'':'eteint'}" style="font-size:inherit"><i></i><i></i></i>\`;window.YP_=eval('('+src.match(/const YP=(\\{.*?\\});/s)[1]+')');window.SP_=eval('('+ses.match(/const SP=(\\{.*?\\});?\\nconst ic=/s)[1]+')');
    window.N=await import('${P}web/mouvement.js');const z=document.createElement('div');z.id='zone';document.body.append(z);
    for(const f of ['480 40px Archivo','720 40px Archivo','500 10px "Martian Mono"'])await document.fonts.load(f);return 1})()`);
  const releve = {};
  for (const [id, g] of Object.entries(GROUPES)) {
    await p.taille(Math.max(1400, g.l), Math.max(1200, g.h), g.densite);
    const vue = async (cote) => {
      await p.js(`(async()=>{const z=document.getElementById('zone');z.style.width='${g.l}px';z.style.height='${g.h}px';const C=${JSON.stringify(g.cases.map((k) => [k.x, k.y, k.l, k.h, k.geste ? "" : k[cote], k.geste ?? null]))};
        z.innerHTML='';for(const[x,y,l,h,t,geste]of C){const d=document.createElement('div');d.style.cssText='left:'+x+'px;top:'+y+'px;width:'+l+'px;height:'+h+'px';z.append(d);
          if(!geste){let h='',i=0;const s=t;while(i<s.length){const j=s.indexOf('@{',i);if(j<0){h+=s.slice(i);break}h+=s.slice(i,j);let n=1,k=j+2;while(n){if(s[k]==='{')n++;if(s[k]==='}')n--;k++}h+=eval(s.slice(j+2,k-1));i=k}d.innerHTML=h;continue}
          d.innerHTML=${JSON.stringify(PANNEAU)};d.className='nuit';d.dataset.theme='dark';const e=d.querySelector('.essai'),r=e.getBoundingClientRect(),b=geste.de==='haut'?{left:r.left+40,right:r.left+76,top:r.top-30,bottom:r.top-6}:{left:r.right-30,right:r.right+6,top:r.bottom+4,bottom:r.bottom+30};
          const M=${cote === "m"}?{o:()=>Mouv.ouvre(e,{depuis:b,co:16}),f:()=>Mouv.ferme(e,{vers:b,co:16})}:{o:()=>N.open(e,{from:b,chamfer:16}),f:()=>N.close(e,{to:b,chamfer:16})};
          geste.g==='ouvre'?M.o():M.f();const A=e.getAnimations({subtree:true}),D=A.find(q=>q.effect.target===e).effect.getComputedTiming().duration;A.forEach(q=>{q.pause();q.currentTime=D*geste.t})}
        for(const b of z.querySelectorAll('.b_'))new Bloc(b,{nuit:b.dataset.n==='dark',fixe:true,etat:'eteint',v:{x:120,y:120,s:+b.dataset.c,feu:0,ouv:0}}).taille();
        await Promise.all([...z.querySelectorAll('img')].filter(i=>i.getAttribute('src')).map(i=>i.decode()));if(z.querySelector('.g-ps,.b_'))await new Promise(r=>setTimeout(r,900));await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));return 1})()`);
      return p.photo({ x: 0, y: 0, width: g.l, height: g.h });
    };
    const m = await vue("m"), q = await vue("p");
    writeFileSync(join(OUT, id + "-maquette.png"), m); writeFileSync(join(OUT, id + "-produit.png"), q);
    // Mesure dans la page : écart le plus grand et part de pixels au-delà du seuil, case par case.
    const r = JSON.parse(await p.js(`(async()=>{const im=async n=>{const i=new Image;i.src='/brand/v3/planche/${id}-'+n+'.png?'+Math.random();await i.decode();const c=document.createElement('canvas');c.width=i.width;c.height=i.height;const x=c.getContext('2d',{willReadFrequently:true});x.drawImage(i,0,0);return x},A=await im('maquette'),B=await im('produit');
      const W=A.canvas.width,H=A.canvas.height,O=document.createElement('canvas');O.width=W;O.height=H;const o=O.getContext('2d'),I=o.createImageData(W,H),R=[];
      for(const[x,y,l,h,nom]of ${JSON.stringify(g.cases.map((k) => [k.x * g.densite, k.y * g.densite, k.l * g.densite, k.h * g.densite, k.nom]))}){const a=A.getImageData(x,y,l,h).data,b=B.getImageData(x,y,l,h).data;let max=0,n=0,som=0;
        for(let i=0;i<a.length;i+=4){const d=Math.max(Math.abs(a[i]-b[i]),Math.abs(a[i+1]-b[i+1]),Math.abs(a[i+2]-b[i+2]));max=Math.max(max,d);som+=d;if(d>8)n++;const j=((y+(i/4/l|0))*W+x+(i/4%l))*4,v=Math.min(255,d*4);I.data[j]=v;I.data[j+1]=v>120?v-120:0;I.data[j+2]=60;I.data[j+3]=255}
        R.push([nom,max,+(n/(l*h)*100).toFixed(3),+(som/(l*h)).toFixed(3)])}
      o.putImageData(I,0,0);window.E=O.toDataURL('image/png').slice(22);return JSON.stringify(R)})()`));
    const n = await p.js("E.length"); let e = ""; for (let i = 0; i < n; i += 1 << 20) e += await p.js(`E.slice(${i},${i + (1 << 20)})`);
    writeFileSync(join(OUT, id + "-ecart.png"), Buffer.from(e, "base64"));
    releve[id] = { cases: r.length, max: Math.max(...r.map((x) => x[1])), horsSeuil: Math.max(...r.map((x) => x[2])), moyen: +(r.reduce((k, x) => k + x[3], 0) / r.length).toFixed(3), pires: [...r].sort((x, y) => y[2] - x[2] || y[1] - x[1]).slice(0, 3) };
    console.log(id, JSON.stringify(releve[id]));
  }
  if (p.erreurs.length) throw new Error(p.erreurs.join("\n"));
  writeFileSync(join(OUT, "releve.json"), JSON.stringify(releve, null, 1) + "\n");
  writeFileSync(join(OUT, "index.html"), page(releve));
  const f = await c.page(1400, 1000);
  await f.va(s.url + "/brand/v3/planche/index.html");
  await f.js("document.fonts.ready.then(()=>Promise.all([...document.images].map(i=>i.decode()))).then(()=>1)");
  const h = await f.js("document.documentElement.scrollHeight");
  await f.taille(1400, h);
  writeFileSync(join(OUT, "planche.png"), await f.photo({ x: 0, y: 0, width: 1400, height: h }));
} finally { await c.fermer(); s.fermer(); }
