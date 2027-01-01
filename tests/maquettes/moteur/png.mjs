// PNG 8 bits, sans dépendance. Une image = {l, h, d} : largeur, hauteur, pixels RVBA.
import {deflateSync,inflateSync,crc32} from 'node:zlib';
import {readFileSync} from 'node:fs';

const SIG=Buffer.from([137,80,78,71,13,10,26,10]);
export function lisPng(b){if(typeof b==='string')b=readFileSync(b);if(!b.subarray(0,8).equals(SIG))throw Error('ce fichier n’est pas un PNG');
 let p=8,l,h,bits,type,pal,tr;const idat=[];
 while(p<b.length){const n=b.readUInt32BE(p),t=b.toString('latin1',p+4,p+8),x=b.subarray(p+8,p+8+n);p+=12+n;
  if(t==='IHDR'){l=x.readUInt32BE(0);h=x.readUInt32BE(4);bits=x[8];type=x[9];if(x[12])throw Error('PNG entrelacé : enregistrez-le sans entrelacement')}else if(t==='PLTE')pal=x;else if(t==='tRNS')tr=x;else if(t==='IDAT')idat.push(x);else if(t==='IEND')break}
 if(bits!==8&&bits!==16)throw Error(`PNG à ${bits} bits par canal : 8 ou 16 attendus`);
 const can={0:1,2:3,3:1,4:2,6:4}[type],o=bits/8,bpp=can*o,rang=l*bpp,brut=inflateSync(Buffer.concat(idat)),s=Buffer.alloc(rang*h);
 for(let y=0,q=0;y<h;y++){const f=brut[q++],k=y*rang,a=k-rang;
  for(let i=0;i<rang;i++){const g=i>=bpp?s[k+i-bpp]:0,u=y?s[a+i]:0,c=y&&i>=bpp?s[a+i-bpp]:0;let v=brut[q+i];
   if(f===1)v+=g;else if(f===2)v+=u;else if(f===3)v+=(g+u)>>1;else if(f===4){const z=g+u-c,A=Math.abs(z-g),B=Math.abs(z-u),C=Math.abs(z-c);v+=A<=B&&A<=C?g:B<=C?u:c}
   s[k+i]=v}
  q+=rang}
 const d=new Uint8Array(l*h*4);
 for(let i=0,n=l*h;i<n;i++){const k=i*bpp,j=i*4;if(type===3){const c=s[k];d[j]=pal[c*3];d[j+1]=pal[c*3+1];d[j+2]=pal[c*3+2];d[j+3]=tr&&c<tr.length?tr[c]:255}
  else if(can<3){d[j]=d[j+1]=d[j+2]=s[k];d[j+3]=can===2?s[k+o]:255}else{d[j]=s[k];d[j+1]=s[k+o];d[j+2]=s[k+2*o];d[j+3]=can===4?s[k+3*o]:255}}
 return{l,h,d}}

const bloc=(t,x)=>{const b=Buffer.alloc(12+x.length);b.writeUInt32BE(x.length,0);b.write(t,4,'latin1');b.set(x,8);b.writeUInt32BE(crc32(b.subarray(4,8+x.length)),8+x.length);return b};
export function ecrisPng({l,h,d},niveau=4){const r=l*3,b=Buffer.alloc((r+1)*h);
 // filtre « haut » : court à calculer, et très efficace sur des interfaces
 for(let y=0;y<h;y++){const q=y*(r+1);b[q]=y?2:0;for(let x=0;x<l;x++)for(let c=0;c<3;c++){const v=d[(y*l+x)*4+c];b[q+1+x*3+c]=y?v-d[((y-1)*l+x)*4+c]:v}}
 const e=Buffer.alloc(13);e.writeUInt32BE(l,0);e.writeUInt32BE(h,4);e.set([8,2,0,0,0],8);return Buffer.concat([SIG,bloc('IHDR',e),bloc('IDAT',deflateSync(b,{level:niveau})),bloc('IEND',Buffer.alloc(0))])}

export const coupe=(im,x,y,l,h)=>{x=Math.max(0,Math.round(x));y=Math.max(0,Math.round(y));l=Math.min(im.l-x,Math.round(l));h=Math.min(im.h-y,Math.round(h));const d=new Uint8Array(Math.max(0,l)*Math.max(0,h)*4);for(let i=0;i<h;i++)d.set(im.d.subarray(((y+i)*im.l+x)*4,((y+i)*im.l+x+l)*4),i*l*4);return{l,h,d}};
// un quart de tour à gauche : une vue que l'app a couchée elle-même, à droite
export const redresse=im=>{const l=im.h,h=im.l,d=new Uint8Array(l*h*4);for(let y=0;y<h;y++)for(let x=0;x<l;x++){const a=(x*im.l+im.l-1-y)*4,b=(y*l+x)*4;d[b]=im.d[a];d[b+1]=im.d[a+1];d[b+2]=im.d[a+2];d[b+3]=im.d[a+3]}return{...im,l,h,d}};
// la même image en plus petit, chaque point étant la moyenne de ceux qu'il couvre
export const reduit=(im,l,h)=>{const d=new Uint8Array(l*h*4),kx=im.l/l,ky=im.h/h;for(let y=0;y<h;y++)for(let x=0;x<l;x++){const s=[0,0,0];let n=0;const y1=(y+1)*ky,x1=(x+1)*kx;
 for(let j=Math.floor(y*ky);j<Math.min(im.h,Math.ceil(y1-1e-9));j++){const b=Math.min(j+1,y1)-Math.max(j,y*ky);for(let i=Math.floor(x*kx);i<Math.min(im.l,Math.ceil(x1-1e-9));i++){const p=b*(Math.min(i+1,x1)-Math.max(i,x*kx)),a=(j*im.l+i)*4;n+=p;for(let c=0;c<3;c++)s[c]+=p*im.d[a+c]}}
 const q=(y*l+x)*4;for(let c=0;c<3;c++)d[q+c]=Math.round(s[c]/n);d[q+3]=255}return{l,h,d}};
