"""Yamaha C5 exterior and playing rig. All construction coordinates are millimetres."""
import bpy, math, mathutils, bmesh, sys, os, struct, json, random
from math import sin,cos,pi,radians as rad
from mathutils import Vector, Matrix
from pathlib import Path
random.seed(77)
root=Path(__file__).resolve().parents[1]
out=root/'target/c5'
args=sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else []
draft='draft' in args
bpy.ops.wm.read_factory_settings(use_empty=True)
sc=bpy.context.scene
sc.unit_settings.system='METRIC'
sc.render.engine='CYCLES'
sc.render.resolution_x=3360
sc.render.resolution_y=2100
sc.render.resolution_percentage=100
sc.render.fps=60
sc.cycles.samples=64
sc.cycles.max_bounces=7
sc.cycles.use_denoising=True
sc.render.image_settings.file_format='PNG'
sc.render.image_settings.color_mode='RGB'
sc.view_settings.view_transform='AgX'
sc.view_settings.look='AgX - Medium High Contrast'
sc.view_settings.exposure=-.32
sc.world=bpy.data.worlds.new('Light sealed studio')
sc.world.use_nodes=True
sc.world.node_tree.nodes['Background'].inputs[0].default_value=(0,0,0,1)
sc.render.film_transparent=False
def group(label):
 global collection
 collection=bpy.data.collections.new(label);sc.collection.children.link(collection)
def m(p):return Vector(p)*.001
def obj(name,data):
 ob=bpy.data.objects.new(name,data);collection.objects.link(ob);return ob
def mat(name,color,rough=.35,metal=0,grain=0,depth=0):
 a=bpy.data.materials.new(name);a.use_nodes=True
 nt=a.node_tree;bs=nt.nodes.get('Principled BSDF')
 if isinstance(color,(float,int)):color=(color,)*3
 a.diffuse_color=(*color,1)
 bs.inputs['Base Color'].default_value=(*color,1);bs.inputs['Roughness'].default_value=rough;bs.inputs['Metallic'].default_value=metal
 if grain and not draft:
  n=nt.nodes.new('ShaderNodeTexNoise');n.inputs['Scale'].default_value=grain;n.inputs['Detail'].default_value=3.0;n.inputs['Roughness'].default_value=.68
  geo=nt.nodes.new('ShaderNodeTexCoord')
  nt.links.new(geo.outputs['Object'],n.inputs['Vector'])
  b=nt.nodes.new('ShaderNodeBump');b.inputs['Distance'].default_value=depth*.001;b.inputs['Strength'].default_value=.48
  nt.links.new(n.outputs['Fac'],b.inputs['Height']);nt.links.new(b.outputs[0],bs.inputs['Normal'])
  ramp=nt.nodes.new('ShaderNodeMapRange');ramp.inputs[3].default_value=max(rough-.13,.04);ramp.inputs[4].default_value=rough+.13
  nt.links.new(n.outputs['Fac'],ramp.inputs[0]);nt.links.new(ramp.outputs[0],bs.inputs['Roughness'])
 return a
def finish(o,material,r=0):
 o.data.materials.append(material)
 if r:
  for p in o.data.polygons:p.use_smooth=True
  mod=o.modifiers.new('Rolled edge','BEVEL');mod.width=r*.001;mod.segments=4 if r>1 else 3;mod.harden_normals=True;mod.limit_method='ANGLE';mod.angle_limit=.46
  # Merge coincident endpoints where the rolled edge meets itself on
  # narrow surfaces. Preserve the silhouette and continuous normals.
  if o.name.startswith(('Felt seat','Pedal slot','Perimeter casting','Shaped music desk')):
   weld=o.modifiers.new('Join bevel seams','WELD');weld.merge_threshold=.000002
  n=o.modifiers.new('Face weighted highlights','WEIGHTED_NORMAL');n.keep_sharp=True
 return o
def geo(name,vertices,faces,material,r=0):
 mesh=bpy.data.meshes.new(name)
 mesh.from_pydata([m(p) for p in vertices],[],faces);mesh.update()
 bm=bmesh.new();bm.from_mesh(mesh);bmesh.ops.recalc_face_normals(bm,faces=list(bm.faces));bm.to_mesh(mesh);bm.free()
 return finish(obj(name,mesh),material,r)
def prism(name,points,start,end,material,r=0,axis=2):
 def point(x,y,z):return [(z,x,y),(x,z,y),(x,y,z)][axis]
 n=len(points)
 faces=[list(reversed(range(n))),list(range(n,2*n))]+[(i,(i+1)%n,n+(i+1)%n,n+i) for i in range(n)]
 return geo(name,[point(x,y,z) for z in (start,end) for x,y in points],faces,material,r)
def box(name,p,size,material,r=0):
 x,y,z=[a/2 for a in size]
 o=prism(name,[(-x,-y),(x,-y),(x,y),(-x,y)],-z,z,material,r);o.location=m(p);return o
def rod(name,p,q,r,material,bevel=.3,n=32,r2=None):
 vec=Vector(q)-Vector(p);a=vec.length/2
 v=[(s*cos(i*2*pi/n),s*sin(i*2*pi/n),z) for z,s in [(-a,r),(a,r if r2 is None else r2)] for i in range(n)]
 f=[list(reversed(range(n))),list(range(n,2*n))]+[(i,(i+1)%n,n+(i+1)%n,i+n) for i in range(n)]
 o=geo(name,v,f,material,bevel)
 o.location=(m(p)+m(q))*.5;o.rotation_euler=vec.to_track_quat('Z','Y').to_euler()
 for face in o.data.polygons:face.use_smooth=len(face.vertices)==4
 return o
def pole(name,x,y,z,length,r,material,b=.2):return rod(name,(x,y,z),(x,y,z+length),r,material,b)
def front(name,x,y,z,length,r,material,b=.2,n=48):return rod(name,(x,y,z),(x,y-length,z),r,material,b,n)
def camera(name,eye,aim,lens):
 data=bpy.data.cameras.new(name);o=obj(name,data)
 o.location=m(eye);o.rotation_euler=(m(aim)-m(eye)).to_track_quat('-Z','Y').to_euler()
 data.lens=lens;data.clip_start=.01;data.clip_end=100;return o
def area(name,p,aim,w,h,power,c):
 data=bpy.data.lights.new(name,'AREA');o=obj(name,data)
 if name in ['Pedal glint','Case rim','Keyboard silk']:o.visible_glossy=False
 o.location=m(p);o.rotation_euler=(m(aim)-m(p)).to_track_quat('-Z','Y').to_euler()
 data.shape='RECTANGLE';data.size=w*.001;data.size_y=h*.001;data.energy=power;data.color=c
def pivot(o,point):
 t=m(point);o.data.transform(Matrix.Translation(-t));o.location=t
# Straight-on C5 reference and measurements in art/c5_work.md. Cap height
# normalized to 100. Contours are in the fallboard plane, including the
# triangular counter in each A and the short centre stroke of the M.
profiles={
 'Y':[(-29,50),(-10,50),(0,12),(10,50),(29,50),(8.5,-13),(8.5,-50),(-8.5,-50),(-8.5,-13)],
 'A':[(-32.5,-50),(-7,50),(7,50),(32.5,-50),(14,-50),(10,-31),(-10,-31),(-14,-50),
      (-6.6,-15),(0,16),(6.6,-15)],
 'M':[(-36,50),(-12.8,50),(0,-11),(12.8,50),(36,50),(36,-50),(20,-50),(20,15),
      (6,-40),(-6,-40),(-20,15),(-20,-50),(-36,-50)],
 'H':[(-25.5,50),(-8.5,50),(-8.5,9),(8.5,9),(8.5,50),(25.5,50),
      (25.5,-50),(8.5,-50),(8.5,-9),(-8.5,-9),(-8.5,-50),(-25.5,-50)]
}
letter_centres=(-301,-181,-51,73,179,300)
def fallboard_inlay(copy,centres,height,face,z,ma):
 unit=height/100
 for c,x in zip(copy,centres):
  xy=[((x+u)*unit,z+v*unit) for u,v in profiles[c]]
  name='Fallboard inlay '+c
  # Catch a narrow bevel highlight just above the piano lacquer.
  if c=='A':
   caps=[[0,1,9,8,6,7],[1,2,9],[2,3,4,5,10,9],[5,6,8,10]]
   # Parallel offsets keep the hole sharp. An automatic bevel on the
   # three coplanar seams can collapse where the counter meets the bar.
   bevel=.095
   front_xy=xy.copy()
   rings=[list(range(8)),[8,9,10]]
   for ring_indices,sign in zip(rings,[1,-1]):
    for j,i in enumerate(ring_indices):
     point=Vector(xy[i])
     u=(point-Vector(xy[ring_indices[j-1]])).normalized()
     v=(Vector(xy[ring_indices[(j+1)%len(ring_indices)]])-point).normalized()
     offset=Vector((u.y+v.y,-u.x-v.x))*(bevel*sign/(1+u.dot(v)))
     front_xy[i]=tuple(point+offset)
   vertices=[(a,y,b) for points,y in [(front_xy,face-.28),(xy,face-.28+bevel),(xy,face+.24)] for a,b in points]
   faces=caps+[[i+22 for i in reversed(f)] for f in caps]
   for ring_indices in rings:
    for i,j in zip(ring_indices,ring_indices[1:]+ring_indices[:1]):
     for k in [0,11]:
      faces.append([i+k,j+k,j+k+11,i+k+11])
   piece=geo(name,vertices,faces,ma)
  else:
   piece=prism(name,xy,face-.28,face+.24,ma,.095,1)
  piece['copy']=c
def card(name,p,aim,w,h,strength):
 a=mat(name,.2);nt=a.node_tree
 e=nt.nodes.new('ShaderNodeEmission');e.inputs[0].default_value=(.88,.93,1,1);e.inputs[1].default_value=strength
 nt.links.new(e.outputs[0],nt.nodes['Material Output'].inputs[0])
 o=box(name,p,(w,h,1),a);o.rotation_euler=(m(aim)-m(p)).to_track_quat('Z','Y').to_euler()
 o.visible_camera=o.visible_shadow=o.visible_diffuse=o.visible_transmission=False
 o.display_type='WIRE'
out.mkdir(parents=True,exist_ok=True)
jet=mat('Ebony • gloss polyester',(.0081,.0085,.0097),.105)
edge=mat('Ebonised key slip',(.006,.005,.004),.22)
ebony=mat('Natural wood sharps',(.006,.005,.0048),.25)
rubber=mat('Bushings',.003,.63)
gold=mat('Polished brass',(.86,.51,.145),.165,1)
cast=mat('Gilt plate',(.67,.417,.145),.355,.68,950,.03)
copper=mat('Wound copper',(.72,.24,.083),.24,.84)
steel=mat('Drawn steel',(.78,.8,.83),.187,1)
oxide=mat('Blued steel',(.088,.102,.119),.235,.87)
felt=mat('Scarlet wool',(.405,.008,.009),.99,0,1800,.10)
wool=mat('Damper felt',(.70,.57,.44),.9)
oak=mat('Layered maple',(.21,.082,.03),.26,0,460,.012)
spruce=mat('Soundboard',(.61,.384,.17),.37,0,730,.009)
ivories=[mat('Ivorite %d'%i,(.88-.005*i,.839-.006*i,.753-.009*i),.245)for i in range(4)]
def taper(name,p,steps,ma,r=2):
 x,y=p
 vv=[(x+i*u/2,y+j*v/2,z) for z,u,v in steps for i,j in [(-1,-1),(1,-1),(1,1),(-1,1)]]
 f=[[3,2,1,0]]+[[4*k+i,4*k+(i+1)%4,4*k+(i+1)%4+4,4*k+i+4]for k in range(len(steps)-1) for i in range(4)]+[list(range(len(vv)-4,len(vv)))]
 return geo(name,vv,f,ma,r)
def path(points,n=10):
 pts=[Vector(p) for p in [points[0]]+points+[points[-1]]]
 result=[]
 for i in range(1,len(pts)-2):
  a,b,c,d=pts[i-1:i+3]
  for j in range(n):
   t=j/n
   result.append(tuple(0.5*(2*b+(-a+c)*t+(2*a-5*b+4*c-d)*t*t+(-a+3*b-3*c+d)*t*t*t)))
 return result+[points[-1]]
def smooth(o):
 for f in o.data.polygons:
  if abs(f.normal.z)<.01:f.use_smooth=True
 return o
def ring(name,x,y,z,r1,r2,h,ma,N=48):
 v=[(x+r*cos(i*2*pi/N),y+r*sin(i*2*pi/N),z+d) for r,d in [(r1,0),(r2,0),(r2,h),(r1,h)] for i in range(N)]
 f=[[j*N+i,j*N+(i+1)%N,((j+1)%4)*N+(i+1)%N,((j+1)%4)*N+i] for i in range(N) for j in range(4)]
 return geo(name,v,f,ma,.45)
group('01  •  Bent rim and belly')
# Front of the keybed at -285, spine at -741, maximum swept length 2000.
line=[(740,-65),(740,237),(734,398),(701,520),(617,610),(491,671),(405,728),(352,816),(319,968),(284,1151),(216,1356),(90,1535),(-80,1653),(-265,1704),(-464,1693),(-606,1635),(-694,1542),(-733,1429),(-740,1300),(-740,940),(-740,376),(-740,64),(-740,-65)]
rim=path(line,12)
rim=[(max(-740,min(740,x)),min(y,1707)) for x,y in rim]
def shell(inset,begin=None):
 q=[]
 for i,(x,y) in enumerate(rim):
  a,b=Vector(rim[min(len(rim)-1,i+1)])-Vector(rim[max(0,i-1)])
  L=math.hypot(a,b)
  q.append((x-inset*b/L,y+inset*a/L))
 if begin!=None:
  q=[p for p in q if p[1]>begin]
  q=[(740-inset,begin)]+q+[(-740+inset,begin)]
 return q
def wall(name,w,d,z,h,ma,r):
 limit=119 if w>=54 else 0 if w>20 else -65
 return smooth(prism(name,shell(w,limit)+shell(w+d,limit)[::-1],z,z+h,ma,r))
wall('Continuous curved rim',0,41,671,313,jet,3)
wall('Maple lining',39,11,722,257,oak,1.4)
wall('Polished rim lip',0,50,979,9,jet,1.9)
wall('Flitch',47,3,970,5,gold,.4)
wall('Lower case moulding',2,40,662,23,edge,3)
prism('Back frame',shell(28),652,734,edge,4)
prism('Soundboard',shell(48,32),736,797,spruce,3)
box('Keybed',(0,33,647),(1480,636,69),jet,5)
box('Front rail',(0,-273,696),(1439,24,53),jet,3)
box('Slip highlight',(0,-284,717),(1444,4,4),edge,1.4)
box('Well',(0,-172,687),(1324,192,16),rubber,1)
for side in (-1,1):
 cheeks=path([(-285,707),(-280,720),(-267,729),(-224,735),(-173,738),(-132,746),(-100,770),(-74,829),(-64,912),(-62,973)],6)
 sidepiece=prism('Scroll cheek',[(-285,643)]+cheeks+[(-5,978),(-5,643)],side*699,side*740,jet,4,0)
 for f in sidepiece.data.polygons:
  if len(f.vertices)==4:f.use_smooth=True
 box('End block',(side*656.5,-180,717),(90,165,60),jet,4)
 box('Hinge cheek',(side*690,-90,800),(22,87,118),jet,4)
box('Cross rail',(0,-20,857),(1436,80,236),jet,4)
box('Fallboard',(0,-76,840),(1380,41,209),jet,8)
box('Lip over keys',(0,-101,768),(1380,19,32),jet,3)
box('Top roll',(0,-92,943),(1393,43,24),jet,8)
box('Hinge strip',(0,-103,922),(1380,10,5),gold,1)
box('Key felt',(0,-110,747),(1240,8,7),felt,1)
for x in [-570,-280,280,570]:
 box('Fallboard hinge',(x,-104,922),(93,9,9),gold,1)
 for off in [-31,31]:front('Screw',x+off,-109,922,1.4,2,oxide,.1)
front('Lock',0,-286,687,3,11,gold,.8)
front('Keyhole',0,-289,687,1,4,edge,.15)
group('02  •  Ivorite and ebony')
def sharp(k):return k%12 in (1,3,6,8,10)
W=23.48
keys=[]
x=-26*W
for k in range(21,109):
 name='Key %03d'%k
 if not sharp(k):
  a=x+.42;b=x+W-.42;left=x+7.4 if k>21 and sharp(k-1) else a;right=x+W-7.4 if sharp(k+1) else b
  pts=[(a,-259),(b,-259)]
  if right<b:pts.extend([(b,-209),(right,-209)])
  pts.extend([(right,-106),(left,-106)])
  if left>a:pts.extend([(left,-209),(a,-209)])
  o=prism(name,pts,710,743+random.uniform(-.07,.07),random.choice(ivories),.68)
  x+=W
 else:
  def row(z,w,front):return [(x-w/2,front,z),(x+w/2,front,z),(x+w/2,-108,z),(x-w/2,-108,z)]
  o=geo(name,row(726,13.1,-207)+row(755.7,10.35,-202),[[0,1,2,3],[4,5,6,7]]+[(i,(i+1)%4,4+(i+1)%4,4+i) for i in range(4)],ebony,.83)
 pivot(o,(0,45,724));keys.append(o);o['midi']=k
 o['angle']=9.8/304 if not sharp(k) else 9.0/247
group('03  •  Legs and casters')
for x,y in [(-629,28),(629,28),(-306,1491)]:
 taper('Square taper',(x,y),[(121,66,66),(580,121,121),(611,162,151),(640,197,192)],jet,4)
 box('Leg block',(x,y,642),(201,198,41),jet,5)
 box('Boot',(x,y,107),(78,79,94),jet,4.5)
 box('Boot bevel',(x,y,153),(81,81,13),jet,3.2)
 box('Plinth',(x,y,65),(74,74,8),edge,2)
 pole('Swivel',x,y,47,16,29,gold,1.2)
 pole('Hub',x,y,43,9,24,oxide,.9)
 for d in [-1,1]:
  box('Caster fork',(x+15*d,y,35),(7,31,31),gold,2.5)
  rod('Brass wheel',(x+19*d,y,22),(x+31*d,y,22),22,gold,1.8,48)
  rod('Wheel lip',(x+30*d,y,22),(x+33*d,y,22),17,cast,.7)
  rod('Stub axle',(x+32*d,y,22),(x+35*d,y,22),6,gold,.4)
 rod('Wheel axle',(x-31,y,22),(x+31,y,22),6,oxide)
group('04  •  Pedal lyre')
box('Lyre crown',(0,-42,598),(201,87,36),jet,4)
box('Lyre block',(0,-42,615),(226,116,16),edge,2)
box('Pedal box',(0,-42,92),(214,116,78),jet,5)
box('Pedal box trim',(0,-42,131),(216,120,12),jet,3)
pedals=[]
for side in [-1,1]:
 taper('Lyre post',(side*82,-42),[(131,24,42),(566,33,56),(592,48,64)],jet,3)
 rod('Pedal brace',(side*80,-21,116),(side*127,255,617),6,oxide,.45)
for x in [-67,0,67]:
 box('Felt seat',(x,-101,88),(39,4,21),felt,3)
 box('Pedal slot',(x,-103,88),(33,1,17),rubber,2)
 pole('Linkage',x*.7,-48,120,470,4,gold,.3)
 l=[(-42,80),(-111,78),(-145,69),(-191,59),(-215,61),(-222,65),(-222,74),(-193,72),(-156,79),(-115,92),(-42,93)]
 pedal=prism('Pedal '+str(x),l,x-14,x+14,gold,3.5,0);pivot(pedal,(x,-42,87))
 pedal['angle']=.097;pedals.append(pedal)
group('05  •  Grand lid')
hinge=Vector((-738,0,992))
theta=rad(36)
def lift(o):
 M=Matrix.Rotation(-theta,4,'Y')
 o.matrix_world=Matrix.Translation(m(hinge))@M@Matrix.Translation(-m(hinge))@o.matrix_basis
 return o
def up(x,y,z):return tuple(hinge+Matrix.Rotation(-theta,3,'Y')@(Vector((x,y,z))-hinge))
smooth(lift(prism('Full lid',shell(-5,285),990,1010,jet,3.3)))
lift(box('Folded forelid',(0,477,1022),(1485,380,20),jet,3.7))
for x in range(-717,716,59):
 lift(rod('Piano hinge',(x,287,1011),(x+56,287,1011),3.3,gold,.23,18))
for y in [346,800,1370]:
 rod('Lid hinge',(-741,y-63,988),(-741,y+63,988),6,gold,.55)
 box('Strap',(-740,y,967),(4,85,38),gold,1.2)
for x in [320,453,570]:
 lift(pole('Stick cup',x,372,981,10,24,gold,.6))
 lift(pole('Cup recess',x,372,980,2,17,oxide,.3))
rod('Long prop',(682,385,921),up(570,372,985),15,jet,2.2,40,11)
rod('Short prop',(661,383,929),(560,379,1240),10,jet,1.6)
rod('Stick pivot',(646,385,930),(722,385,930),8,gold,.6)
box('Stick bracket',(684,385,914),(32,43,72),gold,3)
group('06  •  Music desk')
box('Desk carriage',(0,40,972),(1410,177,19),jet,3)
box('Score ledge',(0,-37,991),(861,51,21),jet,3)
pts=[(-410,988),(410,988),(410,1196)]
pts+=path([(405,1215),(389,1221),(345,1216),(272,1224),(166,1244),(0,1251),(-166,1244),(-272,1224),(-345,1216),(-389,1221),(-405,1215)],8)
pts+=[(-410,1196)]
desk=prism('Shaped music desk',pts,0,16,jet,4,1)
pivot(desk,(0,0,988));desk.rotation_euler.x=-rad(17)
for x in [-378,378]:
 rod('Desk ratchet',(x,101,980),(x,43,1110),4,oxide)
 front('Desk hinge',x,-60,990,4,5,gold,.34)
group('07  •  Brass inlay')
inlay=mat('Satin brass inlay',(.94,.64,.215),.255,.89)
fallboard_inlay('YAMAHA',letter_centres,20.8,-96.5,834,inlay)
group('08  •  Frame and soundboard')
# Bronze perimeter casting, transverse braces, pressure bar and pin field.
wall('Perimeter casting',54,42,807,66,cast,4.5)
prism('Wrest plank',[(x,y) for x,y in [(-682,103),(682,103),(669,370),(461,329),(-664,309)]],794,867,cast,6)
for x,y,r in [(-504,1481,51),(-329,1544,46),(-144,1513,42),(5,1382,36),(123,1219,34)]:
 ring('Plate aperture',x,y,807,r,r+21,35,cast)
 pole('Sound hole',x,y,799,9,r,edge,.2)
for x,x2,y2 in [(-661,-547,1425),(-395,4,1420),(-187,-106,1522),(139,209,1092),(444,567,557),(651,660,428)]:
 rod('Cast brace',(x,293,898),(x2,y2,886),18,cast,1.1,24,23)
 pole('Pillar',x,301,855,52,22,cast,2)
 pole('Cap bolt',x,301,901,14,10,gold,1)
rod('Capo bar',(-649,325,877),(655,343,877),9,gold,.4)
for b in [0,1]:
 a=[(-638,1210),(-436,1390),(-160,1461),(124,1190),(175,842),(252,672),(447,527),(633,413)] if b==0 else [(-59,1391),(27,1230),(74,1050)]
 q=path(a,6)
 for i,j in zip(q,q[1:]):rod('Bridge',(*i,841),(*j,841),16,oak,0,10)
box('Treble bearing',(0,340,877),(1320,16,8),felt,1)
group('09  •  Scale and tuning pins')
def string(label,p,q,r,ma):
 return rod(label,p,q,r,ma,0,8)
for k in range(88):
 x=(k-43.5)*14.6
 bass=k<20
 count=1 if k<8 else (2 if k<20 else 3)
 distance=(1390-27*k) if bass else 1340*math.exp(-(k-20)*.036)
 endX= x+(.42*distance if bass else -.147*distance)
 endY=343+distance
 if bass:endY=min(1525-(endX+140)*.55,endY)
 if k>=20:endY=min(endY,1520+min(0,endX+510)*.55)
 z=890 if bass else 867
 for j in range(count):
  off=(j-(count-1)/2)*3.35
  xp=x+off
  y=182+j*37+(k%3)*6
  rod('Tuning pin',(xp,y,863),(xp-1,y,894),3.4,oxide,0,10)
  rod('Pin coil',(xp,y,876),(xp,y,885),4.2,steel,0,12)
  string('Front length',(xp,y,879),(xp,339,z),.61,steel)
  string('Speaking length',(xp,339,z),(endX+off,endY,z-10),1.23 if bass else .56,copper if bass else steel)
  rod('Hitch pin',(endX+off,endY,812),(endX+off,endY,z-6),2.1,gold,0,8)
 if k<69:
  a=math.atan2(endX-x,distance)
  d=min(109,distance*.44)
  u=x+sin(a)*d;v=343+cos(a)*d
  L=92 if bass else min(75,distance*.49)
  for h,depth,ma in [(7,15,wool),(20,13,edge)]:
   o=box('Damper',(u,v,z+h),(12.3,L,depth),ma,1.3)
   o.rotation_euler.z=-a
for i in range(0,len(rim)-1,5):
 x,y=shell(74)[i]
 rod('Plate bolt',(x,y,870),(x,y,883),7,gold,.3,8)
group('10  •  Portrait studio')
hero=camera('Concert',(4270,-3630,2180),(-87,366,810),56.7)
close=camera('Manual',(450,-2160,2300),(0,-117,792),54)
camera('Belly',(1253,284,3450),(-42,823,772),49)
camera('Lyre',(700,-1370,598),(0,-72,299),51)
sc.camera=hero
area('Octabank',(1700,-1620,2740),(0,90,800),1440,1640,90,(1,.91,.79))
area('Keyboard silk',(-985,-1200,2290),(0,0,750),1100,1550,53,(.89,.936,1))
area('Belly light',(1600,1210,2050),(0,500,906),950,1140,56,(1,.84,.64))
area('Back edge',(-1730,1490,2420),(-280,200,952),1160,1700,86,(.72,.84,1))
area('Crown strip',(0,810,2780),(0,393,1440),1800,265,42,(.94,.964,1))
area('Pedal glint',(-1070,-810,348),(10,0,152),520,720,6.8,(1,.92,.84))
card('Silver horizon',(1870,1800,920),(450,400,870),243,2350,2.6)
card('Edge of wing',(2340,861,930),(0,120,880),450,2360,.8)
card('Side scrim',(-2040,-442,904),(0,30,800),276,2260,1.55)
card('Front ribbon',(530,-1900,1140),(10,0,900),850,2100,.18)
card('Back left',(-1350,2080,820),(0,330,945),460,1900,.38)
card('Footlight',(0,0,-42),(0,0,0),5800,5800,.12)
card('Lid reflection',(3260,750,450),(180,512,1080),2250,198,.77)
card('Rim fill',(2260,2410,440),(200,40,810),1600,540,.73)
card('Overhead',(-1400,3100,1470),(-210,700,1380),1200,510,1.82)
card('Bass return',(-2220,-2310,655),(0,400,752),315,1750,.43)
card('Silk',(-2060,860,740),(0,100,680),360,2520,.52)
card('Rear contour',(430,2860,690),(0,720,620),182,2800,1.43)
card('Corner highlight',(2230,-1380,750),(0,350,730),295,2020,.49)
area('Case rim',(920,2610,1120),(40,771,964),400,1720,38,(.8,.88,1))
card('Back silver',(-407,2640,1125),(205,1015,1450),1490,730,.29)
card('Shimmer',(-176,2350,1170),(138,950,1370),148,2420,.77)
card('Legs',(1430,914,115),(320,120,220),1330,430,.32)
card('Foot return',(-1320,-1450,118),(26,0,313),1730,436,.36)
card('Front flank',(-1700,-1540,721),(40,60,765),446,1700,.45)
card('Piano roll',(-1230,-1720,550),(-400,-40,745),311,1820,.34)
sc.frame_start=1;sc.frame_end=60
for o in keys+pedals:
 if o.get('midi') in [38,45,50,57,60,64,65] or o==pedals[2]:
  for n,u in [(1,0),(7,1),(39,1),(46,0),(60,0)]:
   o.rotation_euler.x=o['angle']*u;o.keyframe_insert('rotation_euler',frame=n)
for item in sc.objects:
 if item.display_type=='WIRE' or item.type=='LIGHT':item.hide_set(True)
for screen in bpy.data.screens:
 for space in [a.spaces.active for a in screen.areas if a.type=='VIEW_3D']:
  space.region_3d.view_perspective='CAMERA';space.region_3d.view_camera_zoom=9
  space.region_3d.view_distance=3.5;space.region_3d.view_location=(0,.45,.82)
  space.overlay.show_overlays=False;space.shading.color_type='MATERIAL'
sc.render.filepath='//Concert.png'
sc.frame_set(1);bpy.context.view_layer.update()
def export():
 dg=bpy.context.evaluated_depsgraph_get()
 moving=keys+pedals
 fixed=[o for o in sc.objects if o.type=='MESH' and not o.hide_render and o.visible_camera and o not in moving]
 stats={'objects':len(moving)+len(fixed),'triangles':0,'keys':len(keys),'pedals':len(pedals),'cameras':[]}
 with open(root/'assets/c5.r3d','wb') as f:
  def pack(fmt,*args):f.write(struct.pack('<'+fmt,*args))
  f.write(b'RHO3')
  for cam in [hero,close]:
   mat4=cam.matrix_world.inverted()
   pack('13f',*(a for row in list(mat4)[:3] for a in row),cam.data.lens/36)
   stats['cameras'].append(cam.name)
  pack('I',len(moving)+len(fixed))
  for ob in moving+fixed:
   o=ob.evaluated_get(dg);mesh=o.to_mesh();mesh.calc_loop_triangles()
   vs=[v for vert in mesh.vertices for v in (o.matrix_world@vert.co)]
   ts=[idx for tri in mesh.loop_triangles for idx in tri.vertices]
   stats['triangles']+=len(ts)//3
   pack('4fII',*o.matrix_world.translation,ob.get('angle',0),len(vs)//3,len(ts)//3)
   pack('%df'%len(vs),*vs);pack('%dI'%len(ts),*ts)
   o.to_mesh_clear()
 assert len(keys)==88 and len(moving)==91
 print(stats);(root/'art/c5-scene.json').write_text(json.dumps(stats,indent=2)+'\n')
if not draft:export()
sc.cycles.samples=72
bpy.context.preferences.filepaths.save_version=0
bpy.ops.wm.save_as_mainfile(filepath=str(out/'test.blend' if draft else root/'art/Yamaha C5.blend'),compress=True)
