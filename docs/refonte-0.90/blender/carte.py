"""Carte de réfraction du cristal : pour chaque pixel, où le regard sort derrière le bloc.
blender -b -P carte.py -- dossier taille"""
import sys,os,math,time
import numpy as np
dos,N_=sys.argv[-2],int(sys.argv[-1])
sys.argv=sys.argv[:sys.argv.index('--')+1]+['--graine','7','--fond','aucun','--taille',str(N_),str(N_),'--cadre','5.4']
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'bloc.py')).read())
from mathutils.bvhtree import BVHTree
bpy.context.view_layer.update()
# maillage taillé sans le petit chanfrein : une facette = une direction nette
bm=bmesh.new();bm.from_mesh(d.data);bm.transform(d.matrix_world);bmesh.ops.recalc_face_normals(bm,faces=bm.faces);T_=BVHTree.FromBMesh(bm)
cm=cam.matrix_world;org=cm.translation;h=math.tan(ca.angle/2);IOR=1.5;PL=3.0
def refr(i,n,e):
    c=-i.dot(n);k=1-e*e*(1-c*c)
    return None if k<0 else (i*e+n*(e*c-math.sqrt(k))).normalized()
dx=np.zeros((N_,N_),np.float32);dz=dx.copy();lg=dx.copy();al=dx.copy();nx=dx.copy();nz=dx.copy()
t0=time.time();R3=cm.to_3x3()
for j in range(N_):
    y=(1-2*(j+.5)/N_)*h
    for i in range(N_):
        x=(2*(i+.5)/N_-1)*h
        v=(R3@Vector((x,y,-1))).normalized()
        p,n,f,_d=T_.ray_cast(org,v)
        if p is None: continue
        if n.dot(v)>0:n=-n
        al[j,i]=1;nx[j,i],nz[j,i]=n.x,n.z
        r=refr(v,n,1/IOR);q=p;L_=0
        for b in range(6):
            q2,n2,f2,dd=T_.ray_cast(q+r*1e-4,r)
            if q2 is None: break
            L_+=dd
            if n2.dot(r)>0:n2=-n2
            s2=refr(r,n2,IOR);q=q2
            if s2: r=s2;break
            r=(r-n2*2*r.dot(n2)).normalized()
        if r.y<.12:r=Vector((r.x,.12,r.z)).normalized()
        a_=q+r*((PL-q.y)/r.y);b_=org+v*((PL-org.y)/v.y)
        dx[j,i],dz[j,i]=(a_.x-b_.x)/4.8,(a_.z-b_.z)/4.8;lg[j,i]=L_
print('CARTE',round(time.time()-t0,1),'s ; écart médian',np.median(np.hypot(dx,dz)[al>0]),'max',np.hypot(dx,dz).max(),'longueur',lg[al>0].mean())
os.makedirs(dos,exist_ok=True);np.savez_compressed(os.path.join(dos,'carte.npz'),dx=dx,dz=dz,lg=lg,al=al,nx=nx,nz=nz)
