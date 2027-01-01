// Le Markdown du guide, et rien de plus : titres, listes, tableaux, encadrés, code, liens, captures et photos.
import { readFileSync } from 'node:fs';
import { cite, garde } from '../adresses.mjs';
import { ech, photo, picto } from './commun.mjs';

/** En-tête « clé: valeur » et corps d'un article. */
export function lis(chemin) {
  const m = readFileSync(chemin, 'utf8').match(/^---\n([\s\S]*?)\n---\n([\s\S]*)$/);
  if (!m) throw new Error(`${chemin} : en-tête absent`);
  const tete = {};
  for (const l of m[1].split('\n')) { const x = l.match(/^(\w+):\s*(.*?)\s*$/); if (x) tete[x[1]] = x[2].startsWith('[') ? x[2].slice(1, -1).split(',').map((s) => s.trim()).filter(Boolean) : x[2]; }
  return { tete, corps: cite(garde(m[2], true), (c) => `[${c.nom}](${c.url})`) };
}
const FINE = '\u202f';
/** Apostrophes courbes et espaces fines : le texte des articles peut rester écrit au clavier. */
export const typo = (s, l) => { s = s.replace(/(?<=[\p{L}\p{N}.])'(?=\p{L})/gu, '’').replace(/(?<=\p{L})'/gu, '’'); return l === 'fr' ? s.replace(/[ \u00a0]([;!?])/g, FINE + '$1').replace(/ :/g, '\u00a0:').replace(/«[ \u00a0]/g, '«' + FINE).replace(/[ \u00a0]»/g, FINE + '»') : s; };
export const ancre = (s) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().replace(/<[^>]+>/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 48).replace(/-$/, '');

/** Une ligne : code, gras, italique, touches, liens. `relie(url)` donne la vraie adresse, ou lève une erreur. */
export function ligne(s, l, relie) {
  const garde = []; const pose = (h) => `\u0001${garde.push(h) - 1}\u0002`;
  s = s.replace(/`([^`]+)`/g, (_, c) => pose(`<code>${ech(c)}</code>`)).replace(/<kbd>(.*?)<\/kbd>/g, (_, c) => pose(`<kbd>${ech(c)}</kbd>`));
  s = ech(typo(s, l)).replace(/\[([^\]]+)\]\(([^)]+)\)/g, (_, t, u) => `<a href="${ech(relie(u.replace(/&amp;/g, '&')))}">${t}</a>`).replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>').replace(/(?<![*\w])\*([^*\n]+)\*(?!\w)/g, '<em>$1</em>');
  return s.replace(/\u0001(\d+)\u0002/g, (_, i) => garde[i]);
}
export const nu = (s) => s.replace(/<[^>]+>/g, '').replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"');

/** Le corps d'un article : { chapo, html, titres: [[ancre, texte]] }. `o` : { langue, relie, capture(écran, légende), figure(nom, légende), bon }. */
export function rends(corps, o) {
  const { langue: l } = o, L = corps.split('\n'), x = (s) => ligne(s, l, o.relie), sortie = [], titres = []; let chapo = '', para = [], panne = false, dehors = '', debut = 0; // dehors : un passage que les maquettes ne montrent pas
  const vide = () => { if (!para.length) return; const t = x(para.join(' ')); if (!chapo && !sortie.length) chapo = t; else sortie.push(`<p>${t}</p>`); para = []; };
  for (let i = 0; i < L.length; i++) {
    const s = L[i].trimEnd(); let m;
    if (!s.trim()) { vide(); continue; }
    if ((m = s.match(/^<!--\s*(capture|figure|photo)\s*:\s*(.*?)\s*-->$/))) { vide(); const [a, b, c] = m[2].split('|').map((y) => y.trim()); sortie.push(m[1] === 'photo' ? `<figure>${photo(a, typo(c, l), 1536, 1024, '(max-width:899px) 100vw,720px')}<figcaption>${x(b)}</figcaption></figure>` : o[m[1]](a, x(b))); continue; }
    if (/^<!-- \/?plus -->$/.test(s)) { vide(); if (s.includes('/')) { for (let k = debut; k < sortie.length; k++) sortie[k] = sortie[k].replace(/^<(\w+)/, '<$1 data-en-plus'); dehors = ''; } else { debut = sortie.length; dehors = ' data-en-plus'; } continue; }
    if (s.startsWith('<!--')) { while (!L[i].includes('-->')) i++; continue; }
    if (s.startsWith('```')) { vide(); const c = []; while (!L[++i].startsWith('```')) c.push(L[i]); sortie.push(`<pre tabindex="0"><code>${ech(c.join('\n'))}</code></pre>`); continue; }
    if ((m = s.match(/^(#{2,3}) (.*)/))) { vide(); const t = x(m[2]); if (m[1].length === 3) { sortie.push(`<h3>${t}</h3>`); continue; } let a = ancre(m[2]), n = 2; while (titres.some(([y]) => y === a)) a = ancre(m[2]) + '-' + n++; titres.push([a, t, dehors]); panne = /^(Si ça ne marche pas|If it doesn['’]t work)/.test(m[2]); sortie.push(`<h2 id="${a}">${t}</h2>`); continue; }
    if (s.startsWith('# ')) { vide(); continue; }
    if (s.startsWith('>')) { vide(); const c = []; for (; i < L.length && L[i].startsWith('>'); i++) c.push(L[i].replace(/^>\s?/, '')); i--; const t = c.join(' ').replace(/^(Bon à savoir|Good to know)\s*:\s*/, ''); sortie.push(`<div class="w-bon"><b>${ech(o.bon)}</b><p>${x(t[0].toUpperCase() + t.slice(1))}</p></div>`); continue; }
    if (s.startsWith('|')) { vide(); const c = []; for (; i < L.length && L[i].startsWith('|'); i++) c.push(L[i].trim().slice(1, -1).split('|').map((y) => x(y.trim()))); i--; const [tete, , ...lignes] = c; sortie.push(`<div class="w-large" tabindex="0" role="region" aria-label="${nu(titres.at(-1)?.[1] || '')}"><table class="w-tab"><thead><tr>${tete.map((y) => `<th scope="col">${y}</th>`).join('')}</tr></thead><tbody>${lignes.map((r) => `<tr>${r.map((y, j) => j ? `<td>${y}</td>` : `<th scope="row">${y}</th>`).join('')}</tr>`).join('')}</tbody></table></div>`); continue; }
    if (/^([-*]|\d+\.) /.test(s)) {
      vide(); const num = /^\d/.test(s), motif = num ? /^\d+\. (.*)/ : /^[-*] (.*)/, items = [];
      for (; i < L.length; i++) { const y = L[i].trimEnd(), z = y.match(motif); if (z) items.push([z[1]]); else if (/^ {2,}\S/.test(y)) items.at(-1).push(y); else if (!y.trim() && /^ {3,}\S/.test(L[i + 1] || '')) items.at(-1).push(''); else break; } i--;
      const rendu = items.map((c) => { const [tete, ...reste] = c; if (!reste.some((y) => /^\s*(```|- |\d+\. )/.test(y))) return x([tete, ...reste.map((y) => y.trim())].filter(Boolean).join(' ')); return x(tete) + rends('\n\n' + reste.map((y) => y.replace(/^ {2,4}/, '')).join('\n'), { ...o, dedans: true }).html; });
      const paires = panne && !num ? rendu.map((y) => y.match(/^<b>(.*?)[.]?<\/b>[.]?\s*([\s\S]+)$/)) : [null];
      sortie.push(paires.every(Boolean) ? `<dl class="w-pan2">${paires.map((y) => `<div><dt>${y[1]}</dt><dd>${y[2]}</dd></div>`).join('')}</dl>` : num ? `<ol>${rendu.map((y) => `<li>${y}</li>`).join('')}</ol>` : `<ul>${rendu.map((y) => `<li>${y}</li>`).join('')}</ul>`); continue;
    }
    if (o.dedans && !sortie.length) sortie.push('');
    para.push(s.trim());
  }
  vide();
  return { chapo, html: sortie.join('\n'), titres };
}

/** La FAQ : [{ titre, items: [{ q, a (HTML) }] }], d'après « # Thème » et « ## Question ». */
export function questions(corps, o) {
  const themes = [];
  for (const bloc of corps.split(/^(?=#{1,2} )/m)) {
    const m = bloc.match(/^(#{1,2}) (.*)\n([\s\S]*)$/); if (!m) continue;
    if (m[1] === '#') { themes.push({ titre: typo(m[2], o.langue), items: [] }); continue; }
    if (!themes.length) themes.push({ titre: '', items: [] });
    themes.at(-1).items.push({ q: typo(m[2], o.langue), a: rends('\n' + m[3], { ...o, dedans: true }).html });
  }
  return themes.filter((t) => t.items.length);
}
export { picto };
