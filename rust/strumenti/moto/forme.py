# Attrezzi per costruire le forme della moto e del pilota (solo numpy + qualche funzione di Blender).
#
# Misure in metri. Mentre si costruisce: X = avanti, Y = sinistra, Z = su, perno della ruota dietro a X = 0,
# terra a Z = 0 (come nel vecchio tools/moto/crea_moto_450.py). Il giro negli assi del gioco lo fa glb.py.
#
# Ogni forma e' un "Pezzo": vertici, triangoli, coordinate della grafica, tinta, materiale, nodo a cui appartiene.

import math
from contextlib import contextmanager

import numpy as np
from mathutils.geometry import delaunay_2d_cdt
from scipy.interpolate import CubicSpline

TAU = math.tau


class Pezzo:
    def __init__(self, V, F, mat, uv=None, tinta=None, angolo=38.0, normali=None, nome=""):
        self.V = np.asarray(V, dtype=np.float64).reshape(-1, 3)
        self.F = np.asarray(F, dtype=np.int64).reshape(-1, 3)
        self.mat = mat
        self.uv = None if uv is None else np.asarray(uv, dtype=np.float64).reshape(-1, 2)
        self.tinta = None if tinta is None else np.asarray(tinta, dtype=np.float64).reshape(-1, 3)
        self.angolo = angolo       # oltre questo angolo lo spigolo resta vivo
        self.normali = normali     # se ci sono, si usano queste (forme organiche)
        self.nome = nome
        self.nodo = None
        self.lod = 2               # ultimo livello di dettaglio in cui il pezzo si vede

    def copia(self):
        p = Pezzo(self.V.copy(), self.F.copy(), self.mat, None if self.uv is None else self.uv.copy(),
                  None if self.tinta is None else self.tinta.copy(), self.angolo,
                  None if self.normali is None else self.normali.copy(), self.nome)
        p.nodo, p.lod = self.nodo, self.lod
        return p


class Officina:
    """Raccoglie i pezzi. `q` e' la finezza: 1 = da vicino, piu' piccolo = meno triangoli."""

    def __init__(self, q=1.0, lod=0):
        self.q, self.lod = q, lod
        self.pezzi = []
        self._nodo = "telaio"

    @contextmanager
    def nodo(self, nome):
        prima, self._nodo = self._nodo, nome
        yield
        self._nodo = prima

    def metti(self, pezzo, lod=2, nome=None):
        if isinstance(pezzo, (list, tuple)):
            for p in pezzo:
                self.metti(p, lod, nome)
            return pezzo
        if self.lod > lod or len(pezzo.F) == 0:
            return pezzo
        pezzo.nodo, pezzo.lod = self._nodo, lod
        if nome:
            pezzo.nome = nome
        self.pezzi.append(pezzo)
        return pezzo

    def n(self, quanti, minimo=4):
        return max(minimo, int(round(quanti * self.q)))


O = Officina()     # l'officina in uso (crea.py la cambia per ogni livello di dettaglio)


def officina(q, lod):
    O.q, O.lod, O.pezzi, O._nodo = q, lod, [], "telaio"
    return O


# ------------------------------------------------------------------ conti di base

def v3(*a):
    return np.array(a[0] if len(a) == 1 else a, dtype=np.float64)


def unita(v):
    v = np.asarray(v, dtype=np.float64)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def terna(asse, su=(0, 0, 1)):
    """Tre assi (x, y, z) con z lungo `asse`."""
    z = unita(asse)
    su = v3(su)
    if abs(np.dot(z, su)) > 0.98:
        su = v3(1, 0, 0) if abs(z[0]) < 0.9 else v3(0, 1, 0)
    x = unita(np.cross(su, z))
    return np.stack([x, np.cross(z, x), z], axis=1)


def raddrizza(p):
    """Per i solidi chiusi: se il volume viene negativo le facce guardano dentro, quindi si girano."""
    a, b, c = p.V[p.F[:, 0]], p.V[p.F[:, 1]], p.V[p.F[:, 2]]
    m = p.V.mean(axis=0)
    if np.sum((a - m) * np.cross(b - m, c - m)) < 0:
        p.F = p.F[:, ::-1].copy()
    return p


def sposta(pezzo, R=None, t=None):
    if R is not None:
        if np.linalg.det(np.asarray(R)) < 0:                # assi specchiati: si gira anche il verso delle facce
            pezzo.F = pezzo.F[:, ::-1].copy()
        pezzo.V = pezzo.V @ np.asarray(R).T
        if pezzo.normali is not None:
            pezzo.normali = pezzo.normali @ np.asarray(R).T
    if t is not None:
        pezzo.V = pezzo.V + v3(t)
    return pezzo


def giro(asse, gradi):
    a = unita(asse)
    g = math.radians(gradi)
    K = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    return np.eye(3) + math.sin(g) * K + (1 - math.cos(g)) * (K @ K)


def specchio(pezzo):
    """Copia a destra (Y negativo) di un pezzo di sinistra (o di una lista di pezzi)."""
    if isinstance(pezzo, (list, tuple)):
        return [specchio(p) for p in pezzo]
    p = pezzo.copia()
    p.V[:, 1] *= -1
    if p.normali is not None:
        p.normali[:, 1] *= -1
    p.F = p.F[:, ::-1].copy()
    return p


def unisci(pezzi, mat=None):
    pezzi = [p for p in pezzi if len(p.F)]
    V, F, U, T, N, base = [], [], [], [], [], 0
    con_uv = any(p.uv is not None for p in pezzi)
    con_t = any(p.tinta is not None for p in pezzi)
    con_n = all(p.normali is not None for p in pezzi)
    for p in pezzi:
        V.append(p.V)
        F.append(p.F + base)
        base += len(p.V)
        U.append(p.uv if p.uv is not None else np.zeros((len(p.V), 2)))
        T.append(p.tinta if p.tinta is not None else np.ones((len(p.V), 3)))
        if con_n:
            N.append(p.normali)
    r = Pezzo(np.concatenate(V), np.concatenate(F), mat or pezzi[0].mat, np.concatenate(U) if con_uv else None,
              np.concatenate(T) if con_t else None, pezzi[0].angolo, np.concatenate(N) if con_n else None, pezzi[0].nome)
    r.nodo, r.lod = pezzi[0].nodo, pezzi[0].lod
    return r


def spline(punti, n, chiusa=False):
    """n punti a distanza regolare su una curva morbida che passa per `punti` (qualsiasi dimensione)."""
    P = np.asarray(punti, dtype=np.float64)
    if len(P) == 2 and not chiusa:
        return P[0] + (P[1] - P[0]) * np.linspace(0, 1, n)[:, None]
    if chiusa:
        P = np.vstack([P, P[:1]])
    t = np.concatenate([[0], np.cumsum(np.sqrt(np.linalg.norm(np.diff(P[:, :3], axis=0), axis=1)) + 1e-9)])
    c = CubicSpline(t, P, bc_type="periodic" if chiusa else "natural")
    fitto = c(np.linspace(0, t[-1], 400))
    s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(fitto[:, :3], axis=0), axis=1))])
    dove = np.linspace(0, s[-1], n + 1 if chiusa else n)
    tt = np.interp(dove, s, np.linspace(0, t[-1], 400))
    r = c(tt)
    return r[:-1] if chiusa else r


def raccorda(punti, raggio=0.01, n=5, chiusa=True):
    """Poligono con gli angoli arrotondati. Ogni punto e' (x, y) oppure (x, y, raggio)."""
    P = [tuple(p) for p in punti]
    m = len(P)
    fuori = []
    for i, p in enumerate(P):
        c = v3(p[0], p[1])
        if not chiusa and i in (0, m - 1):
            fuori.append(c)
            continue
        a, b = v3(P[i - 1][:2]), v3(P[(i + 1) % m][:2])
        r = p[2] if len(p) > 2 else raggio
        da, db = a - c, b - c
        la, lb = np.linalg.norm(da), np.linalg.norm(db)
        da, db = da / max(la, 1e-9), db / max(lb, 1e-9)
        cos = np.clip(np.dot(da, db), -1, 1)
        mezzo = math.acos(cos) / 2
        t = min(max(r / max(math.tan(mezzo), 1e-3), 0.0012), 0.48 * la, 0.48 * lb)      # sempre n punti: serve ai lofti
        for s in np.linspace(0, 1, n):
            fuori.append((1 - s) ** 2 * (c + da * t) + 2 * s * (1 - s) * c + s * s * (c + db * t))
    return np.array(fuori)


def infittisci(C, passo, chiusa=True):
    """Aggiunge punti ai tratti lunghi di un contorno, senza toccare gli angoli."""
    C = np.asarray(C)
    fuori = []
    m = len(C)
    for i in range(m if chiusa else m - 1):
        a, b = C[i], C[(i + 1) % m]
        k = max(1, int(math.ceil(np.linalg.norm(b - a) / passo)))
        for j in range(k):
            fuori.append(a + (b - a) * j / k)
    if not chiusa:
        fuori.append(C[-1])
    return np.array(fuori)


def area2(C):
    x, y = C[:, 0], C[:, 1]
    return 0.5 * float(np.sum(x * np.roll(y, -1) - np.roll(x, -1) * y))


def rientra(C, d):
    """Contorno (antiorario) spostato verso l'interno di d."""
    a, b = np.roll(C, 1, axis=0), np.roll(C, -1, axis=0)
    ta, tb = unita(C - a), unita(b - C)
    na = np.stack([-ta[:, 1], ta[:, 0]], 1)
    nb = np.stack([-tb[:, 1], tb[:, 0]], 1)
    n = unita(na + nb)
    k = np.clip(np.sum(n * na, axis=1), 0.45, 1)
    return C + n * (d / k)[:, None]


def dentro(P, C):
    """Quali punti P stanno dentro il poligono C (regola pari/dispari)."""
    r = np.zeros(len(P), bool)
    a, b = C, np.roll(C, -1, axis=0)
    for (x0, y0), (x1, y1) in zip(a, b):
        if y0 == y1:
            continue
        m = (y0 > P[:, 1]) != (y1 > P[:, 1])
        r ^= m & (P[:, 0] < (x1 - x0) * (P[:, 1] - y0) / (y1 - y0) + x0)
    return r


def distanza_contorno(P, C):
    a, b = C, np.roll(C, -1, axis=0)
    d = np.full(len(P), 1e9)
    for p0, p1 in zip(a, b):
        e = p1 - p0
        l2 = max(float(e @ e), 1e-18)
        t = np.clip(((P - p0) @ e) / l2, 0, 1)
        d = np.minimum(d, np.linalg.norm(P - (p0 + t[:, None] * e), axis=1))
    return d


def triangola(contorni, interni=None):
    """Triangoli dentro il primo contorno e fuori dagli altri. Restituisce (punti, triangoli)."""
    P = [np.asarray(c)[:, :2] for c in contorni]
    lati, base = [], 0
    for c in P:
        lati += [(base + i, base + (i + 1) % len(c)) for i in range(len(c))]
        base += len(c)
    if interni is not None and len(interni):
        P.append(np.asarray(interni)[:, :2])
    tutti = np.concatenate(P)
    vv, _, ff, ov, _, _ = delaunay_2d_cdt([tuple(map(float, p)) for p in tutti], lati, [], 0, 1e-7)
    V = np.array([(p[0], p[1]) for p in vv])
    F = np.array([list(f) for f in ff if len(f) == 3], dtype=np.int64).reshape(-1, 3)
    centri = V[F].mean(axis=1)
    ok = dentro(centri, np.asarray(contorni[0])[:, :2])
    for c in contorni[1:]:
        ok &= ~dentro(centri, np.asarray(c)[:, :2])
    F = F[ok]
    a, b, c = V[F[:, 0]], V[F[:, 1]], V[F[:, 2]]
    s = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
    F = F[np.abs(s) > 1e-14]
    s = s[np.abs(s) > 1e-14]
    F[s < 0] = F[s < 0][:, ::-1]
    # Blender puo' riordinare i vertici: riporto gli indici a quelli dati quando esistono
    dove = np.full(len(V), -1)
    for i, o in enumerate(ov):
        if len(o):
            dove[i] = min(o)
    extra = np.where(dove < 0)[0]
    if len(extra):
        dove[extra] = len(tutti) + np.arange(len(extra))
        tutti = np.vstack([tutti, V[extra]])
    return tutti, dove[F]


def strisce(n_anelli, k, chiuso=True):
    """Triangoli tra anelli consecutivi di k punti."""
    F = []
    j = np.arange(k if chiuso else k - 1)
    j1 = (j + 1) % k
    for i in range(n_anelli - 1):
        a, b = i * k, (i + 1) * k
        F.append(np.stack([a + j, a + j1, b + j1], 1))
        F.append(np.stack([a + j, b + j1, b + j], 1))
    return np.concatenate(F)


# ------------------------------------------------------------------ forme

def lofto(anelli, mat, tappi=True, chiuso=True, angolo=38.0, uv_scala=1.0, inverti=False, tinta=None):
    """Pelle tesa su una fila di anelli (m, k, 3)."""
    A = np.asarray(anelli, dtype=np.float64)
    m, k = A.shape[:2]
    # la prima colonna si ripete alla fine cosi' la grafica non fa una striscia rotta
    if chiuso:
        A = np.concatenate([A, A[:, :1]], axis=1)
        k += 1
    V = A.reshape(-1, 3)
    F = strisce(m, k, chiuso=False)
    du = np.concatenate([np.zeros((m, 1)), np.cumsum(np.linalg.norm(np.diff(A, axis=1), axis=2), axis=1)], axis=1)
    dv = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(A.mean(axis=1), axis=0), axis=1))])
    uv = np.stack([du * uv_scala, np.repeat(dv[:, None], k, 1) * uv_scala], axis=2).reshape(-1, 2)
    T = None if tinta is None else np.repeat(np.asarray(tinta)[:, None, :], k, 1).reshape(-1, 3)
    if tappi and chiuso:
        parti_V, parti_F, parti_uv, base = [V], [F], [uv], len(V)
        parti_T = [T]
        for i, verso in ((0, 1), (m - 1, -1)):
            c = A[i, :-1]
            centro = c.mean(axis=0)
            if np.linalg.norm(c - centro, axis=1).max() < 1e-6:
                continue
            parti_V.append(np.vstack([c, centro]))
            j = np.arange(k - 1)
            t = np.stack([j, (j + 1) % (k - 1), np.full(k - 1, k - 1)], 1)
            parti_F.append((t[:, ::-1] if verso > 0 else t) + base)
            parti_uv.append(np.vstack([uv[i * k:(i + 1) * k - 1], uv[i * k:(i + 1) * k - 1].mean(axis=0)]))
            if T is not None:
                parti_T.append(np.repeat(T[i * k][None], k, 0))
            base += k
        V, F, uv = np.concatenate(parti_V), np.concatenate(parti_F), np.concatenate(parti_uv)
        if T is not None:
            T = np.concatenate(parti_T)
    if inverti:
        F = F[:, ::-1]
    p = Pezzo(V, F, mat, uv, T, angolo)
    if tappi and chiuso:
        raddrizza(p)
    return pulisci(p)


def pulisci(p):
    """Via i triangoli senza area."""
    a, b, c = p.V[p.F[:, 0]], p.V[p.F[:, 1]], p.V[p.F[:, 2]]
    ok = np.linalg.norm(np.cross(b - a, c - a), axis=1) > 1e-12
    p.F = p.F[ok]
    return p


def tornio(profilo, base, asse, mat, lati=32, angolo=50.0, chiudi=False, su=(0, 0, 1), arco=None):
    """Solido di rotazione: profilo = lista di (raggio, quota lungo l'asse)."""
    lati = O.n(lati, 6)
    P = np.asarray(profilo, dtype=np.float64)
    if chiudi:
        P = np.vstack([P, P[:1]])
    R = terna(asse, su)
    a0, a1 = (0, TAU) if arco is None else arco
    a = np.linspace(a0, a1, lati + 1)
    cerchio = np.stack([np.cos(a), np.sin(a)], 1)
    # orientamento verso fuori: profilo percorso con quota crescente sul lato esterno
    A = np.zeros((len(P), lati + 1, 3))
    A[:, :, 0] = P[:, :1] * cerchio[:, 0]
    A[:, :, 1] = P[:, :1] * cerchio[:, 1]
    A[:, :, 2] = P[:, 1:2]
    V = (A @ R.T).reshape(-1, 3) + v3(base)
    F = strisce(len(P), lati + 1, chiuso=False)
    l = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))])
    rm = max(P[:, 0].max(), 1e-4)
    uv = np.stack([np.repeat((a * rm)[None], len(P), 0), np.repeat(l[:, None], lati + 1, 1)], 2).reshape(-1, 2)
    p = Pezzo(V, F, mat, uv, None, angolo)
    if arco is None and (chiudi or np.allclose(P[0], P[-1]) or max(P[0, 0], P[-1, 0]) < 1e-9):
        raddrizza(p)
    return pulisci(p)


def profilo_tondo(punti, raggio, n=3):
    """Profilo del tornio con gli spigoli smussati (il primo e l'ultimo punto restano)."""
    return raccorda(punti, raggio, O.n(n, 2), chiusa=False)


def cilindro(a, b, r, mat, lati=20, smusso=0.0015, foro=0.0):
    a, b = v3(a), v3(b)
    h = np.linalg.norm(b - a)
    s = min(smusso, h * 0.4, r * 0.5)
    if foro > 0:
        P = [(foro, 0), (r - s, 0), (r, s), (r, h - s), (r - s, h), (foro, h), (foro, 0)]
    else:
        P = [(0, 0), (r - s, 0), (r, s), (r, h - s), (r - s, h), (0, h)]
    return tornio(P, a, b - a, mat, lati)


def tubo(punti, raggio, mat, lati=12, passo=None, tappi=True, sezione=None, su=(0, 0, 1), tinta=None, morbido=True):
    """Tubo lungo una curva morbida. `raggio` puo' essere una lista (uno per punto).
    `sezione`: contorno 2D (k,2) da portare lungo la curva al posto del cerchio (moltiplicato per il raggio)."""
    P = np.asarray(punti, dtype=np.float64)
    r = np.full(len(P), raggio, dtype=np.float64) if np.isscalar(raggio) else np.asarray(raggio, dtype=np.float64)
    Q = np.column_stack([P, r])
    lung = np.linalg.norm(np.diff(P, axis=0), axis=1).sum()
    if morbido:
        passo = passo or max(0.008, float(r.max()) * 0.9)
        n = max(3 if len(P) > 2 else 2, int(round(lung / passo * O.q)) + 1)
        if len(P) == 2:
            n = 2
        Q = spline(Q, n)
    C, r = Q[:, :3], Q[:, 3]
    T = unita(np.gradient(C, axis=0))
    R0 = terna(T[0], su)
    x = R0[:, 0]
    k = O.n(lati, 5) if sezione is None else len(sezione)
    if sezione is None:
        a = np.linspace(0, TAU, k, endpoint=False)
        S = np.stack([np.cos(a), np.sin(a)], 1)
    else:
        S = np.asarray(sezione)
    A = []
    for i in range(len(C)):
        x = unita(x - T[i] * np.dot(x, T[i]))
        y = np.cross(T[i], x)
        A.append(C[i] + r[i] * (S[:, :1] * x + S[:, 1:2] * y))
    tt = None if tinta is None else np.array([tinta(s) for s in np.linspace(0, 1, len(C))])
    return lofto(A, mat, tappi, angolo=50, tinta=tt)


def lastra(contorno, fori, spessore, mat, smusso=0.0006, origine=(0, 0, 0), assi=None, interni=None, angolo=50.0):
    """Lastra piatta con fori e bordi smussati. Contorni in 2D; `assi` = matrice 3x3 (colonne x, y, normale)."""
    C = np.asarray(contorno, dtype=np.float64)
    if area2(C) < 0:
        C = C[::-1]
    anelli = [C]
    for f in (fori or []):
        f = np.asarray(f, dtype=np.float64)
        anelli.append(f[::-1] if area2(f) > 0 else f)
    h = spessore / 2
    s = min(smusso, h * 0.9)
    interni_r = [rientra(c, s) for c in anelli] if s > 0 else anelli
    P, F = triangola(interni_r, interni)
    V = [np.column_stack([P, np.full(len(P), h)]), np.column_stack([P, np.full(len(P), -h)])]
    T = [F, F[:, ::-1] + len(P)]
    base = 2 * len(P)
    for c, i in zip(anelli, interni_r):
        k = len(c)
        giri = [np.column_stack([i, np.full(k, h)]), np.column_stack([c, np.full(k, h - s)]),
                np.column_stack([c, np.full(k, -h + s)]), np.column_stack([i, np.full(k, -h)])]
        if s <= 0:
            giri = giri[1:3]
        V += giri
        T.append(strisce(len(giri), k)[:, ::-1] + base)
        base += k * len(giri)
    V = np.concatenate(V)
    uv = V[:, :2].copy()
    p = Pezzo(V, np.concatenate(T), mat, uv, None, angolo)
    if assi is not None:
        sposta(p, assi)
    return pulisci(sposta(p, None, origine))


ASSI_LATO = np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], dtype=np.float64)    # 2D (x, z) -> piano del fianco, normale -Y


def lastra_lato(contorno, fori, y, spessore, mat, **altro):
    """Lastra vista di fianco: contorno in (x, z), al centro della quota y."""
    return lastra(contorno, fori, spessore, mat, origine=(0, y, 0), assi=ASSI_LATO, **altro)


def cerchio2(cx, cy, r, n=16, fase=0.0):
    n = O.n(n, 6)
    a = np.linspace(0, TAU, n, endpoint=False) + fase
    return np.stack([cx + np.cos(a) * r, cy + np.sin(a) * r], 1)


def asola(a, b, r, n=5):
    """Contorno a "pillola" tra due punti."""
    a, b = v3(a), v3(b)
    d = math.atan2(b[1] - a[1], b[0] - a[0])
    n = O.n(n, 3)
    A = d + np.linspace(math.pi / 2, 3 * math.pi / 2, n)
    B = d + np.linspace(-math.pi / 2, math.pi / 2, n)
    return np.vstack([np.stack([a[0] + r * np.cos(A), a[1] + r * np.sin(A)], 1),
                      np.stack([b[0] + r * np.cos(B), b[1] + r * np.sin(B)], 1)])


def scatola(centro, misure, raggio, mat, assi=None, seg=2, angolo=50.0):
    """Scatola con spigoli tondi."""
    seg = max(1, O.n(seg, 1))
    m = v3(misure) / 2
    r = min(raggio, m.min() * 0.99)
    # griglia per faccia: bordi fitti (parte tonda) + centro piatto
    g = np.unique(np.concatenate([-1 - 0 * np.arange(1), np.linspace(-1, 1, 2 * seg)]))
    lati = np.concatenate([np.linspace(-1, 0, seg + 1), np.linspace(0, 1, seg + 1)])
    segno = np.concatenate([np.full(seg + 1, -1.0), np.full(seg + 1, 1.0)])
    k = len(lati)
    V, F, base = [], [], 0
    I, J = np.meshgrid(np.arange(k), np.arange(k), indexing="ij")
    f = strisce(k, k, chiuso=False)
    for asse in range(3):
        for s in (1, -1):
            u, w = (asse + 1) % 3, (asse + 2) % 3
            d = np.zeros((k, k, 3))
            d[..., asse] = s
            d[..., u] = np.tan(lati[I] * math.pi / 4)
            d[..., w] = np.tan(lati[J] * math.pi / 4)
            nucleo = np.zeros((k, k, 3))
            nucleo[..., asse] = s * (m[asse] - r)
            nucleo[..., u] = segno[I] * (m[u] - r)
            nucleo[..., w] = segno[J] * (m[w] - r)
            p = nucleo + r * unita(d)
            V.append(p.reshape(-1, 3))
            F.append((f[:, ::-1] if s > 0 else f) + base)
            base += k * k
    del g
    V = np.concatenate(V)
    p = Pezzo(V, np.concatenate(F), mat, uv_scatola(V, np.concatenate(F)), None, angolo)
    if assi is not None:
        sposta(p, assi)
    return pulisci(sposta(p, None, centro))


def uv_scatola(V, F, scala=1.0):
    """Coordinate semplici: ogni vertice proiettato lungo l'asse a cui la superficie guarda di piu'."""
    n = np.zeros_like(V)
    fn = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]])
    for i in range(3):
        np.add.at(n, F[:, i], fn)
    a = np.argmax(np.abs(n), axis=1)
    uv = np.where((a == 0)[:, None], V[:, [1, 2]], np.where((a == 1)[:, None], V[:, [0, 2]], V[:, [0, 1]]))
    return uv * scala


def pannello(contorno, y_fn, mat, spessore=0.0028, passo=0.011, bordo=0.0035, uv_fn=None, tinta=None, retro=True):
    """Pannello di plastica visto di fianco: contorno (x, z) chiuso e altezza y = y_fn(x, z).
    Il bordo e' ripiegato e tondo come la plastica stampata. Restituisce il pezzo di sinistra."""
    C = np.asarray(contorno, dtype=np.float64)
    passo = passo / max(O.q, 0.2)
    C = infittisci(C, passo * 0.9)
    if area2(C) < 0:
        C = C[::-1]
    giri2, affondo = [], []
    for t in (np.linspace(0, 1, O.n(3, 2) + 1)):
        ang = t * math.pi / 2
        giri2.append(rientra(C, bordo * (1 - math.cos(ang))))
        affondo.append(bordo * (1 - math.sin(ang)))
    ultimo = giri2[-1]
    x0, z0 = C.min(axis=0)
    x1, z1 = C.max(axis=0)

    def griglia(p):
        gx, gz = np.meshgrid(np.arange(x0, x1, p), np.arange(z0, z1, p * 0.866))
        gx = gx + (np.arange(gx.shape[0]) % 2)[:, None] * p / 2
        g = np.stack([gx.ravel(), gz.ravel()], 1)
        g = g[dentro(g, ultimo)]
        return g[distanza_contorno(g, ultimo) > p * 0.55] if len(g) else g

    def alza(P, giu):
        return np.column_stack([P[:, 0], y_fn(P[:, 0], P[:, 1]) - giu, P[:, 1]])

    P, F = triangola([ultimo], griglia(passo))
    V, T = [alza(P, 0.0)], [F[:, ::-1]]          # visto da +Y la rotazione (x, z) e' oraria
    base = len(P)
    k = len(C)
    giri = [alza(np.asarray(g), a) for g, a in zip(giri2, affondo)]
    giri.insert(0, alza(C, spessore + bordo * 0.4))
    V += giri[::-1]
    T.append(strisce(len(giri), k) + base)
    base += k * len(giri)
    if retro:
        P2, F2 = triangola([C], griglia(passo * 2.2))
        V.append(alza(P2, spessore + bordo * 0.4))
        T.append(F2 + base)
    V, T = np.concatenate(V), np.concatenate(T)
    uv = V[:, [0, 2]] if uv_fn is None else uv_fn(V)
    return pulisci(Pezzo(V, T, mat, uv, None if tinta is None else tinta(V), 40.0))


def superficie(ctrl, nu, nv, chiuso_v=False):
    """Superficie morbida che passa per una griglia di punti di controllo (m, n, 3)."""
    C = np.asarray(ctrl, dtype=np.float64)
    m, n = C.shape[:2]
    a = CubicSpline(np.linspace(0, 1, m), C, axis=0, bc_type="natural")(np.linspace(0, 1, nu))
    if chiuso_v:
        a = np.concatenate([a, a[:, :1]], axis=1)
        b = CubicSpline(np.linspace(0, 1, n + 1), a, axis=1, bc_type="periodic")(np.linspace(0, 1, nv + 1))
        return b[:, :-1]
    return CubicSpline(np.linspace(0, 1, n), a, axis=1, bc_type="natural")(np.linspace(0, 1, nv))


def guscio(griglia, spessore, mat, uv_fn=None, bordo=True, angolo=40.0, uv_sotto=None):
    """Foglio con spessore: griglia (m, n, 3) = faccia di fuori (normale = d/dv x d/du)."""
    G = np.asarray(griglia)
    m, n = G.shape[:2]
    du, dv = np.gradient(G, axis=0), np.gradient(G, axis=1)
    N = unita(np.cross(dv, du))
    f = strisce(m, n, chiuso=False)
    k = m * n
    sotto = G - N * spessore
    fuori = Pezzo(G.reshape(-1, 3), f, mat, None, None, angolo)
    V, F = [fuori.V, sotto.reshape(-1, 3)], [f, f[:, ::-1] + k]
    base = 2 * k
    giro_i = np.concatenate([np.arange(n), np.arange(1, m) * n + n - 1, (m - 1) * n + np.arange(n - 2, -1, -1), np.arange(m - 2, 0, -1) * n])
    g3, n3, s3 = G.reshape(-1, 3)[giro_i], N.reshape(-1, 3)[giro_i], sotto.reshape(-1, 3)[giro_i]
    # bordo bombato: un anello in mezzo spinto un po' in fuori
    centro = G.reshape(-1, 3).mean(axis=0)
    tang = unita(np.roll(g3, -1, axis=0) - np.roll(g3, 1, axis=0))
    out = unita(np.cross(tang, n3))
    if np.mean(np.sum(out * (g3 - centro), axis=1)) < 0:
        out = -out
    mezzo = (g3 + s3) / 2 + out * spessore * (0.45 if bordo else 0.0)
    V += [g3, mezzo, s3]
    q = strisce(3, len(giro_i))
    # orientamento del bordo: verso fuori
    a, b, c = np.concatenate([g3, mezzo, s3])[q[0]]
    if np.dot(np.cross(b - a, c - a), out[0]) < 0:
        q = q[:, ::-1]
    F.append(q + base)
    V, F = np.concatenate(V), np.concatenate(F)
    p = Pezzo(V, F, mat, uv_scatola(V, F) if uv_fn is None else uv_fn(V), None, angolo)
    if uv_sotto is not None:                       # la faccia nascosta ha un colore pieno, niente grafica rovescia
        fuori_e_g = np.sum(N * (G - G.reshape(-1, 3).mean(axis=0))) > 0        # la faccia bombata e' quella che si vede
        p.uv[k:2 * k] = uv_sotto if fuori_e_g else p.uv[k:2 * k]
        p.uv[0:k] = p.uv[0:k] if fuori_e_g else uv_sotto
    return pulisci(p)


from misure import LEGGERO  # noqa: E402

LATI_VITE = 10 if LEGGERO else 14


def vite(pos, dir, r=0.004, mat="acciaio", testa=None, rondella=False):
    """Vite a testa cilindrica con incavo esagonale; `pos` = superficie su cui appoggia."""
    d = unita(v3(dir))
    h = testa or r * 0.95
    s = r * 0.18
    prof = [(r, -r * 0.4), (r, h - s), (r - s, h), (r * 0.55, h)]
    corpo = tornio(prof, pos, d, mat, LATI_VITE)
    prof2 = [(r * 0.55, h), (r * 0.50, h - r * 0.55), (0, h - r * 0.6)]
    q = O.q
    O.q = 1.0 if O.lod == 0 else 0.01
    incavo = tornio(prof2, pos, d, mat, 6, angolo=20)
    incavo.tinta = np.full((len(incavo.V), 3), 0.25)
    O.q = q
    r_ = [corpo, incavo]
    if rondella:
        r_.append(tornio([(r * 1.5, -r * 0.2), (r * 1.5, r * 0.18), (r * 0.9, r * 0.2)], pos, d, mat, LATI_VITE))
    return r_


def dado(pos, dir, r, h, mat="acciaio", foro=0.0):
    d = unita(v3(dir))
    q = O.q
    O.q = 1.0
    prof = [(r * 0.92, 0), (r, h * 0.12), (r, h * 0.85), (r * 0.9, h), (max(foro, 0), h)]
    p = tornio(prof, pos, d, mat, 6, angolo=20)
    O.q = q
    return p


def tinta_piena(p, colore):
    c = np.asarray(colore, dtype=np.float64)
    p.tinta = np.repeat((c if c.ndim else np.full(3, float(c)))[None], len(p.V), 0)
    return p
