// Ce que l'accueil et les pages de lecture partagent : le menu du téléphone, la langue choisie.
import { close, open } from './mouvement.js';

export const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];

let ouvert = false;
/** Le menu naît de son bouton et y retourne. */
export function menu(on, focus) {
  const b = $('[data-menu]'), n = b && $('#menu'), tete = n?.closest('header');
  if (!b || on === ouvert) return;
  ouvert = on;
  b.setAttribute('aria-expanded', on);
  b.setAttribute('aria-label', on ? b.dataset.fermer : b.dataset.ouvrir);
  if (focus) b.focus();
  if (on) { tete.classList.add('ouvert'); open(n, { from: b }); } else close(n, { to: b }).then(() => { if (!ouvert) tete.classList.remove('ouvert'); });
}
addEventListener('click', (e) => {
  if (e.target.closest('[data-menu]')) return menu(!ouvert);
  const l = e.target.closest('[data-langue]');
  if (l) try { localStorage.setItem('kn-lang', l.dataset.langue); } catch { /* navigation privée */ }
  if (ouvert && (!e.target.closest('header') || e.target.closest('#menu a'))) menu(false);
});
addEventListener('keydown', (e) => { if (e.key === 'Escape' && ouvert) menu(false, true); });
