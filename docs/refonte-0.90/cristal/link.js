/* Link : ordinateur, télé, téléphone. Le même geste partout : le trait s'allume, le bloc s'ouvre, l'image prend l'écran.
   Dans l'ordre : les titres et leurs jaquettes, les ordinateurs, les surfaces (menus, feuilles, palette, demandes), puis les trois scènes. */

/* ===== Les titres : tous inventés. Une illustration de 1600 × 900 sert à la jaquette (son milieu, en portrait) et à l'image de la session. ===== */
const ART=(()=>{
const al=n=>()=>((n=n*16807%2147483647)-1)/2147483646;
const dg=(id,c,v='0 0 0 1')=>{const[x1,y1,x2,y2]=v.split(' ');return`<linearGradient id="${id}" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}">${c.map((k,i)=>`<stop offset="${(i/(c.length-1)).toFixed(2)}" stop-color="${k}"/>`).join('')}</linearGradient>`};
const rg=(id,c,o=1)=>`<radialGradient id="${id}"><stop offset="0" stop-color="${c}" stop-opacity="${o}"/><stop offset="1" stop-color="${c}" stop-opacity="0"/></radialGradient>`;
const fond=(c)=>dg('ci',c),plein='<rect width="1600" height="900" fill="url(#ci)"/>';
const crete=(n,y,a,pas=80)=>{const r=al(n);let d=`M-60 940L-60 ${y}`;for(let x=-60;x<=1680;x+=pas)d+=`L${x+r()*pas*.6|0} ${y+(r()-.5)*2*a|0}`;return d+'L1700 940Z'};
const onde=(y,a,l,ph=0)=>{let d=`M-100 940L-100 ${y}`;for(let x=-100;x<1800;x+=l)d+=`q${l/4} ${-a} ${l/2} 0t${l/2} 0`;return d+'L1800 940Z'};
const lisse=(y,p)=>`M-20 940L-20 ${y}C${p}L1620 940Z`;
const A={
 col(){ // la route de nuit, deux traînées de phares
  const r=al(11),et=Array.from({length:70},()=>`<circle cx="${r()*1600|0}" cy="${r()*380|0}" r="${(r()*1.7+.5).toFixed(1)}" opacity="${(.3+r()*.6).toFixed(2)}"/>`).join('');
  const v='M760 940C700 800 1180 770 1130 690C1080 616 720 640 742 572C760 520 930 526 900 486C884 462 836 458 840 436';
  return dg('ci',['#0B0F33','#2A1F66','#8C3B86','#F0785A'])+dg('m1',['#6A3480','#3A1D5E'])+dg('m2',['#33205E','#1A1240'])+dg('m3',['#17123A','#0A0820'])+rg('l','#FFE3C2',.55)+`|${plein}<g fill="#fff">${et}</g><circle cx="800" cy="300" r="330" fill="url(#l)"/><circle cx="800" cy="292" r="118" fill="#FFF1DC"/><circle cx="846" cy="264" r="104" fill="#F7D9BE" opacity=".45"/>
  <path d="${crete(5,470,74,70)}" fill="url(#m1)"/><path d="${crete(23,590,70,90)}" fill="url(#m2)"/><path d="M-20 940V700L240 610L470 690L640 640L720 560L860 420L980 540L1120 600L1330 560L1620 690V940Z" fill="url(#m3)"/>
  <path d="${v}" fill="none" stroke="#05040F" stroke-width="58"/><path d="${v}" fill="none" stroke="#FF4D5E" stroke-width="26" opacity=".24"/><path d="${v}" fill="none" stroke="#FF6A5E" stroke-width="7" transform="translate(-9 0)"/><path d="${v}" fill="none" stroke="#FFF1C9" stroke-width="5" transform="translate(12 0)"/>
  <path d="M430 940L470 800L560 760L610 940ZM1000 940L1080 830L1210 800L1300 940Z" fill="#070516"/>`},
 cap(){ // un voilier sous le vent
  return dg('ci',['#0E6E8C','#58B7B4','#FBE3B4','#FFC98A'])+dg('v1',['#FFFFFF','#E9DCC3'],'0 0 1 1')+dg('v2',['#FF7A4D','#D93E3E'])+dg('o1',['#2FA3A6','#167C8C'])+dg('o2',['#14808F','#0C5570'])+dg('o3',['#0B5570','#052C44'])+`|${plein}<circle cx="1010" cy="430" r="86" fill="#FFF3D6"/><g fill="#fff" opacity=".55"><path d="M180 210c60-50 130-40 170 0h120c30 0 30 34 0 34H170c-36 0-30-34 10-34zM1150 150c50-44 120-36 150 0h110c28 0 28 30 0 30h-260c-34 0-30-30 0-30z"/></g>
  <path d="M-20 560L300 470L520 520L700 492L760 560Z" fill="#3E8F97" opacity=".7"/><path d="${onde(560,20,240)}" fill="url(#o1)"/>
  <g transform="rotate(-9 800 640)"><path d="M806 640V96" stroke="#3A2A22" stroke-width="12"/><path d="M822 120C1010 270 1080 460 1062 604L822 612Z" fill="url(#v1)"/><path d="M822 420C930 424 1020 426 1063 470C1068 520 1066 560 1062 604L822 612Z" fill="#E8553F"/><path d="M790 150C730 330 640 500 548 604L790 616Z" fill="url(#v2)"/><path d="M790 150C760 330 720 500 690 611L790 616Z" fill="#fff" opacity=".16"/><path d="M520 634H1120C1080 716 1010 748 930 748H690C600 748 548 706 520 634Z" fill="#20303C"/><path d="M520 634H1120L1110 656H532Z" fill="#FBE9CB"/></g>
  <path d="${onde(716,26,300)}" fill="url(#o2)"/><path d="M560 730c90 26 160 26 250 0s170-20 260 6" fill="none" stroke="#DFF7F2" stroke-width="9" stroke-linecap="round" opacity=".85"/><path d="${onde(812,24,360)}" fill="url(#o3)"/>`},
 quin(){ // des pions en quinconce
  const C=['#F4B942','#EF6351','#F6EAD7','#3FB6A8','#2B6CB0'],r=al(77);let s='';
  for(let j=-1;j<8;j++)for(let i=-1;i<12;i++){const x=i*150+(j&1?75:0)+25,y=j*130+40,k=r()*5|0,h=r()>.62?26:10;s+=`<ellipse cx="${x+14}" cy="${y+h+12}" rx="62" ry="58" fill="#062A2C" opacity=".5"/><circle cx="${x}" cy="${y+h*.55|0}" r="60" fill="${C[k]}"/><circle cx="${x}" cy="${y+h*.55|0}" r="60" fill="#000" opacity=".28"/><circle cx="${x}" cy="${y-h*.45|0}" r="60" fill="${C[k]}"/><circle cx="${x}" cy="${y-h*.45|0}" r="60" fill="url(#br)"/><circle cx="${x}" cy="${y-h*.45|0}" r="34" fill="none" stroke="#000" stroke-opacity=".14" stroke-width="7"/>`}
  return dg('ci',['#14565A','#0B3A40'],'0 0 1 1')+dg('br',['rgba(255,255,255,.34)','rgba(255,255,255,0)'],'0 0 1 1')+dg('om',['rgba(5,20,24,0)','rgba(5,20,24,0)','rgba(5,20,24,.55)'])+`|${plein}${s}<rect width="1600" height="900" fill="url(#om)"/>`},
 potager(){ // la ferme et ses rangs
  let rangs='';for(let i=-9;i<=9;i++)rangs+=`<path d="M${800+i*46} 520L${800+i*210} 940h64L${800+i*46+15} 520Z" fill="${i&1?'#5F8F2F':'#86B63C'}"/>`;
  const car=(x,y,k)=>`<g transform="translate(${x} ${y}) scale(${k})"><path d="M0 0C-70-90-120-110-150-190C-80-190-40-140-14-90C-30-170-20-230 10-280C44-226 44-160 26-90C56-140 96-180 160-176C126-100 70-60 24 0Z" fill="#3E7D2A"/><path d="M4-10C-20-120 0-180 10-250C30-180 30-110 12-10Z" fill="#6FB23E"/><path d="M-92 60C-96-10-50-34 6-34S104-10 100 60C96 130 60 170 60 200H-52C-52 170-88 130-92 60Z" fill="#F07F2D"/><path d="M-86 30c40 14 70 14 96 4M-70 92c30 12 50 12 76 2M96 56c-24 12-40 14-60 8" stroke="#B9531A" stroke-width="9" fill="none" stroke-linecap="round"/><path d="M-62 10c14-22 34-28 52-28" stroke="#FFC38A" stroke-width="12" fill="none" stroke-linecap="round"/></g>`;
  return dg('ci',['#5CB8D6','#BCE4DC','#FFF0C4'])+dg('h1',['#A9CF7B','#7FB35A'])+dg('h2',['#7DB24C','#558C34'])+dg('te',['#6A9A34','#3F6B22'])+`|${plein}<circle cx="1050" cy="200" r="78" fill="#FFF6D0"/><g fill="#fff" opacity=".8"><path d="M560 170c30-44 96-44 120-4c40-10 70 10 70 40H520c0-24 14-38 40-36zM1190 260c24-32 74-32 94-2c30-8 54 8 54 30h-180c0-18 12-30 32-28z"/></g>
  <path d="${lisse(430,'260 330 520 350 760 420S1300 330 1620 400')}" fill="url(#h1)"/><path d="${lisse(520,'300 420 520 470 800 500S1280 420 1620 480')}" fill="url(#h2)"/>
  <g transform="translate(700 318)"><path d="M0 74L100 0L200 74V190H0Z" fill="#C6473A"/><path d="M-18 84L100-8L218 84L204 98L100 18L-4 98Z" fill="#FFF6E4"/><path d="M66 190V118H134V190Z" fill="#FFF6E4"/><path d="M66 118L134 190M134 118L66 190" stroke="#C6473A" stroke-width="7"/><path d="M200 74h64c26 0 26 116 26 116h-90z" fill="#A5392F"/></g>
  <path d="M-20 940V520C300 500 560 516 800 512S1340 500 1620 520V940Z" fill="url(#te)"/>${rangs}${car(610,800,.92)}${car(1010,790,.86)}${car(810,850,1.16)}`},
 cita(){ // un château de poche sur son île
  const P=(x,y,z)=>[800+(x-y)*46,440+(x+y)*25.6-z*50],pt=a=>a.map(q=>q.map(v=>v.toFixed(1)).join()).join(' ');
  const b=(x,y,z,w,d,h,[t,g,k])=>`<polygon points="${pt([P(x,y,z+h),P(x+w,y,z+h),P(x+w,y+d,z+h),P(x,y+d,z+h)])}" fill="${t}"/><polygon points="${pt([P(x,y+d,z+h),P(x+w,y+d,z+h),P(x+w,y+d,z),P(x,y+d,z)])}" fill="${g}"/><polygon points="${pt([P(x+w,y,z+h),P(x+w,y+d,z+h),P(x+w,y+d,z),P(x+w,y,z)])}" fill="${k}"/>`;
  const PI=['#FFF3DC','#E9C9A0','#B98A6B'],HE=['#9CCB6B','#6E9C48','#4E7A3A'],TE=['#8A6248','#74503C','#553829'],RO='#D9503F',RS='#A83340';
  const cr=(x,y,z,w,d)=>{let s='';for(let i=0;i<w;i+=.5)s+=b(x+i,y,z,.28,.24,.26,PI);for(let i=.5;i<d;i+=.5)s+=b(x,y+i,z,.24,.28,.26,PI)+b(x+w-.24,y+i,z,.24,.28,.26,PI);for(let i=0;i<w;i+=.5)s+=b(x+i,y+d-.24,z,.28,.24,.26,PI);return s};
  const toit=(x,y,z,w,h)=>{const s=P(x+w/2,y+w/2,z+h);return`<polygon points="${pt([P(x-.1,y+w+.1,z),P(x+w+.1,y+w+.1,z),s])}" fill="${RO}"/><polygon points="${pt([P(x+w+.1,y-.1,z),P(x+w+.1,y+w+.1,z),s])}" fill="${RS}"/>`};
  const tour=(x,y,h,t)=>b(x,y,0,1,1,h,PI)+(t?toit(x,y,h,1,1.3):cr(x,y,h,1,1));
  const drap=(x,y,z)=>{const[p,q]=P(x,y,z);return`<path d="M${p} ${q}v-62" stroke="#5A3A2C" stroke-width="5"/><path d="M${p} ${q-62}l52 14l-52 18z" fill="#F4B942"/>`};
  const ar=(x,y,k=1)=>{const[p,q]=P(x,y,0);return`<path d="M${p} ${q}v-14" stroke="#553829" stroke-width="7"/><path d="M${p-20*k} ${q-10}L${p} ${q-66*k}L${p+20*k} ${q-10}Z" fill="#3F7A46"/><path d="M${p} ${q-66*k}L${p+20*k} ${q-10}H${p}Z" fill="#2C5C39"/>`};
  return dg('ci',['#BFE6E4','#5DB4C6','#1F7FA3'])+rg('ec','#EFFFFB',.9)+`|${plein}<ellipse cx="800" cy="690" rx="640" ry="300" fill="url(#ec)" opacity=".55"/><g transform="translate(0 40)">${b(-3.6,-3.6,-1,7.6,7.6,.5,TE)}${b(-3.6,-3.6,-.5,7.6,7.6,.5,HE)}${ar(-3,-2.4)}${ar(-2.4,-3,.9)}${ar(3.2,-3)}
  ${b(-2.2,-2.2,0,4.4,.4,1.3,PI)}${b(-2.2,-2.2,0,.4,4.4,1.3,PI)}${tour(-2.6,-2.6,2,1)}${tour(1.6,-2.6,2,1)}${tour(-2.6,1.6,2,1)}${b(-1.1,-1.1,0,2,2,3,PI)}${cr(-1.1,-1.1,3,2,2)}${b(-.6,-.6,3,1,1,1.2,PI)}${toit(-.6,-.6,4.2,1,1.5)}${drap(-.1,-.1,5.6)}
  ${b(1.8,-1.8,0,.4,3.6,1.3,PI)}${b(-1.8,1.8,0,3.6,.4,1.3,PI)}${tour(1.6,1.6,2,0)}<polygon points="${pt([P(-.5,2.2,0),P(.3,2.2,0),P(.3,2.2,.85),P(-.1,2.2,1.1),P(-.5,2.2,.85)])}" fill="#5A3A2C"/>${ar(3.1,2.6,.9)}${ar(2.7,3.3)}${ar(-2.8,3.2,.9)}</g>`},
 rue(){ // la ville sous la pluie
  const r=al(41);let s='';const im=(x0,x1,h,c,g)=>{const w=x1-x0;s+=`<rect x="${x0}" y="${640-h}" width="${w}" height="${h}" fill="${c}"/>`;for(let y=640-h+26;y<600;y+=38)for(let x=x0+16;x<x1-18;x+=30)if(r()>g)s+=`<rect x="${x}" y="${y}" width="14" height="20" fill="${r()>.55?'#FFD08A':'#7FD6FF'}" opacity="${(.35+r()*.6).toFixed(2)}"/>`};
  im(120,330,360,'#142B5C',.6);im(1270,1480,400,'#142B5C',.6);im(560,660,300,'#1A3670',.62);im(930,1050,330,'#1A3670',.62);im(330,560,520,'#0E1F48',.55);im(1050,1270,560,'#0E1F48',.55);im(-20,180,620,'#091534',.6);im(1420,1620,600,'#091534',.6);
  const en=(x,y,w,h,c)=>`<rect x="${x-26}" y="${y-26}" width="${w+52}" height="${h+52}" fill="url(#${c})" opacity=".75"/><rect x="${x}" y="${y}" width="${w}" height="${h}" rx="6" fill="none" stroke="${c==='ro'?'#FF5C9A':'#57E3FF'}" stroke-width="7"/>`;
  let pl='';for(let i=0;i<90;i++){const x=r()*1700,y=r()*860,l=24+r()*40;pl+=`M${x|0} ${y|0}l${-l*.22|0} ${l|0}`}
  let re='';for(let i=0;i<46;i++){const x=300+r()*1000,y=660+r()*210,w=30+r()*110;re+=`<rect x="${x|0}" y="${y|0}" width="${w|0}" height="${3+r()*5|0}" rx="2" fill="${['#FF5C9A','#57E3FF','#FFD08A'][r()*3|0]}" opacity="${(.12+r()*.4).toFixed(2)}"/>`}
  return dg('ci',['#050B22','#12306E','#2E6FB8','#9FD0E8'])+rg('ro','#FF5C9A',.6)+rg('cy','#57E3FF',.55)+rg('ha','#CFEBFF',.8)+dg('so',['#16356F','#070F28'])+`|${plein}<ellipse cx="800" cy="600" rx="420" ry="300" fill="url(#ha)" opacity=".6"/>${s}
  ${en(496,250,44,190,'ro')}${en(1070,200,44,230,'cy')}${en(1140,470,96,44,'ro')}${en(392,500,110,40,'cy')}<path d="M510 280h16M510 310h16M510 340h16M510 370h16M510 400h16" stroke="#FFB3CF" stroke-width="8"/><path d="M1084 236h16M1084 270h16M1084 304h16M1084 338h16M1084 372h16" stroke="#C9F6FF" stroke-width="8"/>
  <path d="M-20 640H1620V940H-20Z" fill="url(#so)"/>${re}<path d="M640 640L330 940H1270L960 640Z" fill="#fff" opacity=".05"/>
  <g><ellipse cx="800" cy="826" rx="110" ry="16" fill="#02050F" opacity=".7"/><path d="M752 820L764 660C764 616 836 616 836 660L850 820Z" fill="#060B1C"/><path d="M772 812h22v14h-28zM808 812h22l8 14h-30z" fill="#02050F"/><path d="M800 640V470" stroke="#02050F" stroke-width="8"/><path d="M620 590C632 470 712 430 800 430S968 470 980 590C950 566 912 566 890 590C866 566 826 566 800 590C774 566 734 566 710 590C688 566 650 566 620 590Z" fill="#E8344E"/><path d="M800 430C712 430 632 470 620 590C650 566 688 566 710 590C720 520 750 460 800 430Z" fill="#FF6B78"/><path d="M800 430C850 460 880 520 890 590C912 566 950 566 980 590C968 470 888 430 800 430Z" fill="#B3203E"/><circle cx="800" cy="626" r="24" fill="#060B1C"/></g><path d="${pl}" stroke="#CFEBFF" stroke-width="2.200" opacity=".34"/>`},
 prof(){ // le sous-marin et ce qui dort dessous
  const r=al(9);let b='',p='';for(let i=0;i<40;i++)b+=`<circle cx="${r()*1600|0}" cy="${r()*860|0}" r="${(r()*4+1).toFixed(1)}" opacity="${(.12+r()*.35).toFixed(2)}"/>`;
  for(let i=0;i<16;i++){const x=560+r()*520,y=150+r()*130,k=.5+r()*.5;p+=`<path transform="translate(${x|0} ${y|0}) scale(${k.toFixed(2)})" d="M0 0C14-14 40-14 56 0C40 14 14 14 0 0ZM54 0L76-12V12Z"/>`}
  return dg('ci',['#1C8FA6','#0C5878','#052C4C','#020C1E'])+dg('fa',['rgba(255,240,190,.75)','rgba(255,240,190,0)'],'1 0 0 .7')+dg('co',['#FFD65C','#F0A02C','#A8621A'])+dg('ro',['#0A2440','#020814'])+`|${plein}<g fill="#fff" opacity=".10"><path d="M380-20L120 900H360L560-20ZM820-20L760 900H960L960-20ZM1240-20L1360 900H1560L1380-20Z"/></g><g fill="#8FE0E8" opacity=".5">${p}</g>
  <path d="M-40 760C180 560 520 540 800 600C1080 660 1300 560 1640 690V940H-40Z" fill="#04192F"/>
  <path d="M700 446L250 640L340 820L760 500Z" fill="url(#fa)"/>
  <g><path d="M1010 420L1092 368V500L1010 460Z" fill="#8A4E16"/><path d="M760 330V274H870V330Z" fill="#C97A1E"/><path d="M800 276V232H852" stroke="#C97A1E" stroke-width="14" fill="none"/><path d="M700 330H920C1000 330 1050 390 1050 430S1000 520 920 520H700C630 520 590 480 590 430S630 330 700 330Z" fill="url(#co)"/><circle cx="690" cy="424" r="50" fill="#7A4312"/><circle cx="690" cy="424" r="38" fill="#CFF6FF"/><path d="M664 408a30 30 0 0 1 40-16" stroke="#fff" stroke-width="9" fill="none" stroke-linecap="round"/><circle cx="820" cy="424" r="24" fill="#7A4312"/><circle cx="820" cy="424" r="15" fill="#CFF6FF"/><circle cx="910" cy="424" r="24" fill="#7A4312"/><circle cx="910" cy="424" r="15" fill="#CFF6FF"/><path d="M640 356C680 338 780 340 900 344" stroke="#FFEFB0" stroke-width="10" fill="none" stroke-linecap="round" opacity=".8"/><path d="M1096 350C1130 380 1130 420 1096 434C1130 450 1130 490 1096 518" stroke="#FFD65C" stroke-width="12" fill="none"/></g>
  <path d="M-20 940V800L160 730L300 820L460 780L620 860L780 820L960 870L1120 800L1300 850L1460 760L1620 820V940Z" fill="url(#ro)"/><g fill="#fff">${b}</g>`}};
// Les apps : un carré, la même coupe claire, un signe plein.
const I={
 montage:['#5B3FD6','#24135F','<path d="M92 118H308V232H92Z" fill="#fff"/><path d="M174 142L236 175L174 208Z" fill="#5B3FD6"/><path d="M92 254H196V300H92Z" fill="#fff" opacity=".72"/><path d="M208 254H308V300H208Z" fill="#fff" opacity=".42"/>'],
 maquette:['#1D9BC4','#0A3F5C','<path d="M200 88L302 144L200 200L98 144Z" fill="#fff"/><path d="M98 162L192 214V318L98 264Z" fill="#fff" opacity=".7"/><path d="M302 162L208 214V318L302 264Z" fill="#fff" opacity=".42"/>'],
 croquis:['#F2784B','#8E2A3C','<path d="M96 286C130 210 176 300 206 246S250 176 282 232" fill="none" stroke="#fff" stroke-width="20" stroke-linecap="round" opacity=".6"/><path d="M226 210L290 90L326 110L262 230L222 254Z" fill="#fff"/>'],
 son:['#26A97C','#0B4A46',[[96,54],[132,110],[168,190],[204,130],[240,216],[276,92],[300,40]].map(([x,h],i)=>`<rect x="${x-4}" y="${200-h/2}" width="20" height="${h}" rx="10" fill="#fff" opacity="${i%2?1:.66}"/>`).join('')],
 navigateur:['#3B82E8','#152F7D','<circle cx="200" cy="200" r="104" fill="none" stroke="#fff" stroke-width="18"/><path d="M96 200H304M200 96C262 150 262 250 200 304C138 250 138 150 200 96Z" fill="none" stroke="#fff" stroke-width="16"/>'],
 fichiers:['#8794A3','#333F4B','<path d="M92 122H172L196 148H308V170H92Z" fill="#fff" opacity=".62"/><path d="M92 176H308V292H92Z" fill="#fff"/>'],
 tableur:['#3F9B57','#12482F','<path d="M96 104H304V148H96Z" fill="#fff"/><path d="M96 160H158V296H96Z" fill="#fff" opacity=".72"/><path d="M170 160H304V204H170ZM170 216H304V250H170ZM170 262H304V296H170Z" fill="#fff" opacity=".44"/>'],
 terminal:['#3A4652','#0D141B','<path d="M104 134L172 200L104 266" fill="none" stroke="#fff" stroke-width="24"/><path d="M196 266H300" stroke="#fff" stroke-width="24"/>'],
 messages:['#E05290','#5E1A5C','<path d="M88 108H312V250H212L152 304V250H88Z" fill="#fff"/><path d="M128 158H272M128 200H226" stroke="#B0397A" stroke-width="18"/>']};
const url=s=>'data:image/svg+xml,'+encodeURIComponent(s.replace(/\s*\n\s*/g,' ')),M={};
const jeu=(k,vb,w,h)=>{const[d,c]=A[k]().split('|');return url(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb}" width="${w}" height="${h}" preserveAspectRatio="xMidYMid slice"><defs>${d}</defs>${c}</svg>`)};
const app=k=>{const[a,b,s]=I[k];return url(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 400" width="400" height="400"><defs>${dg('f',[a,b],'0 0 1 1')}</defs><path fill="url(#f)" d="M0 0H400V400H0Z"/><path d="M0 0H400L0 400Z" fill="#fff" opacity=".09"/>${s}</svg>`)};
const PH={valrouge:'jeu',veilleuse:'jeu2'};
return{jaquette:k=>M['j'+k]??=PH[k]?`img/${PH[k]}.webp`:I[k]?app(k):jeu(k,'500 0 600 900',480,720),large:k=>M['l'+k]??=PH[k]?`img/${PH[k]}.webp`:I[k]?null:jeu(k,'0 0 1600 900',1920,1080)}})();

// Le catalogue : nom, source ; une app n'a pas de nom ici, il est traduit.
const TIT={valrouge:['Valrouge','steam'],veilleuse:['La Veilleuse','gog'],col:['Col de Minuit','epic'],cap:['Cap Mistral','steam'],quin:['Quinconce','steam'],potager:['Potager & Cie','epic'],cita:['Petite Citadelle','ubisoft'],rue:['Rue Cobalt','ubisoft'],prof:['Profondeur 300','gog']};
const estApp=k=>!TIT[k],nomT=k=>TIT[k]?TIT[k][0]:t('ti.noms.'+k),srcT=k=>TIT[k]?.[1]??'app',rem=(s,o)=>s.replace(/\{(\w+)\}/g,(m,k)=>o[k]??m),TX=(k,o={})=>rem(t('ti.'+k),o);
// Ce qui est installé sur chaque ordinateur, du plus récent au plus ancien, et les favoris (retenus sur cet appareil).
const JEUX={
 par:{main:['valrouge','cap','col','quin','potager','rue','cita','prof','veilleuse','navigateur','fichiers'],studio:['maquette','croquis','son','navigateur','quin','fichiers'],attic:['veilleuse','prof','potager','cita','fichiers'],montage:['montage','son','croquis','fichiers','navigateur','messages','tableur'],station:['maquette','terminal','fichiers','navigateur'],accueil:['tableur','messages','navigateur','fichiers'],sam:['veilleuse','rue','col'],sam2:['veilleuse','rue']},
 fav:{main:['cap','quin'],studio:['croquis'],attic:['veilleuse'],montage:['son'],station:[]},
 favori(c,k){return(this.fav[c]||[]).includes(k)},
 bascule(c,k){const l=this.fav[c]??=[],i=l.indexOf(k);i<0?l.push(k):l.splice(i,1);return i<0},
 dernier(c){return this.par[c]?.[0]},
 joue(c,k){const l=this.par[c];l.splice(l.indexOf(k),1);l.unshift(k);this.neuf=k},
 suite(c){const l=(this.par[c]||[]).slice(1);return[...l.filter(k=>this.favori(c,k)),...l.filter(k=>!this.favori(c,k))]},
 quand(c,k){if(this.neuf===k)return t('m.maintenant');const i=(this.par[c]||[]).indexOf(k);return i<0||i>5?t('ti.jamais'):t('ti.quand')[i]}};
const jaq=(k,c='')=>`<span class="jq ${estApp(k)?'app':'j-'+k} ${c}"><img src="${ART.jaquette(k)}" alt="" draggable="false">${estApp(k)?'':`<b aria-hidden="true"><span>${ech(nomT(k))}</span></b>`}</span>`;
Object.assign(P,{etoile:'M12 3.500l2.600 5.500 6 .8-4.400 4.200 1.100 6L12 17.100 6.700 20l1.100-6L3.400 9.800l6-.8z',loupe:'M10.500 17a6.500 6.500 0 1 0 0-13 6.500 6.500 0 0 0 0 13zM15.300 15.300L20.500 20.500',ecranplus:'M3 5.500h11v9H3zM5.500 18.500h6M8.500 14.500v4M17 5.500h4v13h-4M17 9l4-3.500'});

/* ===== Les ordinateurs connus, chez soi et au studio ; la teinte est un choix par ordinateur. ===== */
const PARC={liste:'maison',i:{maison:0,studio:0},teinte:{main:'spectre',studio:'spectre',attic:'spectre',montage:'glacier',station:'glacier',accueil:'glacier',sam:'spectre'},hors:{attic:1,accueil:1},prof:{},
 de(l){return(l==='maison'?t('examples.computers').map((c,k)=>({...c,display:k===2&&this.hors.attic?t('p.eteint'):t('link.home.display')})):t('p.ordis')).map(c=>({...c,display:c.id==='accueil'&&!this.hors.accueil?t('link.home.display'):c.display,teinte:this.teinte[c.id],hors:!!this.hors[c.id],liste:l}))},
 tous(){return[...this.de('maison'),...this.de('studio')]},
 choisi(){return this.de(this.liste)[this.i[this.liste]]},
 // l'ordinateur d'un ami, le temps d'un prêt ou d'un partage : ses titres sont ceux que l'ami permet
 deSam(role){return{id:role==='invite'?'sam2':'sam',name:TX('sam'),os:'Windows 11 Pro',display:TX(role+'T'),teinte:'spectre',hors:false,liste:'sam',role}},
 // qui peut réveiller c : un autre ordinateur allumé du même lieu
 reveilleur(c){return this.de(c.liste).find(x=>x.id!==c.id&&!x.hors&&x.id!=='main')||this.de(c.liste).find(x=>x.id!==c.id&&!x.hors)},
 // la dernière image vue sur chaque ordinateur ; v- : sa vignette ; fond : celle du dernier titre lancé d'ici
 vue:{main:'jeu',studio:'pro',attic:'jeu2',montage:'pro2',station:'pro',accueil:'pro2',sam:'jeu2',sam2:'jeu2'},fond:{},image(c){return this.fond[c.id]||`img/${this.vue[c.id]||'jeu'}.webp`},vignette(c){return this.fond[c.id]||`img/v-${this.vue[c.id]||'jeu'}.webp`}};
// « Montrer les titres sur l'accueil », coupé dans les réglages de cet ordinateur : la rangée s'en va et le bloc prend sa place. Pareil si tous les titres sont cachés.
// L'interrupteur vit dans computer.js ; on lit son état après chaque appui.
PARC.sans={};PARC.sansTitres=c=>!c.role&&(!!PARC.sans[c.id]||!(JEUX.par[c.id]||[]).length);
document.addEventListener('click',e=>{const z=e.target.closest?.('[data-scene=computer],[data-scene=phoneset]');if(!z||!e.target.closest('[data-l=titres]'))return;const id=z.dataset.scene==='phoneset'?PARC.tel:PARC.choisi().id;setTimeout(()=>{const i=$('[data-l=titres] [role=switch]',z);if(i)PARC.sans[id]=i.getAttribute('aria-checked')!=='true'})});
// la place du bloc : la petite au-dessus des titres, la grande sans eux
const place=(avec,sans,q)=>({get x(){return(q()?sans:avec).x},get y(){return(q()?sans:avec).y},get s(){return(q()?sans:avec).s}});
for(const n of['jeu','jeu2','pro','pro2']){const i=new Image;i.src=`img/v-${n}.webp`}
const imageT=(k,c)=>ART.large(k)||`img/${{montage:'pro2',maquette:'pro'}[k]||PARC.vue[c.id]||'pro'}.webp`;
// La vignette d'un ordinateur : sa dernière image, son bloc posé dans le coin.
const vignette=(c,off,src)=>`<span class="vg ${off?'off':''}"><img src="${src||PARC.vignette(c)}" alt="" draggable="false">${petit(c.teinte,off?'eteint':'pret')}</span>`;
// La vignette choisie grandit et devient le décor.
function grandit(E,d,src){if(!d||CALME.matches)return;const e=E.getBoundingClientRect(),k=e.width/E.clientWidth,r=d.getBoundingClientRect(),W=E.clientWidth,H=E.clientHeight,i=new Image;i.src=src;i.className='grandit';E.append(i);
 const x=(r.left-e.left)/k,y=(r.top-e.top)/k,w=r.width/k,h=r.height/k;i.animate([{clipPath:`inset(${y}px ${W-x-w}px ${H-y-h}px ${x}px round 12px)`,transform:'scale(1)',opacity:1,filter:'blur(0) brightness(1)'},{opacity:.9,offset:.55},{clipPath:'inset(0px 0px 0px 0px round 0px)',transform:'scale(1.04)',opacity:0,filter:'blur(10px) brightness(.5)'}],{duration:560,easing:'cubic-bezier(.3,.1,.1,1)',fill:'forwards'}).onfinish=()=>i.remove()}
// La jaquette choisie s'envole et prend la forme de la moitié de cristal ; quand elle y est, le cristal montre déjà l'image du titre.
function envole(E,d,B,k){if(!d||CALME.matches)return null;const e=E.getBoundingClientRect(),z=e.width/E.clientWidth,r=d.getBoundingClientRect(),v=B.v,s=v.s*.9,g=document.createElement('div');if(!r.width)return null;
 const x=(r.left-e.left)/z,y=(r.top-e.top)/z,w=r.width/z,h=r.height/z,X=v.x-s/2,Y=v.y-s/2;g.className='envol';g.innerHTML=`<img src="${ART.jaquette(k)}" alt="" class="${estApp(k)?'app':'j-'+k}">`;E.append(g);
 // une seule boîte, du rectangle de la jaquette au triangle du cristal : les quatre coins glissent, celui du haut gauche rejoint la coupe
 const P=a=>`polygon(${a.map(([p,q])=>`${p}% ${q}%`).join()})`;g.style.cssText=`left:${X}px;top:${Y}px;width:${s}px;height:${s}px`;
 const a=g.animate([{transform:`translate(${x-X}px,${y-Y}px) scale(${w/s},${h/s})`,clipPath:P([[0,0],[100,0],[100,99],[99,100],[0,100]]),easing:'cubic-bezier(.4,0,.1,1)'},{transform:'none',clipPath:P([[50,50],[97,4],[97,87],[87,97],[4,97]])}],{duration:430,fill:'forwards'});
 // l'image garde ses proportions pendant que la boîte change de forme
 const pas=()=>{if(!g.isConnected)return;const q=g.getBoundingClientRect(),i=g.firstChild,n=i.naturalWidth/i.naturalHeight||1,f=q.width/q.height||1;i.style.transform=`scale(${Math.max(1,n/f)},${Math.max(1,f/n)})`;requestAnimationFrame(pas)};pas();
 return{arrive:a.finished.catch(()=>{}),part(){g.animate({opacity:0},{duration:220,fill:'forwards'}).finished.then(()=>g.remove(),()=>g.remove())}}}

// annuler en plein vol : la jaquette s'efface où elle est
const atterrit=E=>$$('.envol',E).forEach(g=>g.animate({opacity:0},{duration:120,fill:'forwards'}));

// Session : rien par-dessus l'image. Le menu ne vient que si on l'appelle.
function seance(E,nom,appareil,role=()=>'hote'){
 const S={},ann=document.createElement('div');ann.className='sr';ann.setAttribute('aria-live','polite');E.append(ann);
 // les commandes en session (session.js) : montées à l'arrivée de l'image, retirées au départ. Elles lisent seules la forme du menu (CHOIX « menu »).
 S.debut=quitter=>{E.classList.add('en-session');ann.textContent=t('p.annonce').replace('{n}',nom());S.H?.detruire();const H=S.H=window.Session.monter(E,{appareil,teinte:E.dataset.teinte,nom,quitter,role:role()});
  // une fois l'arrivée passée, un mot dit comment appeler le menu ; il se tait si la session a déjà parlé
  setTimeout(()=>{if(S.H!==H||H.etat.ouvert||H.el.querySelector('.ks-avis.la'))return;const b=appareil==='bureau'&&window.CHOIX?.lis('menu','barre')==='bouton';
   H.avis(b?t('ti.arrivee.bouton'):appareil==='tele'?t('ti.arrivee.tele'):{fr:{bureau:'Le menu est en haut de l’écran : approchez le pointeur du bord.',tactile:'Le menu se tire depuis le bord droit de l’écran.'},en:{bureau:'The menu is at the top of the screen: move the pointer to the edge.',tactile:'Pull the menu in from the right edge of the screen.'}}[langue()][appareil],{ms:4200})},700)};
 S.fin=()=>{E.classList.remove('en-session');if(S.H){S.H.detruire();S.H=null;ann.textContent=t('link.end.title')}};return S}
/* ----- La connexion : les trois étapes toujours visibles, et la preuve que rien n'est figé -----
   Le cœur annonce Preparing, Connecting, FirstImages ; StationRestarting prend la place de l'étape en cours, puis tout reprend à la première.
   Faite : le petit carré est plein. En cours : la lumière passe dans sa coupe. À venir : son contour. La même lumière parcourt le grand bloc, à la même horloge. */
const CX={boucle:1600,mini:180,long:8000,demo:[760,560,680],k:1};
const cxM=`<svg class="cx-m" viewBox="-2 -2 52 52" aria-hidden="true"><path class="cx-a" d="${S_MG}"/><path class="cx-a cx-b" d="${S_BD}"/><path class="cx-r" d="M4.500 43.500L43.500 4.500"/><path class="cx-t" d="M4.500 43.500L43.500 4.500"/></svg>`;
const cxL=()=>t('link.connection.steps').map((x,i)=>({t:x.text,l:t('ti.cx.long')[i]}));
const cxPhase=()=>`-${(performance.now()%CX.boucle).toFixed(0)}ms`;
// l : [{t : l'étape, l : ce qui se passe si elle dure}] ; i : celle en cours
const etapesH=(i=0,{l=cxL(),c='',long=false,red=false}={})=>`<ol class="cx ${c}">${l.map((x,k)=>`<li class="${k<i?'fait':k===i?'la':''}" ${k===i?'aria-current="step"':''} data-t="${ech(x.t)}" data-l="${ech(x.l)}" style="--ph:${cxPhase()}">${cxM}<span><b>${ech(red&&k===i?t('link.connection.restarting'):x.t)}</b><small class="${(long||red)&&k===i?'la':''}">${ech(k!==i?'':red?TX('cx.red'):long?x.l:'')}</small></span></li>`).join('')}</ol><p class="sr" role="status"></p>`;
const cxOu=R=>$$('.cx',R).filter(x=>!x.closest('.m-fantome')).at(-1);
// change d'étape sans rien redessiner : les marques se remplissent, les textes changent de force, rien ne se déplace
function cxVa(R,i,{red=false,long=false}={}){const L=cxOu(R);if(!L)return;clearTimeout(L._l);const li=[...L.children],x=li[i];if(!x)return;
 li.forEach((e,k)=>{const b=$('b',e),m=$('small',e),q=k===i,r=red&&q,T=r?t('link.connection.restarting'):e.dataset.t;if(q&&!e.classList.contains('la'))e.style.setProperty('--ph',cxPhase());e.className=k<i?'fait':q?'la':'';if(q)e.setAttribute('aria-current','step');else e.removeAttribute('aria-current');if(b.textContent!==T)b.textContent=T;const y=r?TX('cx.red'):q&&long?e.dataset.l:'';if(y)m.textContent=y;m.classList.toggle('la',!!y)});
 // une annonce par étape, une seule
 const s=L.nextElementSibling,dit=red?t('link.connection.restarting'):TX('cx.dit',{i:i+1,n:li.length,t:x.dataset.t});if(s&&s._d!==dit){s._d=dit;setTimeout(()=>{if(s._d===dit)s.textContent=dit},60)}
 if(!red&&!long)L._l=setTimeout(()=>{if(L.isConnected&&x.classList.contains('la')){const m=$('small',x);m.textContent=x.dataset.l;m.classList.add('la')}},CX.long)}
// la file d'affichage : une étape franchie d'un coup se voit quand même 180 ms. L'image, elle, n'attend jamais : fin() coupe court.
function cxFile(pose){let i=-1,but=0,t0=0,h=0,fini=false;const pas=()=>{h=0;if(fini||i>=but)return;const r=t0+CX.mini-performance.now();if(i>=0&&r>0){h=setTimeout(pas,r);return}i++;t0=performance.now();pose(i);if(i<but)h=setTimeout(pas,CX.mini)};
 return{va(k){but=k;if(k<i){clearTimeout(h);h=0;i=k;t0=performance.now();pose(k);return}if(!h)pas()},fin(){fini=true;clearTimeout(h)}}}
// la lueur du grand bloc : elle suit sa coupe tant que ok() est vrai et que l'image n'est pas là
function lueur(B,ok){const vieille=B._lu;B._lu=null;if(vieille)vieille.replaceWith();if(CALME.matches||!B.el)return;const e=B._lu=document.createElement('i');e.className='cx-lu';e.setAttribute('aria-hidden','true');e.innerHTML='<i></i>';e.style.setProperty('--ph',cxPhase());B.el.after(e);let d='';
 const pas=()=>{if(B._lu!==e)return;const v=B.v||B;if(!ok()||v.ouv>0){B._lu=null;e.animate({opacity:0},{duration:120,fill:'forwards'}).finished.then(()=>e.replaceWith(),()=>e.replaceWith());return}const L=B.v?v.s*1.27:B.w*1.36,h=(B.v?v.s:B.h)*.17,n=`translate(${(v.x-L/2).toFixed(1)}px,${(v.y-h/2).toFixed(1)}px) rotate(-45deg)`;if(n!==d){d=n;e.style.width=L+'px';e.style.height=h+'px';e.style.transform=n}requestAnimationFrame(pas)};pas()}
// Connexion : un tiers du trait par étape franchie, puis le bloc s'ouvre. Rend vrai si l'image a pris l'écran. vol : la jaquette qui rejoint le cristal ; pos : la place du bloc s'il y va en même temps.
async function relie(B,img,pas,ok,vol,{durees=CX.demo,pos={}}={}){const n=durees.length,R=B.sc||B.E;if(vol)vol.arrive.then(async()=>{if(ok())await Promise.race([B.image(img),attendre(500)]);vol.part()});else if(img)B.image(img);B.el.classList.add('actif');
 const F=cxFile(i=>{pas(i);cxVa(R,i);B.vers({...pos,feu:i/n},CALME.matches?0:i?260:pos.s?460:200,E_SORT)});F.va(0);lueur(B,ok);
 for(let i=0;i<n;i++){await attendre(durees[i]*CX.k);if(!ok()){F.fin();return false}if(i<n-1)F.va(i+1)}
 if(vol){await vol.arrive;await Promise.race([B.prete,attendre(700)]);if(!ok()){F.fin();return false}}
 // l'image est là : ce qui reste du trait passe en 120 ms, quel que soit le nombre d'étapes affichées
 F.fin();bruit('pass');await B.vers({feu:1},CALME.matches?0:120,E_TRAIT);if(!ok())return false;return await B.ouvrir(img)&&ok()}
const enCours=(nom,i,c='',k)=>`<div class="etapes ${c}"><b>${ech(k?nomT(k):nom)}</b>${k?`<small>${ech(TX('sur',{n:nom}))}</small>`:''}${etapesH(i)}${bt(t('link.connection.cancel'),'annuler')}</div>`;

/* ===== Les surfaces : menus, feuilles, dialogues, palette. Chacune naît de sa commande (Mouv), garde le clavier et le rend en partant. =====
   ouvre({cle,cl,role,nom,html,depuis,voile,foc,items,muet,ferme}) ; depuis : fonction qui rend la commande, car l'écran derrière peut être redessiné. */
const FOCS='button:not([disabled]):not([tabindex="-1"]),input,a[href],[tabindex="0"]';
function couche(E,dessous){const C=document.createElement('div');C.className='sf-c';E.append(C);const pile=[],K={el:C};
 const vis=()=>pile.filter(z=>!z.sort),inerte=()=>dessous(vis().some(z=>z.o.voile!==false));
 K.haut=()=>vis().at(-1);K.a=k=>vis().find(z=>z.o.cle===k);
 K.ouvre=o=>{let z=pile.find(x=>x.o.cle===o.cle);const j=z?++z.j:1;
  if(!z){z={o,j,el:document.createElement('div'),v:document.createElement('div')};z.v.className='sf-v'+(o.voile===false?' clair':'');z.el.className='sf '+(o.cl||'');z.el.tabIndex=-1;C.append(z.v,z.el);pile.push(z);z.v.addEventListener('click',()=>K.ferme(o.cle))
  }else if(!z.sort)return z;
  const neuf=!z.sort;z.sort=false;z.o=o;z.el.inert=false;if(o.role){z.el.setAttribute('role',o.role);if(o.role!=='menu')z.el.setAttribute('aria-modal','true')}if(o.nom)z.el.setAttribute('aria-label',o.nom);if(neuf)z.el.innerHTML=o.html;
  z.v.getAnimations().forEach(a=>a.cancel());if(neuf&&!Mouv.calme)z.v.animate({opacity:[0,1]},{duration:180});z.el.style.translate='';o.pose?.(z.el);inerte();
  if(!o.muet)Mouv.ouvre(z.el,{depuis:o.depuis?.(),items:o.items});(o.foc?$(o.foc,z.el):null)?.focus({preventScroll:true})||z.el.contains(document.activeElement)||z.el.focus({preventScroll:true});return z};
 const retire=z=>{z.el.remove();z.v.remove();const i=pile.indexOf(z);if(i>=0)pile.splice(i,1)};
 K.ferme=(cle,{sec,garde}={})=>{const z=cle?pile.find(x=>x.o.cle===cle):K.haut();if(!z||z.sort&&!sec)return;if(sec){retire(z);inerte();return}z.sort=true;const j=++z.j,d=z.o.depuis?.();z.el.inert=true;inerte();z.o.ferme?.();
  if(!garde)(z.o.retour?z.o.retour():d)?.focus?.({preventScroll:true});z.v.animate({opacity:[getComputedStyle(z.v).opacity,0]},{duration:Mouv.calme?90:170,fill:'forwards'});
  const p=z.glisse?z.el.animate({translate:[z.el.style.translate||'0px 0px',`0px ${z.el.offsetHeight+20}px`]},{duration:190,easing:'cubic-bezier(.4,0,.8,.6)',fill:'forwards'}).finished:Mouv.ferme(z.el,{vers:d});z.glisse=false;p.then(()=>{if(z.sort&&z.j===j)retire(z)},()=>{})};
 K.vide=()=>{for(const z of[...pile])retire(z);dessous(false)};
 // le contenu change, la surface reste : on n'y rejoue pas l'entrée
 K.passe=(cle,html,sens=1,foc)=>{const z=K.a(cle);if(!z)return;Mouv.passe(z.el,()=>{z.el.innerHTML=html},{sens});$(foc||FOCS,z.el)?.focus({preventScroll:true})};
 K.change=(cle,html)=>{const z=K.a(cle);if(z)rendre(z.el,html)};
 C.addEventListener('keydown',e=>{const z=K.haut();if(!z)return;if(e.key==='Escape'){e.preventDefault();e.stopPropagation();K.ferme();return}
  if(e.key==='Tab'){const b=$$(FOCS,z.el).filter(x=>x.getClientRects().length);if(!b.length){e.preventDefault();return}const a=document.activeElement,i=b.indexOf(a);if(e.shiftKey?i<=0:i===b.length-1){e.preventDefault();b[e.shiftKey?b.length-1:0].focus()}}
  if(z.o.role==='menu'&&/^Arrow(Up|Down)$|^Home$|^End$/.test(e.key)){e.preventDefault();e.stopPropagation();const b=$$('button',z.el),i=b.indexOf(document.activeElement);b[e.key==='Home'?0:e.key==='End'?b.length-1:(i+(e.key==='ArrowDown'?1:-1)+b.length)%b.length].focus()}});
 // un mot bref en bas de l'écran
 const av=document.createElement('p');av.className='sf-avis';av.setAttribute('role','status');av.hidden=true;E.append(av);let ta;
 K.dit=(x,i='ok')=>{clearTimeout(ta);const n=av.hidden;av.hidden=false;av.innerHTML=picto(i)+`<span>${ech(x)}</span>`;if(n)Mouv.ouvre(av,{items:[]});ta=setTimeout(()=>Mouv.ferme(av).then(()=>{av.hidden=true}),3400)};
 K.tait=()=>{clearTimeout(ta);av.hidden=true};return K}
// une ligne de menu ; l'élément voisin dans une direction (grilles, télé)
const ligneM=(a,p,x,c='')=>`<button type="button" role="menuitem" class="sf-li ${c}" data-a="${a}">${picto(p)}<span>${ech(x)}</span></button>`;
function voisin(L,de,dx,dy){const c=de.getBoundingClientRect(),cx=c.left+c.width/2;let m=null,d0=1e9;for(const b of L){if(b===de)continue;const r=b.getBoundingClientRect();if(!r.width)continue;const av=dx?(dx>0?r.left-c.right:c.left-r.right):(dy>0?r.top-c.bottom:c.top-r.bottom);if(av<-6)continue;const ec=dx?Math.max(0,Math.abs(r.top+r.height/2-c.top-c.height/2)-(r.height+c.height)/2):Math.max(0,Math.max(r.left-c.right,c.left-r.right));if(dx&&ec>2)continue;const d=av+ec*(dy?.35:3)+(dx?0:Math.abs(r.left+r.width/2-cx)*.05);if(d<d0){d0=d;m=b}}return m}

/* ----- « Tout voir » : la recherche, les sources, la grille ; mêmes données pour les trois appareils ----- */
const TOUT={q:'',s:'tout',
 plat:z=>z.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g,''),
 liste(c){const l=[JEUX.dernier(c),...JEUX.suite(c)].filter(Boolean),q=this.plat(this.q.trim());return l.filter(k=>(this.s==='tout'||srcT(k)===this.s)&&(!q||this.plat(nomT(k)+' '+t('ti.sources.'+srcT(k))).includes(q)))},
 sources(c){const l=JEUX.par[c]||[];return Object.keys(t('ti.sources')).filter(s=>s==='tout'||l.some(k=>srcT(k)===s))},
 nb(c){const n=this.liste(c).length;return n===1?TX('un'):TX('nombre',{x:n})},
 choixH(c){const S=this.sources(c);return S.length<3?'':`<div class="choix tv-src" role="radiogroup" aria-label="${ech(TX('source'))}">${S.map(s=>`<button type="button" role="radio" aria-checked="${s===this.s}" tabindex="${s===this.s?0:-1}" data-a="source" data-v="${s}">${ech(t('ti.sources.'+s))}</button>`).join('')}</div>`},
 grille(c){const l=this.liste(c);return l.length?l.map(k=>`<div class="tu" role="listitem"><button type="button" class="ti" data-a="titre" data-v="${k}">${jaq(k)}<span class="ti-l"><b>${ech(nomT(k))}</b><small>${ech(t('ti.sources.'+srcT(k)))}</small></span></button>${etoile(c,k)}</div>`).join(''):`<div class="tv-rien"><b>${ech(TX('aucun',{q:this.q.trim()}))}</b>${bt(TX('effacer'),'efface')}</div>`}};
const etoile=(c,k)=>{const on=JEUX.favori(c,k);return`<button type="button" class="fv" data-a="favori" data-v="${k}" aria-pressed="${on}" aria-label="${ech(TX(on?'retirer':'mettre',{t:nomT(k)}))}">${picto('etoile')}</button>`};

/* ----- Une demande reçue, ou « Utiliser cet appareil comme écran » ----- */
// Les écrans de l'ordinateur, et celui-ci à côté : la place se voit avant de lire.
const placeH=(cote,ici,fixe)=>`<svg class="sf-pl ${cote?'dr':'ga'} ${fixe?'fixe':''}" viewBox="${fixe?'80 8 214 80':'0 8 300 80'}" aria-hidden="true"><g class="pc"><rect x="86" y="14" width="62" height="40" rx="4"/><rect x="152" y="14" width="62" height="40" rx="4"/><path d="M117 54v9M104 63h26M183 54v9M170 63h26"/></g><g class="moi"><path d="M4 0H62A4 4 0 0 1 66 4V36A4 4 0 0 1 62 40H4A4 4 0 0 1 0 36V4A4 4 0 0 1 4 0Z"/><path class="fa" d="M64 1L20 40H62A4 4 0 0 0 66 36V4Z"/><path class="tr" d="M65 0L20 40"/><path class="pi" d="M33 40v9M20 49h26"/><text x="33" y="67" text-anchor="middle">${ech(ici)}</text></g></svg>`;
const demandeH=(quoi,n,a)=>`<div class="sf-t">${quoi==='ecran'?placeH(1,TX('ecr.ici'),true):`<div class="sf-pass">${petit('spectre')}<i></i>${picto('ecran')}</div>`}<h2>${ech(TX('dem.'+quoi,{n}))}</h2><p>${ech(TX('dem.'+quoi+'T',{n,a}))}</p><p class="d2">${ech(TX('dem.par',{a}))}</p></div>`;
const ecranH=(cs,id,cote)=>`<h2>${ech(TX('ecr.titre'))}</h2><p>${ech(TX('ecr.texte'))}</p><h3 id="ecr-o">${ech(TX('ecr.ordi'))}</h3><div class="sf-ordis" role="radiogroup" aria-labelledby="ecr-o">${cs.map(c=>`<button type="button" role="radio" aria-checked="${c.id===id}" tabindex="${c.id===id?0:-1}" data-a="ecOrdi" data-v="${c.id}" ${c.hors?'disabled':''}>${petit(c.teinte,c.hors?'eteint':'pret')}<span><b>${ech(c.name)}</b><small>${ech(t('link.home.states.'+(c.hors?'offline':'online')))}</small></span></button>`).join('')}</div>
 <div class="sf-cote">${placeH(cote,TX('ecr.ici'))}${choix(TX('ecr.place'),t('ti.ecr.cotes'),cote,'ecCote')}</div><div class="sf-bts">${bt(TX('ecr.go'),'ecGo','pr gr')}${bt(TX('ecr.annuler'),'sfFerme','gr')}</div>`;
// Pendant que cet appareil est un écran : l'image seule. Un mot et « Arrêter » reviennent au moindre geste.
function commeEcran(E,n,cote,stop,tele){const d=document.createElement('div');d.className='sf-ecran';d.innerHTML=`<div class="sf-ep" role="group"><p role="status">${voyant('')}<span>${ech(TX('ecr.la.'+cote,{n}))}</span></p><button type="button" class="${tele?'t-it':'bt'}" data-id="stop"><span>${ech(TX('ecr.stop'))}</span></button></div>`;E.append(d);const p=d.firstChild;let tm,la=true;
 const cache=()=>{if(!la||p.matches(':hover')||p.contains(document.activeElement)&&document.activeElement.matches(':focus-visible')&&!tele)return;la=false;Mouv.ferme(p).then(()=>{if(!la)p.hidden=true})};
 const montre=()=>{clearTimeout(tm);tm=setTimeout(cache,4200);if(la)return;la=true;p.hidden=false;Mouv.ouvre(p,{items:[]});if(tele)$('button',p).focus({preventScroll:true})};
 d.addEventListener('pointermove',montre);d.addEventListener('pointerdown',montre);$('button',p).addEventListener('click',()=>stop());montre();Mouv.ouvre(p,{items:[]});$('button',p).focus({preventScroll:true});
 return{el:d,montre,get la(){return la},retire(){clearTimeout(tm);d.remove()}}}
// Le compte à rebours d'une demande : seul le nombre change.
function rebours(z,s,fin){const e=$('.sf-delai',z.el),j=setInterval(()=>{s--;if(!z.el.isConnected||z.sort){clearInterval(j);return}if(s<=0){clearInterval(j);fin();return}e.textContent=TX('dem.delai',{s})},1000)}

/* ----- Le réveil : la demande part, l'ordinateur répond ou non. L'un ne prouve pas l'autre, et les mots le disent. ----- */
// etat : 0 rien, 1 demandé, 2 il répond, 3 pas de réponse
const parQui=c=>{const p=PARC.reveilleur(c);return p?p.name:null};
const reveilH=(c,s)=>{const p=parQui(c);return s.reveil===1?`<div class="rv" role="status"><p><b>${ech(p?TX('reveil.par',{p}):TX('reveil.moi'))}</b></p><p class="d2">${ech(s.prevu?TX('prevu',{t:nomT(s.prevu),n:c.name}):TX('reveil.attente'))}</p></div>`:s.reveil===3?`<div class="rv" role="status"><p>${ech(TX('reveil.rienT',{p:p||'KyberNow',n:c.name}))}</p><ul>${t('ti.reveil.verif').slice(0,p?3:2).map(x=>`<li>${ech(rem(x,{p}))}</li>`).join('')}</ul></div>`:''};
const etatT=(c,s,off)=>c.role?TX(c.role):off?(s.reveil===1?TX('reveil.etat'):s.reveil===3?TX('reveil.rien'):t('link.home.states.offline')):t('link.home.states.online');
const etatV=(s,off)=>off?s.reveil===1?'veille':s.reveil===3?'alerte':'eteint':'';

/* ----- Situations de démonstration : un choix dans la barre des maquettes, jamais dans l'app ----- */
const SITU={};function situation(scene,liste,pose){SITU[scene]={liste,pose,v:'normal'}}
{const sel=document.createElement('select');sel.id='situ';const maj=()=>{const b=$('#coque');if(!b)return;if(!sel.isConnected){b.prepend(sel);sel.after(document.createElement('i'))}const s=$('.scene.on')?.dataset.scene,x=SITU[s];sel.hidden=!x;sel.nextElementSibling.hidden=!x;if(!x)return;sel.setAttribute('aria-label',TX('situ.label'));sel.innerHTML=['normal',...x.liste].map(k=>`<option value="${k}" ${k===x.v?'selected':''}>${ech(TX('situ.label')+(langue()==='fr'?'\u202f: ':': ')+TX('situ.'+k))}</option>`).join('')};
 sel.addEventListener('change',()=>{const s=$('.scene.on').dataset.scene;SITU[s].v=sel.value;SITU[s].pose(sel.value);sel.blur()});
 for(const s of $$('.scene'))s.addEventListener('montre',()=>{if(SITU[s.dataset.scene])SITU[s.dataset.scene].v='normal';setTimeout(maj)});document.addEventListener('langue',()=>setTimeout(maj));
 window.situ=k=>{maj();sel.value=k;sel.dispatchEvent(new Event('change'))}}

/* ===== Ordinateur ===== */
{
const sc=$('[data-scene=link]'),E=$('.ecran',sc);E.innerHTML='<div class="l-ui"></div>';
const U=$('.l-ui',E),V0={x:232,y:250,s:318},V=place(V0,{x:296,y:334,s:430},()=>s.liste!=='vide'&&PARC.sansTitres(courant())),B=new BlocVif(E,{v:V0}).suit(E);
let s={mode:'accueil',pas:0,reveil:0,prevu:null,titre:null,console:null,role:'',liste:''},file=0,sf=null,ecran=null;const H=k=>t('link.home.'+k);
const courant=()=>s.role?PARC.deSam(s.role):PARC.choisi(),nomS=()=>s.console||courant().name;
const S=seance(E,nomS,'bureau',()=>s.role||'hote'),K=couche(E,m=>{U.inert=m||s.mode==='session'||s.mode==='ecran'});
const eteint=c=>c.hors&&s.reveil!==2,MAC=/Mac|iPhone|iPad/.test(navigator.platform),touches=MAC?'⌘K':'Ctrl K';
const cmd=(a,v)=>()=>$(`[data-a="${a}"]${v===undefined?'':`[data-v="${v}"]`}`,U);
function pose(){const c=courant();E.dataset.teinte=c.teinte;B.image(PARC.image(c));B.mode(eteint(c)?'eteint':'pret',c.teinte)}
// la rangée des titres : celui que l'on reprend, puis les favoris, puis les récents
function titresH(c,off){if(s.liste!=='vide'&&PARC.sansTitres(c))return'';const l=JEUX.par[c.id]||[],pro=c.liste==='studio'||l.every(estApp),nom=TX(pro?'apps':'mixte');
 if(s.liste==='vide')return`<section class="l-ti" aria-label="${ech(nom)}"><div class="l-vide"><span class="fant" aria-hidden="true"><i></i><i></i><i></i></span><div><h2>${ech(TX('vide.0'))}</h2><p class="d2">${ech(TX('vide.1',{n:c.name}))}</p>${bt(TX('vide.2'),'choisirapps','','apps')}</div></div></section>`;
 if(s.liste==='lecture')return`<section class="l-ti" aria-busy="true" aria-label="${ech(nom)}"><div class="l-tt"><h2>${ech(nom)}</h2><p class="d2" role="status">${ech(TX('lecture',{n:c.name}))}</p></div><div class="l-tr lit" aria-hidden="true"><i class="rep"></i>${'<i></i>'.repeat(6)}</div></section>`;
 const d=l[0],su=JEUX.suite(c.id).slice(0,6);
 return`<section class="l-ti ${off?'off':''}" aria-label="${ech(nom)}"><div class="l-tt"><h2>${ech(nom)}</h2><p class="d2">${ech(c.role?'':off?TX(s.prevu?'prevu':'eteint',{t:s.prevu?nomT(s.prevu):'',n:c.name}):'')}</p>${c.role?'':`<button type="button" class="bt nu pt" data-a="tout" aria-haspopup="dialog"><span>${ech(TX('tout'))}</span>${picto('suite')}</button>`}</div>
 <div class="l-tr" role="list"><div role="listitem" class="tu rep"><button type="button" class="ti" data-a="titre" data-v="${d}"><img src="${PARC.fond[c.id]||imageT(d,c)}" alt="" draggable="false"><span class="jq-s">${jaq(d)}</span><span class="ti-r"><small>${ech(TX('reprendre'))}</small><b>${ech(nomT(d))}</b><small>${ech(JEUX.quand(c.id,d))}</small></span></button></div>${su.map(k=>`<div role="listitem" class="tu"><button type="button" class="ti ${estApp(k)?'app':''}" data-a="titre" data-v="${k}">${jaq(k)}<span class="ti-l"><b>${ech(nomT(k))}</b></span></button>${JEUX.favori(c.id,k)?`<span class="fv-m">${picto('etoile')}<span class="sr">${ech(TX('favori'))}</span></span>`:''}</div>`).join('')}</div></section>`}
function accueilH(){const c=courant(),off=eteint(c),pr=t('link.home.profiles').slice(0,4),p=PARC.prof[c.id]??=c.liste==='studio'?1:0,att=s.reveil===1,non=s.reveil===3;
 return`<div class="l-col ${s.neuf?'neuf':''}"><p class="l-etat">${voyant(etatV(s,off))}<b>${ech(etatT(c,s,off))}</b><span class="d2">${ech(c.os)}</span></p>
 <h1>${ech(c.name)}</h1>${off&&s.reveil?reveilH(c,s):`<p class="d2">${ech(c.display)}</p>`}
 <div class="l-act">${off?att?bt(TX('reveil.stop'),'arretereveil','gr'):bt(TX(non?'reveil.encore':'reveiller'),'reveiller','pr gr','power'):bt(H('connect'),'connecter','pr gr')}${c.role?bt(TX(c.role==='ami'?'rendre':'quitter'),'rendre','gr'):non?bt(TX('reveil.regler'),'veille','gr'):bt(H('computer'),'reglages','gr')}</div>
 ${off&&s.reveil?'':`<div class="l-prof">${choix(H('profileLabel'),pr.map(x=>x.name),p,'profil','haut')}<p class="d2">${ech(pr[p].text)}</p></div>`}</div>
 ${titresH(c,off)}
 <div class="l-bas"><h2 class="sr">${ech(H('others'))}</h2>${choix(t('p.listes.label'),[t('p.listes.maison'),t('p.listes.studio')],PARC.liste==='studio'?1:0,'liste')}
 <div class="l-autres">${PARC.de(PARC.liste).map((x,i)=>i===PARC.i[PARC.liste]&&!s.role?'':`<button type="button" data-a="pc" data-v="${i}">${vignette(x,x.hors)}<span><b>${ech(x.name)}</b><small>${voyant(x.hors?'eteint':'')}${ech(H('states.'+(x.hors?'offline':'online')))}</small></span></button>`).filter(Boolean).slice(0,2).join('')}</div>
 <button type="button" class="bt nu l-plus" data-a="plus" aria-haspopup="menu" aria-expanded="${!!K.a('plus')}">${picto('plus')}<span>${ech(TX('plus'))}</span></button></div>
 <div class="l-haut"><button type="button" class="bt nu l-rech" data-a="palette" aria-haspopup="dialog" aria-keyshortcuts="${MAC?'Meta':'Control'}+K">${picto('loupe')}<span>${ech(TX('pal.ouvrir'))}</span><kbd>${touches}</kbd></button>${bt(H('settings'),'reglagesapp','nu','reglages')}<button type="button" class="bt nu" data-a="menu" aria-haspopup="menu" aria-expanded="${!!K.a('compte')}">${picto('accounts')}<span>${ech(H('account'))}</span></button></div>`}
const finH=()=>`<div class="l-col fin neuf"><h1>${ech(t('link.end.title'))}</h1><p class="d2">${ech(t('link.end.text'))}</p><div class="l-act">${bt(t('link.end.again'),'connecter','pr gr')}${bt(t('link.end.home'),'accueil','gr')}</div></div>`;
function dessine(){rendre(U,`<div class="fen"><span class="feux"><i></i><i></i><i></i></span>${ech(t('link.windowTitle'))}</div>`+(s.mode==='accueil'?accueilH():s.mode==='fin'?finH():s.mode==='connexion'?enCours(nomS(),s.pas,'l-col',s.titre):''));U.dataset.mode=s.mode;U.classList.toggle('sans-ti',s.liste!=='vide'&&PARC.sansTitres(courant()));U.inert=s.mode==='session'||s.mode==='ecran'||!!K.haut()&&K.haut().o.voile!==false;s.neuf=false}
const premier=()=>$('.l-act .bt',U)?.focus({preventScroll:true});

/* la session */
async function connecter(k,jq,img){const j=++file,ok=()=>j===file,c=courant();k=typeof k==='string'&&k||null;K.vide();K.tait();s.titre=k;const vol=k?envole(E,jq,B,k):null;img=img||(k?imageT(k,c):PARC.image(c));s.mode='connexion';B.tourne(0,0);
 const r=await relie(B,img,i=>{s.pas=i;if(!i){Mouv.passe(U,dessine,{items:[]});$('.etapes .bt',U).focus({preventScroll:true})}},ok,vol);if(!r)return;if(k){JEUX.joue(c.id,k);PARC.fond[c.id]=estApp(k)?undefined:img}s.mode='session';dessine();S.debut(quitter)}
async function quitter(){const j=++file;S.fin();bruit('back');s.mode='fin';dessine();await B.fermer();if(j===file)$('.bt.pr',U)?.focus({preventScroll:true})}
function accueil(){file++;s.mode='accueil';s.titre=s.console=null;s.neuf=true;S.fin();ecran?.retire();ecran=null;B.stop();B.el.classList.remove('actif');B.set({...V,feu:0,ouv:0});pose();dessine()}
function choisir(i,liste,d){const c=PARC.de(liste)[i];if(d){B.image(PARC.image(c));grandit(E,d,PARC.image(c))}file++;s.role='';s.liste='';PARC.liste=liste;PARC.i[liste]=i;s.reveil=0;s.prevu=null;s.console=null;s.neuf=true;s.mode='accueil';pose();dessine();if(!CALME.matches){B.set({s:V.s*.9,y:V.y+14});B.vers(V,520,E_SORT)}}
/* le réveil : un ordinateur qui répond rallume le bloc ; sinon rien ne s'allume, et l'on dit quoi vérifier */
async function reveiller(k){const j=++file,c=courant(),sourd=s.sourd??c.id==='accueil';s.reveil=1;s.prevu=k||null;dessine();premier();await attendre(sourd?3400:2800);if(j!==file)return;
 if(sourd){s.reveil=3;s.prevu=null;bruit('snag');dessine();premier();return}
 s.reveil=2;PARC.hors[c.id]=0;bruit('lamp');pose();dessine();premier();K.dit(TX('reveil.ok',{n:c.name}));if(s.prevu){const q=s.prevu;s.prevu=null;await attendre(900);if(j===file)connecter(q,$(`.l-tr [data-v="${q}"] .jq`,U))}}

/* « Tout voir » */
const toutH=c=>`<header><div><h2>${ech(TX(JEUX.par[c.id].every(estApp)?'apps':'mixte'))}</h2><p class="d2"><span>${ech(c.name)}</span> · <span class="tv-nb" role="status">${ech(TOUT.nb(c.id))}</span></p></div><label class="tv-q">${picto('loupe')}<span class="sr">${ech(TX('chercher'))}</span><input type="search" placeholder="${ech(TX('chercher'))}" autocomplete="off" spellcheck="false" value="${ech(TOUT.q)}"></label><button type="button" class="sf-x" data-a="sfFerme" aria-label="${ech(t('m.fermer'))}">${picto('non')}</button></header>${TOUT.choixH(c.id)}<div class="tv-g" role="list" data-defile>${TOUT.grille(c.id)}</div>`;
const majTout=casc=>{const z=K.a('tout'),c=courant();if(!z)return;$('.tv-g',z.el).innerHTML=TOUT.grille(c.id);$('.tv-nb',z.el).textContent=TOUT.nb(c.id);if(casc)Mouv.cascade($$('.tu',z.el),{dx:0})};
function tout(){TOUT.q='';TOUT.s='tout';K.ouvre({cle:'tout',cl:'tout',role:'dialog',nom:TX('tout'),html:toutH(courant()),depuis:cmd('tout'),foc:'input',items:'header>*,.tv-src,.tu',pose(el){const g=$('.tv-src',el);if(g)Mouv.repere(g,$('[aria-checked=true]',g))}})}

/* la palette : ⌘K ou Ctrl+K, hors session seulement */
const REG={image:['codec','debit','couleurs','transport','adaptatif','def','agrandir','nettete','hz','sync','vus','garder'],son:['voies','micro','camera'],commandes:['souris','stylet','immersif','cmd','menu','manette','presse'],connexion:['chemin','directe','invrelais','reconnexion'],ecrans:['virtuel','jeudef','hdrpc','gamma','sonpc','qualite','essai'],veille:['reveil','reveilpar','reveille','essaireveil','eveille','demarrer'],apps:['ouvrir','fermer','saufbureau','titres','catalogue','titresinv','titrespret'],invites:['partage','parler'],pret:['pretok','duree','steam','permises'],videos:['enreg','gardervid','dossier'],maj:['version','canal','relance']},REGA={general:['langue','apparence','sons','ouverture','accueil'],appareil:['hdrcal','echo','testpad'],raccourcis:['rappel'],majapp:['versionapp','canalapp'],apropos:['journal','licences']};
// clavauto : sa ligne n'existe que sur les appareils tactiles, la palette seulement sur ordinateur
const RANGES=new Set([...Object.values(REG),...Object.values(REGA),['clavauto','batterie','prenom','icloud','quelmicro','psn','consoles']].flat());
function palListe(){const g=t('rg'),off=c=>c.hors,L=[],sans=x=>x.replace(/\{\w+\}/g,'').trim();
 for(const c of PARC.tous())L.push({g:'ordis',id:'pc:'+c.id,n:c.name,d:`${H('states.'+(off(c)?'offline':'online'))} · ${t('p.listes.'+c.liste)}`,v:off(c)?TX('reveiller'):TX('pal.connecter'),i:petit(c.teinte,off(c)?'eteint':'pret'),m:c.os});
 L.push({g:'ordis',id:'ps',n:t('tv.home.console.name'),d:t('tv.home.console.state'),v:TX('pal.jouer'),i:picto('pad'),m:'playstation console'});
 for(const c of PARC.tous())for(const k of JEUX.par[c.id]||[])L.push({g:'titres',id:`ti:${c.id}:${k}`,n:nomT(k),d:c.name+(estApp(k)?'':' · '+t('ti.sources.'+srcT(k))),v:off(c)?TX('reveiller'):TX('pal.lancer'),i:jaq(k),m:t('ti.sources.'+srcT(k))});
 for(const[sc,o]of[['computer',REG],['settings',REGA]])for(const r in o)for(const i of o[r])if(g.r?.[i])L.push({g:'reglages',id:`rg:${sc}:${r}:${i}`,n:g.r[i][0],d:sc==='computer'?`${courant().name} · ${g.rub[r][0]}`:`${TX('pal.app')} · ${g.rub[r][0]}`,v:TX('pal.regler'),i:picto('reglages'),m:(g.k?.[i]||'')+' '+g.rub[r][0]});
 // un réglage ajouté aux textes mais pas encore rangé ici se trouve quand même : la page dira sa rubrique
 for(const i in g.r)if(!RANGES.has(i)&&!/[{]/.test(g.r[i][0]))L.push({g:'reglages',id:`rg:computer::${i}`,n:g.r[i][0],d:courant().name,v:TX('pal.regler'),i:picto('reglages'),m:g.k?.[i]||''});
 const m=t('ti.pal.mots');for(const[id,n,p]of[['installer',H('add'),'plus'],['rejoindre',H('join'),'code'],['ecran',TX('ecr.menu'),'ecranplus'],['reglagesapp',H('settings'),'reglages'],['compte',H('accountMenu.switch'),'accounts']])L.push({g:'actions',id:'ac:'+id,n,d:'',v:TX('pal.aller'),i:picto(p),m:m[id]});return L}
const RECENTS=()=>window.CHOIX.lis('palette',['ti:main:valrouge','pc:studio','rg:computer:image:codec']);
function palTrouve(q){const L=palListe();q=TOUT.plat(q.trim());if(!q){const r=RECENTS().map(i=>L.find(x=>x.id===i)).filter(Boolean).slice(0,4);return[['recents',r],['ordis',L.filter(x=>x.g==='ordis'&&!r.includes(x)).slice(0,4)],['actions',L.filter(x=>x.g==='actions'&&!r.includes(x)).slice(0,3)]]}
 const mots=q.split(/\s+/),note=x=>{const n=TOUT.plat(x.n),d=TOUT.plat(x.d+' '+x.m);let p=0;for(const w of mots){const a=n.startsWith(w)?0:(' '+n).includes(' '+w)?1:n.includes(w)?3:(' '+d).includes(' '+w)?4:w.length>2&&d.includes(w)?6:99;if(a===99)return 99;p+=a}return p};
 const T=L.map(x=>[note(x),x]).filter(x=>x[0]<99).sort((a,b)=>a[0]-b[0]),vus=new Set,G={};for(const[n,x]of T){if(x.g==='titres'){const k=x.id.split(':')[2];if(vus.has(k)&&vus.size>1&&n>0)continue;vus.add(k)}(G[x.g]??=[n,[]])[1].push(x)}
 return Object.entries(G).sort((a,b)=>a[1][0]-b[1][0]).map(([g,[,l]])=>[g,l.slice(0,g==='reglages'?5:4)])}
let pal={q:'',i:0,l:[]};
const marqueQ=(n,q)=>{const p=TOUT.plat(n),w=TOUT.plat(q.trim()),i=w&&p.length===n.length?p.indexOf(w):-1;return i<0?ech(n):ech(n.slice(0,i))+`<mark>${ech(n.slice(i,i+w.length))}</mark>`+ech(n.slice(i+w.length))};
function palListeH(){const G=palTrouve(pal.q).filter(g=>g[1].length);pal.l=G.flatMap(g=>g[1]);pal.i=0;let n=0;
 return G.length?G.map(([g,l])=>`<div role="group" aria-labelledby="pg-${g}"><h3 id="pg-${g}">${ech(TX('pal.groupes.'+g))}</h3>${l.map(x=>`<div role="option" id="po-${n}" data-i="${n++}" aria-selected="false"><span class="po-i">${x.i}</span><span class="po-n"><b>${marqueQ(x.n,pal.q)}</b>${x.d?`<small>${ech(x.d)}</small>`:''}</span><span class="po-v">${ech(x.v)}<kbd>↵</kbd></span></div>`).join('')}</div>`).join(''):`<div class="pal-rien"><b>${ech(TX('pal.rien',{q:pal.q.trim()}))}</b><p>${ech(TX('pal.rienT'))}</p></div>`}
function palVa(i,saute){const z=K.a('pal');if(!z)return;const L=$('[role=listbox]',z.el),n=pal.l.length,c=$('input',z.el);if(!n){c.removeAttribute('aria-activedescendant');L.querySelector('.m-repere')?.remove();return}pal.i=(i+n)%n;$$('[role=option]',L).forEach((o,k)=>o.setAttribute('aria-selected',k===pal.i));const o=$('#po-'+pal.i,L);c.setAttribute('aria-activedescendant',o.id);if(saute)L.querySelector('.m-repere')?.remove();Mouv.repere(L,o);
 const g=o.offsetTop-(pal.i===0?40:0);if(g<L.scrollTop)L.scrollTop=g-4;else if(o.offsetTop+o.offsetHeight>L.scrollTop+L.clientHeight)L.scrollTop=o.offsetTop+o.offsetHeight-L.clientHeight+6}
function palMaj(){const z=K.a('pal');if(!z)return;const L=$('[role=listbox]',z.el);L.innerHTML=palListeH();L.scrollTop=0;const n=pal.l.length;$('.pal-nb',z.el).textContent=pal.q.trim()?n===0?TX('pal.rien',{q:pal.q.trim()}):n===1?TX('pal.nb1'):TX('pal.nb',{x:n}):'';palVa(0,true)}
function palette(){if(s.mode!=='accueil'&&s.mode!=='fin')return;if(K.a('pal')){K.ferme('pal');return}const h=K.haut();if(h?.o.role==='alertdialog')return;if(h)K.ferme(h.o.cle,{sec:true});pal.q='';const T3=t('ti.pal.touches');
 K.ouvre({cle:'pal',cl:'pal',role:'dialog',nom:TX('pal.nom'),depuis:cmd('palette'),retour:()=>$('[data-a=palette]',U)||$('.bt.pr',U),foc:'input',items:'.pal-q,h3,[role=option],footer',html:`<label class="pal-q">${picto('loupe')}<input type="text" role="combobox" aria-expanded="true" aria-controls="pal-l" aria-autocomplete="list" aria-label="${ech(TX('pal.nom'))}" placeholder="${ech(TX('pal.champ'))}" autocomplete="off" spellcheck="false"></label><div role="listbox" id="pal-l" aria-label="${ech(TX('pal.nom'))}">${palListeH()}</div><p class="sr pal-nb" role="status"></p><footer aria-hidden="true"><span><kbd>↑</kbd><kbd>↓</kbd>${ech(T3[0])}</span><span><kbd>↵</kbd>${ech(T3[1])}</span><span><kbd>Esc</kbd>${ech(T3[2])}</span></footer>`,pose(){}});palVa(0,true)}
// un réglage trouvé ouvre sa page et s'y arrête, par la recherche de la page elle-même
function regle(scene,r,i){location.hash=scene;let n=0;const pas=()=>{const z=$(`[data-scene=${scene}]`),q=$('input[type=search]',z);if(!z.classList.contains('on')||!q){if(n++<40)requestAnimationFrame(pas);return}if(i){q.value=t('rg').r[i][0];q.dispatchEvent(new Event('input',{bubbles:true}));const b=$(`[data-a=aller][data-v$="|${i}"]`,z);if(b){b.click();return}q.value='';q.dispatchEvent(new Event('input',{bubbles:true}))}r&&$(`[data-a=rub][data-v=${r}]`,z)?.click()};requestAnimationFrame(pas)}
function palFait(){const x=pal.l[pal.i];if(!x)return;window.CHOIX.pose('palette',[x.id,...RECENTS().filter(i=>i!==x.id)].slice(0,6));const[a,b,c,d]=x.id.split(':'),o=$(`#po-${pal.i} .jq`,E);bruit('notch');
 const vers=id=>{const q=PARC.tous().find(z=>z.id===id);if(q.id!==courant().id||s.role||s.mode!=='accueil')choisir(PARC.de(q.liste).findIndex(z=>z.id===id),q.liste);return q};
 if(a==='pc'){const q=vers(b);K.ferme('pal',{garde:true});eteint(q)?reveiller():connecter()}
 else if(a==='ps'){K.ferme('pal',{garde:true});location.hash='console'}
 else if(a==='ti'){const r=o?.cloneNode(true),q=o?.getBoundingClientRect(),c0=vers(b);if(eteint(c0)){K.ferme('pal',{garde:true});reveiller(c)}else connecter(c,q?{getBoundingClientRect:()=>q}:null)}
 else if(a==='rg'){K.vide();if(b==='computer'&&s.role)choisir(0,'maison');regle(b,c,d)}
 else if(b==='ecran'){K.ferme('pal',{garde:true});choixEcran()}else if(b==='compte'){K.ferme('pal',{garde:true});compte()}else{K.vide();A[b]()}}

/* menus, demandes, cet appareil comme écran */
const compte=()=>K.a('compte')?K.ferme('compte'):K.ouvre({cle:'compte',cl:'menu hd',role:'menu',nom:H('account'),voile:false,depuis:cmd('menu'),foc:'button',html:`<p class="sf-qui"><b>Camille</b><small>camille@exemple.org</small></p>`+[['switch','accounts'],['manage','reglages'],['signOut','retour']].map(([k,p])=>ligneM(k==='switch'?'autrecompte':k==='manage'?'reglagesapp':'sfFerme',p,H('accountMenu.'+k))).join(''),items:'.sf-qui,.sf-li'});
const plus=()=>K.a('plus')?K.ferme('plus'):K.ouvre({cle:'plus',cl:'menu bd',role:'menu',nom:TX('plus'),voile:false,depuis:cmd('plus'),foc:'button',html:ligneM('installer','plus',H('add'))+ligneM('rejoindre','code',H('join'))+ligneM('ecran','ecranplus',TX('ecr.menu'))});
let ec={id:'main',cote:1};
const choixEcran=()=>{if(K.a('plus'))K.ferme('plus',{garde:true});const cs=PARC.de(PARC.liste);ec.id=(cs.find(c=>!c.hors)||cs[0]).id;K.ouvre({cle:'ecran',cl:'dia',role:'dialog',nom:TX('ecr.titre'),depuis:cmd('plus'),foc:'[aria-checked=true]',html:ecranH(cs,ec.id,ec.cote)})};
function demande(quoi){const c=PARC.de('maison')[0],a=TX('dem.tel');s.dem={quoi,c};bruit('knock');const z=K.ouvre({cle:'dem',cl:'dia dem',role:'alertdialog',nom:TX('dem.'+quoi,{n:c.name}),foc:'.sf-garde',html:`<div class="sf-garde" tabindex="-1"></div>${demandeH(quoi,c.name,a)}<div class="sf-bts trois">${bt(TX('dem.une'),'demUne','pr gr')}${bt(TX('dem.toujours'),'demToujours','gr')}${bt(TX('dem.non'),'demNon','gr nu')}</div><p class="sf-pied">${ech(TX('dem.toujoursT',{n:c.name}))}<br><span class="sf-delai">${ech(TX('dem.delai',{s:60}))}</span></p>`,retour:()=>$('.l-act .bt',U)});rebours(z,60,()=>{K.ferme('dem');K.dit(TX('dem.expire'),'horloge')})}
async function accepte(toujours){const{quoi,c}=s.dem;K.vide();if(toujours)setTimeout(()=>K.dit(TX('dem.acquis',{n:c.name})),1500);s.role='';PARC.liste='maison';PARC.i.maison=0;pose();if(quoi==='suite')connecter();else devient(c,1)}
// cet appareil devient l'écran de c : le même passage, puis l'image d'un second écran
async function devient(c,cote){const j=++file,ok=()=>j===file;K.vide();s.titre=null;s.mode='connexion';E.dataset.teinte=c.teinte;B.mode('pret',c.teinte);const r=await relie(B,'img/pro2.webp',i=>{s.pas=i;if(!i){dessine();$('.etapes b',U).textContent=c.name;$('.etapes .bt',U).focus({preventScroll:true})}},ok);if(!r)return;s.mode='ecran';dessine();ecran=commeEcran(E,c.name,cote,async()=>{file++;ecran.retire();ecran=null;bruit('back');s.mode='accueil';dessine();await B.fermer();pose();K.dit(TX('ecr.fin',{n:c.name}))})}

const A={connecter(){connecter()},quitter,accueil,titre(k,b){const c=courant();if(eteint(c)){K.ferme('tout',{garde:true});reveiller(k)}else connecter(k,$('.jq',b))},tout,palette,menu:compte,plus,sfFerme(){K.ferme()},
 reglagesapp(){location.hash='settings'},reglages(){location.hash='computer'},choisirapps(){regle('computer','apps')},veille(){regle('computer','veille')},autrecompte(){K.ferme('compte');qPar.ouvre('compte','k1','ordi')},installer(){K.ferme('plus');qPar.ouvre('ajouter','a1','ordi')},rejoindre(){K.ferme('plus');qPar.ouvre('ajouter','j1','ordi')},ecran:choixEcran,
 rendre(){s.role='';s.liste='';s.neuf=true;pose();dessine();premier()},
 ecOrdi(v){ec.id=v;bruit('notch');K.change('ecran',ecranH(PARC.de(PARC.liste),v,ec.cote))},ecCote(v){ec.cote=+v;bruit('notch');const z=K.a('ecran');$$('.sf-cote [role=radio]',z.el).forEach((b,i)=>{b.setAttribute('aria-checked',i===ec.cote);b.tabIndex=i===ec.cote?0:-1});$('.sf-pl',z.el).setAttribute('class','sf-pl '+(ec.cote?'dr':'ga'))},ecGo(){devient(PARC.tous().find(c=>c.id===ec.id),ec.cote)},
 demUne(){accepte()},demToujours(){accepte(true)},demNon(){K.ferme('dem');K.dit(TX('dem.refus'),'non')},
 source(v,b){if(v===TOUT.s)return;TOUT.s=v;bruit('notch');const g=b.parentNode;$$('button',g).forEach(x=>{x.setAttribute('aria-checked',x===b);x.tabIndex=x===b?0:-1});Mouv.repere(g,b);majTout(true)},efface(){TOUT.q='';TOUT.s='tout';K.change('tout',toutH(courant()));$('.tout input',E).focus()},
 favori(k,b){const c=courant().id,on=JEUX.bascule(c,k);bruit('notch');b.setAttribute('aria-pressed',on);b.setAttribute('aria-label',TX(on?'retirer':'mettre',{t:nomT(k)}));if(!Mouv.calme)$('.pic',b).animate({scale:[.6,1.25,1]},{duration:260,easing:'ease-out'});dessine()},
 profil(v){PARC.prof[courant().id]=+v;bruit('notch');dessine()},
 pc(v,b){bruit('notch');choisir(+v,PARC.liste,$('.vg',b));premier()},
 liste(v){const l=+v?'studio':'maison';bruit('notch');choisir(PARC.i[l],l)},
 reveiller(){reveiller()},arretereveil(){file++;s.reveil=0;s.prevu=null;dessine();premier()},
 annuler(){file++;atterrit(E);s.mode='accueil';s.titre=s.console=null;pose();dessine();B.fermer();premier()}};
actions(E,A);
E.addEventListener('contextmenu',e=>{const b=e.target.closest('.ti');if(!b||courant().role)return;e.preventDefault();const k=b.dataset.v,on=JEUX.bascule(courant().id,k);bruit('notch');dessine();majTout();K.dit(TX(on?'mis':'enleve',{t:nomT(k)}),'etoile')});
E.addEventListener('input',e=>{if(e.target.closest('.pal')){pal.q=e.target.value;palMaj()}else if(e.target.closest('.tout')){TOUT.q=e.target.value;majTout()}});
E.addEventListener('pointermove',e=>{const o=e.target.closest?.('.pal [role=option]');if(o&&+o.dataset.i!==pal.i)palVa(+o.dataset.i)});
E.addEventListener('pointerdown',e=>{if(e.target.closest('.pal [role=listbox]'))e.preventDefault()});
E.addEventListener('click',e=>{const o=e.target.closest('.pal [role=option]');if(o){pal.i=+o.dataset.i;palFait()}});
document.addEventListener('keydown',e=>{if(!sc.classList.contains('on'))return;
 if((MAC?e.metaKey:e.ctrlKey)&&!e.altKey&&!e.shiftKey&&e.key.toLowerCase()==='k'){if(s.mode==='session'||s.mode==='ecran')return;e.preventDefault();palette();return}
 if(s.mode==='session')return;
 if(e.target.closest?.('.pal')){const d={ArrowDown:1,ArrowUp:-1}[e.key];if(d){e.preventDefault();palVa(pal.i+d)}else if(e.key==='Enter'){e.preventDefault();palFait()}return}
 const b=e.target.closest?.('.ti,.fv'),d={ArrowRight:[1,0],ArrowLeft:[-1,0],ArrowDown:[0,1],ArrowUp:[0,-1]}[e.key];
 if(b&&d){const g=b.closest('.l-tr,.tv-g'),m=voisin($$(b.classList.contains('fv')?'.fv':'.ti',g),b,...d);if(m){e.preventDefault();m.focus();m.scrollIntoView({block:'nearest'})}else if(d[1]<0&&g.matches('.tv-g')){e.preventDefault();$('.tout input',E).focus()}}
 else if(e.key==='ArrowDown'&&e.target.closest?.('.tv-q')){e.preventDefault();$('.tv-g .ti',E)?.focus()}
 if(e.key==='Escape'&&s.mode==='connexion'){e.stopPropagation();$('[data-a=annuler]',U)?.click()}});
situation('link',['vide','lecture','travail','ami','invite','eteint','muet','ecran','suite'],k=>{K.vide();K.tait();PARC.hors.attic=1;Object.assign(s,{role:'',liste:'',reveil:0,prevu:null,sourd:undefined});PARC.liste='maison';PARC.i.maison=0;if(k==='vide'||k==='lecture')s.liste=k;if(k==='travail')PARC.liste='studio';if(k==='ami'||k==='invite')s.role=k;if(k==='eteint'||k==='muet'){PARC.i.maison=2;s.sourd=k==='muet'}accueil();if(k==='ecran'||k==='suite')setTimeout(()=>sc.classList.contains('on')&&demande(k),500)});
document.addEventListener('langue',()=>{const o=K.haut()?.o.cle;K.vide();dessine();if(sc.classList.contains('on')){if(o==='tout')tout();if(o==='pal')palette()}});
sc.addEventListener('montre',()=>{K.vide();K.tait();s.reveil=0;s.prevu=null;s.role='';s.liste='';s.sourd=undefined;accueil()});sc.addEventListener('cache',()=>{file++;B.stop();S.fin();K.vide();ecran?.retire();ecran=null});
}

/* ===== Télé ===== */
{
const sc=$('[data-scene=tv]'),E=$('.ecran',sc);E.innerHTML='<div class="t-ui"></div>';
const U=$('.t-ui',E),V0={x:384,y:326,s:440},V=place(V0,{x:440,y:470,s:580},()=>s.liste!=='vide'&&PARC.sansTitres(courant())),BAS=330,B=new BlocVif(E,{nuit:true,v:V0});B.suit(document.createElement('i'));
let s={mode:'accueil',i:0,f:'connect',pas:0,reveil:0,prevu:null,titre:null,console:null,role:'',liste:'',bas:false},file=0,ecran=null;const H=k=>t('tv.home.'+k);
const L=()=>[...PARC.de('maison'),PARC.de('studio')[0]],courant=()=>s.role?PARC.deSam(s.role):L()[s.i],eteint=c=>c.hors&&s.reveil!==2,nomS=()=>s.console||courant().name;
const S=seance(E,nomS,'tele',()=>s.role||'hote'),K=couche(E,m=>{U.inert=m||s.mode==='session'||s.mode==='ecran'});
const it=(id,html,c='',x='')=>`<button type="button" class="t-it ${c}" data-id="${id}" data-a="ok" data-v="${id}" tabindex="-1" ${x}>${html}</button>`,R=()=>K.haut()?.el||(s.mode==='ecran'?ecran?.el:U)||U;
const posB=pres=>({x:V.x,y:(pres?V.y-4:V.y)-(s.bas?BAS:0),s:pres?V.s*1.04:V.s});
function pose(){const c=courant();E.dataset.teinte=c.teinte;B.image(PARC.image(c));B.mode(eteint(c)?'eteint':'pret',c.teinte)}
const tuile=(c,k)=>it('ti-'+k,jaq(k)+(JEUX.favori(c.id,k)?`<i class="fv-t">${picto('etoile')}</i>`:''),'tt'+(estApp(k)?' app':''),`aria-label="${ech(nomT(k)+(JEUX.favori(c.id,k)?', '+TX('favori'):''))}"`);
function titresH(c,off){if(s.liste!=='vide'&&PARC.sansTitres(c))return'';const l=JEUX.par[c.id]||[],nom=TX(l.every(estApp)?'apps':'mixte');
 if(s.liste==='vide')return`<section class="t-ti"><h2>${ech(TX('vide.0'))}</h2><p class="d2 t-vide">${ech(TX('vide.1',{n:c.name}))}</p>${it('choisirapps',ech(TX('vide.2')))}</section>`;
 if(s.liste==='lecture')return`<section class="t-ti" aria-busy="true"><h2>${ech(nom)}<span class="t-leg">${ech(TX('lecture',{n:c.name}))}</span></h2><div class="t-tr lit"><i class="rep"></i>${'<i></i>'.repeat(7)}</div></section>`;
 const d=l[0];return`<section class="t-ti ${off?'off':''}"><h2>${ech(nom)}<span class="t-leg" role="status">${ech(off&&s.reveil!==3?TX(s.prevu?'prevu':'eteint',{t:s.prevu?nomT(s.prevu):'',n:c.name}):'')}</span></h2><div class="t-tr"><div class="t-gl">${it('ti-'+d,`<img src="${PARC.fond[c.id]||imageT(d,c)}" alt="" draggable="false"><span class="jq-s">${jaq(d)}</span><span class="ti-r"><small>${ech(TX('reprendre'))}</small><b>${ech(nomT(d))}</b><small>${ech(JEUX.quand(c.id,d))}</small></span>`,'tt rep')}${JEUX.suite(c.id).slice(0,8).map(k=>tuile(c,k)).join('')}${c.role?'':it('tout',`<span>${picto('apps')}${ech(TX('tout'))}</span>`,'tt fin')}</div></div></section>`}
function dessine(){const c=courant(),off=eteint(c),pr=t('tv.home.profiles'),p=PARC.prof[c.id]??=c.liste==='studio'?1:0,att=s.reveil===1,non=s.reveil===3;U.inert=s.mode==='session'||s.mode==='ecran'||!!K.haut();
 U.classList.toggle('sans-ti',s.liste!=='vide'&&PARC.sansTitres(c));U.innerHTML=s.mode==='connexion'?`<div class="t-col etapes"><h1>${ech(s.titre?nomT(s.titre):nomS())}</h1>${s.titre?`<small>${ech(TX('sur',{n:c.name}))}</small>`:''}${etapesH(s.pas)}<button type="button" class="t-ann" data-a="annuler"><kbd>${picto('retour')}</kbd>${ech(t('link.connection.cancel'))}</button></div>`:s.mode!=='accueil'?'':
 `<div class="t-page ${s.bas?'bas':''} ${off&&non?'muet':''}"><div class="t-haut">${it('add',picto('plus')+ech(H('add')),'ac')}${it('join',picto('code')+ech(H('join')),'ac')}${it('ecran',picto('ecranplus')+ech(TX('ecr.court')),'ac',`aria-label="${ech(TX('ecr.menu'))}"`)}${it('settings',picto('reglages')+ech(H('settings')),'ac')}</div>
 <div class="t-col"><p class="t-etat">${voyant(etatV(s,off))}<b>${ech(etatT(c,s,off))}</b><span class="d2">${ech(c.os)}</span></p><h1>${ech(c.name)}</h1>
 ${off&&s.reveil?reveilH(c,s):''}<div class="t-act">${off?att?it('stop',ech(TX('reveil.stop'))):it('connect',picto('power')+ech(TX(non?'reveil.encore':'reveiller')),'pr'):it('connect',ech(H('connect')),'pr')}${c.role?it('rendre',ech(TX(c.role==='ami'?'rendre':'quitter'))):it('computer',ech(non?TX('reveil.regler'):H('computer')))}</div>
 ${off&&s.reveil?'':`<div class="t-prof" role="group" aria-label="${ech(t('link.home.profileLabel'))}">${pr.map((x,i)=>it('p'+i,ech(x),'pf'+(i===p?' actif':''),`aria-pressed="${i===p}"`)).join('')}</div>`}</div>
 ${titresH(c,off)}
 <section class="t-autres"><h2>${ech(H('others'))}</h2><div class="t-rang">${L().map((x,i)=>i===s.i&&!s.role?'':it('pc'+i,`${vignette(x,x.hors)}<b>${ech(x.name)}</b><span>${voyant(x.hors?'eteint':'')}${ech(t('link.home.states.'+(x.hors?'offline':'online')))}</span>`,'pc')).join('')}${it('ps5',`<span class="vg"><img src="img/v-jeu2.webp" alt="" draggable="false"></span><b>${ech(H('console.name'))}</b><span>${voyant('veille')}${ech(H('console.state'))}</span>`,'pc')}</div></section></div>
 <div class="t-aide d2"><span><kbd>${picto('retour')}</kbd><kbd>${picto('suite')}</kbd>${ech(t('tv.hints.move'))}</span><span><kbd class="r"></kbd>${ech(t('tv.hints.select'))}</span><span class="t-mt" hidden><kbd class="r m"></kbd>${ech(TX('maintenir'))}</span></div>`;
 if(s.mode==='accueil'&&!K.haut())foyer(s.f)}
/* le foyer : un seul élément, grand et clair ; la page et les rangées avancent pour qu'il reste entier */
function foyer(id,z=R()){let b=$(`[data-id="${id}"]`,z);if(!b)b=$('[data-id=connect],[data-id=stop]',z)||$('.t-it',z);if(!b)return;id=b.dataset.id;for(const x of $$('.t-it',z)){x.classList.remove('vu');x.tabIndex=-1}
 b.tabIndex=0;b.classList.add('vu');if(sc.classList.contains('on')&&!document.activeElement?.closest('#coque'))b.focus({preventScroll:true});
 if(z!==U){K.haut()&&(K.haut().f=id);const g=b.closest('.tv-g');if(g){const y=b.offsetTop,h=b.offsetHeight;if(y-30<g.scrollTop)g.scrollTo({top:Math.max(0,y-40),behavior:'smooth'});else if(y+h+30>g.scrollTop+g.clientHeight)g.scrollTo({top:y+h+40-g.clientHeight,behavior:'smooth'})}return}
 s.f=id;const bas=!!b.closest('.t-autres'),pres=id==='connect',ti=/^ti-/.test(id);if(bas!==s.bas){s.bas=bas;$('.t-page',U)?.classList.toggle('bas',bas)}
 const gl=b.closest('.t-gl');if(gl){const W=gl.parentNode.clientWidth,x=b.offsetLeft,w=b.offsetWidth,a=gl._x||0;let n=a;if(x-a<40)n=Math.max(0,x-120);else if(x+w-a>W-110)n=x+w-W+230;n=Math.min(n,Math.max(0,gl.scrollWidth-W+110));if(b===gl.firstChild)n=0;gl._x=n;gl.style.translate=`${-n}px 0px`}
 const c=courant(),l=$('.t-leg',U);if(l&&!eteint(c)&&s.liste!=='lecture')l.textContent=ti?[nomT(id.slice(3)),t('ti.sources.'+srcT(id.slice(3))),JEUX.quand(c.id,id.slice(3))].join(' · '):'';const mt=$('.t-mt',U);if(mt)mt.hidden=!ti||!!c.role;
 B.tourne(pres?2:0,pres?-13:0);const p=posB(pres);if(s.mode==='accueil'&&!B.v.ouv&&Math.abs(B.v.s-p.s)+Math.abs(B.v.y-p.y)>1)B.vers(p,340,E_SORT)}
function bouge(dx,dy){const z=R(),c=$('.t-it.vu',z);if(!c){foyer('',z);return}let l=$$('.t-it',z).filter(b=>b.getClientRects().length);
 // changer de rangée ramène à l'élément que l'on y avait laissé
 const r=c.closest('.t-gl,.t-rang');if(dx&&r)l=l.filter(b=>r.contains(b));const m=voisin(l,c,dx,dy);if(m){bruit('notch');const g=m.closest('.t-gl');foyer(dy&&g&&r!==g?(s.fg&&$(`[data-id="${s.fg}"]`,g)?s.fg:g.firstChild.dataset.id):m.dataset.id,z);if(g)s.fg=s.f}else if(dy<0&&z!==U){const q=$('input',z);if(q){c.classList.remove('vu');q.focus()}}}

async function connecter(k,b,img){const j=++file,ok=()=>j===file,c=courant();k=k||null;K.vide();K.tait();s.titre=k;const vol=k?envole(E,b&&$('.jq',b),B,k):null;img=img||(k?imageT(k,c):PARC.image(c));s.mode='connexion';B.tourne(0,0);
 const r=await relie(B,img,i=>{s.pas=i;if(!i){B.stop();Mouv.passe(U,dessine,{items:[]});$('.t-ann',U)?.focus({preventScroll:true})}},ok,vol);if(!r)return;if(k){JEUX.joue(c.id,k);PARC.fond[c.id]=estApp(k)?undefined:img;s.fg=null}s.mode='session';U.innerHTML='';S.debut(quitter)}
async function quitter(){file++;S.fin();bruit('back');s.mode='accueil';s.titre=s.console=null;s.f='connect';s.bas=false;const v=B.v.ouv;dessine();B.stop();B.set({...V,ouv:v});await B.fermer(V);pose()}
function annuler(){if(s.mode!=='connexion')return;file++;atterrit(E);s.mode='accueil';s.titre=s.console=null;pose();dessine();B.fermer(posB(s.f==='connect'))}
function choisit(i,b){const c=L()[i];if(b){B.image(PARC.image(c));grandit(E,$('.vg',b),PARC.image(c))}file++;s.role='';s.liste='';s.i=i;s.reveil=0;s.prevu=null;s.f='connect';s.fg=null;s.bas=false;pose();bruit('notch');if(!CALME.matches)B.set({...V,s:V.s*.9,y:V.y+18});dessine();B.vers(posB(true),560,E_SORT)}
async function reveiller(k){const j=++file,c=courant();s.reveil=1;s.prevu=k||null;s.f='stop';dessine();await attendre(s.sourd?3400:2800);if(j!==file)return;s.f='connect';if(s.sourd){s.reveil=3;s.prevu=null;bruit('snag');dessine();return}
 s.reveil=2;PARC.hors[c.id]=0;bruit('lamp');pose();dessine();K.dit(TX('reveil.ok',{n:c.name}));if(s.prevu){const q=s.prevu;s.prevu=null;await attendre(900);if(j===file)connecter(q,$(`[data-id="ti-${q}"]`,U))}}

/* « Tout voir », les demandes, cette télé comme écran */
const cs=()=>L().filter(c=>c.liste==='maison');let ec={id:'main',cote:1};
const toutH=c=>{const S=TOUT.sources(c.id);return`<header><div><h2>${ech(TX(JEUX.par[c.id].every(estApp)?'apps':'mixte'))}</h2><p class="d2">${ech(c.name)} · <span class="tv-nb" role="status">${ech(TOUT.nb(c.id))}</span></p></div><label class="tv-q">${picto('loupe')}<span class="sr">${ech(TX('chercher'))}</span><input type="search" placeholder="${ech(TX('chercher'))}" autocomplete="off" spellcheck="false" value="${ech(TOUT.q)}"></label></header><div class="t-src" role="group" aria-label="${ech(TX('source'))}">${S.length<3?'':S.map(x=>it('src-'+x,ech(t('ti.sources.'+x)),'pf'+(x===TOUT.s?' actif':''),`aria-pressed="${x===TOUT.s}"`)).join('')}</div><div class="tv-g">${grille(c)}</div><div class="t-aide d2"><span><kbd>${picto('retour')}</kbd>${ech(t('tv.hints.back'))}</span><span><kbd class="r m"></kbd>${ech(TX('maintenir'))}</span></div>`};
const grille=c=>{const l=TOUT.liste(c.id);return l.length?l.map(k=>it('ti-'+k,jaq(k)+(JEUX.favori(c.id,k)?`<i class="fv-t">${picto('etoile')}</i>`:'')+`<b class="tg-n">${ech(nomT(k))}</b>`,'tt gr'+(estApp(k)?' app':''),`aria-label="${ech(nomT(k)+(JEUX.favori(c.id,k)?', '+TX('favori'):''))}"`)).join(''):`<div class="tv-rien"><b>${ech(TX('aucun',{q:TOUT.q.trim()}))}</b>${it('efface',ech(TX('effacer')))}</div>`};
const majTout=()=>{const z=K.a('tout');if(!z)return;$('.tv-g',z.el).innerHTML=grille(courant());$('.tv-nb',z.el).textContent=TOUT.nb(courant().id)};
function tout(){TOUT.q='';TOUT.s='tout';const z=K.ouvre({cle:'tout',cl:'tout',role:'dialog',nom:TX('tout'),html:toutH(courant()),depuis:()=>$('[data-id=tout]',U),items:'header>*,.t-src,.tt',retour:()=>null,ferme(){setTimeout(()=>foyer(s.f,U))}});foyer(z.f||'ti-'+TOUT.liste(courant().id)[0],z.el)}
function favori(id){if(!/^ti-/.test(id)||courant().role)return;const k=id.slice(3),c=courant(),on=JEUX.bascule(c.id,k);bruit('notch');if(K.a('tout')){majTout();foyer(id)}const h=K.haut();if(!h)dessine();else{const f=s.f;dessine();s.f=f}K.dit(TX(on?'mis':'enleve',{t:nomT(k)}),'etoile')}
function demande(quoi){const c=PARC.de('maison')[0],a=TX('dem.mac');s.dem={quoi,c};bruit('knock');const z=K.ouvre({cle:'dem',cl:'dia dem',role:'alertdialog',nom:TX('dem.'+quoi,{n:c.name}),html:`${demandeH(quoi,c.name,a)}<div class="sf-bts trois">${it('demUne',ech(TX('dem.une')),'pr')}${it('demToujours',ech(TX('dem.toujours')))}${it('demNon',ech(TX('dem.non')))}</div><p class="sf-pied">${ech(TX('dem.toujoursT',{n:c.name}))}<br><span class="sf-delai">${ech(TX('dem.delai',{s:60}))}</span></p>`,retour:()=>null,ferme(){setTimeout(()=>foyer(s.f,U))}});
 // une demande arrive sans prévenir : un appui déjà parti ne doit pas l'accepter
 z.gel=performance.now()+700;foyer('demUne',z.el);rebours(z,60,()=>{K.ferme('dem');K.dit(TX('dem.expire'),'horloge')})}
const ecH=()=>`<h2>${ech(TX('ecr.titre'))}</h2><p>${ech(TX('ecr.texte'))}</p><h3>${ech(TX('ecr.ordi'))}</h3><div class="sf-ordis">${cs().filter(c=>!c.hors).map(c=>it('eo-'+c.id,`${petit(c.teinte)}<b>${ech(c.name)}</b>`,'or'+(c.id===ec.id?' actif':''),`aria-pressed="${c.id===ec.id}"`)).join('')}</div><h3>${ech(TX('ecr.place'))}</h3><div class="sf-cote">${placeH(ec.cote,TX('ecr.ici'))}${[0,1].map(i=>it('ep-'+i,ech(t('ti.ecr.cotes')[i]),'pf'+(i===ec.cote?' actif':''),`aria-pressed="${i===ec.cote}"`)).join('')}</div><div class="sf-bts">${it('ecGo',ech(TX('ecr.go')),'pr')}${it('fermer',ech(TX('ecr.annuler')))}</div>`;
function choixEcran(){ec.id=(cs().find(c=>!c.hors)||cs()[0]).id;const z=K.ouvre({cle:'ecran',cl:'dia',role:'dialog',nom:TX('ecr.titre'),html:ecH(),depuis:()=>$('[data-id=ecran]',U),retour:()=>null,ferme(){setTimeout(()=>foyer(s.f,U))}});foyer('eo-'+ec.id,z.el)}
async function devient(c,cote){const j=++file,ok=()=>j===file;K.vide();s.titre=null;s.console=c.name;s.mode='connexion';s.bas=false;B.set(V);E.dataset.teinte=c.teinte;B.mode('pret',c.teinte);const r=await relie(B,'img/pro2.webp',i=>{s.pas=i;if(!i) dessine()},ok);if(!r)return;s.console=null;s.mode='ecran';dessine();ecran=commeEcran(E,c.name,cote,finEcran,true);foyer('stop',ecran.el);ecran.c=c}
async function finEcran(){const c=ecran.c;file++;ecran.retire();ecran=null;bruit('back');s.mode='accueil';s.f='connect';dessine();await B.fermer();pose();K.dit(TX('ecr.fin',{n:c.name}))}
function accepte(toujours){const{quoi,c}=s.dem;K.vide();if(toujours)setTimeout(()=>K.dit(TX('dem.acquis',{n:c.name})),1500);s.role='';s.i=0;pose();quoi==='suite'?connecter():devient(c,1)}

function ok(id,b){const z=K.haut();if(z?.gel>performance.now())return;if(s.mode==='ecran')return;if(s.mode!=='accueil')return;let m;
 if(z){if(id.startsWith('ti-')){const c=courant(),k=id.slice(3);if(eteint(c)){K.ferme('tout');reveiller(k)}else connecter(k,b);return}
  if(m=id.match(/^src-(.+)/)){TOUT.s=m[1];bruit('notch');for(const x of $$('.t-src .t-it',z.el)){const a=x.dataset.id===id;x.classList.toggle('actif',a);x.setAttribute('aria-pressed',a)}majTout();Mouv.cascade($$('.tv-g .tt',z.el),{dx:0});return}
  if(m=id.match(/^eo-(.+)/)){ec.id=m[1];z.el.innerHTML=ecH();bruit('notch');foyer(id);return}if(m=id.match(/^ep-(\d)/)){ec.cote=+m[1];z.el.innerHTML=ecH();bruit('notch');foyer(id);return}
  ({efface(){TOUT.q='';$('input',z.el).value='';TOUT.s='tout';majTout();foyer('ti-'+TOUT.liste(courant().id)[0])},demUne(){accepte()},demToujours(){accepte(true)},demNon(){K.ferme('dem');K.dit(TX('dem.refus'),'non')},ecGo(){devient(PARC.tous().find(c=>c.id===ec.id),ec.cote)},fermer(){K.ferme()}})[id]?.();return}
 if(/^p\d$/.test(id)){PARC.prof[courant().id]=+id[1];bruit('notch');s.f=id;dessine();return}if(/^pc/.test(id)){choisit(+id.slice(2),b);return}foyer(id);const c=courant();
 if(id.startsWith('ti-')){const k=id.slice(3);eteint(c)?reveiller(k):connecter(k,b);return}
 ({connect(){eteint(c)?reveiller():connecter()},stop(){file++;s.reveil=0;s.prevu=null;s.f='connect';dessine()},ps5(){location.hash='console'},rendre(){s.role='';s.f='connect';pose();dessine()},tout,ecran:choixEcran,computer(){regleTele()},choisirapps(){regleTele()},join(){qPar.ouvre('ajouter','j1','tele')},add(){qPar.ouvre('ajouter','a1','tele')},settings(){TVSET.ouvre('app')}})[id]?.()}
// la page des réglages s'ouvre sur l'ordinateur que la télé montre
const regleTele=()=>{const c=courant();if(!c.role){PARC.liste=c.liste;PARC.i[c.liste]=PARC.de(c.liste).findIndex(x=>x.id===c.id)}TVSET.ouvre('ordi')};
actions(E,{quitter,annuler,ok});
E.addEventListener('pointerover',e=>{const b=e.target.closest('.t-it');if(b&&R().contains(b)&&!b.classList.contains('vu')&&(s.mode==='accueil'||s.mode==='ecran'))foyer(b.dataset.id)});
E.addEventListener('input',e=>{if(e.target.closest('.tout')){TOUT.q=e.target.value;majTout()}});
E.addEventListener('contextmenu',e=>{const b=e.target.closest('.t-it');if(b&&s.mode==='accueil'){e.preventDefault();favori(b.dataset.id)}});
/* OK ou A : bref, il choisit ; maintenu, il met en favori. La même règle à la télécommande, à la manette et au clavier. */
let tenu=null;const appuie=()=>{if(tenu)return;const b=document.activeElement?.closest?.('.t-it');if(!b)return;tenu={b,t:/^ti-/.test(b.dataset.id)?setTimeout(()=>{const id=b.dataset.id;tenu.long=true;favori(id)},560):0}},relache=()=>{const x=tenu;tenu=null;if(!x)return;clearTimeout(x.t);if(!x.long)x.b.click()};
const retour=()=>{if(s.mode==='connexion')annuler();else if(s.mode==='ecran'){if(ecran.la)finEcran();else ecran.montre()}else if(K.haut())K.ferme();else if(s.bas||/^ti-|^tout$/.test(s.f))foyer('connect')};
// Pendant une session, tout va à la session (session.js) : Retour, la manette, et L1 + R1 + Start + Select.
document.addEventListener('keydown',e=>{if(!sc.classList.contains('on')||e.metaKey||e.ctrlKey||s.mode==='session'||e.target.closest?.('#coque'))return;const q=e.target.matches?.('input');
 if(e.key==='Escape'||e.key==='Backspace'&&!q){e.preventDefault();e.stopPropagation();retour();return}
 if(s.mode==='ecran'){if(!ecran.la){e.preventDefault();ecran.montre();return}}
 if(e.key==='Enter'&&!q&&e.target.closest?.('.t-it')){e.preventDefault();if(!e.repeat)appuie();return}
 const k={ArrowRight:[1,0],ArrowLeft:[-1,0],ArrowDown:[0,1],ArrowUp:[0,-1]}[e.key];if(!k||s.mode!=='accueil')return;if(q){if(k[1]>0||e.key==='Enter'){e.preventDefault();foyer($('.tv-g .t-it',R())?.dataset.id||'')}return}e.preventDefault();e.stopPropagation();bouge(...k)},true);
document.addEventListener('keyup',e=>{if(e.key==='Enter'&&tenu){e.preventDefault();relache()}});
/* la manette à l'accueil : croix ou stick, A, B. Arrêtée dès qu'une session s'ouvre ; un bouton encore tenu au retour ne compte pas. */
{let av=null,rep=0,tourne=false;const pas=now=>{if(!sc.classList.contains('on')){tourne=false;return}requestAnimationFrame(pas);if(s.mode==='session'){av=null;return}const g=[...(navigator.getGamepads?.()||[])].find(Boolean);if(!g)return;const b=i=>!!g.buttons[i]?.pressed,x=g.axes[0]||0,y=g.axes[1]||0,n={h:b(12)||y<-.6,b:b(13)||y>.6,g:b(14)||x<-.6,d:b(15)||x>.6,a:b(0),r:b(1)};
 if(!av){av=Object.fromEntries(Object.keys(n).map(k=>[k,true]));if(Object.values(n).some(Boolean))return}const D={h:[0,-1],b:[0,1],g:[-1,0],d:[1,0]};if(s.mode==='accueil')for(const k in D)if(n[k]&&(!av[k]||now>rep)){rep=now+(av[k]?130:420);bouge(...D[k])}
 if(n.a&&!av.a)s.mode==='connexion'?annuler():appuie();if(!n.a&&av.a)relache();if(n.r&&!av.r)retour();av=n};sc.addEventListener('montre',()=>{if(!tourne){tourne=true;av=null;requestAnimationFrame(pas)}})}
situation('tv',['vide','lecture','travail','ami','invite','eteint','muet','ecran','suite'],k=>{K.vide();K.tait();PARC.hors.attic=1;file++;Object.assign(s,{mode:'accueil',role:'',liste:'',reveil:0,prevu:null,sourd:k==='muet',i:k==='travail'?3:k==='eteint'||k==='muet'?2:0,f:'connect',bas:false,fg:null});if(k==='vide'||k==='lecture')s.liste=k;if(k==='ami'||k==='invite')s.role=k;S.fin();ecran?.retire();ecran=null;B.stop();B.set({...V,feu:0,ouv:0});pose();dessine();if(k==='ecran'||k==='suite')setTimeout(()=>sc.classList.contains('on')&&demande(k),500)});
document.addEventListener('langue',()=>{K.vide();if(s.mode!=='ecran')dessine()});
sc.addEventListener('montre',()=>{file++;K.vide();K.tait();Object.assign(s,{mode:'accueil',i:0,f:'connect',reveil:0,prevu:null,role:'',liste:'',titre:null,console:null,bas:false,fg:null,sourd:false});S.fin();ecran?.retire();ecran=null;B.stop();B.el.classList.remove('actif');B.set({...V,feu:0,ouv:0});pose();dessine()});sc.addEventListener('cache',()=>{file++;B.stop();S.fin();K.vide();ecran?.retire();ecran=null});
}

/* ===== Téléphone ===== */
{
const sc=$('[data-scene=phone]'),E=$('.ecran',sc);E.innerHTML='<div class="p-ui"></div>';
const U=$('.p-ui',E),V0={x:195,y:200,s:196},V=place(V0,{x:195,y:232,s:248},()=>s.liste!=='vide'&&PARC.sansTitres(courant())),B=new BlocVif(E,{v:V0});B.suit(document.createElement('i'));
let s={mode:'accueil',i:0,pas:0,fin:0,code:'',reveil:0,prevu:null,titre:null,role:'',liste:'',err:false},file=0,ecran=null;const H=k=>t('phone.home.'+k),L=()=>[...PARC.de('maison').slice(0,2),PARC.de('studio')[0],PARC.de('maison')[2]],eteint=c=>c.hors&&s.reveil!==2;
const courant=()=>s.role?PARC.deSam(s.role):L()[s.i],S=seance(E,()=>courant().name,'tactile',()=>s.role||'hote'),K=couche(E,m=>{U.inert=m||s.mode==='session'||s.mode==='ecran'});
// une feuille naît du bas de l'écran, à l'aplomb du bouton touché
const bas=a=>()=>{const b=$(`[data-a="${a}"]`,U),e=E.getBoundingClientRect(),r=b?.getBoundingClientRect()||{left:e.left+e.width/2,right:e.left+e.width/2};return{left:r.left,right:r.right,top:e.bottom,bottom:e.bottom,focus:()=>$(`[data-a="${a}"]`,U)?.focus({preventScroll:true})}};
const feuille=(cle,html,o={})=>K.ouvre({...o,cle,cl:'feuille '+(o.cl||''),role:o.role||'dialog',html:`<div class="sf-poignee" aria-hidden="true"><i></i></div>`+html,depuis:bas(o.de||cle),foc:o.foc,items:o.items||'.sf-poignee~*'});
const FEUILLES={
 ajout:()=>`<h2>${ech(t('phone.pairing.title'))}</h2><div class="p-code">${tuiles(t('phone.pairing.code'))}</div>${s.fin?`<p class="p-ok">${voyant('')}<b>${ech(t('phone.pairing.done'))}</b></p>${bt(t('m.fermer'),'fermer','')}`:`<p>${ech(t('phone.pairing.text'))}</p><p class="d2 p-ok">${voyant('veille')}${ech(t('phone.pairing.waiting'))}</p>${bt(t('phone.pairing.cancel'),'fermer','')}`}`,
 scan:()=>`<h2>${ech(H('scan'))}</h2><div class="p-viseur">${picto('scan')}</div><p>${ech(t('phone.camera.denied'))}</p>${bt(t('phone.camera.typeCode'),'joindre2','pr')}${bt(t('phone.pairing.cancel'),'fermer','')}`,
 joindre:()=>`<h2>${ech(H('join'))}</h2><form class="p-form"><label class="champ ${s.err?'faux':''}"><span>${ech(t('relay.public.codeLabel'))}</span><input id="p-code" class="mono" inputmode="numeric" maxlength="7" autocomplete="off" value="${ech(s.code)}" aria-describedby="p-ca"></label><p id="p-ca" class="${s.err?'p-err':'d2'}" role="status">${ech(s.err?t('relay.public.errors.short'):t('relay.public.text'))}</p><button class="bt pr gr"><span>${ech(t('relay.public.join'))}</span></button></form>${bt(t('phone.pairing.cancel'),'fermer','')}`
},POI='<div class="sf-poignee" aria-hidden="true"><i></i></div>';
function pose(){const c=courant();E.dataset.teinte=c.teinte;B.image(PARC.image(c));B.mode(eteint(c)?'eteint':'pret',c.teinte)}
function titresH(c,off){const l=JEUX.par[c.id]||[],nom=TX(l.every(estApp)?'apps':'mixte');if(s.reveil===3&&off||s.liste!=='vide'&&PARC.sansTitres(c))return'';
 if(s.liste==='vide')return`<section class="p-ti"><div class="p-vide"><b>${ech(TX('vide.0'))}</b><p class="d2">${ech(TX('vide.1',{n:c.name}))}</p></div></section>`;
 const lit=s.liste==='lecture';return`<section class="p-ti ${off?'off':''}" aria-label="${ech(nom)}">${c.role?`<div class="p-tt"><h2>${ech(nom)}</h2></div>`:`<button type="button" class="p-tt" data-a="tout" data-tire aria-haspopup="dialog" ${lit?'disabled':''}><h2>${ech(nom)}</h2><span class="d2">${ech(TX('tout'))}${picto('suite')}</span></button>`}
 ${lit?`<div class="p-tr lit" aria-hidden="true">${'<i></i>'.repeat(5)}</div><p class="sr" role="status">${ech(TX('lecture',{n:c.name}))}</p>`:`<div class="p-tr" role="list" data-libre>${[l[0],...JEUX.suite(c.id)].filter(Boolean).slice(0,8).map((k,i)=>`<div role="listitem" class="tu"><button type="button" class="ti ${estApp(k)?'app':''}" data-a="titre" data-v="${k}" aria-label="${ech((i||c.role==='invite'?'':TX('reprendre')+', ')+nomT(k))}">${jaq(k)}${i||c.role==='invite'?'':`<span class="p-rep">${picto('lire')}</span>`}</button>${JEUX.favori(c.id,k)?`<span class="fv-m">${picto('etoile')}<span class="sr">${ech(TX('favori'))}</span></span>`:''}</div>`).join('')}</div>`}</section>`}
function dessine(){const l=L(),c=courant(),off=eteint(c),p=PARC.prof[c.id]??=c.liste==='studio'?1:0,att=s.reveil===1,non=s.reveil===3;U.inert=s.mode==='session'||s.mode==='ecran'||!!K.haut();if(s.mode==='session'||s.mode==='ecran'){U.innerHTML='';return}if(!c.role)PARC.tel=c.id;U.classList.toggle('sans-ti',s.liste!=='vide'&&PARC.sansTitres(c));const x0=$('.p-tr',U)?.scrollLeft||0;
 rendre(U,`<div class="p-stat" aria-hidden="true"><b>18:24</b><span><svg viewBox="0 0 46 14"><path d="M1 9h3v4H1zM6 6.500h3V13H6zM11 4h3v9h-3zM16 1h3v12h-3z"/><path d="M24 2h17v10H24zM42.500 5.500h1.500v3h-1.500z" fill="none" stroke="currentColor"/><path d="M26 4h10v6H26z"/></svg></span></div>
 ${s.mode==='connexion'?enCours(c.name,s.pas,'p-cours',s.titre):`<div class="p-haut"><button type="button" class="p-rond" data-a="compte" aria-haspopup="menu" aria-label="${ech(H('account'))}">${picto('accounts')}</button><button type="button" class="p-rond" data-a="reglagesapp" aria-label="${ech(H('settings'))}">${picto('reglages')}</button></div>
 <div class="p-zone" role="group" aria-label="${ech(t('p.tel.swipe'))}">${c.role?'':[-1,1].map(d=>l[s.i+d]?`<button type="button" class="p-voisin ${d<0?'g':'d'}" data-a="va" data-v="${s.i+d}" aria-label="${ech(t(d<0?'p.tel.prev':'p.tel.next')+', '+l[s.i+d].name)}">${petit(l[s.i+d].teinte,l[s.i+d].hors?'eteint':'pret')}</button>`:'').join('')}</div>
 ${c.role?'':`<div class="p-points" aria-hidden="true">${l.map((_,i)=>`<i class="${i===s.i?'la':''}"></i>`).join('')}</div>`}
 <main class="p-corps ${s.neuf?'neuf':''}"><h1>${ech(c.name)}</h1><p class="p-etat">${voyant(etatV(s,off))}<b>${ech(etatT(c,s,off))}</b>${c.role?'':`<span class="d2">${ech(c.os)}</span>`}</p>
 ${off&&s.reveil?reveilH(c,s):`<p class="p-loin d2">${ech(off?s.liste?c.display:TX('eteint'):c.role?c.display:'')}${off||c.role?'':`${ech(H('away'))}.<br>${ech(H('awayHelp'))}`}</p>`}</main>${titresH(c,off)}
 <div class="p-act">${choix(t('link.home.profileLabel'),t('phone.home.profiles'),p,'profil','haut')}<div>${off?att?bt(TX('reveil.stop'),'arretereveil','gr'):bt(TX(non?'reveil.encore':'reveiller'),'reveiller','pr gr','power'):bt(H('connect'),'connecter','pr gr')}${c.role?bt(TX(c.role==='ami'?'rendre':'quitter'),'rendre','gr'):bt(H('computer'),'reglages','gr')}</div></div>
 <div class="p-bas">${[['ajout','plus',H('add'),t('p.tel.add')],['joindre','code',H('join'),t('p.tel.join')],['scan','scan',H('scan'),t('p.tel.scan')],['ecran','ecranplus',TX('ecr.menu'),TX('ecr.court')]].map(([a,i,k,q])=>`<button type="button" data-a="${a}" aria-haspopup="dialog" aria-label="${ech(k)}">${picto(i)}<span>${ech(q)}</span></button>`).join('')}</div>`}
 <div class="p-indic" aria-hidden="true"></div>`);s.neuf=false;const z=$('.p-tr',U);if(z)z.scrollLeft=x0}
async function connecter(k,jq){const j=++file,ok=()=>j===file,c=courant();k=typeof k==='string'&&k||null;K.vide();K.tait();s.titre=k;const vol=k?envole(E,jq,B,k):null,img=k?imageT(k,c):PARC.image(c);s.mode='connexion';const r=await relie(B,img,i=>{s.pas=i;if(!i) Mouv.passe(U,dessine,{items:[]})},ok,vol);if(!r)return;if(k){JEUX.joue(c.id,k);PARC.fond[c.id]=estApp(k)?undefined:img}s.mode='session';dessine();S.debut(quitter)}
async function quitter(){file++;S.fin();bruit('back');s.mode='accueil';s.titre=null;dessine();await B.fermer();$('.p-act .pr',U)?.focus({preventScroll:true})}
async function va(i){i=+i;const n=L().length;if(s.role||i<0||i>=n||i===s.i){B.vers(V,300,E_SORT);return}file++;const d=i>s.i?1:-1;s.i=i;s.reveil=0;s.prevu=null;s.liste='';s.neuf=true;bruit('notch');if(!CALME.matches)B.set({x:V.x+d*230,s:V.s*.62,y:V.y+30});pose();dessine();const z=$('.p-tr',U);if(z)z.scrollLeft=0;B.vers(V,360,E_SORT)}
async function reveiller(k){const j=++file,c=courant();s.reveil=1;s.prevu=k||null;dessine();await attendre(s.sourd?3400:2800);if(j!==file)return;if(s.sourd){s.reveil=3;s.prevu=null;bruit('snag');dessine();return}
 s.reveil=2;PARC.hors[c.id]=0;bruit('lamp');pose();dessine();K.dit(TX('reveil.ok',{n:c.name}));if(s.prevu){const q=s.prevu;s.prevu=null;await attendre(900);if(j===file)connecter(q,$(`.p-tr [data-v="${q}"] .jq`,U))}}
/* les feuilles */
const toutH=c=>`<header><h2>${ech(TX(JEUX.par[c.id].every(estApp)?'apps':'mixte'))}</h2><span class="d2 tv-nb" role="status">${ech(TOUT.nb(c.id))}</span></header><label class="tv-q">${picto('loupe')}<span class="sr">${ech(TX('chercher'))}</span><input type="search" placeholder="${ech(TX('chercher'))}" autocomplete="off" spellcheck="false" value="${ech(TOUT.q)}"></label><div class="p-srcs">${TOUT.choixH(c.id)}</div><div class="tv-g" role="list" data-defile>${TOUT.grille(c.id)}</div>`;
const majTout=casc=>{const z=K.a('tout');if(!z)return;$('.tv-g',z.el).innerHTML=TOUT.grille(courant().id);$('.tv-nb',z.el).textContent=TOUT.nb(courant().id);if(casc)Mouv.cascade($$('.tu',z.el),{dx:0})};
const tout=(o={})=>{TOUT.q='';TOUT.s='tout';return feuille('tout',toutH(courant()),{cl:'tout',nom:TX('tout'),items:'header,.tv-q,.p-srcs,.tu',pose(el){const g=$('.tv-src',el);if(g)Mouv.repere(g,$('[aria-checked=true]',g))},...o})};
const compte=()=>feuille('compte',`<p class="sf-qui"><b>Camille</b><small>camille@exemple.org</small></p>`+[['switch','accounts'],['manage','reglages'],['signOut','retour']].map(([k,p])=>ligneM(k==='switch'?'autrecompte':k==='manage'?'reglagesapp':'fermer',p,t('link.home.accountMenu.'+k))).join(''),{role:'menu',nom:H('account'),foc:'button'});
let ec={id:'main',cote:1};const cs=()=>PARC.de('maison');
const choixEcran=()=>{ec.id=(cs().find(c=>!c.hors)||cs()[0]).id;feuille('ecran',ecranH(cs(),ec.id,ec.cote),{nom:TX('ecr.titre'),foc:'[aria-checked=true]'})};
function demande(quoi){const c=PARC.de('maison')[0],a=TX('dem.mac');s.dem={quoi,c};bruit('knock');const z=feuille('dem',`${demandeH(quoi,c.name,a)}<div class="sf-bts trois">${bt(TX('dem.une'),'demUne','pr gr')}${bt(TX('dem.toujours'),'demToujours','gr')}${bt(TX('dem.non'),'demNon','gr nu')}</div><p class="sf-pied">${ech(TX('dem.toujoursT',{n:c.name}))}<br><span class="sf-delai">${ech(TX('dem.delai',{s:60}))}</span></p>`,{cl:'dem',role:'alertdialog',nom:TX('dem.'+quoi,{n:c.name})});rebours(z,60,()=>{K.ferme('dem');K.dit(TX('dem.expire'),'horloge')})}
async function devient(c,cote){const j=++file,ok=()=>j===file;K.vide();s.titre=null;s.mode='connexion';E.dataset.teinte=c.teinte;B.mode('pret',c.teinte);const r=await relie(B,'img/pro2.webp',i=>{s.pas=i;if(!i){dessine();$('.etapes b',U).textContent=c.name}},ok);if(!r)return;s.mode='ecran';dessine();ecran=commeEcran(E,c.name,cote,async()=>{file++;ecran.retire();ecran=null;bruit('back');s.mode='accueil';dessine();await B.fermer();pose();K.dit(TX('ecr.fin',{n:c.name}))})}
function accepte(toujours){const{quoi,c}=s.dem;K.vide();if(toujours)setTimeout(()=>K.dit(TX('dem.acquis',{n:c.name})),1500);s.role='';s.i=0;pose();quoi==='suite'?connecter():devient(c,1)}
actions(E,{connecter(){connecter()},quitter,va,titre(k,b){const c=courant();if(eteint(c)){K.ferme('tout',{garde:true});reveiller(k)}else connecter(k,$('.jq',b))},tout(){tout()},compte,autrecompte(){K.ferme('compte');qPar.ouvre('compte','k1','tel')},reglagesapp(){K.ferme('compte');TVSET.ouvre('tel')},ecran:choixEcran,
 annuler(){file++;atterrit(E);s.mode='accueil';s.titre=null;pose();dessine();B.fermer()},reglages(){location.hash='phoneset'},rendre(){s.role='';s.neuf=true;pose();dessine()},profil(v){PARC.prof[courant().id]=+v;bruit('notch');dessine()},
 reveiller(){reveiller()},arretereveil(){file++;s.reveil=0;s.prevu=null;dessine()},
 async ajout(){const j=++file;s.fin=0;feuille('ajout',FEUILLES.ajout(),{nom:t('phone.pairing.title')});bruit('knock');await attendre(3200);if(j===file&&K.a('ajout')){s.fin=1;bruit('key');K.passe('ajout',POI+FEUILLES.ajout(),1,'.bt')}},
 scan(){feuille('scan',FEUILLES.scan(),{nom:H('scan')})},joindre(){s.err=false;feuille('joindre',FEUILLES.joindre(),{nom:H('join'),foc:'input'})},joindre2(){s.err=false;K.passe('scan',POI+FEUILLES.joindre(),1,'input')},fermer(){K.ferme()},sfFerme(){K.ferme()},
 ecOrdi(v){ec.id=v;bruit('notch');K.change('ecran',POI+ecranH(cs(),v,ec.cote))},ecCote(v){ec.cote=+v;bruit('notch');const z=K.a('ecran');$$('.sf-cote [role=radio]',z.el).forEach((b,i)=>{b.setAttribute('aria-checked',i===ec.cote);b.tabIndex=i===ec.cote?0:-1});$('.sf-pl',z.el).setAttribute('class','sf-pl '+(ec.cote?'dr':'ga'))},ecGo(){devient(PARC.tous().find(c=>c.id===ec.id),ec.cote)},
 demUne(){accepte()},demToujours(){accepte(true)},demNon(){K.ferme('dem');K.dit(TX('dem.refus'),'non')},
 source(v,b){if(v===TOUT.s)return;TOUT.s=v;bruit('notch');const g=b.parentNode;$$('button',g).forEach(x=>{x.setAttribute('aria-checked',x===b);x.tabIndex=x===b?0:-1});Mouv.repere(g,b);majTout(true)},efface(){TOUT.q='';TOUT.s='tout';K.change('tout',POI+toutH(courant()))},
 favori(k,b){const on=JEUX.bascule(courant().id,k);bruit('notch');b.setAttribute('aria-pressed',on);b.setAttribute('aria-label',TX(on?'retirer':'mettre',{t:nomT(k)}));if(!Mouv.calme)$('.pic',b).animate({scale:[.6,1.25,1]},{duration:260,easing:'ease-out'});dessine()}});
// un appui long met en favori
E.addEventListener('contextmenu',e=>{const b=e.target.closest('.ti');if(!b||courant().role)return;e.preventDefault();const k=b.dataset.v,on=JEUX.bascule(courant().id,k);bruit('notch');dessine();majTout();K.dit(TX(on?'mis':'enleve',{t:nomT(k)}),'etoile')});

/* le doigt : glisser entre ordinateurs ; tirer une feuille vers le bas la ferme ; tirer « Jeux et apps » vers le haut l'ouvre */
const zoom=()=>E.getBoundingClientRect().width/390,sansClic=()=>{const x=e=>{e.stopPropagation();e.preventDefault()};E.addEventListener('click',x,{capture:true,once:true});setTimeout(()=>E.removeEventListener('click',x,{capture:true}),60)};
let g=null,f=null;E.addEventListener('pointerdown',e=>{if(s.mode!=='accueil'||e.button)return;const z=K.haut(),q=e.target;
 if(z&&z.el.classList.contains('feuille')&&(q.closest('.sf-poignee,.sf-t,.sf-qui,h2,header')&&z.el.contains(q))){f={id:e.pointerId,y:e.clientY,t:e.timeStamp,v:0,d:0,z}}
 else if(!z&&q.closest('[data-tire]')&&!q.closest('[disabled]'))f={id:e.pointerId,y:e.clientY,t:e.timeStamp,v:0,d:0,monte:true};
 else if(!z&&q.closest('.p-zone'))g={id:e.pointerId,x:e.clientX,d:0}});
E.addEventListener('pointermove',e=>{if(f&&e.pointerId===f.id){const d=(e.clientY-f.y)/zoom(),dt=Math.max(1,e.timeStamp-f.t);f.v=f.v*.6+(d-f.d)/dt*.4;f.t=e.timeStamp;f.d=d;
  if(f.monte){if(!f.z&&d<-8)f.z=tout({muet:true});if(f.z){f.pris=true;f.z.el.style.translate=`0px ${Math.max(0,f.z.el.offsetHeight+d*1.6)}px`}}else if(Math.abs(d)>4){f.pris=true;f.z.el.style.translate=`0px ${d>0?d:d*.18}px`}return}
 if(!g||e.pointerId!==g.id)return;g.d=(e.clientX-g.x)/zoom();if(Math.abs(g.d)>6){B.stop();const l=L().length,bord=s.role||(g.d>0&&s.i===0)||(g.d<0&&s.i===l-1),d=g.d*(bord?.3:1);B.set({x:V.x+d,ry:borne(-d/14,-12,12)})}});
const lache=e=>{if(f&&e.pointerId===f.id){const q=f;f=null;if(!q.pris)return;sansClic();const el=q.z.el,y=parseFloat(el.style.translate.split(' ')[1])||0,H0=el.offsetHeight,part=q.monte?y>H0*.55&&q.v>-.3:y>110||q.v>.55;
  if(part||e.type==='pointercancel'&&q.monte){q.z.glisse=true;K.ferme(q.z.o.cle)}else{el.style.translate='';if(!Mouv.calme)el.animate({translate:[`0px ${y}px`,'0px 0px']},{duration:q.monte?300:240,easing:'cubic-bezier(.2,.9,.1,1)'})}return}
 if(!g||e.pointerId!==g.id)return;const d=g.d;g=null;B.v.ry=0;if(Math.abs(d)>6)sansClic();if(Math.abs(d)>64)va(s.i+(d<0?1:-1));else if(Math.abs(d)>6)B.vers({...V,ry:0},300,E_SORT)};addEventListener('pointerup',lache);addEventListener('pointercancel',lache);
E.addEventListener('input',e=>{if(e.target.id==='p-code'){s.code=e.target.value=e.target.value.replace(/[^\d]/g,'').slice(0,6).replace(/^(\d{3})(\d)/,'$1 $2');s.err=false}else if(e.target.closest('.tout')){TOUT.q=e.target.value;majTout()}});
E.addEventListener('submit',e=>{e.preventDefault();if(s.code.replace(/\D/g,'').length<6){s.err=true;bruit('snag');const z=K.haut();K.change(z.o.cle,POI+FEUILLES.joindre());$('#p-code',E).focus()}else connecter()});
sc.addEventListener('keydown',e=>{if(e.key==='Escape'&&s.mode==='connexion')$('[data-a=annuler]',U).click();if(s.mode==='accueil'&&!K.haut()&&!e.target.closest('[role=radiogroup]')){const b=e.target.closest('.ti'),d={ArrowRight:1,ArrowLeft:-1}[e.key];if(!d)return;if(b){const m=voisin($$('.p-tr .ti',U),b,d,0);if(m){e.preventDefault();m.focus({preventScroll:true});m.scrollIntoView({block:'nearest',inline:'nearest'})}}else va(s.i+d)}});
situation('phone',['vide','lecture','travail','ami','invite','eteint','muet','ecran','suite'],k=>{K.vide();K.tait();file++;PARC.hors.attic=1;Object.assign(s,{mode:'accueil',role:'',liste:'',reveil:0,prevu:null,titre:null,sourd:k==='muet',i:k==='travail'?2:k==='eteint'||k==='muet'?3:0,neuf:true});if(k==='vide'||k==='lecture')s.liste=k;if(k==='ami'||k==='invite')s.role=k;S.fin();ecran?.retire();ecran=null;B.stop();B.set({...V,feu:0,ouv:0});pose();dessine();if(k==='ecran'||k==='suite')setTimeout(()=>sc.classList.contains('on')&&demande(k),500)});
document.addEventListener('langue',()=>{K.vide();if(s.mode!=='ecran')dessine()});sc.addEventListener('montre',()=>{file++;K.vide();K.tait();Object.assign(s,{mode:'accueil',i:0,reveil:0,prevu:null,titre:null,role:'',liste:'',sourd:false});S.fin();ecran?.retire();ecran=null;B.stop();B.el.classList.remove('actif');B.set({...V,feu:0,ouv:0});pose();dessine()});sc.addEventListener('cache',()=>{file++;B.stop();S.fin();K.vide();ecran?.retire();ecran=null});
}
