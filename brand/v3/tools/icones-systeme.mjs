// Les icônes près de l'horloge, en une couleur, tracées sur la grille de
// pixels de chaque taille (docs/refonte-0.90/SYSTEME.md, « Icônes »).
//
// Le produit est sa moitié pleine, toujours au même coin : haut gauche pour la
// Station, bas droite pour Link. L'état est ce que contient l'autre moitié.
// Rien ne dépend de la couleur ni de la transparence.
//
// Grille d'une taille (source/traces.json, « iconesSysteme.grille ») :
//   m    marge ; r : rayon du grand coin ; w : épaisseur d'un contour
//   b    côté de la case du signe ; tete, cou : la personne ; fut : la flèche
//   att  le point d'exclamation : largeur, hauteur du trait, espace
import { T, nb } from "./source.mjs";

export const { tailles: TAILLES, etats: ETATS, grille: GRILLE } = T.iconesSysteme;
export const ETATS_EN = { repos: "idle", session: "session", pret: "lent", rec: "recording", maj: "update", att: "attention", arret: "stopped" };
const f = (v) => nb(v, 2);

/** Le tracé (règle pair-impair) de l'icône de `produit` (station, link) dans `etat`, sur n × n pixels. */
export function chemin(n, produit, etat) {
  const g = GRILLE[n], lien = produit === "link", debut = g.m, fin = n - g.m, b = g.b, w = g.w;
  // Tout est tracé pour la Station ; Link est la même figure retournée.
  const P = (x, y) => (lien ? `${f(n - x)} ${f(n - y)}` : `${f(x)} ${f(y)}`);
  // Une moitié : un triangle au coin arrondi dont la coupe est la droite x + y = s, rentré de e.
  const moitie = (s, e, r, haut) => {
    const a = haut ? debut + e : fin - e, q = s - a, k = haut ? 1 : -1;
    return `M${P(a + k * r, a)}L${P(q, a)}L${P(a, q)}L${P(a, a + k * r)}A${r} ${r} 0 0 1 ${P(a + k * r, a)}Z`;
  };
  const contour = (s, haut) => moitie(s, 0, g.r, haut) + moitie(s + (haut ? -1 : 1) * 1.5 * w, w, Math.max(0.5, g.r - w), haut);
  const coupeHaut = n - 1, coupeBas = n + 2;
  if (etat === "arret") return contour(coupeHaut, true);
  if (etat === "repos") return moitie(coupeHaut, 0, g.r, true) + contour(coupeBas, false);
  if (etat === "session") {
    const a = coupeBas + (n > 18 ? 1 : 0), t = a + Math.round(n * 0.3);
    return moitie(coupeHaut, 0, g.r, true) + `M${P(fin, a - fin)}L${P(fin, t - fin)}L${P(t - fin, fin)}L${P(a - fin, fin)}Z`;
  }
  // Un signe dans la case libre : la moitié du produit recule pour lui laisser de l'air.
  // Les signes ne se retournent pas : ils gardent leur sens de lecture.
  const produitCourt = moitie(n - (n > 20 ? 4 : 3), 0, g.r, true), o = lien ? debut : fin - b, M = o + b / 2;
  if (etat === "rec") return produitCourt + `M${o} ${M}a${b / 2} ${b / 2} 0 1 1 ${b} 0a${b / 2} ${b / 2} 0 1 1 ${-b} 0Z`;
  if (etat === "pret") {
    const t = g.tete / 2, k = g.tete < 4 ? 0.7 : t, l = 2 * (t - k), y = o + g.tete + g.cou, h = b - g.tete - g.cou, q = Math.min(b / 2, h);
    const tete = `M${f(M - t)} ${f(o + k)}a${k} ${k} 0 0 1 ${k} ${-k}h${f(l)}a${k} ${k} 0 0 1 ${k} ${k}v${f(l)}a${k} ${k} 0 0 1 ${-k} ${k}h${f(-l)}a${k} ${k} 0 0 1 ${-k} ${-k}Z`;
    return produitCourt + tete + `M${o} ${y + q}a${q} ${q} 0 0 1 ${q} ${-q}h${b - 2 * q}a${q} ${q} 0 0 1 ${q} ${q}v${h - q}h${-b}Z`;
  }
  if (etat === "maj") {
    const h = b / 2, z = b - h, k = g.fut / 2;
    return produitCourt + `M${M - k} ${o}h${g.fut}v${f(z - 0.5)}h${b / 2 - k}l${-b / 2} ${f(h + 0.5)}l${-b / 2} ${f(-h - 0.5)}h${b / 2 - k}Z`;
  }
  const [l, h, j] = g.att, x = o + Math.floor((b - l) / 2) + (!lien && b % 2 ? 1 : 0);
  return produitCourt + `M${x} ${o}h${l}v${h}h${-l}ZM${x} ${o + h + j}h${l}v${b - h - j}h${-l}Z`;
}
