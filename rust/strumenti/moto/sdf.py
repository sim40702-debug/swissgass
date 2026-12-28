# Forme "fuse" (carter, pinze, casco, corpo del pilota): si descrivono con distanze da solidi semplici che si
# uniscono con raccordi morbidi, come nel metallo fuso o nella pelle, e poi si trasformano in una pelle di triangoli.


import bpy
import numpy as np

from forme import O, Pezzo, unita, uv_scatola, v3


# ------------------------------------------------------------------ solidi (P = punti (N,3); negativo = dentro)

def sfera(P, c, r):
    return np.linalg.norm(P - v3(c), axis=1) - r


def ellissoide(P, c, r, R=None):
    q = P - v3(c)
    if R is not None:
        q = q @ np.asarray(R)
    r = v3(r)
    k0 = np.linalg.norm(q / r, axis=1)
    k1 = np.linalg.norm(q / (r * r), axis=1)
    return k0 * (k0 - 1.0) / np.maximum(k1, 1e-9)


def capsula(P, a, b, ra, rb=None):
    """Cono con le punte tonde da a (raggio ra) a b (raggio rb)."""
    a, b = v3(a), v3(b)
    rb = ra if rb is None else rb
    ba = b - a
    t = np.clip(((P - a) @ ba) / max(float(ba @ ba), 1e-12), 0, 1)
    return np.linalg.norm(P - (a + t[:, None] * ba), axis=1) - (ra + (rb - ra) * t)


def capsula_s(P, a, b, ra, rb, x, sx, sy=1.0):
    """Come capsula ma con sezione ovale: sx = quanto e' larga lungo l'asse x, sy nell'altro verso."""
    a, b, x = v3(a), v3(b), v3(x)
    ba = b - a
    d = unita(ba)
    x = unita(x - d * np.dot(x, d))
    y = np.cross(d, x)
    t = np.clip(((P - a) @ ba) / max(float(ba @ ba), 1e-12), 0, 1)
    q = P - (a + t[:, None] * ba)
    l = np.sqrt((q @ x / sx) ** 2 + (q @ y / sy) ** 2 + (q @ d) ** 2)
    return (l - (ra + (rb - ra) * t)) * min(sx, sy, 1.0)


def scatola(P, c, m, r=0.0, R=None):
    q = P - v3(c)
    if R is not None:
        q = q @ np.asarray(R)
    q = np.abs(q) - (v3(m) / 2 - r)
    return np.linalg.norm(np.maximum(q, 0), axis=1) + np.minimum(q.max(axis=1), 0) - r


def disco(P, a, b, r, s=0.0):
    """Cilindro da a a b con spigolo tondo s."""
    a, b = v3(a), v3(b)
    h = np.linalg.norm(b - a) / 2
    d = unita(b - a)
    q = P - (a + b) / 2
    z = q @ d
    rad = np.linalg.norm(q - z[:, None] * d, axis=1)
    x, y = rad - r + s, np.abs(z) - h + s
    return np.hypot(np.maximum(x, 0), np.maximum(y, 0)) + np.minimum(np.maximum(x, y), 0) - s


def anello(P, c, n, R, r):
    n = unita(v3(n))
    q = P - v3(c)
    z = q @ n
    rad = np.linalg.norm(q - z[:, None] * n, axis=1)
    return np.hypot(rad - R, z) - r


def poligono(P2, C):
    """Distanza 2D (con segno) da un poligono C."""
    d = np.full(len(P2), 1e9)
    s = np.ones(len(P2))
    n = len(C)
    for i in range(n):
        a, b = np.asarray(C[i], float), np.asarray(C[(i + 1) % n], float)
        e, w = b - a, P2 - a
        t = np.clip((w @ e) / max(float(e @ e), 1e-15), 0, 1)
        d = np.minimum(d, np.hypot(*(w - t[:, None] * e).T))
        c1, c2 = P2[:, 1] >= a[1], P2[:, 1] < b[1]
        c3 = e[0] * w[:, 1] > e[1] * w[:, 0]
        s = np.where((c1 & c2 & c3) | (~c1 & ~c2 & ~c3), -s, s)
    return s * d


def estruso(d2, z, h, r=0.0):
    """Da distanza 2D a solido alto +-h con spigolo tondo r."""
    x, y = d2 + r, np.abs(z) - h + r
    return np.hypot(np.maximum(x, 0), np.maximum(y, 0)) + np.minimum(np.maximum(x, y), 0) - r


def unione(a, b, k=0.0):
    if k <= 0:
        return np.minimum(a, b)
    h = np.maximum(k - np.abs(a - b), 0) / k
    return np.minimum(a, b) - h * h * k * 0.25


def togli(a, b, k=0.0):
    return -unione(-a, b, k)


def interseca(a, b, k=0.0):
    return -unione(-a, -b, k)


# ------------------------------------------------------------------ dalla distanza ai triangoli

def _griglia(fn, basso, alto, voxel, lip=1.6):
    basso, alto = v3(basso), v3(alto)
    B = 8
    nb = np.ceil((alto - basso) / (voxel * B)).astype(int)
    n = nb * B + 1
    D = np.empty(n, dtype=np.float32)
    assi = [np.arange(k) for k in nb]
    I = np.stack(np.meshgrid(*assi, indexing="ij"), -1).reshape(-1, 3)
    centri = basso + (I + 0.5) * B * voxel
    dc = fn(centri)
    vicino = np.abs(dc) < voxel * B * 0.87 * lip + voxel
    segno = np.where(dc < 0, -1.0, 1.0)
    locale = np.stack(np.meshgrid(*[np.arange(B + 1)] * 3, indexing="ij"), -1).reshape(-1, 3)
    for i in np.where(~vicino)[0]:
        a = I[i] * B
        D[a[0]:a[0] + B + 1, a[1]:a[1] + B + 1, a[2]:a[2] + B + 1] = segno[i]
    attivi = np.where(vicino)[0]
    gruppo = 400
    for g in range(0, len(attivi), gruppo):
        ii = attivi[g:g + gruppo]
        P = (I[ii][:, None, :] * B + locale[None]).reshape(-1, 3) * voxel + basso
        val = fn(P).reshape(len(ii), B + 1, B + 1, B + 1)
        for i, v in zip(ii, val):
            a = I[i] * B
            D[a[0]:a[0] + B + 1, a[1]:a[1] + B + 1, a[2]:a[2] + B + 1] = v
    return D, basso


def gradiente(fn, P, e=2e-4):
    n = len(P)
    Q = np.concatenate([P + np.eye(3)[i] * s * e for i in range(3) for s in (1, -1)])
    d = fn(Q).reshape(6, n)
    return np.stack([d[0] - d[1], d[2] - d[3], d[4] - d[5]], 1) / (2 * e)


def appoggia(fn, P, passi=3, limite=0.002):
    """Spinge i punti esattamente sulla superficie."""
    for _ in range(passi):
        d = fn(P)
        g = gradiente(fn, P)
        l = np.maximum(np.linalg.norm(g, axis=1), 0.3)
        s = np.clip(d / l, -limite, limite)
        P = P - (g / l[:, None]) * s[:, None]
    return P


def reti(D, basso, voxel):
    """Superficie zero di una griglia (metodo "surface nets"): vertici e quadrilateri."""
    s = D < 0
    nx, ny, nz = D.shape
    c = [s[i:nx - 1 + i, j:ny - 1 + j, k:nz - 1 + k] for i in (0, 1) for j in (0, 1) for k in (0, 1)]
    somma = sum(x.astype(np.int8) for x in c)
    cella = (somma > 0) & (somma < 8)
    idx = np.argwhere(cella)
    num = np.full(cella.shape, -1, dtype=np.int64)
    num[cella] = np.arange(len(idx))
    acc, cnt = np.zeros((len(idx), 3)), np.zeros(len(idx))
    ang = [(i, j, k) for i in (0, 1) for j in (0, 1) for k in (0, 1)]
    val = {a: D[idx[:, 0] + a[0], idx[:, 1] + a[1], idx[:, 2] + a[2]].astype(np.float64) for a in ang}
    for a in ang:
        for asse in range(3):
            if a[asse] == 0:
                b = list(a)
                b[asse] = 1
                va, vb = val[a], val[tuple(b)]
                m = (va < 0) != (vb < 0)
                t = va[m] / (va[m] - vb[m])
                p = np.repeat(np.array(a, float)[None], m.sum(), 0)
                p[:, asse] = t
                acc[m] += p
                cnt[m] += 1
    V = basso + (idx + acc / cnt[:, None]) * voxel
    Q = []
    for asse in range(3):
        u, w = (asse + 1) % 3, (asse + 2) % 3
        sl0, sl1 = [slice(None)] * 3, [slice(None)] * 3
        sl0[asse], sl1[asse] = slice(0, -1), slice(1, None)
        a, b = s[tuple(sl0)], s[tuple(sl1)]
        taglio = np.argwhere(a != b)
        ok = (taglio[:, u] > 0) & (taglio[:, w] > 0) & (taglio[:, u] < D.shape[u] - 1) & (taglio[:, w] < D.shape[w] - 1)
        taglio = taglio[ok]
        dentro = a[tuple(taglio.T)]
        eu, ew = np.eye(3, dtype=int)[u], np.eye(3, dtype=int)[w]
        q = np.stack([num[tuple((taglio - eu - ew).T)], num[tuple((taglio - ew).T)], num[tuple(taglio.T)], num[tuple((taglio - eu).T)]], 1)
        q[~dentro] = q[~dentro][:, ::-1]
        Q.append(q)
    return V, np.concatenate(Q)


def alleggerisci(V, F, triangoli, uv=None, simmetrico=False, gruppi=None):
    """Riduce i triangoli con Blender (Decimate) tenendo la forma. F triangoli o quadrilateri."""
    me = bpy.data.meshes.new("tmp")
    me.from_pydata([tuple(p) for p in V], [], [tuple(map(int, f)) for f in F])
    if uv is not None:
        strato = me.uv_layers.new(name="UV")
        li = np.empty(len(me.loops), dtype=np.int32)
        me.loops.foreach_get("vertex_index", li)
        strato.data.foreach_set("uv", np.asarray(uv)[li].astype(np.float32).ravel())
    if gruppi is None:
        me.validate()                                 # via i triangoli doppi: manderebbero in tilt la riduzione
    if gruppi is not None:                            # a quale pezzo appartiene ogni triangolo
        for _ in range(int(max(gruppi)) + 1):
            me.materials.append(None)
        me.polygons.foreach_set("material_index", np.asarray(gruppi, dtype=np.int32))
    ob = bpy.data.objects.new("tmp", me)
    bpy.context.collection.objects.link(ob)
    ora = sum(len(p.vertices) - 2 for p in me.polygons)
    if triangoli < ora:
        mod = ob.modifiers.new("d", "DECIMATE")
        mod.ratio = triangoli / ora
        mod.use_collapse_triangulate = True
        if simmetrico:
            mod.use_symmetry = True
            mod.symmetry_axis = "Y"
    else:
        ob.modifiers.new("t", "TRIANGULATE")
    dg = bpy.context.evaluated_depsgraph_get()
    val = ob.evaluated_get(dg)
    m2 = val.to_mesh()
    m2.calc_loop_triangles()
    V2 = np.empty(len(m2.vertices) * 3)
    m2.vertices.foreach_get("co", V2)
    V2 = V2.reshape(-1, 3)
    F2 = np.empty(len(m2.loop_triangles) * 3, dtype=np.int32)
    m2.loop_triangles.foreach_get("vertices", F2)
    F2 = F2.reshape(-1, 3).astype(np.int64)
    u2 = None
    if uv is not None:
        L = np.empty(len(m2.loop_triangles) * 3, dtype=np.int32)
        m2.loop_triangles.foreach_get("loops", L)
        u = np.empty(len(m2.loops) * 2, dtype=np.float32)
        m2.uv_layers[0].data.foreach_get("uv", u)
        u2 = u.reshape(-1, 2)[L].reshape(-1, 3, 2)     # una coppia per angolo di triangolo
    g2 = None
    if gruppi is not None:
        g2 = np.empty(len(m2.loop_triangles), dtype=np.int32)
        m2.loop_triangles.foreach_get("material_index", g2)
    val.to_mesh_clear()
    bpy.data.objects.remove(ob)
    bpy.data.meshes.remove(me)
    return (V2, F2, u2) if gruppi is None else (V2, F2, u2, g2)


def fondi(fn, basso, alto, voxel, triangoli, mat, organico=False, angolo=32.0, lip=1.6, tinta=None, simmetrico=False):
    """Dalla distanza `fn` a un Pezzo leggero. organico=True: normali prese dalla forma vera (pelle, casco)."""
    if O.lod == 1:
        voxel, triangoli = voxel * 1.4, triangoli * 0.24
    elif O.lod >= 2:
        voxel, triangoli = voxel * 2.0, triangoli * 0.05
    D, b = _griglia(fn, basso, alto, voxel, lip)
    V, Q = reti(D, b, voxel)
    V = appoggia(fn, V, 3, voxel)
    V, F, _ = alleggerisci(V, Q, int(max(triangoli, 24)), simmetrico=simmetrico)
    V = appoggia(fn, V, 2, voxel * 0.5)
    N = unita(gradiente(fn, V, 6e-4)) if organico else None
    p = Pezzo(V, F, mat, uv_scatola(V, F), None if tinta is None else tinta(V), angolo, N)
    return p


