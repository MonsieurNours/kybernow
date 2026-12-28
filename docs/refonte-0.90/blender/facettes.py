"""Facettes avant du cristal, projetées sur la grille 48 du symbole : blender -b -P facettes.py -- sortie.json"""
import sys,json,os
arg=sys.argv[-1];sys.argv=sys.argv[:sys.argv.index('--')+1]+['--graine','7','--gauche','cristal']
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'bloc.py')).read())
R_={}
for ob,cle in((d,'droite'),(g,'gauche')):
    m=ob.data;F=[]
    for p in m.polygons:
        if p.normal.y<-.3:
            F.append(dict(n=[round(x,3) for x in p.normal],a=round(p.area,3),pts=[[round(m.vertices[i].co.x/K+24,2),round(24-m.vertices[i].co.z/K,2)] for i in p.vertices]))
    R_[cle]=sorted(F,key=lambda f:-f['a'])
json.dump(R_,open(arg,'w'))
print('FACETTES',{k:len(v) for k,v in R_.items()})
