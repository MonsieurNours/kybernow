// Toutes les adresses du site, au même endroit : pages, téléchargements, services.

import { readFileSync } from 'node:fs';

export const BASE = 'https://www.kybernow.app';

/** Adresse de l'app sur l'App Store (iPhone, iPad et Apple TV), sans pays : « https://apps.apple.com/app/id… ».
 *  Vide tant qu'Apple n'a pas publié l'app : l'iPhone et l'iPad vont alors à leur article du guide. */
export const APP_STORE = '';
export const GOOGLE_PLAY = 'https://play.google.com/store/apps/details?id=fr.leslignesclaires.kybernow';

/** Ce qui peut glisser après la 0.90. `false` retire d'un coup, du guide et de `llms.txt`, les passages
 *  « <!-- si nom --> … <!-- fin --> » ; les essais refusent alors leurs mots partout. */
export const PRET = { connexionDirecte: true, ecranEnPlus: true };
export const garde = (s, balise = false, pret = PRET) => s.replace(/<!-- si (\w+) -->\n?([\s\S]*?)<!-- fin -->\n?/g, (_, k, t) => { if (!(k in pret)) throw new Error(`interrupteur inconnu : ${k}`); return !pret[k] ? '' : balise ? `<!-- plus -->\n${t}<!-- /plus -->\n` : t; });

export const GITHUB = 'https://github.com/MonsieurNours/kybernow';
export const DISCORD = 'https://discord.gg/sVy2mu5WdT';
export const RELAIS = 'https://share.kybernow.app';
export const COURRIEL = 'hello@kybernow.app';
export const EDITEUR = 'https://www.leslignesclaires.fr';

const publie = (f) => `${GITHUB}/releases/latest/download/${f}`;
/** Les fichiers que chaque version publie : la liste que lit aussi scripts/release.sh. */
const PUBLIES = readFileSync(new URL('../scripts/release-fichiers.txt', import.meta.url), 'utf8');
// Link pour Mac : l'image disque dès que la publication en fait une, l'archive sinon. Ce nom ne s'écrit nulle part ailleurs :
// les pages, le guide ({{linkMac}}) et llms.txt le prennent ici.
const LINK_MAC = ['KyberNow-Link-macOS.dmg', 'KyberNow-Link-macOS.zip'].find((f) => new RegExp(`^${f.replaceAll('.', '\\.')}\\s`, 'm').test(PUBLIES));
export const FICHIERS = {
  stationWindows: publie('KyberNow-Station-Setup.exe'),
  stationMac: publie('KyberNow-Station-Mac.dmg'),
  stationDeb: publie('KyberNow-Station-Linux-x86_64.deb'),
  stationRpm: publie('KyberNow-Station-Linux-x86_64.rpm'),
  stationDebArm: publie('KyberNow-Station-Linux-arm64.deb'),
  stationRpmArm: publie('KyberNow-Station-Linux-arm64.rpm'),
  linkAndroid: publie('KyberNow-Link-Android.apk'),
  linkMac: publie(LINK_MAC),
  linkWindows: publie('KyberNow-Link-Setup.exe'),
  linkLinux: publie('KyberNow-Link-Linux-x86_64.flatpak'),
  linkLinuxArm: publie('KyberNow-Link-Linux-aarch64.flatpak'),
  linkOs: publie('KyberNow-Link-OS.img.xz'),
  empreintes: publie('SHA256SUMS'),
  notes: `${GITHUB}/releases/latest`,
};

/** Dans un article ou llms.txt : {{linkMac}} donne le nom du fichier (et son lien dans un article), {{googlePlay}} la boutique. */
export const CITES = { ...Object.fromEntries(Object.entries(FICHIERS).filter(([, u]) => u.includes('/download/')).map(([k, u]) => [k, { nom: u.split('/').pop(), url: u }])), googlePlay: { nom: 'Google Play', url: GOOGLE_PLAY } };
export const cite = (s, forme) => s.replace(/\{\{(\w+)\}\}/g, (_, k) => { if (!CITES[k]) throw new Error(`citation inconnue : {{${k}}}`); return forme(CITES[k]); });

/** Les pages, dans les deux langues. L'adresse courte /app/ n'en a qu'une : elle suit la langue de l'appareil. */
export const PAGES = {
  fr: { play: '/', work: '/pro/', share: '/share/', technology: '/technologie/', download: '/telecharger/', guide: '/guide/', faq: '/guide/faq/', legal: '/mentions-legales/' },
  en: { play: '/en/', work: '/en/pro/', share: '/en/share/', technology: '/en/technology/', download: '/en/download/', guide: '/en/guide/', faq: '/en/guide/faq/', legal: '/en/legal/' },
};

/** Anciennes adresses : une page qui renvoie, avec sa table d'ancres. */
export const RENVOIS = {
  '/jeu/': { vers: '/', langue: 'fr', ancres: { appareil: '/telecharger/', playstation: '/guide/playstation/', linkos: '/guide/raspberry-pi/', ensemble: '/share/', regle: '/#usages', comparer: '/technologie/#comparer', telecharger: '/telecharger/' } },
  '/en/play/': { vers: '/en/', langue: 'en', ancres: { appareil: '/en/download/', playstation: '/en/guide/playstation/', linkos: '/en/guide/raspberry-pi/', ensemble: '/en/share/', regle: '/en/#usages', comparer: '/en/technology/#comparer', telecharger: '/en/download/' } },
};

/** Ancres des sites précédents, page par page : « ancre: adresse » (pour le guide, le nom de l'article). Une ancre qui existe encore dans la page passe devant. */
export const ANCRES = {
  '/': { appareils: '/telecharger/', playstation: '/guide/playstation/', partage: '/share/', fonctions: '/#usages', commencer: '/guide/ce-qu-il-vous-faut/', apps: '/#famille', questions: '/guide/faq/', technique: '/technologie/', reel: '/#telecharger' },
  '/en/': { appareils: '/en/download/', playstation: '/en/guide/playstation/', partage: '/en/share/', fonctions: '/en/#usages', commencer: '/en/guide/what-you-need/', apps: '/en/#famille', questions: '/en/guide/faq/', technique: '/en/technology/', reel: '/en/#telecharger' },
  '/pro/': { usages: '/pro/#usages', comparer: '/technologie/#comparer', equipe: '/guide/familles-et-equipes/', deployer: '/guide/familles-et-equipes/', securite: '/pro/#confiance', prix: '/pro/#nouveautes' },
  '/en/pro/': { comparer: '/en/technology/#comparer', equipe: '/en/guide/families-and-teams/', deployer: '/en/guide/families-and-teams/', securite: '/en/pro/#confiance', prix: '/en/pro/#nouveautes' },
  '/share/': { comptes: '/guide/compte-kybernow/', distance: '/guide/hors-de-chez-vous/', questions: '/guide/faq/', commencer: '/telecharger/' },
  '/en/share/': { comptes: '/en/guide/kybernow-account/', distance: '/en/guide/away-from-home/', questions: '/en/guide/faq/', commencer: '/en/download/' },
  '/technologie/': { pyrowave: '/guide/profils-et-qualite/', fonctions: '/guide/profils-et-qualite/', telecharger: '/telecharger/' },
  '/en/technology/': { pyrowave: '/en/guide/profiles-and-quality/', fonctions: '/en/guide/profiles-and-quality/', telecharger: '/en/download/' },
  '/guide/': { prerequis: 'ce-qu-il-vous-faut', serveur: 'installer-station-windows', appareil: 'connecter-un-appareil', mac: 'link-mac', windows: 'link-windows', linux: 'link-linux-steam-deck', 'steam-deck': 'link-linux-steam-deck', 'apple-tv': 'apple-tv', iphone: 'iphone-ipad', android: 'android', 'android-tv': 'android', lg: 'televiseur-lg', 'raspberry-pi': 'raspberry-pi', navigateur: 'navigateur', session: 'profils-et-qualite', playstation: 'playstation', partage: 'partager', pret: 'preter', compte: 'compte-kybernow', distance: 'hors-de-chez-vous', relais: 'installer-votre-relais', 'mises-a-jour': 'mettre-a-jour', desinstaller: 'desinstaller', faq: 'faq' },
};
