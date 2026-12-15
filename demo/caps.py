"""Run with blender -b -t 4 --factory-startup -P demo/caps.py -- /path/to/caps.png"""
import bpy, math, sys
from mathutils import Vector
from math import cos, sin, pi, sqrt

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = 'CYCLES'
scene.cycles.samples = 28
scene.cycles.use_denoising = True
scene.cycles.max_bounces = 5
scene.render.resolution_x, scene.render.resolution_y = 2400,1350
scene.view_settings.view_transform = 'AgX'
scene.view_settings.look = 'AgX - Medium High Contrast'
scene.render.filepath = sys.argv[-1]
scene.world = bpy.data.worlds.new('Sky')
scene.world.color = (.48,.53,.65)

def mat(name, color, rough=.21, coat=.35):
    m=bpy.data.materials.new(name)
    m.use_nodes=True
    shader=m.node_tree.nodes.get('Principled BSDF')
    for key,value in [('Base Color',(*color,1)),('Roughness',rough),('Coat Weight',coat),('Coat Roughness',.12)]:
        shader.inputs[key].default_value=value
    return m

white=mat('Ivory',(.94,.93,.87))
ink=mat('Cobalt',(.012,.054,.39),.18,.52)
ground=mat('Paper',(.40,.54,.78),.82,0)
bpy.ops.mesh.primitive_plane_add(size=200)
bpy.context.object.data.materials.append(ground)
font=bpy.data.fonts.load('/usr/share/fonts/gsfonts/C059-Roman.otf')
def cap(name,x,y,angle,surface,paint):
    pts=[]
    faces=[]
    # Loft the skirt through the rolled rim and into a shallow spherical dish.
    profile=[(.86,.006),(.932,.006),(.981,.034),(1,.087),(.996,.15),(.885,.794),
             (.87,.861),(.842,.915),(.788,.952),(.729,.955),(.639,.935),
             (.51,.898),(.35,.873),(.15,.859),(.04,.857)]
    n=80
    for k,(r,z) in enumerate(profile):
        for j in range(n):
            a=2*pi*j/n
            u,v=cos(a),sin(a)
            radius=r/(u**8+v**8)**.125
            pts.append((u*radius,v*radius,z))
            if k:
                start=(k-1)*n
                lo=start+j
                nxt=start+(j+1)%n
                faces.append((lo,nxt,nxt+n,lo+n))
    faces.extend([tuple(reversed(range(n))),tuple(range(len(pts)-n,len(pts)))])
    mesh=bpy.data.meshes.new(name)
    mesh.from_pydata(pts,[],faces)
    ob=bpy.data.objects.new(name,mesh)
    scene.collection.objects.link(ob)
    ob.location=(x,y,0)
    ob.rotation_euler.z=math.radians(angle)
    mesh.materials.append(surface)
    for p in mesh.polygons: p.use_smooth=True
    sub=ob.modifiers.new('Continuous rim','SUBSURF')
    sub.levels=2
    sub.render_levels=2
    if name in ('C','K'):
        bpy.ops.object.text_add()
        glyph=bpy.context.object
        glyph.data.body=name
        glyph.data.font=font
        glyph.data.align_x='CENTER'
        glyph.data.align_y='CENTER'
        glyph.data.size=1.11
        bpy.ops.object.convert(target='MESH')
        cx,cy=(sum((Vector(c) for c in glyph.bound_box),Vector())/8)[:2]
        for v in glyph.data.vertices:
            v.co.x-=cx
            v.co.y-=cy
        glyph.data.materials.append(paint)
        glyph.parent=ob
        glyph.location.z=1.15
        mod=glyph.modifiers.new('Drape','SHRINKWRAP')
        mod.target=ob
        mod.wrap_method='PROJECT'
        mod.use_project_z=True
        mod.use_negative_direction=True
        mod.offset=.003
    else:
        for i,h in enumerate([.19,.50,.85,.44,.22]):
            line=bpy.data.curves.new('Chime','CURVE')
            line.dimensions='3D'
            line.bevel_depth=.05
            line.bevel_resolution=6
            spline=line.splines.new('POLY')
            spline.points.add(64)
            x=(i-2)*.189
            for j,p in enumerate(spline.points):
                y=h*(j/64-.5)
                p.co=(x,y,.839+.15*max(abs(x),abs(y))**2,1)
                p.radius=min(1,sqrt(max(0,1-max(0,1-min(j,64-j)*h/.05/64)**2)))
            obj=bpy.data.objects.new('Chime',line)
            scene.collection.objects.link(obj)
            obj.parent=ob
            line.materials.append(paint)

cap('C',-1.27,.59,5,white,ink)
cap('K',1.08,1.14,-7,white,ink)
cap('Chime',.62,-1.24,7,ink,white)
def aim(ob,point):
    ob.rotation_euler=(Vector(point)-ob.location).to_track_quat('-Z','Y').to_euler()
def light(pos,power,w,h,tint):
    bpy.ops.object.light_add(type='AREA',location=pos)
    ob=bpy.context.object
    ob.data.shape='RECTANGLE'
    ob.data.energy=power
    ob.data.color=tint
    ob.data.size=w
    ob.data.size_y=h
    aim(ob,(0,0,0))
light((-4,-3,7),810,4,2,(1,.93,.83))
light((4,3,5),540,1.5,5,(.73,.84,1))
light((-2,5,2),190,5,.55,(.93,.97,1))
bpy.ops.object.camera_add(location=(3.6,-9,10.1))
scene.camera=bpy.context.object
aim(scene.camera,(0,0,.47))
scene.camera.data.type='ORTHO'
scene.camera.data.ortho_scale=11.8
scene.camera.location += scene.camera.rotation_euler.to_matrix() @ Vector((-2.49,0,0))
bpy.ops.render.render(write_still=True)
