# Anteprime dei .glb finali con Cycles (senza scheda video).
#   blender -b -t 2 -P anteprima.py -- <cartella glb> <cartella uscita> vista[,vista...] [campioni] [lod] [cielo.hdr] [900x600]
#   altre opzioni: --veicolo <id> (gli altri veicoli, pilota messo in posa dal json), --senza-pilota, --solo-pilota,
#                  --sterzo gradi, --prefisso nome_
import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

A = sys.argv[sys.argv.index("--") + 1:]
CART, USC, VISTE = Path(A[0]), Path(A[1]), A[2].split(",")
CAMP = int(A[3]) if len(A) > 3 else 32
LOD = A[4] if len(A) > 4 else "0"
CIELO = A[5] if len(A) > 5 and A[5] else None
RIS = A[6] if len(A) > 6 else "600x400"

def opz(n, d):
    return A[A.index(n) + 1] if n in A else d


VEIC, PREF = opz("--veicolo", "sm450"), opz("--prefisso", "")
PILOTA = CART.parent / "moto" / "pilota.glb" if CART.name == "auto" else CART / "pilota.glb"
if not PILOTA.exists():
    PILOTA = Path(__file__).resolve().parents[2] / "risorse" / "moto" / "pilota.glb"
bpy.ops.wm.read_factory_settings(use_empty=True)
if "--solo-pilota" not in A:
    bpy.ops.import_scene.gltf(filepath=str(CART / (VEIC + ".glb")))
if "--senza-pilota" not in A and PILOTA.exists():
    bpy.ops.import_scene.gltf(filepath=str(PILOTA))
    if VEIC != "sm450":                            # mette lo scheletro nella posa scritta nel json del veicolo
        nuove = json.load(open(CART / (VEIC + ".json")))["pilota"]["ossa"]
        vecchie = json.load(open(PILOTA.parent / "sm450.json"))["pilota"]["ossa"]
        ad = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))       # assi del gioco -> Blender

        def mat(o):
            x, y, z, w = o["rotazione_mondo"]
            from mathutils import Quaternion
            return Matrix.Translation(o["inizio"]) @ Quaternion((w, x, y, z)).to_matrix().to_4x4()
        arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
        inv = arm.matrix_world.inverted()
        for n, o in nuove.items():
            pb = arm.pose.bones[n]
            delta = ad @ mat(o) @ mat(vecchie[n]).inverted() @ ad.inverted()
            pb.matrix = inv @ delta @ arm.matrix_world @ pb.bone.matrix_local
            bpy.context.view_layer.update()
if "--sterzo" in A:
    from mathutils import Quaternion
    for n in ("sterzo", "sterzo_as", "sterzo_ad"):
        if n in bpy.data.objects:
            o = bpy.data.objects[n]
            o.rotation_mode = "QUATERNION"
            o.rotation_quaternion = o.rotation_quaternion @ Quaternion((0, 0, 1), math.radians(float(opz("--sterzo", 0))))
for o in list(bpy.data.objects):
    if "_lod" in o.name and not o.name.split(".")[0].endswith("_lod" + LOD):
        bpy.data.objects.remove(o)
    elif o.name.startswith("Icosphere"):
        bpy.data.objects.remove(o)
# Il colore dei vertici (tinta x ombra) moltiplica il colore di base come fa il gioco
for m in bpy.data.materials:
    if not m.use_nodes:
        continue
    nt = m.node_tree
    p = next((n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"), None)
    if p is None:
        continue
    b = p.inputs["Base Color"]
    if any(n.type == "VERTEX_COLOR" for n in nt.nodes):
        continue
    v = nt.nodes.new("ShaderNodeVertexColor")
    x = nt.nodes.new("ShaderNodeMix")
    x.data_type, x.blend_type = "RGBA", "MULTIPLY"
    x.inputs["Factor"].default_value = 1.0
    if b.links:
        nt.links.new(b.links[0].from_socket, x.inputs[6])
    else:
        x.inputs[6].default_value = b.default_value
    nt.links.new(v.outputs["Color"], x.inputs[7])
    nt.links.new(x.outputs[2], b)

sc = bpy.context.scene
sc.render.engine = "CYCLES"
sc.cycles.samples = CAMP
sc.cycles.use_denoising = False
try:
    sc.cycles.use_denoising = True
    sc.cycles.denoiser = "OPENIMAGEDENOISE"
except Exception:
    sc.cycles.use_denoising = False
sc.cycles.max_bounces = 5
sc.cycles.sample_clamp_indirect = 4
sc.render.threads_mode = "FIXED"
sc.render.threads = 2
sc.render.resolution_x, sc.render.resolution_y = map(int, RIS.split("x"))
sc.view_settings.view_transform = "Filmic"
sc.view_settings.look = "Medium High Contrast"
sc.view_settings.exposure = 0.45
w = bpy.data.worlds.new("Cielo")
sc.world = w
w.use_nodes = True
bg = w.node_tree.nodes["Background"]
if CIELO:
    t = w.node_tree.nodes.new("ShaderNodeTexEnvironment")
    t.image = bpy.data.images.load(CIELO)
    # il sole vero lo fa la luce "Sole": qui lo taglio, cosi' l'immagine ha poca grana
    m = w.node_tree.nodes.new("ShaderNodeVectorMath")
    m.operation = "MINIMUM"
    m.inputs[1].default_value = (3.0, 3.0, 3.0)
    w.node_tree.links.new(t.outputs[0], m.inputs[0])
    w.node_tree.links.new(m.outputs[0], bg.inputs["Color"])
    bg.inputs["Strength"].default_value = 0.8
else:
    t = w.node_tree.nodes.new("ShaderNodeTexSky")
    t.sun_elevation, t.sun_rotation = math.radians(42), math.radians(130)
    w.node_tree.links.new(t.outputs[0], bg.inputs["Color"])
    bg.inputs["Strength"].default_value = 0.075
l = bpy.data.lights.new("Sole", "SUN")
l.energy, l.angle = 2.6, math.radians(1.2)
s = bpy.data.objects.new("Sole", l)
s.rotation_euler = Vector((-0.75, 0.55, 0.95)).to_track_quat("Z", "Y").to_euler()      # sole da davanti a sinistra
sc.collection.objects.link(s)
me = bpy.data.meshes.new("Terra")
me.from_pydata([(-30, -30, 0), (30, -30, 0), (30, 30, 0), (-30, 30, 0)], [], [(0, 1, 2, 3)])
mt = bpy.data.materials.new("Asfalto")
mt.use_nodes = True
mt.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.09, 0.09, 0.093, 1)
mt.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.9
me.materials.append(mt)
sc.collection.objects.link(bpy.data.objects.new("Terra", me))

# In Blender, dopo l'importazione: avanti = +Y, destra = +X, su = +Z; origine a meta' passo.
INQ = {   # posizione, punto guardato, lente (mm)
    "davanti": ((-2.7, 3.1, 1.35), (0, 0.02, 0.72), 70), "dietro": ((2.3, -3.4, 1.45), (0, -0.05, 0.72), 70),
    "lato_s": ((-5.2, 0.05, 0.95), (0, 0.02, 0.68), 85), "lato_d": ((5.2, 0.05, 0.95), (0, 0.02, 0.68), 85),
    "motore_d": ((1.25, 0.75, 0.75), (0, 0.12, 0.48), 55), "motore_s": ((-1.25, 0.65, 0.70), (0, 0.08, 0.46), 55),
    "ruota_d": ((-1.0, 1.75, 0.65), (0, 0.72, 0.38), 60), "ruota_p": ((-1.0, -1.65, 0.75), (0, -0.70, 0.42), 55),
    "manubrio": ((-0.50, -0.55, 1.75), (0, 0.28, 1.05), 45), "muso": ((-0.75, 2.2, 1.15), (0, 0.55, 0.90), 65),
    "coda": ((0.9, -2.0, 1.25), (0, -0.65, 0.82), 60), "scia": ((0.0, -4.5, 1.9), (0, 0, 0.85), 60),
    "alto": ((-1.4, -0.4, 2.6), (0, 0.1, 0.8), 55),
    "pilota_d": ((-2.6, 3.0, 1.75), (0, 0.05, 1.02), 62), "pilota_p": ((2.4, -3.2, 1.85), (0, 0.0, 1.02), 62), "pilota_s": ((-5.0, 0.0, 1.2), (0, 0.05, 0.98), 72),
    "casco": ((-0.85, 1.25, 1.75), (0, 0.20, 1.58), 60), "mano": ((-0.95, 0.95, 1.50), (-0.30, 0.25, 1.14), 60), "schiena": ((0.7, -1.7, 1.9), (0, 0.0, 1.35), 55), "stivale": ((-1.2, 0.5, 0.75), (-0.2, 0.17, 0.50), 60),
    "scarpa": ((-0.95, 0.75, 0.62), (-0.21, 0.13, 0.52), 75), "scarpa_d": ((-0.75, -0.45, 0.60), (-0.21, 0.13, 0.52), 60),
    "torso": ((-0.9, 1.5, 1.55), (0, 0.1, 1.25), 50), "copertina": ((-3.0, 3.3, 1.05), (0, 0.03, 0.88), 70),
}
cam = bpy.data.objects.new("Cam", bpy.data.cameras.new("Cam"))
sc.collection.objects.link(cam)
sc.camera = cam
cam.data.clip_start = 0.02
if "--luce" in A:                                   # lampada vicino alla camera, per gli interni
    lp = bpy.data.objects.new("Lampada", bpy.data.lights.new("Lampada", "POINT"))
    lp.data.energy, lp.data.shadow_soft_size = float(opz("--luce", 12)), 0.12
    sc.collection.objects.link(lp)
sc.render.image_settings.file_format = "JPEG"
sc.render.image_settings.quality = 90
# auto: stesse regole, piu' lontano
INQ.update({
    "a_davanti": ((-4.6, 5.6, 1.75), (0, 0.15, 0.55), 70), "a_dietro": ((4.4, -5.8, 1.9), (0, -0.15, 0.6), 70), "a_lato": ((-9.0, 0.0, 1.0), (0, 0.0, 0.62), 75),
    "a_muso": ((-1.5, 4.6, 0.95), (-0.25, 1.9, 0.5), 60), "a_coda": ((1.4, -4.3, 1.1), (0.15, -2.0, 0.6), 60), "a_fronte": ((0.0, 8.0, 0.9), (0, 0, 0.6), 80), "a_retro": ((0.0, -8.0, 0.95), (0, 0, 0.62), 80),
    "a_alto": ((-3.6, 0.6, 5.0), (0, 0.1, 0.5), 55), "a_ruota": ((-2.4, 2.0, 0.55), (-0.76, 1.27, 0.32), 75), "a_interni": ((-0.95, -0.55, 1.45), (-0.10, 0.75, 0.78), 26),
    "a_volante": ((-0.38, -0.28, 1.12), (-0.30, 0.8, 0.86), 22), "a_porta": ((-3.0, -0.6, 1.25), (-0.8, 0.2, 0.7), 60), "a_sotto": ((-3.0, 2.0, -1.2), (0, 0, 0.3), 40),
    "a_faro": ((-1.6, 2.9, 0.95), (-0.62, 1.95, 0.62), 75), "guida": ((-0.38, 0.05, 1.14), (-0.30, 1.0, 0.92), 18), "dentro": ((0.30, -0.35, 1.18), (-0.30, 0.55, 0.62), 18),
    "foglio_d": ((-2.55, 2.95, 1.40), (0, 0.04, 0.80), 49), "foglio_p": ((2.35, -2.95, 1.45), (0, -0.02, 0.58), 57),
    "vista_casco": ((0.0, 0.06, 1.55), (0, 0.9, 0.95), 24), "serbatoio": ((-1.3, 0.35, 1.45), (0, 0.08, 0.90), 60), "tre": ((-1.9, 2.2, 1.25), (0, 0.10, 0.62), 50), "tre_p": ((-1.9, -2.1, 1.35), (0, -0.10, 0.62), 50),
})
for v in VISTE:
    pos, g, lente = INQ[v]
    cam.location = pos
    if "--luce" in A:
        lp.location = Vector(pos) + Vector((0.05, 0, 0.08))
    cam.data.lens = lente
    bpy.data.objects["Terra"].hide_render = pos[2] < 0
    cam.rotation_euler = (Vector(g) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
    sc.render.filepath = str(USC / (PREF + v + ".jpg"))
    bpy.ops.render.render(write_still=True)
    print("fatto", v, flush=True)
