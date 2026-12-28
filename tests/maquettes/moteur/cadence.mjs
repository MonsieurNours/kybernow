/* La cadence d'une animation. Deux sources : la liste des instants où l'app a vraiment affiché une image (le plus sûr),
   ou un film de l'écran (simulateur, VM), dont on compte les images qui changent. */
import {execFile} from 'node:child_process';
import {promisify} from 'node:util';
import {Souci,lisJson} from './outils.mjs';
const lance=promisify(execFile);
export function mesure(instants,{cible=60}={}){const t=[...instants].sort((a,b)=>a-b),e=t.slice(1).map((v,i)=>v-t[i]).filter(v=>v>0);if(e.length<4)throw new Souci('moins de cinq images : la cadence ne se mesure pas');const s=[...e].sort((a,b)=>a-b),q=p=>s[Math.min(s.length-1,Math.floor(p*s.length))],pas=1000/cible,duree=t.at(-1)-t[0];
 const perdues=e.reduce((n,v)=>n+Math.max(0,Math.round(v/pas)-1),0),r={images:t.length,duree:Math.round(duree),moyenne:Math.round(e.length*1e4/duree)/10,median:Math.round(q(.5)*10)/10,p95:Math.round(q(.95)*10)/10,pire:Math.round(s.at(-1)*10)/10,perdues,cible};
 // fluide : au plus 5 % d'images perdues, et jamais trois de suite
 r.fluide=perdues<=Math.max(1,e.length*.05)&&s.at(-1)<=pas*3.5;return r}
export async function duFilm(f){const{stdout}=await lance('ffprobe',['-v','error','-select_streams','v:0','-show_entries','frame=pts_time','-of','csv=p=0',f],{maxBuffer:1<<26}).catch(e=>{throw new Souci('film illisible (ffprobe) : '+e.message.split('\n')[0])});const pts=stdout.trim().split('\n').map(x=>parseFloat(x)*1000).filter(Number.isFinite);
 // les images identiques à la précédente ne comptent pas : ffmpeg les nomme
 const{stderr}=await lance('ffmpeg',['-hide_banner','-i',f,'-vf','mpdecimate=hi=200:lo=100:frac=0.0005,showinfo','-f','null','-'],{maxBuffer:1<<28});const v=[...stderr.matchAll(/pts_time:([\d.]+)/g)].map(m=>+m[1]*1000);return{instants:v.length>4?v:pts,film:pts.length}}
export async function cadence(f,cible){const x=/\.json$/.test(f)?lisJson(f):await duFilm(f);return mesure(Array.isArray(x)?x:x.instants,{cible:x.cible||cible})}
