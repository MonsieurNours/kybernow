#!/usr/bin/env node
// Les images de brand/v3/produits : icônes d'app et icônes près de l'horloge en
// PNG, ICO, ICNS, jeux d'images de Xcode, couches de tvOS, icônes de webOS.
// Tracées par Chrome depuis les mêmes SVG que les maquettes ; `iconutil`
// (macOS) assemble les ICNS. Node 22 ou plus, aucun paquet.
//
//   node brand/v3/tools/images.mjs
//
// produits/empreintes.json garde l'empreinte de ce qui décide des images
// (source, émetteurs) et de chaque image : les essais disent, sans Chrome, si
// elles ne sont plus à jour ou si l'une a été retouchée.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chrome } from "./chrome.mjs";
import { iconeApp, logoSvg } from "./emet/svg.mjs";
import { chemin, ETATS, ETATS_EN, TAILLES } from "./icones-systeme.mjs";
import { J, S, TEINTES, V3, formes, nb, svg, svgFormes } from "./source.mjs";

const PRODUITS = join(V3, "produits");
const sha = (b) => createHash("sha256").update(b).digest("hex").slice(0, 16);
/** Ce qui décide des images : la source et le dessin, pas la mise en page des autres produits. */
const ENTREES = ["source/jetons.json", "source/traces.json", "source/contours.json", "tools/source.mjs", "tools/icones-systeme.mjs", "tools/emet/svg.mjs", "tools/images.mjs"];
export const empreintesEntrees = () => Object.fromEntries(ENTREES.map((f) => [f, sha(readFileSync(join(V3, f)))]));
export const empreinte = (f) => sha(readFileSync(join(PRODUITS, f)));

// ── Dessins composés ────────────────────────────────────────────────────────

const SOMBRE = { spectre: formes("link", "spectre", "dark") };
const fond = (l, h) => `<defs><linearGradient id="t" gradientUnits="userSpaceOnUse" x1="${(l - h) / 2}" y1="0" x2="${(l + h) / 2}" y2="${h}"><stop offset="0" stop-color="${J.fixed.tileTop.value}"/><stop offset="1" stop-color="${J.fixed.tileBottom.value}"/></linearGradient></defs><rect width="${l}" height="${h}" fill="url(#t)"/>`;
/** L'axe du dégradé d'un fond, et d'une tuile : pour reposer ses couleurs exactes (voir T, plus bas). */
const axeFond = (l, h) => [(l - h) / 2, 0, (l + h) / 2, h];
const axeTuile = (n, marge = 0) => [n * marge, n * marge, n * (1 - marge), n * (1 - marge)];
const uni = (l, h) => `<rect width="${l}" height="${h}" fill="${J.colors.background.dark}"/>`;
/** Le symbole de `cote` points, au centre de l × h. */
const symbole = (l, h, cote, f = SOMBRE.spectre) => { const s = cote / S.vue[2]; return `<g transform="translate(${nb((l - cote) / 2 - S.vue[0] * s)} ${nb((h - cote) / 2 - S.vue[1] * s)}) scale(${nb(s, 5)})">${svgFormes(f)}</g>`; };
const cadre = (l, h, corps) => svg(`0 0 ${l} ${h}`, corps, "", ` width="${l}" height="${h}"`);
/** Le logo de Link, étiquette comprise, de `large` points de large au centre de l × h. */
function logoAu(l, h, large) {
  const s = logoSvg("link", "spectre", "dark", 100), [x, y, w, H] = s.match(/viewBox="([^"]+)"/)[1].split(" ").map(Number), k = large / w;
  return `<g transform="translate(${nb((l - large) / 2 - x * k)} ${nb((h - H * k) / 2 - y * k)}) scale(${nb(k, 5)})">${s.replace(/^[\s\S]*?<\/title>/, "").replace(/<\/svg>\s*$/, "")}</g>`;
}
const systeme = (n, p, e, couleur) => `<svg xmlns="http://www.w3.org/2000/svg" width="${n}" height="${n}" viewBox="0 0 ${n} ${n}"><path fill="${couleur}" fill-rule="evenodd" d="${chemin(n, p, e)}"/></svg>`;

// ── Commandes ───────────────────────────────────────────────────────────────

const TAILLES_ICO = [16, 20, 24, 32, 40, 48, 64, 128, 256];
/** Tailles d'icône demandées par Windows à 100, 125, 150, 200, 250, 300 et 400 % : chacune un multiple entier d'une taille tracée. */
const TAILLES_BARRE = [[16, 1], [20, 1], [24, 1], [32, 1], [20, 2], [24, 2], [32, 2]];
/** Gabarit d'Apple pour une icône de Mac : la tuile occupe 824 points sur 1024. */
const MARGE_MAC = 100 / 1024;

const png = {};   // fichier → { svg, l, h, opaque }
const ico = {};   // fichier → [svg, taille][]
const icns = {};  // fichier → produit
const textes = {}; // Contents.json et icon.json
const json = (o) => JSON.stringify(o, null, 2) + "\n";
const INFO = { author: "xcode", version: 1 };
const carre = (f, s, n, opaque = false, axe) => { png[f] = { svg: s, l: n, h: n, opaque, axe }; };

for (const p of ["station", "link", "share", "admin"]) for (const n of [16, 32, 48, 64, 128, 256, 512]) carre(`icones-app/png/${p}-${n}.png`, iconeApp(p, n), n, false, axeTuile(n));
for (const p of ["station", "link"]) {
  ico[`icones-app/windows/${p}.ico`] = TAILLES_ICO.map((n) => [iconeApp(p, n), n]);
  icns[`icones-app/mac/${p}.icns`] = p;
  // Linux : thème hicolor, à côté du SVG.
  const id = p === "station" ? "fr.leslignesclaires.kybernow.station" : "fr.leslignesclaires.kybernow";
  for (const n of [48, 64, 128, 256]) carre(`linux/icons/hicolor/${n}x${n}/apps/${id}.png`, iconeApp(p, n), n, false, axeTuile(n));
  for (const e of ETATS) {
    const nom = `${p}-${ETATS_EN[e]}`;
    for (const n of TAILLES) carre(`icones-systeme/rust/masques/${nom}-${n}.png`, systeme(n, p, e, "#FFFFFF"), n);
    for (const [theme, couleur] of [["barre-sombre", "#FFFFFF"], ["barre-claire", "#000000"]])
      ico[`icones-systeme/windows/${theme}/${nom}.ico`] = TAILLES_BARRE.map(([n, k]) => [systeme(n, p, e, couleur), n, k]);
    // Mac : 18 points, image modèle (le système la teinte). Le jeu d'images pour Xcode, et les mêmes fichiers pour NSImage(named:).
    const jeu = `icones-systeme/mac/MenuBar.xcassets/${nom}.imageset`;
    for (const [k, suf] of [[1, ""], [2, "@2x"]]) {
      png[`${jeu}/${nom}${suf}.png`] = { svg: systeme(18, p, e, "#000000"), l: 18, h: 18, k };
      png[`icones-systeme/mac/modeles/${nom}Template${suf}.png`] = { svg: systeme(18, p, e, "#000000"), l: 18, h: 18, k };
    }
    textes[`${jeu}/Contents.json`] = json({ images: [{ filename: `${nom}.png`, idiom: "mac", scale: "1x" }, { filename: `${nom}@2x.png`, idiom: "mac", scale: "2x" }], info: INFO, properties: { "template-rendering-intent": "template" } });
  }
}
textes["icones-systeme/mac/MenuBar.xcassets/Contents.json"] = json({ info: INFO });

// Mac et iPhone, iPad : Icon Composer, à plat ; le système découpe la tuile et pose son bord.
{
  const d = "icones-app/apple/AppIcon.icon/", c = 1024, k = J.tile.mark, f = SOMBRE.spectre, couche = (l) => cadre(c, c, symbole(c, c, c * k, l));
  const noms = { "platre.svg": f.filter((x) => x.fond && !x.bord && !x.dessous), "cristal.svg": f.filter((x) => x.bord || x.dessous), "trait.svg": f.filter((x) => x.couleur) };
  for (const [n, l] of Object.entries(noms)) textes[`${d}Assets/${n}`] = couche(l);
  const srgb = (h) => "srgb:" + [1, 3, 5].map((i) => (parseInt(h.slice(i, i + 2), 16) / 255).toFixed(5)).join(",") + ",1.00000";
  const layer = (name) => ({ "blend-mode": "normal", fill: "automatic", glass: false, hidden: false, "image-name": `${name}.svg`, name, opacity: 1, position: { scale: 1, "translation-in-points": [0, 0] } });
  // Icon Composer ignore l'angle d'un dégradé de fond : le fond diagonal est donc une couche. Les rendus teintés et
  // transparents du système (iOS, macOS) la masquent et montrent leur propre fond ; `fill` est là pour eux.
  textes[`${d}Assets/fond.svg`] = cadre(c, c, fond(c, c));
  const fill = { "linear-gradient": [srgb(J.fixed.tileTop.value), srgb(J.fixed.tileBottom.value)] };
  const { hidden, ...couleur } = layer("fond");
  const groupe = (layers) => ({ layers, shadow: { kind: "none", opacity: 0 }, translucency: { enabled: false, value: 0 } });
  textes[`${d}icon.json`] = json({
    "fill-specializations": [{ value: fill }, { appearance: "dark", value: fill }],
    groups: [groupe(["trait", "cristal", "platre"].map(layer)), groupe([{ ...couleur, "hidden-specializations": [{ value: hidden }, { appearance: "tinted", value: true }] }])],
    "supported-platforms": { circles: ["watchOS"], squares: "shared" },
  });
  carre("icones-app/apple/link-1024.png", iconeApp("link", 1024, { pleine: true }), 1024, true, axeTuile(1024));
}

// Apple TV : fond et symbole en deux couches (parallaxe). Une seule couche pour le symbole : ses moitiés et son trait ne doivent pas glisser l'un sur l'autre.
{
  const d = "icones-app/tvos/App Icon & Top Shelf Image.brandassets/";
  const pile = (nom, l, h, echelles) => {
    textes[`${d}${nom}.imagestack/Contents.json`] = json({ info: INFO, layers: [{ filename: "Front.imagestacklayer" }, { filename: "Back.imagestacklayer" }] });
    for (const [couche, corps] of [["Front", symbole(l, h, h * J.tile.mark)], ["Back", fond(l, h)]]) {
      const b = `${d}${nom}.imagestack/${couche}.imagestacklayer/`, n = couche.toLowerCase();
      textes[b + "Contents.json"] = json({ info: INFO });
      textes[b + "Content.imageset/Contents.json"] = json({ images: echelles.map((k) => ({ filename: `${n}${k === 1 ? "" : `@${k}x`}.png`, idiom: "tv", scale: `${k}x` })), info: INFO });
      for (const k of echelles) png[`${b}Content.imageset/${n}${k === 1 ? "" : `@${k}x`}.png`] = { svg: cadre(l, h, corps), l, h, k, opaque: couche === "Back", axe: couche === "Back" ? axeFond(l, h) : undefined };
    }
  };
  const etagere = (nom, l, h) => {
    const n = nom.replaceAll(" ", "-").toLowerCase(), b = `${d}${nom}.imageset/`;
    for (const k of [1, 2]) png[`${b}${n}${k === 1 ? "" : "@2x"}.png`] = { svg: cadre(l, h, fond(l, h) + logoAu(l, h, l * 0.42)), l, h, k, opaque: true, axe: axeFond(l, h) };
    textes[b + "Contents.json"] = json({ images: [1, 2].map((k) => ({ filename: `${n}${k === 1 ? "" : "@2x"}.png`, idiom: "tv", scale: `${k}x` })), info: INFO });
  };
  pile("App Icon", 400, 240, [1, 2]); pile("App Icon - App Store", 1280, 768, [1]);
  etagere("Top Shelf Image", 1920, 720); etagere("Top Shelf Image Wide", 2320, 720);
  textes[d + "Contents.json"] = json({ info: INFO, assets: [
    { filename: "App Icon - App Store.imagestack", idiom: "tv", role: "primary-app-icon", size: "1280x768" }, { filename: "App Icon.imagestack", idiom: "tv", role: "primary-app-icon", size: "400x240" },
    { filename: "Top Shelf Image Wide.imageset", idiom: "tv", role: "top-shelf-image-wide", size: "2320x720" }, { filename: "Top Shelf Image.imageset", idiom: "tv", role: "top-shelf-image", size: "1920x720" }] });
}

// Android TV, Google Play, téléviseurs LG, site.
png["android/res/drawable-xhdpi/tv_banner.png"] = { svg: cadre(320, 180, fond(320, 180) + logoAu(320, 180, 232)), l: 320, h: 180, k: 2, opaque: true, axe: axeFond(320, 180) };
carre("icones-app/play-store-512.png", iconeApp("link", 512, { pleine: true }), 512, true, axeTuile(512));
for (const [nom, n] of [["icon", 80], ["icon-large", 130]]) carre(`icones-app/webos/${nom}.png`, iconeApp("link", n, { pleine: true }), n, true, axeTuile(n));
// LG refuse tout effet de dégradé sur l'icône du magasin : fond uni, sans la tuile.
carre("icones-app/webos/store-400.png", cadre(400, 400, uni(400, 400) + symbole(400, 400, 248)), 400, true);
carre("icones-app/web/apple-touch-icon.png", iconeApp("link", 180, { pleine: true }), 180, true, axeTuile(180));
for (const p of ["station", "link", "share", "admin"]) ico[`icones-app/web/favicon-${p}.ico`] = [16, 32, 48].map((n) => [iconeApp(p, n), n]);

// Le logo de Link en PNG, à la hauteur de l'accueil (48 points) et à ses multiples : Linux et LG ne lisent pas le SVG.
for (const t of TEINTES) for (const th of ["dark", "light"]) {
  const s = logoSvg("link", t, th, 100), [, , w, H] = s.match(/viewBox="([^"]+)"/)[1].split(" ").map(Number);
  for (const h of [48, 72, 96, 144]) png[`logos-png/link-${t}-${th}-${h}.png`] = { svg: s.replace("<svg ", `<svg width="${Math.round((w * h) / H)}" height="${h}" `), l: Math.round((w * h) / H), h };
}

// Le symbole de Share pour les e-mails du relais : les messageries ne lisent pas le SVG. 23 points, au triple.
{
  const s = readFileSync(join(PRODUITS, "svg/symboles/share-glacier-light.svg"), "utf8");
  png["logos-png/share-symbole-69.png"] = { svg: s.replace("<svg ", '<svg width="69" height="69" '), l: 69, h: 69 };
}

// ── Tracé ───────────────────────────────────────────────────────────────────

/** Un ICO dont chaque image est un PNG (Windows Vista et suivants ; c'est aussi ce que lit server/tray). */
function assembleIco(images) {
  const tete = Buffer.alloc(6 + 16 * images.length);
  tete.writeUInt16LE(1, 2); tete.writeUInt16LE(images.length, 4);
  let o = tete.length;
  images.forEach(([n, d], i) => { const e = 6 + 16 * i; tete[e] = tete[e + 1] = n === 256 ? 0 : n; tete.writeUInt16LE(1, e + 4); tete.writeUInt16LE(32, e + 6); tete.writeUInt32LE(d.length, e + 8); tete.writeUInt32LE(o, e + 12); o += d.length; });
  return Buffer.concat([tete, ...images.map(([, d]) => d)]);
}

async function main() {
  const c = await chrome(), t0 = Date.now(), faits = {};
  const ecris = (f, d) => { const p = join(PRODUITS, f); mkdirSync(dirname(p), { recursive: true }); if (!existsSync(p) || !readFileSync(p).equals(d)) writeFileSync(p, d); faits[f] = sha(d); };
  try {
    const p = await c.page(200, 200);
    await p.va("about:blank");
    // Chrome sème un bruit d'un niveau dans les dégradés : invisible, mais une image de 3840 × 1440
    // pèse alors 3 Mo. `net` rend au fond ses couleurs exactes, là où l'écart n'est que ce bruit.
    const [haut, bas] = [J.fixed.tileTop.value, J.fixed.tileBottom.value].map((v) => [1, 3, 5].map((i) => parseInt(v.slice(i, i + 2), 16)));
    await p.js(`window.net=(x,w,h,[x1,y1,x2,y2])=>{const A=${JSON.stringify(haut)},B=${JSON.stringify(bas)},I=x.getImageData(0,0,w,h),d=I.data,dx=x2-x1,dy=y2-y1,q=dx*dx+dy*dy;
      for(let j=0,o=0;j<h;j++)for(let i=0;i<w;i++,o+=4){if(d[o+3]!==255)continue;const t=Math.max(0,Math.min(1,((i+.5-x1)*dx+(j+.5-y1)*dy)/q));let ok=true;const v=[0,1,2].map(n=>{const e=A[n]+(B[n]-A[n])*t;if(Math.abs(d[o+n]-e)>1.01)ok=false;return Math.round(e)});if(ok){d[o]=v[0];d[o+1]=v[1];d[o+2]=v[2]}}x.putImageData(I,0,0)};1`);
    await p.js(`window.T=async(l)=>Promise.all(l.map(async([s,w,h,k,o,g])=>{const i=new Image;i.src='data:image/svg+xml,'+encodeURIComponent(s);await i.decode();const c=document.createElement('canvas');c.width=w*k;c.height=h*k;const x=c.getContext('2d',{alpha:!o,willReadFrequently:true});
      if(k>1&&w<=32){const a=document.createElement('canvas');a.width=w;a.height=h;a.getContext('2d',{willReadFrequently:true}).drawImage(i,0,0,w,h);x.imageSmoothingEnabled=false;x.drawImage(a,0,0,w*k,h*k)}else x.drawImage(i,0,0,w*k,h*k);
      if(g)net(x,w*k,h*k,g.map(v=>v*k));
      return c.toDataURL('image/png').slice(22)}));1`);
    // Une image à la fois, relue par tranches : un message de plusieurs mégaoctets ne passe pas d'un coup.
    const rend = async (l) => {
      const r = [], TRANCHE = 1 << 20;
      for (const x of l) {
        const n = await p.js(`T(${JSON.stringify([[x.svg, x.l, x.h, x.k ?? 1, !!x.opaque, x.axe ?? null]])}).then(([b])=>(window.B=b).length)`);
        let b = "";
        for (let i = 0; i < n; i += TRANCHE) b += await p.js(`B.slice(${i},${i + TRANCHE})`);
        r.push(Buffer.from(b, "base64"));
      }
      return r;
    };
    const noms = Object.keys(png), r = await rend(Object.values(png));
    noms.forEach((f, i) => ecris(f, r[i]));
    const tous = Object.entries(ico), plat = await rend(tous.flatMap(([f, l]) => l.map(([s, n, k = 1]) => ({ svg: s, l: n, h: n, k, axe: f.startsWith("icones-app") ? axeTuile(n) : undefined }))));
    let i = 0;
    for (const [f, l] of tous) ecris(f, assembleIco(l.map(([, n, k = 1]) => [n * k, plat[i++]])));
    for (const [f, produit] of Object.entries(icns)) {
      const d = join(mkdtempSync(join(tmpdir(), "kybernow-icns-")), "i.iconset"); mkdirSync(d);
      const l = [16, 32, 128, 256, 512].flatMap((b) => [1, 2].map((k) => [`icon_${b}x${b}${k === 2 ? "@2x" : ""}.png`, b * k]));
      (await rend(l.map(([, n]) => ({ svg: iconeApp(produit, n, { marge: MARGE_MAC }), l: n, h: n, axe: axeTuile(n, MARGE_MAC) })))).forEach((b, j) => writeFileSync(join(d, l[j][0]), b));
      execFileSync("/usr/bin/iconutil", ["-c", "icns", d, "-o", d + ".icns"]);
      ecris(f, readFileSync(d + ".icns")); rmSync(dirname(d), { recursive: true });
    }
    if (p.erreurs.length) throw new Error(p.erreurs.join("\n"));
  } finally { await c.fermer(); }
  for (const [f, s] of Object.entries(textes)) ecris(f, Buffer.from(s));
  const ancien = join(PRODUITS, "empreintes.json");
  if (existsSync(ancien)) for (const f of Object.keys(JSON.parse(readFileSync(ancien, "utf8")).images)) if (!faits[f]) rmSync(join(PRODUITS, f), { force: true });
  writeFileSync(ancien, JSON.stringify({ entrees: empreintesEntrees(), images: Object.fromEntries(Object.entries(faits).sort(([a], [b]) => (a < b ? -1 : 1))) }, null, 1) + "\n");
  console.log(`${Object.keys(faits).length} fichiers en ${((Date.now() - t0) / 1000).toFixed(1)} s`);
}
if (process.argv[1] === fileURLToPath(import.meta.url)) await main();
