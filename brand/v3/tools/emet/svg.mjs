// Symboles, logos, icônes d'app, icônes système et pictos en SVG ; vecteurs Android ; icônes et thèmes Linux.
import { chemin, ETATS, ETATS_EN, TAILLES } from "../icones-systeme.mjs";
import { AVIS, CRISTAL, J, NOMS, PRODUITS, S, T, TEINTES, THEMES, formes, logo, nb, svg, svgFormes, teinture, trace, traceEtiquette, tracesLettres } from "../source.mjs";

const MARQUES = [...PRODUITS, "kybernow"], VUE = S.vue.join(" ");

// ── Icône d'app ─────────────────────────────────────────────────────────────

/** La moitié ou le trait d'une petite icône : deux aplats, sans facette ni trait (sauf Admin, dont c'est le signe). */
function petitSymbole(produit) {
  const cristal = J.fixed.smallIconFill.value, admin = produit === "admin", platre = admin ? J.fixed.adminPlasterDark.value : J.colors.plaster.dark;
  return ["hautGauche", "basDroite"].map((m) => `<path d="${S[m]}" fill="${CRISTAL[produit].includes(m) ? cristal : platre}"/>`).join("") +
    (admin ? `<path d="M${S.coupe[0]} ${S.coupe[1]}L${S.coupe[2]} ${S.coupe[3]}" stroke="${cristal}" stroke-width="4"/>` : "");
}

/** L'icône d'app dessinée pour `px` pixels, dans un carré de `px`.
 *  `marge` : part laissée vide autour de la tuile (gabarit du Mac) ; `pleine` : sans coins ni bord (iOS, Android, webOS découpent). */
export function iconeApp(produit, px, { marge = 0, pleine = false } = {}) {
  const t = J.tile, p = px * (1 - 2 * marge), o = px * marge, petit = p < t.smallBelow, r = p * (petit ? t.radiusSmall : t.radius);
  const e = Math.max(t.edgeMin, p * t.edge), s = (p * (petit ? t.markSmall : t.mark)) / S.vue[2], d = o + (p - S.vue[2] * s) / 2 - S.vue[0] * s;
  const dedans = petit ? petitSymbole(produit) : svgFormes(formes(produit, "spectre", "dark"));
  return svg(`0 0 ${nb(px)} ${nb(px)}`, `<defs><linearGradient id="t" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${J.fixed.tileTop.value}"/><stop offset="1" stop-color="${J.fixed.tileBottom.value}"/></linearGradient></defs>` +
    `<rect x="${nb(o)}" y="${nb(o)}" width="${nb(p)}" height="${nb(p)}"${pleine ? "" : ` rx="${nb(r)}"`} fill="url(#t)"/>` +
    (pleine ? "" : `<rect x="${nb(o + e / 2)}" y="${nb(o + e / 2)}" width="${nb(p - e)}" height="${nb(p - e)}" rx="${nb(r - e / 2)}" fill="none" stroke="#FFFFFF" stroke-opacity="${t.edgeAlpha}" stroke-width="${nb(e)}"/>`) +
    `<g transform="translate(${nb(d)} ${nb(d)}) scale(${nb(s, 5)})">${dedans}</g>`, NOMS[produit], ` width="${px}" height="${px}"`);
}

// ── Logos ───────────────────────────────────────────────────────────────────

export function logoSvg(produit, teinte, theme, corps) {
  const l = logo(produit, corps), s = l.symbole.cote / S.vue[2], c = J.colors;
  let corpsSvg = `<g transform="translate(${nb(l.symbole.x - S.vue[0] * s)} ${nb(l.symbole.y - S.vue[1] * s)}) scale(${nb(s, 5)})">${svgFormes(formes(produit, teinte, theme))}</g>` +
    `<path fill="${c.text[theme]}" d="${tracesLettres(l.nom)}"/>`;
  if (l.etiquette) corpsSvg += `<path fill="${c.line[theme]}" d="${traceEtiquette(l.etiquette)}"/><path fill="${c.textSecond[theme]}" d="${tracesLettres(l.etiquette.texte, 3)}"/>`;
  return svg(l.vue.map((v) => nb(v, 2)).join(" "), corpsSvg, NOMS[produit]);
}

/** Deux corps : 100 (l'étiquette garde ses proportions, dès 35 points) et 20 (l'étiquette à son minimum de 9). */
const CORPS = { "": 100, "-petit": 20 };

function marques() {
  const r = {};
  for (const p of MARQUES) for (const t of TEINTES) {
    for (const th of THEMES) {
      r[`svg/symboles/${p}-${t}-${th}.svg`] = svg(VUE, svgFormes(formes(p, t, th)), NOMS[p]);
      for (const [suffixe, corps] of Object.entries(CORPS)) if (p !== "kybernow" || !suffixe) r[`svg/logos/${p}-${t}-${th}${suffixe}.svg`] = logoSvg(p, t, th, corps);
    }
    // Onglet du navigateur : le plâtre et le trait suivent le thème du système.
    const [l, d] = THEMES.map((th) => teinture(p, t, th));
    r[`svg/favicon/${p}-${t}.svg`] = svg(VUE, `<style>.p{fill:${l.platre}}.g{stroke:${l.gaine}}@media(prefers-color-scheme:dark){.p{fill:${d.platre}}.g{stroke:${d.gaine}}}</style>` +
      svgFormes(formes(p, t, "light")).replaceAll(`fill="${l.platre}"`, 'class="p"').replaceAll(`stroke="${l.gaine}" stroke-width="${l.trait}"`, `class="g" stroke-width="${l.trait}"`), NOMS[p]);
  }
  return r;
}

// ── Icônes système ──────────────────────────────────────────────────────────

const SYSTEME = ["station", "link"], ID = { station: "fr.leslignesclaires.kybernow.station", link: "fr.leslignesclaires.kybernow" };

function systeme() {
  const r = {};
  for (const p of SYSTEME) for (const e of ETATS) for (const n of TAILLES)
    r[`icones-systeme/svg/${n}/${p}-${ETATS_EN[e]}.svg`] = `<svg xmlns="http://www.w3.org/2000/svg" width="${n}" height="${n}" viewBox="0 0 ${n} ${n}"><path fill="currentColor" fill-rule="evenodd" d="${chemin(n, p, e)}"/></svg>\n`;
  // Linux : thème hicolor. La classe et la feuille de styles sont celles que Plasma recolore ; GTK recolore tout SVG « -symbolic ».
  for (const p of SYSTEME) {
    for (const e of ETATS) for (const n of [16, 24, 32])
      r[`linux/icons/hicolor/${n === 16 ? "symbolic" : `${n}x${n}`}/${n === 16 ? "apps" : "status"}/${ID[p]}-${ETATS_EN[e]}-symbolic.svg`] =
        `<svg xmlns="http://www.w3.org/2000/svg" width="${n}" height="${n}" viewBox="0 0 ${n} ${n}"><style id="current-color-scheme" type="text/css">.ColorScheme-Text{color:#232629}</style><path class="ColorScheme-Text" fill="currentColor" fill-rule="evenodd" d="${chemin(n, p, e)}"/></svg>\n`;
    r[`linux/icons/hicolor/scalable/apps/${ID[p]}.svg`] = iconeApp(p, 256);
    r[`linux/icons/hicolor/symbolic/apps/${ID[p]}-symbolic.svg`] = r[`linux/icons/hicolor/symbolic/apps/${ID[p]}-idle-symbolic.svg`];
  }
  return r;
}

// ── Pictos ──────────────────────────────────────────────────────────────────

function pictos() {
  const { grille: g, trait, traces } = T.pictos, r = {}, attr = `fill="none" stroke="currentColor" stroke-width="${trait}" stroke-linejoin="miter"`;
  for (const [k, d] of Object.entries(traces)) r[`svg/pictos/${k}.svg`] = `<svg xmlns="http://www.w3.org/2000/svg" width="${g}" height="${g}" viewBox="0 0 ${g} ${g}"><path ${attr} d="${d}"/></svg>\n`;
  r["svg/pictos.svg"] = `<svg xmlns="http://www.w3.org/2000/svg">\n<!-- ${AVIS} -->\n${Object.entries(traces).map(([k, d]) => `<symbol id="${k}" viewBox="0 0 ${g} ${g}"><path ${attr} d="${d}"/></symbol>`).join("\n")}\n</svg>\n`;
  return r;
}

// ── Android ─────────────────────────────────────────────────────────────────

const vecteur = (l, h, vl, vh, corps) => `<?xml version="1.0" encoding="utf-8"?>\n<!-- ${AVIS} -->\n<vector xmlns:android="http://schemas.android.com/apk/res/android"\n    xmlns:aapt="http://schemas.android.com/aapt"\n    android:width="${nb(l, 2)}dp" android:height="${nb(h, 2)}dp"\n    android:viewportWidth="${nb(vl, 2)}" android:viewportHeight="${nb(vh, 2)}">\n${corps}</vector>\n`;
const aForme = (f, s, dx, dy) => f.fond
  ? `    <path android:fillColor="${f.fond}"${f.bord ? ` android:strokeColor="${f.fond}" android:strokeWidth="${nb(f.bord * s)}"` : ""} android:pathData="${trace(f.d, s, dx, dy, 2)}" />\n`
  : `    <path android:strokeColor="${f.couleur}" android:strokeWidth="${nb(f.trait * s)}" android:strokeLineCap="round" android:pathData="${trace(f.d, s, dx, dy, 2)}" />\n`;

function android() {
  const r = {}, dans = "android/res/drawable/";
  // Icône adaptative : 108 dp, dont 72 visibles ; la tuile des maquettes est ce carré de 72, le symbole en prend 62 %.
  const cote = 72 * J.tile.mark, s = cote / S.vue[2], d = (108 - cote) / 2 - S.vue[0] * s;
  r[dans + "ic_launcher_foreground.xml"] = vecteur(108, 108, 108, 108, formes("link", "spectre", "dark").map((f) => aForme(f, s, d, d)).join(""));
  r[dans + "ic_launcher_background.xml"] = vecteur(108, 108, 108, 108, `    <path android:pathData="M0 0L108 0L108 108L0 108Z">\n        <aapt:attr name="android:fillColor">\n            <gradient android:type="linear" android:startX="18" android:startY="18" android:endX="90" android:endY="90" android:startColor="${J.fixed.tileTop.value}" android:endColor="${J.fixed.tileBottom.value}" />\n        </aapt:attr>\n    </path>\n`);
  // Icônes à thème d'Android : une seule couleur, comme près de l'horloge, sans trait dans la coupe.
  const mono = ["hautGauche", "basDroite"].map((m) => `    <path android:fillColor="#FFFFFF"${m === "hautGauche" ? ' android:fillAlpha="0.55"' : ""} android:pathData="${trace(S[m], s, d, d, 2)}" />\n`).join("");
  r[dans + "ic_launcher_monochrome.xml"] = vecteur(108, 108, 108, 108, mono);
  r["android/res/mipmap-anydpi-v26/ic_launcher.xml"] = `<?xml version="1.0" encoding="utf-8"?>\n<!-- ${AVIS} -->\n<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n    <background android:drawable="@drawable/ic_launcher_background" />\n    <foreground android:drawable="@drawable/ic_launcher_foreground" />\n    <monochrome android:drawable="@drawable/ic_launcher_monochrome" />\n</adaptive-icon>\n`;
  for (const p of MARQUES) for (const t of TEINTES) for (const th of THEMES)
    r[`${dans}kn_mark_${p}_${t}_${th}.xml`] = vecteur(48, 48, S.vue[2], S.vue[3], formes(p, t, th).map((f) => aForme(f, 1, -S.vue[0], -S.vue[1])).join(""));
  for (const t of TEINTES) for (const th of THEMES) {
    const l = logo("link", 100), [x, y, w, h] = l.vue, k = l.symbole.cote / S.vue[2], c = J.colors, p = (coul, tr) => `    <path android:fillColor="${coul}" android:pathData="${tr}" />\n`;
    const dec = (t2) => ({ ...t2, x: t2.x - x, y: t2.y - y });
    r[`${dans}kn_logo_link_${t}_${th}.xml`] = vecteur((w * 24) / h, 24, w, h, formes("link", t, th).map((f) => aForme(f, k, l.symbole.x - S.vue[0] * k - x, l.symbole.y - S.vue[1] * k - y)).join("") +
      p(c.text[th], tracesLettres(dec(l.nom))) + p(c.line[th], traceEtiquette({ ...l.etiquette, x: l.etiquette.x - x, y: l.etiquette.y - y })) + p(c.textSecond[th], tracesLettres(dec(l.etiquette.texte))));
  }
  return r;
}

export const images = () => ({ ...marques(), ...systeme(), ...pictos(), ...android(), ...Object.fromEntries(PRODUITS.map((p) => [`svg/icones-app/${p}.svg`, iconeApp(p, 1024)])) });
