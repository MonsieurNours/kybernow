"""affichage.py appareil mode mhz secs [stallEvery stallMs] : retard rendu -> écran, par tranche, d'après SurfaceFlinger."""
import subprocess,sys,time,os
adb=os.environ.get('ADB') or os.path.expanduser('~/Library/Android/sdk/platform-tools/adb'); serie,mode,mhz,secs=sys.argv[1:5]; ex=sys.argv[5:7]
def sh(c): return subprocess.run([adb,'-s',serie,'shell',c],capture_output=True,text=True).stdout
sh('am force-stop kn.banc'); time.sleep(1); sh('logcat -c'); sh('rm -f /sdcard/Android/data/kn.banc/files/images.txt')
c=f'am start -W -n kn.banc/.Affichage --es mode {mode} --ei mhz {mhz} --ei secs {secs}'
if ex: c+=f' --ei stallEvery {ex[0]} --ei stallMs {ex[1]}'
sh(c); lay=None; pres={}; end=time.time()+int(secs)+15
while time.time()<end:
    if not pres:
        L=[l for l in sh('dumpsys SurfaceFlinger --list').splitlines() if 'SurfaceView' in l and 'kn.banc' in l]
        L=[l.strip() for l in L if 'Background' not in l and 'Bounds' not in l and 'container' not in l.lower()]
        b=[l for l in L if 'BLAST' in l]; lay=(b or L or [None])[-1]
        if lay and lay.startswith('RequestedLayerState{'): lay=lay[len('RequestedLayerState{'):].split(' parentId')[0].rstrip('}')
    if lay:
        for l in sh(f"dumpsys SurfaceFlinger --latency '{lay}'").splitlines()[1:]:
            q=l.split()
            if len(q)==3 and 0<int(q[1])<1<<62: pres[int(q[0])]=int(q[1])
    if 'FIN' in sh('logcat -d -s BANC:*'): break
    time.sleep(.4)
rows=[list(map(int,l.split())) for l in sh('cat /sdcard/Android/data/kn.banc/files/images.txt').splitlines()]
hz=int(mhz)/1000; seg=max(1,int(secs)//8); out={}
for k,pts,sent,dec,ts in rows:
    key=ts if mode=='date' else pts
    b=int(k/hz)//seg*seg; out.setdefault(b,[[],[],0])
    if key in pres: out[b][0].append((pres[key]-dec)/1e6); out[b][1].append((pres[key]-sent)/1e6)
    else: out[b][2]+=1
print(f'== {len(pres)} présentations, {len(rows)} images'); print(f'== {serie} mode={mode} flux={hz} Hz {ex} couche={lay}');
for b,(a,e,m) in sorted(out.items()):
    if a: a.sort(); e.sort(); print(f'{b:3d}s rendu->écran med {a[len(a)//2]:6.1f} p95 {a[int(len(a)*.95)]:6.1f} | envoi->écran med {e[len(e)//2]:6.1f} | {len(a)} montrées, {m} pas vues')
print(sh('logcat -d -s BANC:*').splitlines()[-1].split('BANC')[-1])
