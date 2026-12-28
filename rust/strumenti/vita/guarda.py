# Guarda un file della vita:  blender -b -t 2 -P strumenti/vita/guarda.py -- file.glb uscita.jpg nome[,nome] [az] [alza] [dist] [LxA]
import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bpy
import numpy as np
from base import PARTE
from mathutils import Vector

A = sys.argv[sys.argv.index("--") + 1:]
file, fuori, nomi = A[0], A[1], A[2].split(",")
az, alza, dist = (float(A[i]) if len(A) > i else d for i, d in ((3, 35), (4, 12), (5, 0)))
L, H = map(int, (A[6] if len(A) > 6 else "1000x560").split("x"))
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=file)
S = bpy.context.scene
MAT = {}
TINTA = (0.05, 0.12, 0.28)


def materiale(p):
    if p in MAT:
        return MAT[p]
    m = bpy.data.materials.new(str(p))
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    c = m.node_tree.nodes.new("ShaderNodeVertexColor")
    c.layer_name = "Tinta"
    m.node_tree.links.new(c.outputs[0], b.inputs["Base Color"])
    n = {v: k for k, v in PARTE.items()}[p]
    b.inputs["Roughness"].default_value = {"vernice": 0.3, "vetro": 0.04, "cromo": 0.1, "metallo": 0.35, "gomma": 0.8, "finestrino": 0.05}.get(n, 0.6)
    b.inputs["Metallic"].default_value = 1.0 if n in ("cromo", "metallo") else 0.0
    if n == "vernice":
        b.inputs["Coat Weight"].default_value = 1.0
    e = {"faro": (1, 1, 1), "stop": (0.9, 0.02, 0.01), "freccia_s": (1, 0.35, 0), "freccia_d": (1, 0.35, 0), "scritta": (1, 0.5, 0.1)}.get(n)
    if e:
        b.inputs["Emission Color"].default_value = (*e, 1)
        b.inputs["Emission Strength"].default_value = 0.8
    MAT[p] = m
    return m


x = 0
for o in list(S.objects):
    if o.name not in nomi:
        if o.type == "MESH":
            o.hide_render = True
        continue
    me = o.data
    vetri = o.name.endswith("vetri")
    col = me.color_attributes[0]
    me.materials.clear()
    ind = {}
    C = np.zeros((len(me.vertices), 4))
    if col.domain == "POINT":
        for i, d in enumerate(col.data):
            C[i] = d.color[:]
    UV = np.zeros(len(me.loops) * 2)
    me.uv_layers[1].data.foreach_get("uv", UV)
    UV = 1 - UV.reshape(-1, 2)[:, 1]
    CL = [tuple(d.color) for d in col.data]
    dom = col.domain
    nuovo = me.color_attributes.new("Tinta", "FLOAT_COLOR", "CORNER")
    for p in me.polygons:
        k = int(round(UV[p.loop_start]))
        if k not in ind:
            ind[k] = len(me.materials)
            me.materials.append(materiale(k))
        p.material_index = ind[k]
        for l in p.loop_indices:
            c = CL[l] if dom == "CORNER" else C[me.loops[l].vertex_index]
            c = [v * v for v in c[:3]]
            if k in (1, 13, 14):
                c = [a * b for a, b in zip(c, TINTA)]
            if k == 12:
                c = [0.6, 0.35, 0.25]
            if k == 15:
                c = [0.05, 0.03, 0.02]
            nuovo.data[l].color = (*c, 1)
    0 and print(o.name, {k: len([1 for p in me.polygons if p.material_index == i]) for k, i in ind.items()}, [u.name for u in me.uv_layers])
    if vetri:
        m = bpy.data.materials.new("v")
        m.use_nodes = True
        b = m.node_tree.nodes["Principled BSDF"]
        b.inputs["Alpha"].default_value = 0.25
        b.inputs["Roughness"].default_value = 0.03
        b.inputs["Base Color"].default_value = (0.02, 0.03, 0.03, 1)
        me.materials.clear()
        me.materials.append(m)
        for p in me.polygons:
            p.material_index = 0
P = np.concatenate([[o.matrix_world @ Vector(c) for c in o.bound_box] for o in S.objects if o.name in nomi])
c, r = (P.min(0) + P.max(0)) / 2, np.linalg.norm(np.ptp(P, axis=0)) / 2
bpy.ops.mesh.primitive_plane_add(size=80)
g = bpy.data.materials.new("terra")
g.use_nodes = True
g.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.18, 0.18, 0.18, 1)
bpy.context.object.data.materials.append(g)
w = bpy.data.worlds.new("w")
S.world = w
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value = (0.55, 0.68, 0.9, 1)
sole = bpy.data.lights.new("s", "SUN")
sole.energy, sole.angle = 3.0, 0.05
so = bpy.data.objects.new("s", sole)
so.rotation_euler = (0.7, 0.2, 0.9)
S.collection.objects.link(so)
cam = bpy.data.cameras.new("c")
cam.lens = 60
co = bpy.data.objects.new("c", cam)
a, e = math.radians(az), math.radians(alza)
d = dist or r * 3.6
# davanti = +Y di Blender dopo l'importazione
co.location = Vector(c) + Vector((math.sin(a) * math.cos(e), math.cos(a) * math.cos(e), math.sin(e))) * d
co.rotation_euler = (Vector(c) - co.location).to_track_quat("-Z", "Y").to_euler()
S.collection.objects.link(co)
S.camera = co
S.render.engine = "CYCLES"
S.cycles.samples = 24
S.cycles.use_denoising = False
S.cycles.device = "CPU"
S.render.resolution_x, S.render.resolution_y = L, H
S.render.image_settings.file_format = "JPEG"
S.render.filepath = fuori
S.view_settings.view_transform = "Standard"
bpy.ops.render.render(write_still=True)
