// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.
/** La stèle d'une console (docs/plongee.md) : longueurs en part de sa hauteur. */
export const STELE = {
 "width": 0.6,
 "half": 0.8,
 "radiusLarge": 0.075,
 "radiusSmall": 0.02,
 "topOffset": -0.02,
 "topScale": 1.07,
 "bottomOffset": -0.015,
 "bottomScale": 1.05,
 "hue": 64,
 "saturate": 1.12,
 "beam": {
  "rest": 2,
  "lit": 4,
  "restColor": "#FFF1F8",
  "litColor": "#FFFAFD",
  "glow": [
   "#FFF1F8",
   "#FF8FC2",
   "#D9498F"
  ],
  "off": "#05070A"
 },
 "small": {
  "image": 0.84,
  "radiusLarge": 0.09,
  "radiusSmall": 0.03,
  "cutTop": 0.2,
  "cutBottom": 0.62,
  "gap": 0.02,
  "off": 0.5
 },
 "motion": {
  "beam": 300,
  "open": 720,
  "close": 560,
  "beamOff": 300,
  "power": 1.7,
  "travel": 0.92,
  "grow": 1.7
 }
}
/** Le démarrage (docs/mouvement.md) : temps en millisecondes depuis la première image de l'app. */
export const STARTUP = {
 "normal": {
  "wake": [
   0,
   200
  ],
  "beam": [
   90,
   330
  ],
  "move": [
   200,
   560
  ],
  "picture": [
   240,
   600
  ],
  "home": [
   330,
   640
  ],
  "homeShift": 10
 },
 "first": {
  "move": [
   60,
   420
  ],
  "home": [
   200,
   560
  ]
 },
 "title": {
  "wake": [
   0,
   200
  ],
  "beamFrom": 90,
  "text": [
   180,
   380
  ],
  "reducedFade": 200
 },
 "slow": {
  "say": 2000,
  "offer": 8000
 }
}
/** Les signes des boutons de manette : grille de 24, trait de 2.2. */
export const BUTTON_SIGNS = {
 "croix": "M6.5 6.5l11 11M17.5 6.5l-11 11",
 "rond": "M12 18.5a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13z",
 "carre": "M6.5 6.5h11v11h-11z",
 "triangle": "M12 5.5l7 12H5z",
 "lignes": "M5 7.5h14M5 12h14M5 16.5h14",
 "cadres": "M4.5 4.5h10v10h-10zM9.5 17.5v2h10v-10h-2",
 "veille": "M12 4v7.5M7.5 6.7a7 7 0 1 0 9 0"
}
/** Ce que montre chaque appareil pour chaque bouton : un texte, « @nom » pour un signe, « x.nom » pour un texte à traduire. */
export const BUTTON_LEGEND = {
 "deck": {
  "A": "A",
  "B": "B",
  "X": "X",
  "Y": "Y",
  "L1": "L1",
  "R1": "R1",
  "start": "@lignes",
  "select": "@cadres",
  "guide": "…"
 },
 "xbox": {
  "A": "A",
  "B": "B",
  "X": "X",
  "Y": "Y",
  "L1": "LB",
  "R1": "RB",
  "start": "@lignes",
  "select": "@cadres",
  "guide": "@veille"
 },
 "ps": {
  "A": "@croix",
  "B": "@rond",
  "X": "@carre",
  "Y": "@triangle",
  "L1": "L1",
  "R1": "R1",
  "start": "@lignes",
  "select": "Create",
  "guide": "PS"
 },
 "switch": {
  "A": "A",
  "B": "B",
  "X": "X",
  "Y": "Y",
  "L1": "L",
  "R1": "R",
  "start": "+",
  "select": "−",
  "guide": "@veille"
 },
 "tele": {
  "A": "OK",
  "B": "@retour",
  "start": "@lignes"
 },
 "clavier": {
  "A": "↵",
  "B": "x.echap",
  "X": "X",
  "Y": "Y",
  "L1": "[",
  "R1": "]",
  "start": "M",
  "select": "C",
  "guide": "V"
 }
}
