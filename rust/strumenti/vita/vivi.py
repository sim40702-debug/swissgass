# Persone, uccelli e barche:  blender -b -t 2 -P strumenti/vita/vivi.py -- [--fuori cartella]
# Ordine delle mesh (lo usa sg_gioco/src/vita/vivi.rs): 8 figure x 3 livelli, 4 uccelli x 2, 5 barche x 2, la scia.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from base import *  # noqa: E402,F403
import numpy as np  # noqa: E402
from forme import lofto  # noqa: E402

ARG = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
FUORI = Path(ARG[ARG.index("--fuori") + 1]) if "--fuori" in ARG else QUI.parents[1] / "risorse" / "vita"
GENTE = 33
ANCA, GINOCCHIO, SPALLA, GOMITO, OMBRELLO, ALA = GENTE, GENTE + 2, GENTE + 4, GENTE + 6, GENTE + 8, GENTE + 9


def anelli(m, sez, lati, parte, col=0xffffff, perno=0, angolo=60):
    """Forma chiusa da ellissi: (x, y, z, mezza lunghezza in x, mezza larghezza in y)."""
    a = np.linspace(0, 2 * np.pi, lati, endpoint=False) + np.pi / lati
    A = [[(x + rx * np.cos(t), y + ry * np.sin(t), z) for t in a] for x, y, z, rx, ry in sez]
    m.pezzo(lofto(A, "x", angolo=angolo), parte, col, perno)


# ------------------------------------------------------------------ persone (1,72 m)

def persona(k, lod):
    m = Modello()
    n = {0: 11, 1: 7, 2: 4}[lod]
    f = {0: 3, 1: 2, 2: 1}[lod]
    donna = k in (1, 3, 6)
    cappotto, gonna, corti = k == 1, k == 3, k in (7, 2)
    maniche_corte = k in (2, 7, 3)
    def taglia(S):
        """Da lontano meno anelli: sempre il primo e l'ultimo."""
        return S if f == 3 else S[::2] + ([S[-1]] if len(S) % 2 == 0 else []) if f == 2 else [S[0], S[len(S) // 2], S[-1]]
    fi, sp = (0.165, 0.185) if donna else (0.155, 0.215)
    vita = 0.125 if donna else 0.145
    # busto
    B = [(0.0, 0, 0.84, 0.095, fi * 0.80), (-0.005, 0, 0.92, 0.112, fi), (0.0, 0, 1.03, 0.10, vita + 0.02), (0.0, 0, 1.12, 0.098, vita), (0.005, 0, 1.24, 0.115, sp * 0.84),
         (0.0, 0, 1.36, 0.108, sp * 0.93), (-0.005, 0, 1.43, 0.085, sp * 0.80), (-0.008, 0, 1.475, 0.058, 0.075)]
    if cappotto:
        B = [(0.0, 0, 0.56, 0.17, 0.225), (0.0, 0, 0.72, 0.155, 0.21)] + [(x, y, z, a + 0.02, b + 0.02) for x, y, z, a, b in B[1:]]
    elif not gonna:
        anelli(m, taglia([(0.0, 0, 0.80, 0.09, fi * 0.75), (-0.005, 0, 0.90, 0.108, fi * 0.97), (0, 0, 0.985, 0.10, fi * 0.86)]), n, "sotto")
        B = [(x, y, z, a, b) for x, y, z, a, b in B if z > 0.9]
        B[0] = (0, 0, 0.945, 0.118, fi + 0.012)
    if gonna:
        anelli(m, taglia([(0.0, 0, 0.52, 0.19, 0.24), (0.0, 0, 0.70, 0.155, 0.205), (0, 0, 0.90, 0.118, fi + 0.01), (0, 0, 1.03, 0.102, vita + 0.02)]), n, "sotto")
        B = B[2:]
    anelli(m, taglia(B), n, "sopra")
    # collo e testa
    anelli(m, [(-0.005, 0, 1.45, 0.05, 0.052), (0.0, 0, 1.535, 0.048, 0.048)], max(n - 3, 4), "pelle")
    T = [(0.022, 0, 1.488, 0.022, 0.022), (0.022, 0, 1.512, 0.058, 0.046), (0.012, 0, 1.565, 0.086, 0.066), (0.002, 0, 1.625, 0.094, 0.074), (-0.004, 0, 1.68, 0.082, 0.066), (-0.006, 0, 1.722, 0.03, 0.026)]
    anelli(m, taglia(T), n, "pelle")
    if lod == 0:
        m.pezzo(scatola((0.105, 0, 1.592), (0.028, 0.022, 0.042), 0.009, "x", seg=1), "pelle")
        for l in (1, -1):
            m.pezzo(scatola((0.0, 0.074 * l, 1.60), (0.032, 0.014, 0.05), 0.006, "x", seg=1), "pelle")
    # capelli o cappello
    if k == 4:
        anelli(m, [(0.0, 0, 1.648, 0.150, 0.130), (0.0, 0, 1.660, 0.150, 0.130), (0, 0, 1.662, 0.092, 0.080), (0, 0, 1.752, 0.078, 0.066), (0, 0, 1.758, 0.03, 0.03)], n, "opaco", 0x4a4238)
    else:
        C = [(-0.045, 0, 1.55, 0.055, 0.070), (-0.030, 0, 1.61, 0.077, 0.081), (-0.012, 0, 1.665, 0.092, 0.078), (-0.008, 0, 1.71, 0.074, 0.060), (-0.008, 0, 1.742, 0.03, 0.026)]
        if donna:
            C = [(-0.058, 0, 1.42, 0.032, 0.070), (-0.055, 0, 1.50, 0.045, 0.080)] + C
        anelli(m, taglia(C), n, "capelli")
    i = len(m.pezzi)
    # gamba sinistra: coscia, stinco, scarpa
    g = 0.95 if donna else 1.0
    pelle_g = "pelle" if (gonna or k == 7 or k == 2) else "sotto"
    if corti:
        anelli(m, taglia([(0, 0.092, 0.90, 0.088 * g, 0.084 * g), (0.0, 0.094, 0.74, 0.082, 0.080), (0.0, 0.094, 0.58, 0.080, 0.080)]), max(n - 2, 4), "sotto", perno=ANCA)
        anelli(m, taglia([(0, 0.092, 0.62, 0.058, 0.058), (0.0, 0.092, 0.455, 0.050, 0.050)]), max(n - 2, 4), "pelle", perno=ANCA)
    else:
        anelli(m, taglia([(0, 0.090, 0.91, 0.090 * g, 0.082 * g), (0.0, 0.092, 0.72, 0.076 * g, 0.074 * g), (0.0, 0.092, 0.55, 0.062 * g, 0.060 * g), (0.0, 0.092, 0.455, 0.055, 0.054)]), max(n - 2, 4), pelle_g, perno=ANCA)
    anelli(m, taglia([(0, 0.092, 0.51, 0.054, 0.053), (-0.012, 0.092, 0.36, 0.056 * g, 0.053 * g), (-0.008, 0.092, 0.20, 0.044, 0.042), (-0.004, 0.092, 0.075, 0.044 if pelle_g == "sotto" else 0.032, 0.040 if pelle_g == "sotto" else 0.030)]), max(n - 2, 4), pelle_g, perno=GINOCCHIO)
    scarpa = 0xd8d8d6 if k in (5, 7) else 0x1d1a18
    if lod < 2:
        A = [[(0.045 + rx * np.cos(t) + dx, 0.094 + ry * np.sin(t), z) for t in np.linspace(0, 2 * np.pi, 9 if lod == 0 else 6, endpoint=False)] for z, rx, ry, dx in ((0.0, 0.128, 0.044, 0), (0.03, 0.130, 0.047, 0), (0.062, 0.095, 0.042, -0.022), (0.105, 0.045, 0.040, -0.045))]
        m.pezzo(lofto(A, "x", angolo=50), "opaco", scarpa, GINOCCHIO)
    else:
        m.pezzo(scatola((0.045, 0.094, 0.035), (0.25, 0.085, 0.07), 0.01, "x", seg=1), "opaco", scarpa, GINOCCHIO)
    # braccio sinistro: la mano pende lungo il fianco
    y = sp + 0.012
    b = 0.045 if donna else 0.054
    anelli(m, taglia([(-0.005, y - 0.045, 1.435, 0.040, 0.030), (0, y - 0.005, 1.40, b * 1.15, b * 1.05), (0, y + 0.010, 1.26, b, b * 0.92), (0, y + 0.018, 1.11, b * 0.82, b * 0.78)]), max(n - 3, 4), "sopra", perno=SPALLA)
    anelli(m, taglia([(0, y + 0.018, 1.15, b * 0.80, b * 0.76), (0.0, y + 0.020, 1.02, b * 0.78, b * 0.70), (0.0, y + 0.020, 0.88, b * 0.60, b * 0.52)]), max(n - 3, 4), "pelle" if maniche_corte else "sopra", perno=GOMITO)
    anelli(m, [(0.0, y + 0.020, 0.895, 0.024, 0.020), (0.010, y + 0.018, 0.835, 0.040, 0.020), (0.012, y + 0.014, 0.765, 0.022, 0.014)], 6 if lod == 0 else 4, "pelle", perno=GOMITO)
    m.specchia(i)
    if k == 5 and lod < 2:                                                    # zaino
        m.pezzo(scatola((-0.175, 0, 1.22), (0.17, 0.30, 0.44), 0.06, "x", seg=2 if lod == 0 else 1), "opaco", 0x27384a)
    if k == 6 and lod < 2:                                                    # borsa a tracolla
        m.pezzo(scatola((0.0, -0.245, 0.90), (0.26, 0.09, 0.20), 0.03, "x", seg=1), "opaco", 0x6a4a30)
        m.pezzo(tubo([(0.0, -0.24, 0.98), (0.10, -0.10, 1.22), (0.02, 0.13, 1.47)], 0.011, "x", 4), "opaco", 0x4a3422)
    # ombrello, nella mano destra; senza pioggia lo shader lo fa sparire
    c = np.array([0.23, -0.10, 0])
    m.pezzo(tubo([c + (0.09, -0.08, 1.30), c + (0.0, 0.0, 2.10)], 0.009, "x", 4, morbido=False), "metallo", 0x6a6c70, OMBRELLO)
    r = {0: 16, 1: 8, 2: 6}[lod]
    a = np.linspace(0, 2 * np.pi, r + 1)
    G = np.array([[(c[0] + q * np.cos(t), c[1] + q * np.sin(t), z - (0.022 if (j % 2 == 0 and lod == 0 and q > 0.45) else 0)) for j, t in enumerate(a)] for q, z in ((0.0, 2.10), (0.26, 2.055), (0.50, 1.93))])
    m.griglia(G, "ombrello", 0xffffff, OMBRELLO, 30)
    m.pezzi[-1].F = np.vstack([m.pezzi[-1].F, m.pezzi[-1].F[:, ::-1]])
    return m


# ------------------------------------------------------------------ uccelli (radice delle ali a 0,11 m da terra)

def uccello(k, lod):
    m = Modello()
    n = 8 if lod == 0 else 5
    def corpo(sez, parte="penna"):
        a = np.linspace(0, 2 * np.pi, n, endpoint=False)
        for (x0, z0, ry, rz, _), (x1, z1, ry1, rz1, col) in zip(sez[:-1], sez[1:]):
            A = [[(x, ry_ * np.cos(t), z + rz_ * np.sin(t)) for t in a] for x, z, ry_, rz_ in ((x0, z0, ry, rz), (x1, z1, ry1, rz1))]
            m.pezzo(lofto(A, "x", tappi=False, angolo=80), parte, col)
    def ala(col, punta, corda, apertura, dietro=0.02, col2=None):
        i = len(m.pezzi)
        S = [(0.0, corda, 0.0), (0.45, corda * 0.95, -0.01), (1.0, corda * 0.28, -dietro - corda * 0.55)]
        G = [[(dx + c * 0.45, 0.035 + s * apertura, 0.11), (dx - c * 0.55, 0.035 + s * apertura, 0.108)] for s, c, dx in S]
        m.griglia(G[:2], "penna", col, ALA, 20)
        m.griglia(G[1:], "penna", col2 or col, ALA, 20)
        for p in m.pezzi[i:]:
            p.F = np.vstack([p.F, p.F[:, ::-1]])
        m.specchia(i)
        del punta
    if k == 0:                                                                # piccione
        G, S = 0x7b838c, 0x4a5159
        corpo([(-0.19, 0.095, 0.022, 0.006, S), (-0.10, 0.10, 0.034, 0.018, S), (-0.03, 0.105, 0.052, 0.046, G), (0.045, 0.115, 0.050, 0.052, G), (0.085, 0.145, 0.030, 0.036, 0x3f5a52), (0.105, 0.180, 0.021, 0.023, 0x4d5a63), (0.128, 0.192, 0.020, 0.019, S), (0.146, 0.190, 0.008, 0.008, S), (0.166, 0.182, 0.002, 0.002, 0x1a1a1a)])
        ala(0x8d959d, 0.2, 0.13, 0.30, col2=S)
    elif k == 1:                                                              # gabbiano
        B = 0xeef0f0
        corpo([(-0.24, 0.10, 0.035, 0.005, B), (-0.12, 0.105, 0.040, 0.030, B), (0.0, 0.105, 0.062, 0.052, B), (0.10, 0.112, 0.050, 0.046, B), (0.16, 0.13, 0.030, 0.032, B), (0.20, 0.138, 0.028, 0.028, B), (0.225, 0.134, 0.012, 0.012, B), (0.265, 0.124, 0.003, 0.004, 0xd9a02c)])
        ala(0xb4bac0, 0.3, 0.16, 0.58, 0.05, 0xa2a8ae)
    elif k == 2:                                                              # germano
        corpo([(-0.24, 0.10, 0.012, 0.005, 0xe8e8e4), (-0.17, 0.085, 0.050, 0.030, 0x2a2622), (-0.05, 0.075, 0.085, 0.058, 0x9a9488), (0.08, 0.075, 0.080, 0.058, 0x8a8478), (0.14, 0.085, 0.050, 0.046, 0x5a3420), (0.165, 0.125, 0.026, 0.030, 0xe8e8e4), (0.185, 0.165, 0.030, 0.030, 0x1f5a3c), (0.22, 0.180, 0.026, 0.024, 0x1f5a3c), (0.245, 0.172, 0.014, 0.010, 0x1f5a3c), (0.295, 0.160, 0.014, 0.004, 0xd0b030)])
        ala(0x6f675a, 0.2, 0.15, 0.36)
    else:                                                                     # stormo, visto da lontano
        N = 0x2a2a2e
        m.metti([(-0.10, 0, 0.11), (0.10, 0.02, 0.11), (0.10, -0.02, 0.11)], [(0, 1, 2)], "penna", N, due_facce=True)
        ala(N, 0.2, 0.09, 0.21)
    return m


# ------------------------------------------------------------------ barche (z = 0 e' il pelo dell'acqua)

def scafo(m, L, W, bordo, lod, parte="vernice", col=0xffffff, prua=0.42, giu=0.35, poppa=0.86, insella=0.12, n=None):
    """Scafo aperto: sezioni lungo x, prua a punta. Restituisce la linea del bordo sinistro."""
    n = n or {0: 13, 1: 6}[lod]
    X = np.linspace(-L / 2, L / 2, n)
    G, orlo = [], []
    for x in X:
        t = (x / L + 0.5)
        w = W / 2 * (poppa + (1 - poppa) * min(t / 0.35, 1)) * (1 - np.clip((t - (1 - prua)) / prua, 0, 1) ** 2.1)
        z = bordo * (1 + insella * 2.5 * np.clip(t - 0.45, 0, 1) ** 1.6)
        G.append([(x, w, z), (x + 0.02 * L * t ** 3, w * 0.94, z * 0.45), (x - 0.03 * L * t ** 4, w * 0.72, -giu * 0.4), (x - 0.05 * L * t ** 4, 0, -giu)])
        orlo.append((x, w, z))
    i = len(m.pezzi)
    m.griglia(G, parte, col, 0, 35)
    x, w, z = orlo[0]
    m.metti([(x, w, z), (x, w * 0.94, z * 0.45), (x, w * 0.72, -giu * 0.4), (x, 0, -giu), (x, 0, z)], [(0, 1, 4), (1, 2, 4), (2, 3, 4)], parte, col)
    m.specchia(i)
    return np.array(orlo)


def ponte(m, orlo, giu, parte="opaco", col=0xc8b48c, dentro=0.0):
    A = orlo.copy()
    A[:, 1] = np.maximum(A[:, 1] - dentro, 0)
    A[:, 2] -= giu
    B = A.copy()
    B[:, 1] *= -1
    m.griglia(np.stack([A, B], 1), parte, col, 0, 40, gira=True)


def barca(k, lod):
    m = Modello()
    if k == 0:                                                                # battello di linea
        L, W = 28.0, 6.4
        o = scafo(m, L, W, 1.5, lod, "opaco", 0xf0f0ec, 0.36, 0.7, 0.9, 0.10)
        # fascia blu sul bordo e linea rossa: livrea inventata
        i = len(m.pezzi)
        m.griglia(np.stack([o + (0, 0.02, 0.06), o + (0, 0.02, -0.22)], 1), "opaco", 0x1d4a6a, 0, 40, gira=False)
        m.griglia(np.stack([o * (1, 0.985, 0.36), o * (1, 0.975, 0.24)], 1), "opaco", 0x9c2a2a, 0, 40, gira=False)
        m.specchia(i)
        ponte(m, o, 0.10, col=0x8a8378)
        def cabina(x0, x1, w, z0, z1, finestre):
            i = len(m.pezzi)
            P = [(x1, 0), (x1 - 0.5, w), (x0 + 0.2, w), (x0, 0)]
            G = [[(x, y, z) for x, y in P] for z in (z0, z1)]
            m.griglia(G, "opaco", 0xf0f0ec, 0, 30)
            v0, v1 = z0 + (z1 - z0) * 0.40, z0 + (z1 - z0) * 0.86
            Q = [(x1 + 0.02, 0), (x1 - 0.48, w + 0.02), (x0 + 0.5, w + 0.02)]
            m.griglia([[(x, y, z) for x, y in Q] for z in (v0, v1)], "finestrino" if finestre else "vetro", 0x101418, 0, 30, uv=[(-x, 1.0 + (z - z0) * 0.7) for z in (v0, v1) for x, _ in Q])
            if lod == 0:
                for x in np.arange(x0 + 1.4, x1 - 0.7, 1.5):
                    m.pezzo(scatola((x, w + 0.02, (v0 + v1) / 2), (0.14, 0.04, v1 - v0), 0.01, "x", seg=1), "opaco", 0xf0f0ec)
            m.specchia(i)
            m.pezzo(scatola(((x0 + x1) / 2, 0, z1 + 0.05), (x1 - x0 + 0.7, 2 * w + 0.7, 0.10), 0.03, "x", seg=1), "opaco", 0xe6e6e0)
        cabina(-10.5, 7.5, 2.55, 1.4, 3.7, True)
        cabina(-3.5, 5.6, 2.1, 3.8, 5.9, True)
        cabina(2.6, 5.2, 1.35, 6.0, 7.9, False)
        m.pezzo(tubo([(-5.2, 0, 3.8), (-5.4, 0, 6.6)], 0.55, "x", 10 if lod == 0 else 6, morbido=False), "opaco", 0x1d4a6a)
        m.pezzo(tubo([(3.4, 0, 7.9), (3.3, 0, 11.5)], 0.06, "x", 5, morbido=False), "opaco", 0xe6e6e0)
        if lod == 0:
            i = len(m.pezzi)                                                  # ringhiere
            for z in (0.45, 0.95):
                m.pezzo(tubo(o[1:-1] + (0, -0.12, z), 0.022, "x", 4, morbido=False), "metallo", 0xd0d3d6)
            for p in o[1:-1]:
                m.pezzo(tubo([p + (0, -0.12, 0), p + (0, -0.12, 0.95)], 0.022, "x", 4, morbido=False), "metallo", 0xd0d3d6)
            for x in np.linspace(-9.8, -4.0, 7):
                m.pezzo(tubo([(x, 2.5, 3.8), (x, 2.5, 4.8)], 0.02, "x", 4, morbido=False), "metallo", 0xd0d3d6)
            m.pezzo(tubo([(-9.8, 2.5, 4.8), (-3.8, 2.5, 4.8)], 0.022, "x", 4, morbido=False), "metallo", 0xd0d3d6)
            for x in (-8, -4, 1):
                m.pezzo(tornio([(0.22, -0.06), (0.34, -0.06), (0.34, 0.06), (0.22, 0.06), (0.22, -0.06)], (x, 2.62, 2.0), (0, 1, 0), "x", 12), "opaco", 0xe05a20)
            m.specchia(i)
            for x in np.linspace(-9.4, -4.4, 5):                              # panche sul ponte
                m.pezzo(scatola((x, 0, 4.15), (0.42, 3.8, 0.10), 0.02, "x", seg=1), "opaco", 0xa9713f)
        m.metti([(12.9, 0.12, 1.6), (12.9, -0.12, 1.6), (12.9, 0, 1.85)], [(0, 1, 2)], "faro", 0xffffff, due_facce=True)
    elif k == 1:                                                              # motoscafo
        o = scafo(m, 6.4, 2.3, 0.72, lod, prua=0.55, giu=0.25, insella=0.10)
        ponte(m, o[len(o) // 2:], 0.02, "opaco", 0xece8dc)
        ponte(m, o[:len(o) // 2 + 1], 0.42, "opaco", 0xb98d5a, 0.12)
        i = len(m.pezzi)
        q = o[:len(o) // 2 + 1]
        m.griglia(np.stack([q, q - (0, 0.12, 0), q - (0, 0.12, 0.42)], 1), "opaco", 0xece8dc, 0, 30)
        m.specchia(i)
        m.metti([(0.75, 0.86, 0.78), (0.75, -0.86, 0.78), (0.28, -0.80, 1.22), (0.28, 0.80, 1.22)], [(0, 1, 2), (0, 2, 3)], "vetro", 0x1a2226, due_facce=True)
        for x in (-0.6, -1.9):
            m.pezzo(scatola((x, 0, 0.52), (0.5, 1.6, 0.34), 0.08, "x", seg=1), "tessuto", 0xe8e0d0)
        m.pezzo(scatola((-3.35, 0, 0.55), (0.45, 0.42, 0.75), 0.10, "x", seg=1), "opaco", 0x1b1c1e)
    elif k in (2, 4):                                                         # barca a vela, con le vele su o ammainate
        o = scafo(m, 7.6, 2.5, 0.80, lod, prua=0.60, giu=0.40, poppa=0.72, insella=0.06)
        ponte(m, o, 0.03, "opaco", 0xe4dfd0)
        A = [[(x, y, z) for x, y in ((1.9, 0), (1.3, 0.62), (-0.9, 0.72), (-0.9, 0))] for z in (0.76, 1.16)]
        i = len(m.pezzi)
        m.griglia(A, "opaco", 0xf0eee6, 0, 30)
        m.metti([(1.9, 0, 1.16), (1.3, 0.62, 1.16), (-0.9, 0.72, 1.16), (-0.9, 0, 1.16)], [(0, 1, 2), (0, 2, 3)], "opaco", 0xf0eee6)
        m.metti([(1.0, 0.655, 0.90), (1.0, 0.655, 1.06), (-0.6, 0.72, 1.06), (-0.6, 0.72, 0.90)], [(0, 1, 2), (0, 2, 3)], "vetro", 0x101418, due_facce=True)
        m.specchia(i)
        m.pezzo(tubo([(0.75, 0, 0.8), (0.72, 0, 9.6)], [0.065, 0.045], "x", 6 if lod == 0 else 4, morbido=False), "metallo", 0xc4c8cc)
        m.pezzo(tubo([(0.7, 0, 1.75), (-2.7, 0, 1.70)], 0.05, "x", 5, morbido=False), "metallo", 0xc4c8cc)
        for a, b in (((3.7, 0, 0.9), (0.72, 0, 9.3)), ((-3.7, 0, 0.85), (0.72, 0, 9.5))) + ((((0.6, 1.15, 0.8), (0.72, 0, 8.0)), ((0.6, -1.15, 0.8), (0.72, 0, 8.0))) if lod == 0 else ()):
            m.pezzo(tubo([a, b], 0.012, "x", 3, morbido=False), "metallo", 0x8a8d90)
        if k == 2:
            def vela(a, b, c, pancia, col):
                a, b, c = map(np.array, (a, b, c))
                n = 7 if lod == 0 else 3
                G = []
                for v in np.linspace(0, 1, n):
                    r = []
                    for u in np.linspace(0, 1, n):
                        p = (a * (1 - u) + b * u) * (1 - v) + c * v
                        r.append(p + np.array([0, pancia * np.sin(np.pi * u) * (1 - v) ** 0.7 * (0.35 + v), 0]))
                    G.append(r)
                m.griglia(G, "ombrello", col, 0, 60)
                m.pezzi[-1].parte = PARTE["opaco"]
                m.pezzi[-1].F = np.vstack([m.pezzi[-1].F, m.pezzi[-1].F[:, ::-1]])
            vela((0.66, 0, 1.85), (-2.6, 0.45, 1.80), (0.70, 0, 9.3), 0.55, 0xf2efe6)
            vela((3.55, 0, 1.05), (0.4, 0.75, 1.15), (0.85, 0, 8.6), 0.55, 0xf2efe6)
        else:
            m.pezzo(tubo([(0.6, 0, 1.90), (-1.0, 0, 1.92), (-2.6, 0, 1.84)], [0.13, 0.15, 0.08], "x", 6, morbido=False), "opaco", 0x24507a)
    else:                                                                     # gozzo di legno con il telo
        o = scafo(m, 4.6, 1.7, 0.52, lod, "opaco", 0x7a4a2a, prua=0.55, giu=0.2, poppa=0.66, insella=0.18)
        i = len(m.pezzi)
        A = o[1:-1]
        G = [[p, p * (1, 0.55, 1) + (0, 0, 0.13), p * (1, 0, 1) + (0, 0, 0.20)] for p in A]
        m.griglia(G, "vernice", 0xffffff, 0, 60)
        m.pezzi[-1].parte = PARTE["tessuto"]
        m.pezzi[-1].col = colore(0x35607a)
        m.specchia(i)
    return m


def scia():
    """Ventaglio di schiuma dietro a una barca: uv = (di traverso -1..1, metri dietro la poppa / lunghezza barca)."""
    m = Modello()
    U, V = np.linspace(-1, 1, 7), np.linspace(-0.5, 5.0, 23)
    G = [[(-v, u * (0.10 + 0.085 * max(v + 0.5, 0) ** 0.9), 0.0) for u in U] for v in V]
    m.griglia(G, "scia", 0xffffff, 0, 60, uv=[(u, v) for v in V for u in U])
    if m.pezzi[0].F.size:
        a, b, c = (m.pezzi[0].V[m.pezzi[0].F[0, i]] for i in range(3))
        if np.cross(b - a, c - a)[2] < 0:
            m.pezzi[0].F = m.pezzi[0].F[:, ::-1]
    return m


def principale():
    FUORI.mkdir(parents=True, exist_ok=True)
    f, veloce = File(), "--veloce" in ARG
    def scrivi(nome, m, raggi, lontano=0.35, terra=True):
        p = m.finito(0 if veloce else raggi, lontano, terra)
        print("%s: %d triangoli, %d vertici" % (nome, len(p["F"]), len(p["P"])), flush=True)
        f.aggiungi(nome, p)
    for k in range(8):
        for lod in range(3):
            officina(1.0, lod)
            scrivi("persona%d_%d" % (k, lod), persona(k, lod), 20 if lod < 2 else 12)
    for k, n in enumerate(("piccione", "gabbiano", "germano", "stormo")):
        for lod in range(2):
            officina(1.0, lod)
            scrivi("%s_%d" % (n, lod), uccello(k, lod), 0)
    for k, n in enumerate(("battello", "motoscafo", "vela", "gozzo", "vela_giu")):
        for lod in range(2):
            officina({0: 1.0, 1: 0.6}[lod], lod)
            scrivi("%s_%d" % (n, lod), barca(k, lod), 16, 1.6 if k == 0 else 0.6, False)
    officina(1.0, 0)
    scrivi("scia", scia(), 0)
    n = f.scrivi(FUORI / "vivi.glb")
    print("vivi.glb %.2f MB" % (n / 1e6))


principale()
