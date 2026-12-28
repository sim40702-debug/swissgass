# Pannelli veri ritagliati su una forma continua.
#
# La carrozzeria si descrive con una funzione (negativa dentro, positiva fuori, come in sdf.py). Ogni pannello e' un
# contorno disegnato su una "carta" (di lato, dall'alto, da davanti, in giro): i punti si proiettano sulla forma, il bordo
# si ripiega in dentro e tra due pannelli vicini resta la fuga. Le normali vengono dalla forma vera: riflessi puliti.

import math

import numpy as np
from scipy.interpolate import CubicSpline, PchipInterpolator, RectBivariateSpline
from scipy.ndimage import map_coordinates, spline_filter

import sdf
from forme import (O, Pezzo, area2, dentro, distanza_contorno, infittisci, pulisci, raccorda, specchio, strisce, triangola, unita, v3)


# ------------------------------------------------------------------ funzioni per disegnare forme

def liscio(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def curva(punti, dolce=True):
    """Curva y(x) morbida per punti dati; fuori resta costante."""
    p = np.array(sorted(punti), float)
    c = PchipInterpolator(p[:, 0], p[:, 1]) if dolce else CubicSpline(p[:, 0], p[:, 1], bc_type="natural")
    a, b = p[0, 0], p[-1, 0]
    return lambda x: c(np.clip(x, a, b))


def tabella(xs, zs, W):
    """Superficie morbida data per righe (una per x) e colonne (una per z)."""
    xs, zs, W = np.array(xs, float), np.array(zs, float), np.array(W, float)
    s = RectBivariateSpline(xs, zs, W, kx=min(3, len(xs) - 1), ky=min(3, len(zs) - 1))
    return lambda x, z: s.ev(np.clip(x, xs[0], xs[-1]), np.clip(z, zs[0], zs[-1]))


class Sagoma:
    """Distanza da un contorno 2D, veloce (griglia) e morbida."""

    def __init__(self, C, passo=0.004, margine=0.25):
        C = np.asarray(C, float)
        self.p, self.o = passo, C.min(axis=0) - margine
        n = np.ceil((C.max(axis=0) + margine - self.o) / passo).astype(int) + 1
        g = np.stack(np.meshgrid(np.arange(n[0]), np.arange(n[1]), indexing="ij"), -1).reshape(-1, 2) * passo + self.o
        self.D = spline_filter(sdf.poligono(g, C).reshape(n), order=3)

    def __call__(self, a, b):
        q = np.stack([(np.asarray(a) - self.o[0]) / self.p, (np.asarray(b) - self.o[1]) / self.p])
        return map_coordinates(self.D, q, order=3, mode="nearest", prefilter=False)


def angolo_tondo(a, b, r):
    """Dentro ad a e dentro a b, con lo spigolo tondo di raggio r (r puo' variare)."""
    x, y = a + r, b + r
    return np.hypot(np.maximum(x, 0), np.maximum(y, 0)) + np.minimum(np.maximum(x, y), 0) - r


def cuscino(P, sag, largo, r):
    """Forma con una sagoma di lato e una mezza larghezza (funzione di x e z), spigoli tondi."""
    return angolo_tondo(sag(P[:, 0], P[:, 2]), np.abs(P[:, 1]) - largo(P[:, 0], P[:, 2]), r)


# ------------------------------------------------------------------ carte

class Carta:
    """segno = +1 se il verso antiorario della carta e' antiorario anche visto da fuori."""
    def __init__(self, raggi, inv, segno):
        self.raggi, self.inv, self.segno = raggi, inv, segno


def lato(l=1, y0=1.2, y1=0.0):
    """(x, z): si guarda il fianco sinistro (l = 1) o destro."""
    return Carta(lambda q: (np.column_stack([q[:, 0], np.full(len(q), l * y0), q[:, 1]]), np.tile([0.0, -l, 0.0], (len(q), 1)), y0 - y1), lambda P: P[:, [0, 2]], -l)


def sopra(z0=2.0, z1=0.0):
    """(x, y): dall'alto."""
    return Carta(lambda q: (np.column_stack([q[:, 0], q[:, 1], np.full(len(q), z0)]), np.tile([0.0, 0, -1.0], (len(q), 1)), z0 - z1), lambda P: P[:, [0, 1]], 1)


def sotto(z0=-0.2, z1=1.0):
    return Carta(lambda q: (np.column_stack([q[:, 0], q[:, 1], np.full(len(q), z0)]), np.tile([0.0, 0, 1.0], (len(q), 1)), z1 - z0), lambda P: P[:, [0, 1]], -1)


def fronte(x0=5.0, x1=0.0, verso=1):
    """(y, z): da davanti (verso = 1) o da dietro (verso = -1)."""
    return Carta(lambda q: (np.column_stack([np.full(len(q), x0), q[:, 0], q[:, 1]]), np.tile([-float(verso), 0, 0], (len(q), 1)), abs(x0 - x1)), lambda P: P[:, [1, 2]], verso)


def giro_z(cx, raggio, verso=1, fuori=3.0):
    """(arco, z): si gira attorno a un asse verticale in x = cx. Per i musi e le code. arco = angolo * raggio, + = sinistra."""
    def raggi(q):
        a = q[:, 0] / raggio
        d = np.column_stack([verso * np.cos(a), np.sin(a), np.zeros(len(q))])
        return np.column_stack([np.full(len(q), cx), np.zeros(len(q)), q[:, 1]]) + d * fuori, -d, fuori
    return Carta(raggi, lambda P: np.column_stack([np.arctan2(P[:, 1], verso * (P[:, 0] - cx)) * raggio, P[:, 2]]), verso)


def giro_x(yc, zc, raggio, l=1, fuori=2.0):
    """(x, arco): si gira attorno a un asse lungo la macchina. Per fiancate che diventano tetto. arco 0 = orizzontale."""
    def raggi(q):
        a = q[:, 1] / raggio
        d = np.column_stack([np.zeros(len(q)), l * np.cos(a), np.sin(a)])
        return np.column_stack([q[:, 0], np.full(len(q), l * yc), np.full(len(q), zc)]) + d * fuori, -d, fuori
    return Carta(raggi, lambda P: np.column_stack([P[:, 0], np.arctan2(P[:, 2] - zc, l * P[:, 1] - yc) * raggio]), -l)


def proietta(fn, carta, q, passi=56):
    """Primo punto della forma lungo i raggi della carta (chi manca il bersaglio si ferma dove passa piu' vicino)."""
    q = np.asarray(q, float).reshape(-1, 2)
    if len(q) == 0:
        return np.zeros((0, 3))
    o, d, L = carta.raggi(q)
    t = np.linspace(0, L, passi)
    F = np.empty((len(q), passi))
    for i in range(0, passi, 8):
        tt = t[i:i + 8]
        P = (o[:, None] + d[:, None] * tt[None, :, None]).reshape(-1, 3)
        F[:, i:i + 8] = fn(P).reshape(len(q), len(tt))
    neg = F < 0
    colpito = neg.any(axis=1)
    k = np.where(colpito, np.argmax(neg, axis=1), np.argmin(F, axis=1))
    a, b = t[np.maximum(k - 1, 0)], t[k]
    for _ in range(18):
        m = (a + b) / 2
        dentro_ = fn(o + d * m[:, None]) < 0
        a, b = np.where(dentro_, a, m), np.where(dentro_, m, b)
    r = np.where(colpito, (a + b) / 2, t[k])
    return o + d * r[:, None]


def normale(fn, P):
    return unita(sdf.gradiente(fn, P, 7e-4)) if len(P) else np.zeros((0, 3))


def _griglia(anelli, p):
    C = anelli[0]
    (x0, z0), (x1, z1) = C.min(axis=0), C.max(axis=0)
    gx, gz = np.meshgrid(np.arange(x0 + p * 0.3, x1, p), np.arange(z0 + p * 0.3, z1, p * 0.866))
    gx = gx + (np.arange(gx.shape[0]) % 2)[:, None] * p / 2
    g = np.stack([gx.ravel(), gz.ravel()], 1)
    g = g[dentro(g, C)]
    for i, h in enumerate(anelli):
        if not len(g):
            break
        if i:
            g = g[~dentro(g, h)]
        g = g[distanza_contorno(g, h) > p * 0.5]
    return g


def sfoltisci(C, tol):
    """Toglie da un contorno chiuso i punti che non servono (Douglas-Peucker)."""
    C = np.asarray(C, float)
    n = len(C)
    if n < 8:
        return C
    tieni = np.zeros(n, bool)
    a = int(np.argmax(np.linalg.norm(C - C[0], axis=1)))
    tieni[[0, a]] = True
    pila = [(0, a), (a, n)]
    while pila:
        i, j = pila.pop()
        if j - i < 2:
            continue
        p, q = C[i], C[j % n]
        e = q - p
        l = np.linalg.norm(e)
        P = C[i + 1:j]
        d = np.linalg.norm(P - p, axis=1) if l < 1e-9 else np.abs((P[:, 0] - p[0]) * e[1] - (P[:, 1] - p[1]) * e[0]) / l
        k = int(np.argmax(d))
        if d[k] > tol:
            tieni[i + 1 + k] = True
            pila += [(i, i + 1 + k), (i + 1 + k, j)]
    return C[tieni] if tieni.sum() >= 4 else C


def triangola_con(anelli, interni, linee):
    """Come forme.triangola ma con linee in piu' che i triangoli devono rispettare. linee = [(punti, chiusa)]."""
    from mathutils.geometry import delaunay_2d_cdt
    P, lati, base = [], [], 0
    for c in anelli:
        k = len(c)
        lati += [(base + i, base + (i + 1) % k) for i in range(k)]
        P.append(c)
        base += k
    for c, chiusa in linee:
        k = len(c)
        lati += [(base + i, base + (i + 1) % k) for i in range(k if chiusa else k - 1)]
        P.append(c)
        base += k
    if len(interni):
        P.append(interni)
    Q = np.concatenate(P)
    vv, _, ff, ov, _, _ = delaunay_2d_cdt([tuple(map(float, q)) for q in Q], lati, [], 0, 1e-6)
    V = np.array([(q[0], q[1]) for q in vv])
    F = np.array([list(f) for f in ff if len(f) == 3], dtype=np.int64).reshape(-1, 3)
    m = V[F].mean(axis=1)
    ok = dentro(m, anelli[0])
    for c in anelli[1:]:
        ok &= ~dentro(m, c)
    F = F[ok]
    a, b, c = V[F[:, 0]], V[F[:, 1]], V[F[:, 2]]
    s = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
    F, s = F[np.abs(s) > 1e-12], s[np.abs(s) > 1e-12]
    F[s < 0] = F[s < 0][:, ::-1]
    dove = np.full(len(V), -1)
    for i, o in enumerate(ov):
        if len(o):
            dove[i] = min(o)
    extra = np.where(dove < 0)[0]
    if len(extra):
        dove[extra] = len(Q) + np.arange(len(extra))
        Q = np.vstack([Q, V[extra]])
    return Q, dove[F]


def pannello(fn, carta, contorno, mat, spessore=0.003, bordo=0.004, fuga=0.0, passo=0.02, fori=(), pieghe=(), retro=True, uv_fn=None,
             alza=0.0, liscia=True, fondo=None, zone=(), mat_retro=None):
    """Pannello ritagliato sulla forma. contorno e fori in coordinate della carta. fuga = quanto si ritira dal contorno.
    pieghe = linee dove la forma ha uno spigolo. zone = [(contorno, materiale)]: parti dello stesso pannello verniciate di un
    altro colore (nessuna sovrapposizione). fondo = profondita' del risvolto del bordo. Restituisce una lista di pezzi."""
    f = passo / (0.19 if O.lod == 2 else max(O.q, 0.22))
    if O.lod == 2:                                     # da lontano niente buchi: li copre vasca() con una macchia piatta
        fori = ()
    anelli = []
    for i, c in enumerate([contorno, *fori]):
        if O.lod:
            c = sfoltisci(c, 0.0045 if O.lod == 2 else 0.0008)
        c = infittisci(np.asarray(c, float), f * 0.9)
        if (area2(c) < 0) == (i == 0):
            c = c[::-1]
        anelli.append(c)
    nb = O.n(3, 1)
    giu = fondo if fondo is not None else spessore + bordo * 0.4
    ultimi, ultimi3, F_giri = [], [], []
    if O.lod == 2:                                     # da lontano basta la faccia: niente bordo ripiegato
        bordo = 0.001
    for c in anelli:
        P0 = proietta(fn, carta, c)
        N0 = normale(fn, P0)
        T0 = unita(np.roll(P0, -1, axis=0) - np.roll(P0, 1, axis=0))
        I = carta.segno * unita(np.cross(N0, T0))
        giri, norm = [P0 + I * fuga - N0 * giu], [-I]
        for t in np.linspace(0, 1, nb + 1):
            a = t * math.pi / 2
            d = fuga + bordo * (1 - math.cos(a))
            Q = P0 + I * d
            for _ in range(2):
                Q = Q - N0 * np.clip(fn(Q), -0.02, 0.02)[:, None]
            giri.append(Q - N0 * bordo * (1 - math.sin(a)))
            norm.append(unita(N0 * math.sin(a) - I * math.cos(a)))
        norm[-1] = normale(fn, giri[-1])
        k = len(c)
        s = strisce(len(giri), k)
        F_giri.append((np.concatenate(giri), np.concatenate(norm), s if carta.segno > 0 else s[:, ::-1]))
        ultimi.append(carta.inv(giri[-1]))
        ultimi3.append(giri[-1])

    def interno(q, d):
        ok = dentro(q, ultimi[0]) & (distanza_contorno(q, ultimi[0]) > d)
        for h in ultimi[1:]:
            ok &= ~dentro(q, h) & (distanza_contorno(q, h) > d)
        return ok
    g = _griglia(ultimi, f)
    linee, fitti = [], []
    e = 0.0045 if O.lod == 0 else 0.0
    for l in pieghe:
        if O.lod == 2:
            break
        l = infittisci(np.asarray(l, float), f * 0.8, chiusa=False)
        t = unita(np.gradient(l, axis=0))
        n = np.column_stack([-t[:, 1], t[:, 0]])
        for d in ((-e, 0, e) if e else (0,)):
            fitti.append((l + n * d)[interno(l + n * d, 0.002)])
    for c, _ in zone:
        if O.lod:
            c = sfoltisci(c, 0.0045 if O.lod == 2 else 0.0008)
        c = infittisci(np.asarray(c, float), f * 0.8)
        fitti.append(c)
        linee.append((c, True))
    if fitti and len(g):
        from scipy.spatial import cKDTree
        v = np.concatenate(fitti)
        if len(v):
            g = g[cKDTree(v).query(g)[0] > f * 0.42]
    pp = [q for q in (fitti[:len(fitti) - len(zone)] if zone else fitti) if len(q)]
    if linee or pp:
        q2, tri = triangola_con(ultimi, np.concatenate([g] + pp) if len(g) or pp else g, linee)
    else:
        q2, tri = triangola(ultimi, g)
    n0 = sum(map(len, ultimi))
    P = np.concatenate(ultimi3 + [proietta(fn, carta, q2[n0:])])
    Nt = normale(fn, P)
    m = q2[tri].mean(axis=1)
    quale = np.zeros(len(tri), int)
    for i, (c, _) in enumerate(zone):
        quale[dentro(m, np.asarray(c, float))] = i + 1
    tri = tri if carta.segno > 0 else tri[:, ::-1]
    fuori = []

    def aggiungi(V, F, N, M):
        if len(F) == 0:
            return
        if alza:
            V = V + N * alza
        usati, inv = np.unique(F, return_inverse=True)
        V, N, F = V[usati], N[usati], inv.reshape(-1, 3)
        fuori.append(pulisci(Pezzo(V, F, M, V[:, [0, 2]] if uv_fn is None else uv_fn(V), None, 40.0, N if liscia else None)))
    for i, M in enumerate([mat] + [z[1] for z in zone]):
        if i:
            aggiungi(P, tri[quale == i], Nt, M)
    V, N, T, base = [P], [Nt], [tri[quale == 0]], len(P)
    if zone:                                           # il bordo prende il colore della zona che tocca
        per = [[] for _ in range(len(zone) + 1)]
        for (p, n, s), an, c3 in zip(F_giri, anelli, ultimi):
            k = len(an)
            z = np.zeros(k, int)
            t = unita(np.roll(c3, -1, axis=0) - np.roll(c3, 1, axis=0))
            dentro_ = c3 + np.column_stack([-t[:, 1], t[:, 0]]) * 0.0012
            for i, (c, _) in enumerate(zone):
                z[dentro(dentro_, np.asarray(c, float))] = i + 1
            col = z[s % k]
            r = np.where(col[:, 0] == col[:, 1], col[:, 0], np.where(col[:, 1] == col[:, 2], col[:, 1], col[:, 2]))
            for i in range(1, len(zone) + 1):
                aggiungi(p, s[r == i], n, zone[i - 1][1])
            V.append(p)
            N.append(n)
            T.append(s[r == 0] + base)
            base += len(p)
        del per
    else:
        for p, n, s in F_giri:
            V.append(p)
            N.append(n)
            T.append(s + base)
            base += len(p)
    if retro and (O.lod < 2 or mat_retro):
        q3, t3 = triangola([carta.inv(r[0][:len(c)]) for r, c in zip(F_giri, anelli)], _griglia(anelli, f * 1.8))
        m = sum(map(len, anelli))
        p = proietta(fn, carta, q3[m:])
        P = np.concatenate([r[0][:len(c)] for r, c in zip(F_giri, anelli)] + [p - normale(fn, p) * giu])
        Nr, t3 = -normale(fn, P), (t3[:, ::-1] if carta.segno > 0 else t3)
        if mat_retro:
            aggiungi(P, t3, Nr, mat_retro)
        else:
            V.append(P)
            N.append(Nr)
            T.append(t3 + base)
    aggiungi(np.concatenate(V), np.concatenate(T), np.concatenate(N), mat)
    return fuori


def adesivo(fn, carta, contorno, mat, alza=0.0005, passo=0.02, fori=(), uv_fn=None):
    """Striscia sottile appoggiata sulla forma (vernice di un altro colore)."""
    f = passo / (0.19 if O.lod == 2 else max(O.q, 0.22))
    if O.lod == 1:
        alza = alza * 3
    elif O.lod == 2:
        alza = 0.004
    an = []
    for i, c in enumerate([contorno, *fori]):
        c = infittisci(np.asarray(c, float), f)
        an.append(c[::-1] if (area2(c) < 0) == (i == 0) else c)
    q, tri = triangola(an, _griglia(an, f))
    P = proietta(fn, carta, q)
    N = normale(fn, P)
    return pulisci(Pezzo(P + N * alza, tri if carta.segno > 0 else tri[:, ::-1], mat, P[:, [0, 2]] if uv_fn is None else uv_fn(q), None, 60, N))


def lettere(testo, alto, font="InterDisplay-BlackItalic.otf", largo=1.0):
    """Scritta come triangoli piatti, alta `alto` metri, centrata in 0."""
    import bpy
    from pathlib import Path
    cu = bpy.data.curves.new("t", "FONT")
    f = Path("/usr/share/fonts/opentype/inter") / font
    if f.exists():
        cu.font = bpy.data.fonts.load(str(f), check_existing=True)
    cu.body, cu.size, cu.resolution_u = testo, alto / 0.727, 3 if O.lod == 0 else 1
    ob = bpy.data.objects.new("t", cu)
    bpy.context.collection.objects.link(ob)
    me = ob.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    me.calc_loop_triangles()
    P = np.array([v.co[:2] for v in me.vertices])
    F = np.array([t.vertices[:] for t in me.loop_triangles])
    bpy.data.objects.remove(ob)
    bpy.data.curves.remove(cu)
    P = P - (P.min(axis=0) + P.max(axis=0)) / 2
    a, b, c = P[F[:, 0]], P[F[:, 1]], P[F[:, 2]]
    s = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
    F[s < 0] = F[s < 0][:, ::-1]
    return P * [largo, 1], F


def spezza(P, F, lungo):
    """Divide i triangoli con lati lunghi, cosi' seguono le curve."""
    for _ in range(6):
        L = np.stack([np.linalg.norm(P[F[:, i]] - P[F[:, (i + 1) % 3]], axis=1) for i in range(3)], 1)
        if L.max() <= lungo:
            break
        m = {}
        P = list(P)
        nuovi = []
        def mezzo(a, b):
            k = (min(a, b), max(a, b))
            if k not in m:
                m[k] = len(P)
                P.append((P[a] + P[b]) / 2)
            return m[k]
        for t, l in zip(F.tolist(), (L > lungo).tolist()):
            r = [mezzo(t[i], t[(i + 1) % 3]) if l[i] else None for i in range(3)]
            n = sum(x is not None for x in r)
            if n == 0:
                nuovi.append(t)
            elif n == 3:
                nuovi += [(t[0], r[0], r[2]), (r[0], t[1], r[1]), (r[2], r[1], t[2]), tuple(r)]
            elif n == 1:
                i = next(i for i in range(3) if r[i] is not None)
                a, b, c = t[i], t[(i + 1) % 3], t[(i + 2) % 3]
                nuovi += [(a, r[i], c), (r[i], b, c)]
            else:
                i = next(i for i in range(3) if r[i] is None)
                a, b, c = t[i], t[(i + 1) % 3], t[(i + 2) % 3]
                bc, ca = r[(i + 1) % 3], r[(i + 2) % 3]
                nuovi += [(a, b, bc), (a, bc, ca), (ca, bc, c)]
        P, F = np.array(P), np.array(nuovi, dtype=np.int64)
    return np.asarray(P), F


def scritta(fn, carta, testo, dove, alto, mat, angolo=0.0, destra=(1, 0), alza=0.0009, font="InterDisplay-BlackItalic.otf", largo=1.0, inclina=0.0):
    """Lettere vere (triangoli) appoggiate sulla forma. destra = verso di lettura nella carta."""
    P, F = lettere(testo, alto, font, largo)
    P, F = spezza(P, F, 0.022 / max(O.q, 0.3))
    if O.lod:
        alza = alza * 2.5
    P = P + np.column_stack([P[:, 1] * inclina, np.zeros(len(P))])
    a = math.radians(angolo)
    d = np.array(destra, float)
    su = np.array([0.0, 1.0])
    Q = v3(0, 0)[:2] + np.asarray(dove) + np.outer(P[:, 0] * math.cos(a) - P[:, 1] * math.sin(a), d) + np.outer(P[:, 0] * math.sin(a) + P[:, 1] * math.cos(a), su)
    X = proietta(fn, carta, Q)
    N = normale(fn, X)
    p = Pezzo(X + N * alza, F, mat, None, None, 60, N)
    n = np.cross(X[F[:, 1]] - X[F[:, 0]], X[F[:, 2]] - X[F[:, 0]])
    p.F = np.where((np.sum(n * N[F[:, 0]], axis=1) < 0)[:, None], F[:, ::-1], F)
    return pulisci(p)


def due_lati(fa, lod=2):
    """Costruisce un pezzo a sinistra e lo specchia a destra."""
    p = fa()
    O.metti(p, lod)
    O.metti(specchio(p), lod)
    return p


def tondo(punti, r=0.03, n=7):
    return raccorda(punti, r, O.n(n, 3))


def morbida(punti, n=60):
    """Linea aperta morbida per punti 2D."""
    from forme import spline
    return spline(np.asarray(punti, float), n)
