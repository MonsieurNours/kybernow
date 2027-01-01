// Montre chaque écran l'un après l'autre et lit ce que la vitrine en dit.
import {existsSync, readFileSync, renameSync, writeFileSync} from 'node:fs'
import {execFileSync} from 'node:child_process'
const [T, sim, cas, photos] = process.argv.slice(2)
const tel = (p, l) => l.split(' ').map(x => `${p}.${x}`)
const ECRANS = (process.env.ECRANS || [
  ...tel('phone', 'accueil accueil.titres travail eteint eteint.demande muet.rien compte vide favori connexion connexion.titre'),
  ...tel('bienvenue.tel', 'b1 b2 b3 v0 m1 m2 m3 m4'),
  ...tel('ajouter.tel', 'a1 a2 a3 a4 a5 a5.rien a6 a7 a8 a9 f1 f2 f3 f4 j1 j2 j3 j4 j5 j6 p1 p2 x1 x2 x3 x4 x5 x6 x7'),
  ...tel('pret.ami.tel', 'ailleurs compte coupure creneau demande fin hors invitation libre muet occupe off refus motdepasse rendu verrou'),
  ...tel('tvset.tel', 'manettes manettes.derive manettes.mesure manettes.tenu manettes.corrige manettes.sain manettes.usee'),
  ...tel('pret.hote.tel', 'lanceur lanceur.titres preavis.titres fin.titres'),
  ...tel('session.debout', 'ouvert etat.manette.xbox pan.commandes pan.image.perso pan.son pan.partage'),
].join(' ')).split(' ')
// Un nom d'ordinateur ou d'app peut finir par « … », et l'indice d'un champ vide.
const NOMS = /^(Invité sur |Guest on )?(PC du bureau|Office PC|Desk PC|Study PC|Mac Studio|PC du salon|Living room PC|PC de montage|Editing PC|xxxx-xxxx-xxxx|Sound studio|Spreadsheet|Studio son|Tableur)$/
const ecris = s => { writeFileSync(`${T}/suite.tmp`, s); renameSync(`${T}/suite.tmp`, `${T}/suite.json`) }
const attends = ms => new Promise(r => setTimeout(r, ms))
let bad = 0, vus = 0, boutons = 0
const absents = []
for (const [i, ecran] of ECRANS.entries()) {
  let lignes = null
  // Un vrai défaut se retrouve deux fois ; une mesure peut tomber pendant un changement de place.
  for (let essai = 0; essai < 2; essai++) {
    const pret = `${T}/pret-${i}-${essai}`
    ecris(JSON.stringify({ecran, theme: 'sombre', pret, instant: 100000 + essai}))
    const fin = Date.now() + 15000
    while (!existsSync(pret) && !existsSync(pret + '.inconnu') && Date.now() < fin) await attends(30)
    if (existsSync(pret + '.inconnu')) { absents.push(ecran); lignes = []; break }
    if (!existsSync(pret)) { lignes = ['rien']; continue }
    await attends(20)
    const lu = readFileSync(pret, 'utf8').split('\n').map(l => l.split('\t'))
    if (essai === 0) { vus++; boutons += Number(lu.find(l => l[0] === 'boutons')?.[1] ?? 0) }
    const ici = lu.filter(l => l[0] === 'bouton' || l[0] === 'texte' || l[0] === 'coupe' && !NOMS.test(l[1])).map(l => l.slice(0, 4).join(' '))
    const place = Object.fromEntries(lu.map(l => [l.slice(0, 4).join(' '), l[4] ?? '']))
    lignes = lignes === null ? ici : lignes.filter(l => ici.includes(l)).map(l => l + (place[l] ? ` (${place[l]})` : ''))
    if (!ici.length) { lignes = []; break }
  }
  for (const l of lignes) { console.log(`ÉCHEC : ${ecran} [${cas}] : ${l}`); bad++ }
  // En photo : ce qui a un défaut, et trois tailles à regarder.
  if (photos && (lignes.length || / fr (large|accessibility2|accessibility5)$/.test(cas))) execFileSync('xcrun', ['simctl', 'io', sim, 'screenshot', '--type=png', `${photos}/${cas.replaceAll(' ', '_')}_${ecran}.png`], {stdio: 'ignore'})
}
console.log(`${cas} : ${vus} écrans, ${boutons} boutons, ${bad} défaut(s)${absents.length ? ', absents : ' + absents.join(' ') : ''}`)
if (!vus || !boutons) { console.log('ÉCHEC : rien de mesuré'); bad++ }
process.exit(bad ? 1 : 0)
