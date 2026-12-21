"""Rhodes Mark I exterior, millimetres at the modeling interface, metres in Blender."""
import bpy, math, mathutils, bmesh, sys, os, struct, json, random
from math import sin,cos,pi,radians as rad
from mathutils import Vector, Matrix
from pathlib import Path
sys.dont_write_bytecode=True
sys.path.insert(0,str(Path(__file__).resolve().parent))
from keybed import NOTES, WHITE_COUNT, natural, sharp
random.seed(77)
root=Path(__file__).resolve().parents[1]
out=root/'target/studio'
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
tolex=mat('Pebbled black vinyl',(.010,.009,.009),.51,0,460,1.18)
absblack=mat('Thermoformed black hood',(.008,.008,.009),.375,0,960,.17)
ebony=mat('Polished key sharps',(.006,.006,.007),.23)
cheek=mat('Piano black end blocks',(.009,.010,.012),.18)
ivories=[mat('Aged urea %02d'%i,(.79-i*.009,.752-i*.011,.656-i*.013),.23) for i in range(4)]
nickel=mat('Nickel brightwork',(.73,.71,.67),.17,1)
chrome=mat('Mirror plated steel',(.82,.83,.86),.115,1)
al=mat('Satin extruded aluminium',(.64,.62,.57),.31,.85,3800,.006)
brushed=mat('Brushed anodized sheet',(.76,.75,.70),.36,.74,2600,.008)
ox=mat('Oxidised metal',(.095,.092,.084),.33,.78)
rubber=mat('Rubber feet',.012,.58)
felt=mat('Wool damper strip',(.32,.013,.012),.88,0,2300,.3)
black=mat('Screen print',.004,.5)
white=mat('Ivory enamel',(.91,.87,.79),.34)
def finish(o,material,r=0):
 o.data.materials.append(material)
 if r:
  for p in o.data.polygons:p.use_smooth=True
  mod=o.modifiers.new('Rolled edge','BEVEL');mod.width=r*.001;mod.segments=4 if r>1 else 3;mod.harden_normals=True;mod.limit_method='ANGLE';mod.angle_limit=.46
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
 o.location=m(p);o.rotation_euler=(m(aim)-m(p)).to_track_quat('-Z','Y').to_euler()
 data.shape='RECTANGLE';data.size=w*.001;data.size_y=h*.001;data.energy=power;data.color=c
# Preserve key spacing, cheek width, hardware and printed panel proportions.
# Only the long rails and hood span the nine extra naturals.
W=23.6
EXT=(WHITE_COUNT-43)*W/2
group('01 • Hardwood case and moulded cover')
box('Vinyl keybed',(0,0,650),(1172+2*EXT,566,69),tolex,10)
box('Rear cabinet',(0,97,734),(1168+2*EXT,372,119),tolex,9)
for side in [-1,1]:
 box('Return',(side*(574+EXT),0,696),(24,546,48),tolex,5)
 box('Cheek block',(side*(535+EXT),-183,705),(49,156,45),cheek,4)
box('Front beading',(0,-270,681),(1140+2*EXT,24,16),tolex,3)
box('Key well',(0,-180,685),(1040+2*EXT,152,7),black,2)
box('Scarlet felt',(0,-111,732),(1021+2*EXT,8,5),felt,1)
hood=[(-96,792),(-96,847),(-94,853),(-89,857)]
hood+=[(-83+345*t,858+21*sin(pi*t)**.82-8*t) for t in [i/40 for i in range(41)]]
hood.extend([(268,846),(271,841),(271,783),(244,783)])
lid=prism('Vacuum formed harp hood',hood,-568-EXT,568+EXT,absblack,6,0)
for face in lid.data.polygons:
 if len(face.vertices)==4:face.use_smooth=True
box('Aluminum name rail',(0,-101,766),(1127+2*EXT,19,61),al,3.7)
box('Control plate',(-380-EXT,-113,768),(253,6,51),brushed,2)
group('02 • Key levers')
keys=[]
x=-WHITE_COUNT*W/2
def pivot(o,point):
 t=m(point);o.data.transform(Matrix.Translation(-t));o.location=t
for k in NOTES:
 name='Key %03d'%k
 if not sharp(k):
  pts=natural(k,x,W,.49,-257,-107)
  o=prism(name,pts,699,729+random.uniform(-.12,.12),random.choice(ivories),.76)
  x+=W
 else:
  def section(z,w,front):
   return [(x-w/2,front,z),(x+w/2,front,z),(x+w/2,-108,z),(x-w/2,-108,z)]
  o=geo(name,section(711,13.35,-207)+section(741.6,10.7,-203.2),[[0,1,2,3],[4,5,6,7]]+[(i,(i+1)%4,4+(i+1)%4,4+i) for i in range(4)],ebony,.84)
 pivot(o,(0,45,716));keys.append(o)
 o['midi']=k
 o['dip']=9.525 if not sharp(k) else 9.1
 o['angle']=o['dip']/(302 if not sharp(k) else 248)
group('03 • Chrome stand')
for side in [-1,1]:
 for end in [-1,1]:
  top=Vector((side*(467+EXT),end*186,618));foot=Vector((side*(545+EXT),end*240,0))
  def loc(h):return foot+(top-foot)*(h/618)
  rod('Chromed leg',loc(79),top,12.55,chrome,.55,64)
  rod('Ferrule',loc(18),loc(100),9.9,nickel,.4)
  pole('Foot %d %d'%(side,end),foot.x,foot.y,0,25,13,rubber,2)
  if end==1:rod('Diagonal stay',loc(80),(side*50,219,617),4.9,chrome)
group('04 • Sustain')
pedalcase=box('Pedal casting',(0,-110,26),(66,241,46),absblack,9)
blade=box('Treadle',(0,-263,28),(28,99,8),nickel,3)
pedalrod=pole('Sustain rod',0,-32,45,574,4.5,chrome)
group('05 • Studio')
hero=camera('Stage',(-1080,-2720,1780),(0,-18,426),55.5)
close=camera('Keyboard',(-340,-1930,1990),(0,-40,749),50.0)
camera('Rear',(1390,2410,1600),(0,0,426),48)
camera('Plaque',(-505-EXT,-532,878),(-379-EXT,-109,756),51)
sc.camera=hero
area('Softbox • key',(-1140,-1120,2100),(0,0,710),1200,900,43,(1,.91,.8))
area('Softbox • fill',(1370,-500,1250),(0,-90,740),640,1280,33,(.76,.86,1))
area('Hood skim',(430,1460,2180),(0,0,795),1030,85,6.0,(.79,.87,1))
area('Front bounce',(0,-1700,570),(0,0,600),1550,190,6,(1,.94,.87))
area('Edge strip',(-1430,410,650),(0,0,520),156,1550,13,(1,.96,.91))
area('Low reflection',(320,-370,110),(0,0,440),600,160,1.3,(.96,.88,.76))
def save(label):
 bpy.context.view_layer.update()
 bpy.ops.wm.save_as_mainfile(filepath=str(out/(label+'.blend')),compress=True)
area('Silver back edge',(-620,920,1040),(0,90,751),520,120,9,(.76,.85,1))
area('Keyboard wash',(240,-80,1660),(0,-140,680),930,390,14,(1,.97,.91))
if draft:save('draft')
if draft:sys.exit()
# Typography is converted to curves or meshes before delivery, without bundling font files.
fonts={}
def text(name,copy,x,y,z,width,height,material,font='Arial Bold',depth=.08,bevel=0,rear=False):
 if font not in fonts:fonts[font]=bpy.data.fonts.load('/System/Library/Fonts/Supplemental/'+font+'.ttf')
 cu=bpy.data.curves.new(name,'FONT');cu.body=copy;cu.font=fonts[font]
 cu.size=.1;cu.align_x='CENTER';cu.align_y='CENTER';cu.resolution_u=12
 o=obj(name,cu);cu.materials.append(material)
 bpy.context.view_layer.update()
 bounds=[Vector(p) for p in o.bound_box]
 a,b=Vector(map(min,zip(*bounds))),Vector(map(max,zip(*bounds)))
 sx=width*.001/(b.x-a.x);sy=height*.001/(b.y-a.y)
 o.scale=(sx,sy,(sx+sy)/2)
 cu.extrude=depth*.001/o.scale.z
 cu.bevel_depth=bevel*.001/o.scale.z;cu.bevel_resolution=3
 o.rotation_euler=(pi/2,0,pi if rear else 0)
 o.location=m((x,y,z))-o.rotation_euler.to_matrix()@Vector(((b.x+a.x)*sx/2,(b.y+a.y)*sy/2,0))
 o['lettering']=copy
 bpy.context.view_layer.update()
 mesh=bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
 new=obj('Die • '+name,mesh);new.matrix_world=o.matrix_world;new['copy']=copy
 bpy.data.objects.remove(o,do_unlink=True);bpy.data.curves.remove(cu)
 return new
def screw(x,y,z,size=1.8,side=0):
 if not side:
  front('Pan head',x,y,z,.95,size,nickel,.38,20)
  for a in [0,pi/2]:
   b=box('Driver slot',(x,y-1,z),(size*1.43,.16,.38),ox)
   b.rotation_euler[1]=.37+a
 else:
  rod('Countersunk rivet',(x,y,z),(x+side*1.15,y,z),size,nickel,.36,20)
  rod('Rivet dimple',(x+side*1.13,y,z),(x+side*1.23,y,z),size*.35,ox,0,12)
# Large, invisible photographic flags and kickers shape the curves of the chrome.
def card(name,p,aim,w,h,strength):
 a=mat(name,.2);nt=a.node_tree
 e=nt.nodes.new('ShaderNodeEmission');e.inputs[0].default_value=(.88,.93,1,1);e.inputs[1].default_value=strength
 nt.links.new(e.outputs[0],nt.nodes['Material Output'].inputs[0])
 o=box(name,p,(w,h,1),a);o.rotation_euler=(m(aim)-m(p)).to_track_quat('Z','Y').to_euler()
 o.visible_camera=o.visible_shadow=o.visible_diffuse=o.visible_transmission=False
 o.display_type='WIRE'
card('Long white silk',(1370,500,480),(0,0,420),810,1980,1.7)
card('Silver bounce',(-1180,-700,400),(0,0,440),680,1480,1.05)
card('West stripe',(-1480,167,405),(0,0,400),200,1550,3.5)
card('Behind stand',(0,1280,370),(0,0,410),1790,1030,.62)
card('Low front silk',(390,-1600,365),(0,0,440),1510,760,.28)
card('East stripe',(1360,-600,390),(0,0,440),315,1900,2.4)
card('Under stand',(0,0,-60),(0,0,0),4000,4000,.052)
# Finely fluted aluminium rail and printed plate
group('06 • Namerail and escutcheon')
for i in range(14):
 z=740+i*4.
 box('Bright extrusion', (0,-110.73,z),(1123+2*EXT,.68,1.96),brushed,.29)
 box('Flute', (0,-110.8,z-1.25),(1123+2*EXT,.73,.50),al,.19)
box('Spill strip',(0,-111,736),(1124+2*EXT,2,2.6),nickel,.88)
box('Seam below cap',(0,-96,796),(1134+2*EXT,8,3.3),black,.7)
box('Control gasket',(-380-EXT,-112,768),(257,5,54),ebony,2)
box('Plate lip',(-380-EXT,-115.2,768),(252,1.8,50.5),black,.74)
box('Control anodizing',(-380-EXT,-116.3,768),(249.5,.6,48.5),brushed,.26)
text('Control maker','Rhodes',-462-EXT,-116.8,779,68,14,black,'Georgia Bold')
text('Series','M A R K   I',-462-EXT,-116.8,765,43,4.6,black)
text('Model','S T A G E   P I A N O',-462-EXT,-116.8,755,63,4.2,black)
front('Jack washer',-401-EXT,-116.5,769,1.4,8,nickel)
front('Jack nut',-401-EXT,-117.9,769,3.8,7.4,chrome,.45,6)
front('Jack mouth',-401-EXT,-121.7,769,1,5.3,al)
front('Jack interior',-401-EXT,-122.7,769,.22,3.3,black,.06)
text('Jack label','INPUT',-401-EXT,-116.8,749,20,3.9,black)
knobs=[]
for dx,label in [(-343,'BASS BOOST'),(-285,'VOLUME')]:
 cx=dx-EXT
 for i in range(11):
  a=rad(-40-i*28)
  x=cx+20.2*sin(a);z=771-19.4*cos(a)
  text('Index',str(i),x,-116.78,z,2.6 if i<10 and i!=0 else 3.7,3.35,black,'Arial',.025)
  b=box('Graduation',(cx+16.9*sin(a),-116.79,771-16.9*cos(a)),(.40,.2,1.55),black);b.rotation_euler.y=-a
 text('Label',label,cx,-116.8,748.7,42 if dx==-343 else 31,4.5,black)
 front('Knob seat',cx,-116.8,769,4,13,ox)
 front('Skirt',cx,-119,769,3.5,14,nickel,.8)
 front('Bakelite knob',cx,-122,769,13.7,11.5,ebony,1.1)
 for i in range(46):
  t=i*2*pi/46
  front('Knurl',cx+11.32*sin(t),-123,769+11.32*cos(t),10,.39,rubber,.085,14)
 front('Inlay rim',cx,-135.5,769,1,8.6,chrome,.36)
 front('Spun insert',cx,-136,769,1,7.8,al,.28)
 for j in range(3,15,2):front('Turned cap',cx,-137.1+.03*j,769,.06,j*.5,brushed if j%4==1 else al,.012)
 needle=box('Level' if dx==-285 else 'Bass',(cx,-136.6,779),(1.7,.9,5),white,.22)
 pivotPt=m((cx,-136.6,769))
 needle.data.transform(Matrix.Translation(needle.location-pivotPt));needle.location=pivotPt
 needle.rotation_euler[1]=rad(84 if dx==-285 else 140)
 knobs.append(needle)
box('Central chrome bezel',(0,-112.4,768),(89,4.6,28),nickel,1.6)
box('Badge enamel',(0,-114.7,768),(86,1.4,25.6),black,.65)
text('Badge','Rhodes',0,-115.55,771,80,16,white,'Georgia Bold',.31,.085)
text('Badge subline','M U S I C A L   I N S T R U M E N T S',0,-115.54,759.8,77,3.1,white,'Arial Bold',.07)
text('Series script','Eighty Eight',430+EXT,-96.8,824.8,120,28,nickel,'Brush Script',.98,.22)
# Rear cabinet and fittings
group('07 • Flight hardware')
box('Rear valance',(0,282.5,758),(1120+2*EXT,4,46),tolex,1.8)
text('Back casting','Rhodes',0,286,756,350,55,al,'Georgia Bold',2.3,.75,True)
for side in [-1,1]:
 box('End return',(side*(575+EXT),76,734),(22,383,103),tolex,6)
 box('Lip splice',(side*(573+EXT),-181,690),(23,165,28),tolex,4)
 screw(side*(552+EXT),-111.2,767,2.8)
 # Nickel caps wrap over three adjacent faces
 for end in [-1,1]:
  x=side*(566.5+EXT);y=end*264
  box('Chromed corner • base',(x,y,616),(40,39,4),nickel,1.85)
  box('Chromed corner • end',(side*(585+EXT),y,633),(4,43,35),nickel,1.87)
  points=[(side*(a+EXT),b) for a,b in [(582,615),(552,615),(547,618),(545,626),(545,637),(549,644),(555,646),(566,646),(570,650),(582,650)]]
  prism("Chromed corner • face",points,end*280,end*284,nickel,1.68,1)
  rod('Corner radius',(side*(581+EXT),end*278,616),(side*(581+EXT),end*278,649),6,chrome,2.8)
  screw(side*(587+EXT),end*256,636,2.6,side)
  if end==-1:screw(side*(558+EXT),-284,635,2.7)
  else:
   box('Rear hinge',(side*(379+EXT),284,667),(80,6,36),nickel,2)
   rod('Hinge pin',(side*(379+EXT)-42,288,665),(side*(379+EXT)+42,288,665),4,chrome)
 # Cast carry handle with twin sockets and ribbed grip
 for y in [21,203]:
  box('Handle bezel',(side*(587+EXT),y,724),(6,41,44),nickel,2.8)
  box('Handle cleat',(side*(593+EXT),y,724),(10,21,26),ox,3)
  for dy in [-15,15]:screw(side*(590+EXT),y+dy,724,2.1,side)
  rod('Handle hinge',(side*(590+EXT),y,724),(side*(606+EXT),y,703),4,chrome)
 box('Carry grip',(side*(605+EXT),112,702),(18,185,21),rubber,8)
 for i in range(-5,6):box('Grip rib',(side*(605+EXT),112+i*12,702),(18.9,1,21.7),rubber,.4)
 # Drawbolt latches
 for y in [-169,229]:
  box('Catch',(side*(587+EXT),y,656),(4,45,29),al,1.8)
  box('Spring latch',(side*(591+EXT),y,656),(5,24,19),nickel,1.6)
  for dy in [-17,17]:screw(side*(589+EXT),y+dy,656,1.9,side)
group('08 • Threaded hardware and struts')
for side in [-1,1]:
 for end in [-1,1]:
  top=Vector((side*(467+EXT),end*186,618));foot=Vector((side*(545+EXT),end*240,0))
  def loc(h):return foot+(top-foot)*(h/618)
  pole('Leg plate',top.x,top.y,609,7,33,nickel,1)
  rod('Bell socket',loc(581),loc(611),16,al,1.8,48,23)
  rod('Lock collar',loc(73),loc(106),14.2,al,1.5,48)
  for j in [76,79,100,103,576,580]:
   rod('Collar trim',loc(j),loc(j+1.5),14.55 if j<110 else 12.85,nickel,.18)
  for j in range(6):
   rod('Thread',loc(28+j*2),loc(29+j*2),10.43,ox,.22)
  if end==1:
   rod('Strut collar',loc(68),loc(91),14,al,.9)
   front('Brace pivot',loc(80).x,loc(80).y-7,80,10,6,nickel)
   box('Stay bracket',(side*50,219,608),(42,34,18),al,2)
   front('Stay pin',side*50,208,606,12,6.8,chrome)
group('09 • Pedal and pushrod')
for o in [blade,pedalcase,pedalrod]:bpy.data.objects.remove(o,do_unlink=True)
def outline(w,h,r,c):
 return [(x+r*cos(rad(d+t)),y+r*sin(rad(d+t))) for x,y,d in [(w/2-r,c+h/2-r,0),(-w/2+r,c+h/2-r,90),(-w/2+r,c-h/2+r,180),(w/2-r,c-h/2+r,270)] for t in range(0,91,15)]
prism('Pedal sole',outline(68,256,22,-122),0,8,rubber,2)
prism('Lower casting',outline(65,251,21,-122),7,18,ox,2)
prism('Die cast pedal shell',outline(65,250,21,-122),16,49,absblack,4)
prism('Rim',outline(59,243,22,-122),47,50,ox,1.1)
prism('Pedal inset',outline(55,239,21,-122),49,51,absblack,.86)
for x in [-21,21]:
 box('Moulded rib',(x,-112,51),(2,172,2),ox,.8)
for x in [-1,1]:rod('Axle bolt',(x*31,-215,33),(x*35,-215,33),5,nickel,.45)
blade=prism('Damper pedal',[(-220,32),(-253,32),(-288,21),(-331,19),(-347,22),(-347,30),(-318,27),(-292,29),(-253,40),(-220,41)],-14,14,al,2.6,0)
pivot(blade,(0,-215,35));blade['angle']=.093
for y in [-235,-62]:pole('Pedal fastener',0,y,51,1.2,2.8,nickel,.3)
pole('Lower guide',0,-32,46,23,11,ebony)
pole('Pedal seat',0,-32,606,11,16,ox)
push=pole('Pedal linkage',0,-32,50,563,4.6,chrome)
pole('Pushrod adjuster',0,-32,248,40,7.6,nickel)
for z in [246,283]:pole('Lock nut',0,-32,z,6,8.8,al)
# Two poses for nondestructive rig checks, initial frame is unpressed.
for o in keys+[blade]:
 if o==blade or o['midi'] in (40,52,56,59,63,66):
  for frame,t in [(1,0),(6,1),(24,1),(30,0)]:
   o.rotation_euler.x=t*o['angle'];o.keyframe_insert('rotation_euler',frame=frame)
for frame,t in [(1,0),(6,1),(24,1),(30,0)]:
 push.location.z=.3315+t*.006;push.keyframe_insert('location',frame=frame)
sc.frame_start=1;sc.frame_end=30;sc.frame_set(1)
for f in fonts.values():
 if f.users==0:bpy.data.fonts.remove(f)

# Keep the editor easy to navigate, with no light cards obscuring the instrument.
for item in sc.objects:
 if item.display_type=='WIRE' or item.type=='LIGHT':item.hide_set(True)
for screen in bpy.data.screens:
 for space in [a.spaces.active for a in screen.areas if a.type=='VIEW_3D']:
  space.region_3d.view_perspective='CAMERA';space.region_3d.view_camera_zoom=9
  space.region_3d.view_distance=2.3;space.region_3d.view_location=(0,0,.47)
  space.overlay.show_overlays=False;space.shading.color_type='MATERIAL'
sc.render.filepath='//Stage.png'
sc.frame_set(1)
# Only renderable geometry is exported. Lighting remains in the authored scene.
def export():
 dg=bpy.context.evaluated_depsgraph_get()
 moving=keys+[blade,knobs[1],knobs[0],push]
 fixed=[o for o in sc.objects if o.type=='MESH' and not o.hide_render and o.visible_camera and o not in moving]
 stats={'objects':len(moving)+len(fixed),'triangles':0,'keys':len(keys),'cameras':[]}
 with open(root/'assets/stage.r3d','wb') as f:
  def pack(fmt,*args):f.write(struct.pack('<'+fmt,*args))
  f.write(b'RHO3')
  for cam in [hero,close]:
   mat4=cam.matrix_world.inverted()
   pack('13f',*(a for row in list(mat4)[:3] for a in row),cam.data.lens/36)
   stats['cameras'].append(cam.name)
  pack('I',len(moving)+len(fixed))
  for i,ob in enumerate(moving+fixed):
   o=ob.evaluated_get(dg)
   mesh=o.to_mesh();mesh.calc_loop_triangles()
   vs=[v for vert in mesh.vertices for v in (o.matrix_world@vert.co)]
   ts=[idx for tri in mesh.loop_triangles for idx in tri.vertices]
   stats['triangles']+=len(ts)//3
   origin=o.matrix_world.translation
   amount=ob.get('angle',0)
   if i in (len(keys)+1,len(keys)+2): amount=ob.rotation_euler.y
   if i==len(keys)+3:amount=.006
   pack('4fII',*origin,amount,len(vs)//3,len(ts)//3)
   pack('%df'%len(vs),*vs)
   pack('%dI'%len(ts),*ts)
   o.to_mesh_clear()
 assert len(keys)==88 and len(moving)==92
 checks={}
 for frame in [1,6,24,30]:
  sc.frame_set(frame);bpy.context.view_layer.update()
  center=push.matrix_world.translation.z
  lo,hi=center-.2815,center+.2815
  assert .046<lo<.069 and .606<hi<.623
  checks[str(frame)]={'rod_z':[lo,hi],'pedal_tip_z':(blade.matrix_world@Vector((0,-.132,-.013))).z,'E3_angle':keys[52-NOTES.start].rotation_euler.x}
 stats['check']=checks
 print(stats)
 (root/'art/scene.json').write_text(json.dumps(stats,indent=2))
 sc.frame_set(1)
export()
sc.cycles.samples=72
bpy.context.preferences.filepaths.save_version=0
bpy.ops.wm.save_as_mainfile(filepath=str(root/'art/Stage 88.blend'),compress=True)
