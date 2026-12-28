// Les défauts semés exprès : on abîme la maquette dans la page, on la fait passer pour l'app, et le banc doit dire quoi et où.
const css=(s,p)=>`const s=document.createElement('style');s.textContent=${JSON.stringify(`.scene.on ${s}{${p}}`)};document.head.append(s)`;
export const DEFAUTS=[
 {nom:'bouton décalé de 2 points',ecran:'link.accueil',js:css('[data-a=connecter]','translate:2px 0'),type:'decalage',sur:/connecter|Se connecter/},
 {nom:'texte décalé de 2 points vers le bas',ecran:'link.accueil',js:css('h1','position:relative;top:2px'),type:'decalage',sur:/PC du bureau/},
 {nom:'icône décalée de 2 points',ecran:'phone.accueil',js:css('[data-a=reglagesapp] svg','translate:-2px 0'),type:'decalage',sur:/reglagesapp|p-rond/},
 {nom:'fond d’un bouton d’une couleur voisine',ecran:'link.accueil',js:css('[data-a=connecter]','filter:brightness(1.04)'),type:'couleur',sur:/connecter/},
 {nom:'fond d’un panneau, 2 niveaux d’écart',ecran:'computer.image',js:css('.rg-rail','filter:none;box-shadow:inset 0 0 0 999px rgb(255 255 255/.01)'),type:['couleur','zone'],sur:/rg-rail/},
 {nom:'couleur de texte voisine',ecran:'computer.image',js:css('.rg-feuille h1','color:#8A99A3'),type:'couleur',sur:/Image/},
 {nom:'texte coupé',ecran:'link.accueil',js:css('.l-prof p','max-width:120px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap'),type:'coupe',sur:/Pour jouer/},
 {nom:'texte coupé dans un bouton',ecran:'phone.ami',js:`const b=document.querySelector('.scene.on [data-a=rendre] span');b.textContent=b.textContent.slice(0,-4)+'…'`,type:'coupe',sur:/Rendre/},
 {nom:'graisse fausse, 600 au lieu de 700 sur un titre',ecran:'computer.image',js:css('.rg-feuille h1','font-weight:500!important'),type:'graisse',sur:/Image/},
 {nom:'graisse fausse, texte courant en 500',ecran:'link.accueil',js:css('.l-col .d2','font-weight:500'),type:'graisse',sur:/Écran de|Windows/},
 {nom:'police fausse',ecran:'link.accueil',js:css('h1','font-family:Arial!important'),type:['texte','graisse'],sur:/PC du bureau/},
 {nom:'élément absent : une icône',ecran:'link.accueil',js:css('[data-a=reglagesapp] svg','visibility:hidden'),type:'absent',sur:/svg/},
 {nom:'élément absent : un bouton',ecran:'phone.accueil',js:css('.p-act [data-a=reglages]','visibility:hidden'),type:['absent','texte','dimension','zone'],sur:/Votre ordinateur|reglages/},
 {nom:'élément absent : une jaquette',ecran:'link.accueil',js:css('[data-v=rue]','visibility:hidden'),type:['absent','zone'],sur:/rue|jq|Rue/i},
 {nom:'élément en trop',ecran:'computer.image',js:`const d=document.createElement('div');d.style.cssText='position:absolute;left:600px;top:40px;width:90px;height:24px;background:#6D5BFF;z-index:99';document.querySelector('.scene.on .ecran').append(d)`,type:'zone',sur:/./},
 {nom:'ombre oubliée',ecran:'link.compte',js:css('.sf-c','filter:none!important'),type:'ombre',sur:/sf/},
 {nom:'ombre oubliée sous une jaquette, en clair',ecran:'link.tout',theme:'clair',js:css('.sf .jq','box-shadow:none!important'),type:['ombre','zone'],sur:/jq/},
 {nom:'rayon faux',ecran:'link.accueil',js:css('[data-a=reglages]','border-radius:16px!important'),type:'coin',sur:/reglages/},
 {nom:'largeur fausse',ecran:'phone.accueil',js:css('.p-act .pr','margin-right:4px'),type:['dimension','decalage','coupe'],sur:/./},
 {nom:'interligne faux',ecran:'computer.image',js:css('.rg-txt p','line-height:1.7!important'),type:['decalage','texte','dimension'],sur:/./,max:20}
];
// Ce qui doit passer : le même écran, et le même avec un autre lissage des lettres.
export const TOLERES=[
 {nom:'la maquette elle-même',js:''},
 {nom:'un autre lissage des lettres',js:`const s=document.createElement('style');s.textContent='*{-webkit-font-smoothing:antialiased!important;text-rendering:geometricPrecision!important}';document.head.append(s)`},
 {nom:'tout décalé d’un demi-point',js:css('.l-col,.rg-feuille','translate:.5px 0')}
];
