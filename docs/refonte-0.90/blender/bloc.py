"""Bloc KyberNow : moitié plâtre, moitié cristal, laser dans la coupe.
blender -b -P bloc.py -- --sortie x.png [--ouvert 0..1] [--allume 0..1] [--teinte spectre|glacier]
  [--fond encre|jour|aucun] [--gauche platre|cristal] [--droite platre|cristal] [--taille L H] [--ech N] [--glb f] [--blend f]"""
import bpy, bmesh, math, random, sys, argparse
from mathutils import Vector
a=argparse.ArgumentParser()
a.add_argument('--sortie');a.add_argument('--ouvert',type=float,default=0);a.add_argument('--allume',type=float,default=1)
a.add_argument('--teinte',default='spectre');a.add_argument('--fond',default='encre')
a.add_argument('--gauche',default='platre');a.add_argument('--droite',default='cristal')
a.add_argument('--taille',type=int,nargs=2,default=[1280,720]);a.add_argument('--ech',type=int,default=128)
a.add_argument('--angle',type=float,default=0);a.add_argument('--cadre',type=float,default=6.3)
a.add_argument('--anim',type=int,default=0);a.add_argument('--graine',type=int,default=3);a.add_argument('--plans',type=int,default=16);a.add_argument('--env',type=float,default=1.5);a.add_argument('--seul');a.add_argument('--tour',type=int,default=0);a.add_argument('--amp',type=float,default=26);a.add_argument('--passe',default='tout');a.add_argument('--fin',type=int,default=0);a.add_argument('--glb');a.add_argument('--blend')
o=a.parse_args(sys.argv[sys.argv.index('--')+1:])
def lin(h):
    h=h.lstrip('#');c=[int(h[i:i+2],16)/255 for i in(0,2,4)]
    return [x/12.92 if x<=.04045 else((x+.055)/1.055)**2.4 for x in c]+[1]
T={'spectre':dict(coeur='#9A8CFF',laser='#7A3BFF',abs='#A883FF'),'glacier':dict(coeur='#5CC8E8',laser='#0E86BC',abs='#5CC4EA')}[o.teinte]
jour=o.fond=='jour'
bpy.ops.wm.read_factory_settings(use_empty=True)
sc=bpy.context.scene; K=.1; P=1.0   # 48 unités -> 4,8 ; profondeur 1
# --- contours du symbole (grille 48, y vers le bas)
def arc(cx,cy,r,a0,a1,n):
    return[(cx+r*math.cos(math.radians(a0+(a1-a0)*i/n)),cy+r*math.sin(math.radians(a0+(a1-a0)*i/n)))for i in range(n+1)]
HG=arc(7,7,7,180,270,14)+arc(42.275,1.2,1.2,-90,45,8)+arc(1.2,42.275,1.2,45,180,8)
BD=[(48-x,48-y)for x,y in HG]
def v3(p): return Vector(((p[0]-24)*K,0,(24-p[1])*K))
def solide(nom,cont,prof):
    bm=bmesh.new(); f=[bm.verts.new(v3(p)+Vector((0,-prof/2,0)))for p in cont]; b=[bm.verts.new(v3(p)+Vector((0,prof/2,0)))for p in cont]
    bm.faces.new(f);bm.faces.new(b[::-1]);n=len(cont)
    for i in range(n): bm.faces.new((f[i],b[i],b[(i+1)%n],f[(i+1)%n]))
    bmesh.ops.recalc_face_normals(bm,faces=bm.faces); return bm
def poser(nom,bm,mat,lisse=False):
    m=bpy.data.meshes.new(nom);bm.to_mesh(m);bm.free();ob=bpy.data.objects.new(nom,m);sc.collection.objects.link(ob);m.materials.append(mat)
    if lisse:
        for p in m.polygons:p.use_smooth=True
    return ob
def tailler(bm,pt,n):
    r=bmesh.ops.bisect_plane(bm,geom=bm.verts[:]+bm.edges[:]+bm.faces[:],plane_co=pt,plane_no=n,clear_outer=True)
    e=[x for x in r['geom_cut'] if isinstance(x,bmesh.types.BMEdge)]
    if e: bmesh.ops.contextual_create(bm,geom=e)
    bmesh.ops.recalc_face_normals(bm,faces=bm.faces)
def noeuds(nom):
    m=bpy.data.materials.new(nom);m.use_nodes=True;t=m.node_tree;return m,t,t.nodes,t.links
# --- matières
def mat_platre():
    m,t,N,L=noeuds('Platre');b=N['Principled BSDF'];b.inputs['Roughness'].default_value=1;b.inputs['Specular IOR Level'].default_value=.06
    c=N.new('ShaderNodeTexCoord')
    def bruit(e,d,r=.6):
        n=N.new('ShaderNodeTexNoise');n.inputs['Scale'].default_value=e;n.inputs['Detail'].default_value=d;n.inputs['Roughness'].default_value=r;L.new(c.outputs['Object'],n.inputs['Vector']);return n.outputs[0]
    def rampe(x,a_,b_,ca='#000000',cb='#FFFFFF'):
        r=N.new('ShaderNodeValToRGB');e=r.color_ramp.elements;e[0].position,e[0].color=a_,lin(ca);e[1].position,e[1].color=b_,lin(cb);L.new(x,r.inputs[0]);return r.outputs[0]
    L.new(rampe(bruit(1.1,8,.7),.3,.7,'#DDE4E7','#F4F7F8'),b.inputs['Base Color'])
    grain,bulles=bruit(26,12,.72),rampe(bruit(17,2),.27,.34)
    prev=None
    for h,f,di in((bruit(2.2,5),.25,.10),(grain,.16,.03),(bulles,.30,.02)):
        u=N.new('ShaderNodeBump');u.inputs['Strength'].default_value=f;u.inputs['Distance'].default_value=di;L.new(h,u.inputs['Height'])
        if prev:L.new(prev,u.inputs['Normal'])
        prev=u.outputs[0]
    L.new(prev,b.inputs['Normal']);return m
def mat_cristal():
    m,t,N,L=noeuds('Cristal');b=N['Principled BSDF'];b.inputs['Roughness'].default_value=.0
    b.inputs['Transmission Weight'].default_value=1;b.inputs['IOR'].default_value=1.52;b.inputs['Base Color'].default_value=(1,1,1,1)
    a_=N.new('ShaderNodeVolumeAbsorption');a_.inputs['Color'].default_value=lin(T['abs']);a_.inputs['Density'].default_value=.38 if not jour else .5
    e=N.new('ShaderNodeEmission');e.inputs['Color'].default_value=lin(T['laser']);e.inputs['Strength'].default_value=.10*o.allume
    s=N.new('ShaderNodeAddShader');L.new(a_.outputs[0],s.inputs[0]);L.new(e.outputs[0],s.inputs[1]);L.new(s.outputs[0],N['Material Output'].inputs['Volume']);return m
def mat_lum(c,f):
    m,t,N,L=noeuds('Lum');N.remove(N['Principled BSDF']);e=N.new('ShaderNodeEmission');e.inputs[0].default_value=c;e.inputs[1].default_value=f;L.new(e.outputs[0],N['Material Output'].inputs[0]);return m
mp,mc=mat_platre(),mat_cristal()
def moitie(cote,genre):
    cont=HG if cote=='g' else BD; s=-1 if cote=='g' else 1
    bm=solide('m',cont,P)
    if genre=='platre':
        ob=poser('Platre',bm,mp);bv=ob.modifiers.new('b','BEVEL');bv.width=.055;bv.segments=5;bv.limit_method='ANGLE';bv.angle_limit=math.radians(40)
        for p in ob.data.polygons:p.use_smooth=True
        ob.modifiers.new('n','WEIGHTED_NORMAL');return ob
    R=random.Random(o.graine+(0 if cote=='d' else 50)); pts=[v3(p) for p in cont]
    # chaque plan part du bord et monte vers le centre : la silhouette du symbole reste intacte
    ce=Vector((.62,0,-.62)) if cote=='d' else Vector((-.62,0,.62))
    for face,nb,hc,bas in((-1,o.plans,(.27,.50),(.03,.24)),(1,o.plans+10+o.fin,(.34,.50),(.0,.30))):
        for i in range(nb):
            an=2*math.pi*(i*.381966+R.uniform(-.05,.05));u=Vector((math.cos(an),0,math.sin(an)));m=max(p.dot(u) for p in pts)
            b=R.uniform(*bas);q=max(.02,(R.uniform(*hc)-b)/(m-ce.dot(u)))
            n=Vector((u.x*q,face,u.z*q)).normalized();tailler(bm,u*m+Vector((0,face*b,0)),n)
    bmesh.ops.remove_doubles(bm,verts=bm.verts,dist=.004);bmesh.ops.recalc_face_normals(bm,faces=bm.faces)
    ob=poser('Cristal',bm,mc);bv=ob.modifiers.new('b','BEVEL');bv.width=.012;bv.segments=2;bv.limit_method='ANGLE';bv.angle_limit=math.radians(4);return ob
g,d=moitie('g',o.gauche),moitie('d',o.droite)
# --- laser
bpy.ops.mesh.primitive_cylinder_add(radius=.007,depth=1,vertices=24);la=bpy.context.object;la.name='Laser'
la.rotation_euler=(0,math.radians(45),0);la.location=(0,-P/2+.03,0)
co=lin(T['coeur']);col=[.55*1+.45*x for x in co[:3]]+[1]
la.data.materials.append(mat_lum(lin(T['laser']),0));LS=la.data.materials[0].node_tree.nodes['Emission'].inputs[1]
nappe=bpy.data.lights.new('Nappe','AREA');nappe.shape='RECTANGLE';nappe.size=6.1;nappe.size_y=.9;nappe.color=lin(T['laser'])[:3]
bpy.ops.mesh.primitive_plane_add(size=1);na=bpy.context.object;na.name='Nappe';na.scale=(6.05,.9,1);na.rotation_euler=(0,math.radians(-45),0)
na.data.materials.append(mat_lum(lin(T['laser']),0));NS=na.data.materials[0].node_tree.nodes['Emission'].inputs[1];na.visible_camera=False
la.scale=(1,1,6.2)
def poses(ouv,al,f=None):
    e=-.182+ouv*.62;u=Vector((-1,0,1)).normalized()
    g.location=u*e;d.location=-u*e;LS.default_value=al*60;NS.default_value=al*2.2;na.hide_render=al<=0;la.hide_render=al<=0
    if f is not None:
        for x in(g,d):x.keyframe_insert('location',frame=f)
        LS.keyframe_insert('default_value',frame=f);NS.keyframe_insert('default_value',frame=f)
poses(o.ouvert,o.allume)
# --- décor
w=bpy.data.worlds.new('M');sc.world=w;w.use_nodes=True;bg=w.node_tree.nodes['Background']
bg.inputs[0].default_value=lin('#F2F5F6') if jour else lin('#05070A');bg.inputs[1].default_value=1.0 if jour else .6
# environnement vu seulement à travers le cristal : bandes et plages violettes, quelques éclats blancs
def monde():
    t=w.node_tree;N,L=t.nodes,t.links
    co=N.new('ShaderNodeTexCoord');mp_=N.new('ShaderNodeMapping');mp_.inputs['Scale'].default_value=(1.5,1.5,2.6);mp_.inputs['Location'].default_value=(o.graine*.37,.2,.6)
    vo=N.new('ShaderNodeTexNoise');vo.inputs['Scale'].default_value=1.7;vo.inputs['Detail'].default_value=2.2;vo.inputs['Distortion'].default_value=.6
    cr=N.new('ShaderNodeValToRGB');e=cr.color_ramp.elements
    P_=[(.30,'#0A0620'),(.42,'#2B1880' if o.teinte=='spectre' else '#063246'),(.52,T['laser']),(.60,T['coeur']),(.67,'#E6E2FF' if o.teinte=='spectre' else '#E2F6FF')]
    e[0].position,e[0].color=P_[0][0],lin(P_[0][1]);e[1].position,e[1].color=P_[-1][0],lin(P_[-1][1])
    for p,c_ in P_[1:-1]:x=e.new(p);x.color=lin(c_)
    b2=N.new('ShaderNodeBackground');b2.inputs[1].default_value=o.env*(.06+.94*o.allume);lp=N.new('ShaderNodeLightPath');mi=N.new('ShaderNodeMixShader')
    L.new(co.outputs['Generated'],mp_.inputs[0]);L.new(mp_.outputs[0],vo.inputs['Vector']);L.new(vo.outputs[0],cr.inputs[0]);L.new(cr.outputs[0],b2.inputs[0])
    L.new(lp.outputs['Is Transmission Ray'],mi.inputs[0]);L.new(bg.outputs[0],mi.inputs[1]);L.new(b2.outputs[0],mi.inputs[2]);L.new(mi.outputs[0],N['World Output'].inputs[0])
monde()
if o.fond!='aucun':
    bpy.ops.mesh.primitive_plane_add(size=80,location=(0,0,-2.4+.13-(o.ouvert*.44)));so=bpy.context.object;so.visible_transmission=False
    m,t,N,L=noeuds('Sol');b=N['Principled BSDF'];b.inputs['Base Color'].default_value=lin('#F2F5F6') if jour else lin('#07090F');b.inputs['Roughness'].default_value=.6 if jour else .32;so.data.materials.append(m)
RC=bpy.data.collections.new('Bloc');RC.objects.link(g);RC.objects.link(d)
def aire(nom,loc,vers,tx,ty,f,c=(1,1,1)):
    l=bpy.data.lights.new(nom,'AREA');l.shape='RECTANGLE';l.size=tx;l.size_y=ty;l.energy=f;l.color=c;ob=bpy.data.objects.new(nom,l);sc.collection.objects.link(ob);ob.location=loc
    ob.rotation_euler=(Vector(vers)-Vector(loc)).to_track_quat('-Z','Y').to_euler();ob.visible_camera=False;ob.light_linking.receiver_collection=RC;return ob
k=(.38+.62*o.allume)*(2.2 if jour else 1)
aire('Cle',(-6,-8,7),(-.6,0,.4),5,5,1250*k,(.95,.97,1))
kc=(.05+.95*o.allume)*(2.2 if jour else 1)
V=lin(T['coeur'])[:3]
aire('Contre',(6,3.5,3),(1,0,-.5),1.2,7,150*kc,(.80,.80,1))
aire('Bande',(4.2,-5.5,1.5),(1.2,0,-1),.5,6,60*k)
aire('Haut',(1.5,2,6),(1,0,-1),5,1.2,170*kc,V)
aire('Dessous',(1,4,-4.5),(1,0,-1),7,2,130*kc,V)
aire('Fond',(4,6,2.5),(1,0,-1),5,5,150*kc,V)
aire('FondB',(-5,6,-1),(1,0,-1),3,6,90*kc,lin(T['laser'])[:3])
ca=bpy.data.cameras.new('C');cam=bpy.data.objects.new('C',ca);sc.collection.objects.link(cam);sc.camera=cam
an=math.radians(o.angle);D=17;cam.location=(D*math.sin(an),-D*math.cos(an),.55);cam.rotation_euler=(Vector((0,0,-.06))-cam.location).to_track_quat('-Z','Y').to_euler()
ca.sensor_fit='VERTICAL' if o.taille[0]>=o.taille[1] else 'HORIZONTAL';ca.angle=2*math.atan(o.cadre/2/D)
# --- rendu
sc.render.engine='CYCLES';c=sc.cycles;c.samples=o.ech;c.use_denoising=True;c.transmission_bounces=24;c.max_bounces=32;c.glossy_bounces=8;c.transparent_max_bounces=16;c.sample_clamp_indirect=12
pr=bpy.context.preferences.addons['cycles'].preferences;pr.compute_device_type='METAL';pr.get_devices()
for x in pr.devices:x.use=x.type=='METAL'
c.device='GPU';sc.render.resolution_x,sc.render.resolution_y=o.taille;sc.view_settings.view_transform='Khronos PBR Neutral'
sc.render.film_transparent=o.fond=='aucun';sc.render.image_settings.file_format='PNG';sc.render.image_settings.color_mode='RGBA' if o.fond=='aucun' else 'RGB'
ng=bpy.data.node_groups.new('Halo','CompositorNodeTree');sc.compositing_node_group=ng
ng.interface.new_socket('Image',in_out='OUTPUT',socket_type='NodeSocketColor')
rl=ng.nodes.new('CompositorNodeRLayers');gl=ng.nodes.new('CompositorNodeGlare');gs=ng.nodes.new('NodeGroupOutput')
for k_,v_ in(('Type','Bloom'),('Quality','High'),('Threshold',4.0),('Strength',.30),('Size',.55),('Saturation',1.0)):
    try:gl.inputs[k_].default_value=v_
    except Exception as x:print('GLARE',k_,x)
ng.links.new(rl.outputs['Image'],gl.inputs['Image']);ng.links.new(gl.outputs['Image'],gs.inputs[0])
if o.blend:bpy.ops.wm.save_as_mainfile(filepath=o.blend)
if o.glb:bpy.ops.export_scene.gltf(filepath=o.glb,export_apply=True,export_cameras=False,export_lights=False)
if o.passe!='tout':
    for l_ in list(bpy.data.objects):
        if l_.type=='LIGHT' and o.passe=='laser': l_.hide_render=True
    if o.passe=='cle': la.hide_render=na.hide_render=True
    for n_ in w.node_tree.nodes:
        if n_.type=='BACKGROUND': n_.inputs[1].default_value=0
    for n_ in mc.node_tree.nodes:
        if n_.type=='EMISSION' and o.passe=='cle': n_.inputs['Strength'].default_value=0
if o.seul:
    la.visible_camera=False;(d if o.seul=='g' else g).visible_camera=False
    if o.seul=='d':g.visible_transmission=False
if o.tour:
    import os
    os.makedirs(o.sortie,exist_ok=True)
    for i in range(o.tour):
        an=math.radians(-o.amp+2*o.amp*i/(o.tour-1));cam.location=(D*math.sin(an),-D*math.cos(an),.55);cam.rotation_euler=(Vector((0,0,-.06))-cam.location).to_track_quat('-Z','Y').to_euler()
        sc.render.filepath=os.path.join(o.sortie,'%02d.png'%i);bpy.ops.render.render(write_still=True)
elif o.sortie:sc.render.filepath=o.sortie;bpy.ops.render.render(write_still=True)
