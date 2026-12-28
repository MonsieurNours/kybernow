#!/usr/bin/env node
// Joue la plongée de l'écran d'essai dans Chrome sans fenêtre : cadence, repos, et passage à la vidéo au pixel.
//   node tools/bloc/web/mesure.mjs [dossier pour les images] [option de Chrome…]
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chrome, servir } from "../../../brand/v3/tools/chrome.mjs";

const RACINE = resolve(dirname(fileURLToPath(import.meta.url)), "../../.."), OUT = process.argv[2] && resolve(process.argv[2]), dort = (ms) => new Promise((r) => setTimeout(r, ms));
if (OUT) mkdirSync(OUT, { recursive: true });
const s = await servir(RACINE), c = await chrome(process.argv.slice(3));
try {
  const p = await c.page(1280, 800);
  await p.va(s.url + "/tools/bloc/web/index.html");
  await p.js("vue.ready.then(()=>{document.getElementById('commandes').style.display='none'})"); await dort(700);
  const photo = async (n) => { const b = await p.photo(); if (OUT) writeFileSync(join(OUT, n + ".png"), b); };
  const etape = async (nom, ms, js = "") => { await p.js(`vide();${js};1`); await dort(ms); console.log(`${nom} : ${await p.js("lit()")} (${await p.js("vue.block.phase")})`); };
  await photo("accueil");
  await etape("repos", 1500);
  // La vidéo de l'essai tient dans la page, avec des bandes noires : la plongée doit finir dessus.
  await p.js("vue.block.setStage({x:0,y:0,width:innerWidth,height:innerHeight});1");
  await etape("ouverture", 1300, "vue.block.open()"); await photo("dedans");
  await etape("dans l'image", 1000);
  await etape("passage à la vidéo", 700, "document.getElementById('video').style.visibility='visible';vue.block.videoReady()"); await photo("video");
  await etape("pendant la session", 1000);
  await etape("fermeture", 1300, "vue.block.close()"); await photo("retour");
  await etape("interrompu", 1500, "vue.block.open();setTimeout(()=>vue.block.close(),600)");
  await p.media({ "prefers-reduced-motion": "reduce" }); await dort(100);
  await etape("ouverture en mouvement réduit", 600, "vue.block.open()");
  if (p.erreurs.length) throw new Error(p.erreurs.join("\n"));
} finally { await c.fermer(); s.fermer(); }
