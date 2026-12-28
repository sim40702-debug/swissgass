# Cerca facce rovesciate: colora di rosso tutto cio' che si vede dal rovescio e conta i pixel, da otto punti di vista.
#   blender -b -t 2 -P strumenti/moto/verso.py -- <file.glb> <immagine.jpg> [lod]
import math
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector

A = sys.argv[sys.argv.index("--") + 1:]
LOD = A[2] if len(A) > 2 else "0"
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=A[0])
m = bpy.data.materials.new("verso")
m.use_nodes = True
nt = m.node_tree
nt.nodes.clear()
g, e, o = nt.nodes.new("ShaderNodeNewGeometry"), nt.nodes.new("ShaderNodeEmission"), nt.nodes.new("ShaderNodeOutputMaterial")
mx, d = nt.nodes.new("ShaderNodeMix"), nt.nodes.new("ShaderNodeVectorMath")
mx.data_type = "RGBA"
d.operation = "DOT_PRODUCT"
nt.links.new(g.outputs["True Normal"], d.inputs[0])
nt.links.new(g.outputs["Incoming"], d.inputs[1])
gr = nt.nodes.new("ShaderNodeCombineColor")
for i in range(3):
    nt.links.new(d.outputs["Value"], gr.inputs[i])
nt.links.new(g.outputs["Backfacing"], mx.inputs["Factor"])
nt.links.new(gr.outputs[0], mx.inputs[6])
mx.inputs[7].default_value = (1, 0, 0, 1)
nt.links.new(mx.outputs[2], e.inputs[0])
nt.links.new(e.outputs[0], o.inputs[0])
for ob in list(bpy.data.objects):
    if ob.type != "MESH" or not ob.name.split(".")[0].endswith("_lod" + LOD):
        if ob.type == "MESH":
            bpy.data.objects.remove(ob)
        continue
    for s in ob.material_slots:
        n = s.material.name.split(".")[0] if s.material else ""
        if n in ("vetro", "vetro_faro", "plexiglass"):
            t = bpy.data.materials.get("niente") or bpy.data.materials.new("niente")
            t.use_nodes = True
            t.node_tree.nodes.clear()
            q, r = t.node_tree.nodes.new("ShaderNodeBsdfTransparent"), t.node_tree.nodes.new("ShaderNodeOutputMaterial")
            t.node_tree.links.new(q.outputs[0], r.inputs[0])
            s.material = t
        else:
            s.material = m
auto = "ruota_as" in bpy.data.objects
R = 7.5 if auto else 4.0
sc = bpy.context.scene
sc.render.engine = "CYCLES"
sc.cycles.samples = 1
sc.cycles.use_denoising = False
sc.render.threads_mode, sc.render.threads = "FIXED", 2
sc.render.resolution_x, sc.render.resolution_y = 640, 400
sc.view_settings.view_transform = "Raw"
sc.render.image_settings.file_format = "PNG"
sc.render.film_transparent = True
cam = bpy.data.objects.new("c", bpy.data.cameras.new("c"))
sc.collection.objects.link(cam)
sc.camera = cam
cam.data.lens = 58
foto, tot, rossi = [], 0, 0
for i, (a, h) in enumerate([(35, 0.4), (90, 0.25), (145, 0.4), (215, 0.4), (270, 0.25), (325, 0.4), (20, 1.1), (200, 1.1)]):
    p = Vector((math.sin(math.radians(a)) * R, math.cos(math.radians(a)) * R, 0.55 + h * R * 0.6))
    cam.location = p
    cam.rotation_euler = (Vector((0, 0, 0.6)) - p).to_track_quat("-Z", "Y").to_euler()
    f = Path(bpy.app.tempdir) / ("v%d.png" % i)
    sc.render.filepath = str(f)
    bpy.ops.render.render(write_still=True)
    im = bpy.data.images.load(str(f))
    x = np.array(im.pixels[:]).reshape(400, 640, 4)[::-1]
    pieno = x[..., 3] > 0.5
    r = pieno & (x[..., 0] > 0.6) & (x[..., 1] < 0.1)
    tot, rossi = tot + pieno.sum(), rossi + r.sum()
    foto.append((x[..., :3] * 255).astype(np.uint8))
from PIL import Image  # noqa: E402
Image.fromarray(np.vstack([np.hstack(foto[:4]), np.hstack(foto[4:])])).save(A[1], quality=88)
print("VERSO %s lod%s: pixel dal rovescio %.3f%%" % (Path(A[0]).stem, LOD, 100 * rossi / tot))
