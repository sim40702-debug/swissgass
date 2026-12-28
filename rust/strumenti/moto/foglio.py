# Apre le superfici del pilota su un foglio piano: poche zone grandi (davanti/dietro, dentro/fuori), poi Blender le stende.

import math

import bpy
import numpy as np
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components


def lati_comuni(F):
    """Coppie di triangoli che condividono un lato: (t1, t2)."""
    e = np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]])
    t = np.tile(np.arange(len(F)), 3)
    e.sort(axis=1)
    o = np.lexsort((e[:, 1], e[:, 0]))
    e, t = e[o], t[o]
    u = np.nonzero((e[1:] == e[:-1]).all(axis=1))[0]
    return t[u], t[u + 1]


def zone(V, F, etichette, minimo, giri=6):
    """Pulisce le etichette: confini lisci, niente zone minuscole, ogni zona in un pezzo solo."""
    a, b = lati_comuni(F)
    n = len(F)
    L = np.unique(etichette, return_inverse=True)[1].reshape(-1)
    for _ in range(giri):
        k = L.max() + 1
        C = coo_matrix((np.ones(len(a) * 2 + n) * np.r_[np.ones(len(a) * 2), np.full(n, 0.9)], (np.r_[a, b, np.arange(n)], np.r_[L[b], L[a], L])), shape=(n, k)).tocsr()
        L = np.asarray(C.argmax(axis=1)).reshape(-1)
    for _ in range(40):
        ok = L[a] == L[b]
        nc, comp = connected_components(coo_matrix((np.ones(ok.sum()), (a[ok], b[ok])), shape=(n, n)), directed=False)
        misura = np.bincount(comp)
        piccole = np.nonzero(misura < minimo)[0]
        if len(piccole) == 0:
            return comp
        ca, cb = comp[a], comp[b]
        m = ca != cb
        X = coo_matrix((np.ones(m.sum() * 2), (np.r_[ca[m], cb[m]], np.r_[cb[m], ca[m]])), shape=(nc, nc)).tocsr()
        nuovo = np.arange(nc)
        fatto = False
        for p in piccole[np.argsort(misura[piccole])]:
            riga = X.getrow(p)
            if riga.nnz == 0 or nuovo[p] != p:
                continue
            q = riga.indices[riga.data.argmax()]
            if nuovo[q] == p:
                continue
            nuovo[p] = nuovo[q]
            fatto = True
        for _ in range(8):
            nuovo = nuovo[nuovo]
        L = nuovo[comp]
        if not fatto:
            return comp
    return comp


def stendi(V, F, zona):
    """UV (per angolo) con cuciture ai confini delle zone."""
    me = bpy.data.meshes.new("foglio")
    me.from_pydata(V.tolist(), [], F.tolist())
    me.uv_layers.new(name="UV")
    chi = {}
    for i, f in enumerate(F.tolist()):
        for x, y in ((0, 1), (1, 2), (2, 0)):
            chi.setdefault((min(f[x], f[y]), max(f[x], f[y])), []).append(zona[i])
    for e in me.edges:
        z = chi.get(tuple(sorted(e.vertices)), [0, 1])
        e.use_seam = len(z) != 2 or z[0] != z[1]
    ob = bpy.data.objects.new("foglio", me)
    bpy.context.collection.objects.link(ob)
    for o in bpy.context.selected_objects:
        o.select_set(False)
    bpy.context.view_layer.objects.active = ob
    ob.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.unwrap(method="ANGLE_BASED", fill_holes=True, correct_aspect=False, margin=0.0)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.uv.pack_islands(rotate=True, scale=True, margin_method="FRACTION", margin=0.0016, shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")
    uv = np.empty(len(me.loops) * 2, dtype=np.float32)
    me.uv_layers[0].data.foreach_get("uv", uv)
    bpy.data.objects.remove(ob)
    bpy.data.meshes.remove(me)
    return uv.reshape(-1, 3, 2).astype(np.float64)


def direzione(N, R=None):
    """A quale delle 6 direzioni guarda ogni normale (0-5)."""
    if R is not None:
        N = N @ R
    a = np.argmax(np.abs(N), axis=1)
    return a * 2 + (N[np.arange(len(N)), a] > 0)
