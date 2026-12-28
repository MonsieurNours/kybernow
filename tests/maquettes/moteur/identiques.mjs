// Deux écrans du catalogue qui donnent partout la même image : un geste sans effet, ou un doublon.
import {existsSync,readFileSync} from 'node:fs';
export function identiques(L){const P={};for(const p of L)if(existsSync(p.json))(P[p.ecran.id]??={})[p.cle.replace(p.ecran.id,'')]=JSON.parse(readFileSync(p.json)).pixels;
 const G={};for(const[id,x]of Object.entries(P))(G[JSON.stringify(Object.entries(x).sort())]??=[]).push(id);// au démarrage, la première image de l'app doit être celle du système : ces doublons-là sont voulus
 return Object.values(G).map(l=>l.filter(x=>!x.startsWith('demarrage.'))).filter(l=>l.length>1)}
