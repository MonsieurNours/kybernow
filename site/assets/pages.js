// Les pages de lecture : menu, recherche du guide, réponses qui se déplient, lien envoyé à soi-même.
import { cascade, expand } from './mouvement.js';
import { $, $$ } from './commun.js';

/* ---- Chercher dans le guide : tous les mots, sans accents ---- */
const champ = $('#recherche');
if (champ) {
  const nu = (s) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().replace(/’/g, "'");
  const articles = $$('.w-tous li').map((li) => [li, nu(li.dataset.mots)]);
  const cherche = () => {
    const mots = nu(champ.value).split(/\s+/).filter(Boolean), neufs = [];
    let n = 0;
    for (const [li, t] of articles) { const on = mots.every((m) => t.includes(m)); if (on && li.hidden) neufs.push(li); li.hidden = !on; n += on; }
    for (const s of $$('.w-tous section')) s.hidden = !$('li:not([hidden])', s);
    $('.w-parc').hidden = mots.length > 0;
    $('.w-note').hidden = n > 0;
    cascade(neufs, { shift: 0 });
  };
  champ.addEventListener('input', cherche);
}

addEventListener('click', (e) => {
  const s = e.target.closest('summary');
  if (s) {
    e.preventDefault();
    const d = s.parentNode, c = s.nextElementSibling;
    if (d.open) expand(c, false).then(() => { d.open = false; c.hidden = false; }); else { d.open = true; expand(c, true); }
    return;
  }
  if (e.target.closest('.w-som a')) $('.w-som').open = false;
  const avis = e.target.closest('[data-avis]');
  if (avis) {   // rien ne part nulle part : la page remercie, ou dit où nous écrire
    const p = $('.w-util [role=status]');
    if (avis.dataset.avis === 'oui') p.textContent = p.dataset.oui;
    p.hidden = false;
    avis.closest('.act').hidden = true;
    return;
  }
  const envoi = e.target.closest('[data-envoi]');
  if (envoi && navigator.share) { e.preventDefault(); navigator.share({ title: 'KyberNow Station', url: envoi.dataset.envoi }).catch(() => {}); }
});

// Un Linux sur ARM reçoit son paquet.
if (/aarch64|arm64|armv8/i.test(navigator.userAgent + navigator.platform)) for (const a of $$('[data-arm]')) a.href = a.dataset.arm;
