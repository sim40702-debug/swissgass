# Interni della Drift GT: vasca, sedili a guscio con cinture, plancia, volante, leve, pedali e gabbia.
import math

import numpy as np

import sdf
from ciclistica import etichetta
from drift_forma import *
from drift_forma import F as SC
from forme import (O, TAU, Pezzo, cilindro, giro, guscio, lastra, lastra_lato, lofto, profilo_tondo, raccorda, scatola, specchio, spline, superficie,
                   terna, tinta_piena, tornio, tubo, unita, vite)
from pelle import pannello

Y = v3(0, 1, 0)
R_VOL = 0.166
PEDALI = {"gas": v3(1.905, 0.270, 0.365), "freno": v3(1.880, 0.365, 0.380), "frizione": v3(1.880, 0.470, 0.380)}
CAMBIO, FRENO_MANO = v3(1.395, 0.020, 0.700), v3(1.300, 0.105, 0.690)


def verso(G, d):
    n = np.cross(G[0, 1] - G[0, 0], G[1, 0] - G[0, 0])
    return G if n @ v3(d) > 0 else G[::-1]


def interni():
    vasca()
    for l in (1, -1):
        sedile(l)
    plancia()
    comandi()
    gabbia()


def vasca():
    # pavimento con tunnel centrale, dalla paratia ai sedili dietro
    x = [(-0.42, 0.36, 0.40), (0.10, 0.30, 0.42), (0.45, 0.225, 0.40), (1.20, 0.220, 0.40), (1.85, 0.225, 0.42), (2.02, 0.420, 0.46), (2.06, 0.700, 0.70)]
    A = np.array([[(a, y, z if abs(y) > 0.17 else t) for y, z in ((-0.70, f + 0.06), (-0.66, f), (-0.19, f), (-0.13, 0), (-0.08, 0), (0.08, 0), (0.13, 0), (0.19, f), (0.66, f), (0.70, f + 0.06))] for a, f, t in x])
    n = O.n(16, 7)
    from scipy.interpolate import interp1d
    G = interp1d(np.linspace(0, 1, len(x)), A, axis=0)(np.linspace(0, 1, n))
    O.metti(guscio(verso(G, (0, 0, 1)), 0.004, "plastica_interni"), lod=2)
    # paratia dietro
    G = np.array([[(-0.10 - 0.30 * (z - 0.40), y, z) for y in (-0.66, 0, 0.66)] for z in (0.34, 0.60, 0.96)])
    O.metti(guscio(verso(G, (1, 0, 0)), 0.004, "plastica_interni"), lod=1)
    G = np.array([[(x_, y, 0.945) for y in (-0.60, 0, 0.60)] for x_ in (-0.44, -0.26)])
    O.metti(guscio(verso(G, (0, 0, 1)), 0.004, "plastica_interni"), lod=1)
    for l in (1, -1):              # soglie
        O.metti(scatola((1.40, 0.745 * l, 0.305), (1.20, 0.090, 0.130), 0.020, "plastica_interni"), lod=1)
        O.metti(scatola((1.55, 0.420 * l, 0.233), (0.55, 0.42, 0.010), 0.004, "gomma"), lod=0)


def sedile(l):
    """Sedile a guscio da gara, con fianchi, fori per le cinture e imbottiture."""
    c = v3(0, 0.380 * l, 0)
    # linea di mezzo (x, z) dal bordo davanti della seduta fino al poggiatesta
    m = spline(np.array([(1.445, 0.405), (1.300, 0.372), (1.120, 0.335), (0.985, 0.345), (0.900, 0.440), (0.845, 0.620), (0.795, 0.820), (0.760, 0.985), (0.742, 1.115)]), O.n(34, 9))
    s = np.linspace(0, 1, len(m))
    largo = np.interp(s, [0, 0.25, 0.42, 0.62, 0.80, 0.88, 1.0], [0.215, 0.232, 0.225, 0.232, 0.245, 0.170, 0.135])
    alto = np.interp(s, [0, 0.10, 0.30, 0.42, 0.60, 0.80, 0.87, 0.94, 1.0], [0.050, 0.115, 0.135, 0.125, 0.150, 0.130, 0.090, 0.130, 0.080])
    t = unita(np.gradient(m, axis=0))
    nn = np.column_stack([t[:, 1], -t[:, 0]])                        # verso chi siede
    if nn[0, 1] < 0:
        nn = -nn
    k = O.n(17, 7)
    G = []
    for p, n, w, h in zip(m, nn, largo, alto):
        riga = []
        for a in np.linspace(-1, 1, k):
            b = abs(a)
            y = w * np.sign(a) * min(1.0, (b / 0.80)) if b < 0.80 else w * np.sign(a) * (1.0 + 0.06 * (b - 0.80) / 0.20)
            su = h * max(0.0, (b - 0.62) / 0.38) ** 1.35
            riga.append((p[0] + n[0] * su, y, p[1] + n[1] * su))
        G.append(riga)
    G = np.array(G) + c
    O.metti(guscio(verso(G, (0, 0, 1)), 0.009, "carbonio"), lod=2)
    # imbottiture
    def cuscini(s0, s1, k0, spess, righe):
        i = np.linspace(s0, s1, O.n(righe, 4))
        Q = np.stack([np.interp(i, s, m[:, j]) for j in range(2)], 1)
        N = np.stack([np.interp(i, s, nn[:, j]) for j in range(2)], 1)
        W = np.interp(i, s, largo) * k0
        A = []
        for j, (p, n, w) in enumerate(zip(Q, N, W)):
            e = math.sin(math.pi * min(1, max(0, (j + 0.35) / (len(i) - 0.3)))) ** 0.3
            onda = 0.0035 * math.cos(j * math.pi * 0.5)
            sez = raccorda([(-w, 0.004), (w, 0.004), (w * 0.99, spess * e + 0.004), (0, spess * 0.72 * e + 0.004 + onda), (-w * 0.99, spess * e + 0.004)], 0.018, O.n(5, 2))
            A.append([(p[0] + n[0] * h, y, p[1] + n[1] * h) for y, h in sez])
        A = np.array(A) + c
        v = np.cross(A[1, 1] - A[1, 0], A[2, 0] - A[1, 0]) @ (A[1, 0] - A[1].mean(axis=0))
        O.metti(lofto(A, "tessuto", inverti=v < 0, angolo=60), lod=1)
    cuscini(0.02, 0.36, 0.78, 0.045, 14)
    cuscini(0.42, 0.79, 0.74, 0.040, 16)
    cuscini(0.86, 0.985, 0.80, 0.036, 7)
    # cinture a sei punti
    for y in (-0.080, 0.080):
        P = [(0.700, y * 0.75, 0.940), (0.790, y, 0.985), (0.865, y, 0.860), (0.945, y * 0.95, 0.640), (1.040, y * 0.55, 0.480), (1.085, y * 0.25, 0.430)]
        O.metti(tubo([v3(p) + c for p in P], 1.0, "cintura", sezione=raccorda([(-0.0016, -0.024), (0.0016, -0.024), (0.0016, 0.024), (-0.0016, 0.024)], 0.0008, 2), su=(0, 1, 0), passo=0.03), lod=1)
        P = [(0.990, y * 2.75, 0.420), (1.030, y * 2.2, 0.455), (1.070, y * 1.1, 0.445), (1.085, y * 0.3, 0.432)]
        O.metti(tubo([v3(p) + c for p in P], 1.0, "cintura", sezione=raccorda([(-0.0016, -0.024), (0.0016, -0.024), (0.0016, 0.024), (-0.0016, 0.024)], 0.0008, 2), su=(1, 0, 0.6), passo=0.03), lod=1)
    q = v3(1.090, 0, 0.436) + c
    O.metti(tornio(profilo_tondo([(0, -0.008), (0.028, -0.008), (0.030, 0.002), (0.022, 0.009), (0, 0.010)], 0.002, 3), q, (0.55, 0, 0.83), "alluminio", 24), lod=1)
    # attacchi al pavimento
    for y in (-0.235, 0.235):
        O.metti(lastra_lato(raccorda([(1.330, 0.232), (0.930, 0.232), (0.940, 0.262), (1.000, 0.370), (1.050, 0.345), (1.240, 0.352), (1.330, 0.262)], 0.012, 4), [], c[1] + y, 0.006, "alluminio_nero", smusso=0.001), lod=1)
    O.metti(scatola(v3(1.16, 0, 0.242) + c, (0.34, 0.44, 0.012), 0.003, "alluminio_nero"), lod=0)


def plancia():
    # corpo della plancia: sezione (x, z) portata da un lato all'altro
    st = np.linspace(-0.70, 0.70, O.n(24, 8))
    A = []
    for y in st:
        g = math.exp(-((y - 0.38) / 0.19) ** 4)                       # palpebra sopra gli strumenti
        cn = math.exp(-(y / 0.16) ** 4)
        sez = [(2.050, 0.925), (1.900, 0.945), (1.760, 0.935 + 0.052 * g), (1.655 - 0.020 * g, 0.915 + 0.060 * g), (1.640 - 0.016 * g, 0.895 + 0.050 * g), (1.700 - 0.035 * cn, 0.855 - 0.02 * g), (1.690 - 0.075 * cn, 0.720), (1.740 - 0.105 * cn, 0.620), (1.860 - 0.10 * cn, 0.560), (2.050, 0.560)]
        A.append([(x, y, z) for x, z in raccorda(sez, 0.020, O.n(4, 2))])
    A = np.array(A)
    v = np.cross(A[0, 1] - A[0, 0], A[-1, 0] - A[0, 0]) @ (A[0, 0] - A[0].mean(axis=0))
    O.metti(lofto(A, "plastica_interni", inverti=v < 0, angolo=50), lod=2)
    # quadro strumenti a schermo e tre manometri
    n = unita(v3(-0.93, 0, 0.36))
    u, w = v3(0, -1, 0), unita(np.cross(n, v3(0, -1, 0)))
    w = w if w[2] > 0 else -w
    R = np.stack([u, w, np.cross(u, w)], 1)
    c = v3(1.648, 0.380, 0.905)
    O.metti(scatola(c - n * 0.012, (0.286, 0.112, 0.030), 0.010, "plastica_nera", R, 3), lod=1)
    O.metti(etichetta(c + n * 0.0045, u, w, 0.262, 0.092, None, mat="display"), lod=1)
    for k in range(3):
        p = v3(1.700, 0.090 - k * 0.090, 0.975)
        O.metti(tornio(profilo_tondo([(0, -0.050), (0.026, -0.048), (0.030, -0.01), (0.031, 0.006), (0.027, 0.008), (0.026, 0.0)], 0.002, 3), p, n, "plastica_nera", 28), lod=1)
        O.metti(tornio([(0.0262, 0.001), (0, 0.001)], p, n, "alluminio_nero", 24), lod=1)
        O.metti(scatola(p + n * 0.0025 + w * 0.006 + u * 0.004, (0.0018, 0.022, 0.0012), 0.0004, "cintura", R @ giro((0, 0, 1), -35 + 30 * k), 1), lod=0)
        for a in np.linspace(-2.2, 2.2, 9):
            O.metti(scatola(p + n * 0.0016 + R @ v3(math.sin(a) * 0.021, math.cos(a) * 0.021, 0), (0.0014, 0.005, 0.0008), 0.0002, "plastica_grigia", R @ giro((0, 0, 1), -math.degrees(a)), 1), lod=0)
    # consolle: interruttori con paletta, bocchette, manopole
    n2 = unita(v3(-0.97, 0, 0.22))
    w2 = unita(np.cross(n2, u))
    w2 = w2 if w2[2] > 0 else -w2
    R2 = np.stack([u, w2, np.cross(u, w2)], 1)
    b = v3(1.606, 0.0, 0.765)
    O.metti(scatola(b, (0.225, 0.120, 0.016), 0.006, "carbonio", R2, 2), lod=1)
    for k in range(5):
        q = b + n2 * 0.008 + u * (-0.080 + k * 0.040) + w2 * 0.026
        O.metti(cilindro(q, q + n2 * 0.006, 0.0085, "alluminio", 12, 0.001), lod=0)
        O.metti(tubo([q + n2 * 0.004, q + n2 * 0.026 + w2 * (0.008 if k % 2 else -0.008)], [0.0030, 0.0042], "alluminio", 8), lod=0)
    for k in range(3):
        q = b + n2 * 0.008 + u * (-0.065 + k * 0.065) - w2 * 0.030
        O.metti(tornio(profilo_tondo([(0, 0), (0.017, 0), (0.0155, 0.014), (0, 0.015)], 0.002, 3), q, n2, "plastica_nera" if k else "cintura", 20), lod=0)
    for y in (0.625, 0.135, -0.135, -0.625):
        p = v3(1.688 if abs(y) > 0.3 else 1.664, y, 0.880 if abs(y) > 0.3 else 0.872)
        O.metti(tornio(profilo_tondo([(0.026, -0.004), (0.034, -0.004), (0.034, 0.006), (0.027, 0.007), (0.026, -0.002)], 0.002, 3), p, n, "alluminio_nero", 26), lod=1)
        for k in range(4):
            O.metti(scatola(p + w * (-0.0165 + k * 0.011), (0.050, 0.0020, 0.012), 0.0006, "plastica_nera", R @ giro((1, 0, 0), 20), 1), lod=0)
    O.metti(etichetta(v3(1.6975, -0.400, 0.795), u, v3(0, 0, 1), 0.001, 0.001, "nero", mat="plastica_nera"), lod=0)
    # specchietto interno
    p = v3(1.330, 0.0, 1.205)
    O.metti(scatola(p, (0.022, 0.270, 0.062), 0.010, "plastica_nera", giro((0, 1, 0), 8) @ giro((0, 0, 1), 6), 3), lod=1)
    Rs = giro((0, 1, 0), 8) @ giro((0, 0, 1), 6)
    O.metti(scatola(p + Rs @ v3(-0.0108, 0, 0), (0.0024, 0.250, 0.050), 0.001, "specchio", Rs, 1), lod=1)
    O.metti(tubo([p + v3(0.008, 0, 0.02), p + v3(0.045, 0, 0.055)], 0.007, "plastica_nera", 8), lod=0)


def volante(c, n):
    """Volante a tre razze: corona in pelle, segno in alto, pulsante al centro. c = centro, n = verso il pilota."""
    c, n = v3(c), unita(n)
    R = terna(n, (0, 0, 1))
    if (R[:, 0] @ Y) < 0:
        R[:, :2] *= -1
    x, y = R[:, 0], R[:, 1]
    x, y = (x, y) if abs(x @ Y) > 0.9 else (y, x)
    su = y if y[2] > 0 else -y
    a = np.linspace(0, TAU, O.n(72, 20))
    P = c + np.outer(np.cos(a), x) * R_VOL + np.outer(np.sin(a), su) * R_VOL
    k = 1 + 0.10 * np.cos(4 * a + math.pi) * 0.5
    O.metti(tubo(P, 0.0158 * k, "pelle_volante", 14, morbido=False, tappi=False))
    t = np.linspace(math.pi / 2 - 0.10, math.pi / 2 + 0.10, 6)
    O.metti(tubo(c + np.outer(np.cos(t), x) * R_VOL + np.outer(np.sin(t), su) * R_VOL, 0.0166, "cintura", 14, morbido=False), lod=1)
    A = np.stack([x, su, np.cross(x, su)], 1)
    if A[:, 2] @ n < 0:
        A = np.stack([-x, su, np.cross(-x, su)], 1)
    g = 0.034                       # il mozzo sta piu' avanti della corona (calice)
    for w in (0.0, math.pi, -math.pi / 2):
        d = A @ v3(math.cos(w), math.sin(w), 0)
        e = A @ v3(-math.sin(w), math.cos(w), 0)
        G = np.array([[c + d * r + e * s * h - n * q for s in (-1, 0, 1)] for r, h, q in ((0.030, 0.026, g), (0.075, 0.017, g * 0.92), (0.120, 0.015, g * 0.40), (0.156, 0.020, 0.002))])
        G = superficie(G, O.n(9, 4), 5)
        O.metti(guscio(verso(G, n), 0.004, "alluminio_nero"), lod=1)
        for r in ((0.085, 0.108) if O.lod == 0 else ()):
            pp = c + d * r - n * (g * (0.86 if r < 0.1 else 0.55) - 0.0012)
            O.metti(tinta_piena(tornio([(0.0075, 0.0), (0, 0.0004)], pp, n, "plastica_nera", 14), 0.15), lod=0)
    m = c - n * g
    O.metti(tornio(profilo_tondo([(0.0, -0.012), (0.044, -0.010), (0.046, 0.004), (0.030, 0.010), (0.028, 0.018), (0.024, 0.021), (0, 0.022)], 0.002, 3), m, n, "plastica_nera", 32), lod=1)
    for i in range(6):
        b = i / 6 * TAU
        O.metti(vite(m + n * 0.005 + A @ v3(math.cos(b) * 0.037, math.sin(b) * 0.037, 0), n, 0.0032), lod=0)
    O.metti(cilindro(m - n * 0.115, m - n * 0.008, 0.036, "alluminio_nero", 24, 0.004), lod=1)
    O.metti(cilindro(m - n * 0.300, m - n * 0.110, 0.024, "plastica_nera", 18), lod=1)
    for s in (1, -1):               # levette frecce e luci
        O.metti(tubo([m - n * 0.085 + A @ v3(0.03 * s, 0, 0), m - n * 0.060 + A @ v3(0.110 * s, 0.022, 0), m - n * 0.050 + A @ v3(0.150 * s, 0.030, 0)], [0.0065, 0.0060, 0.0085], "plastica_nera", 10), lod=0)


def comandi():
    # cambio con soffietto e pomello, freno a mano idraulico verticale, pedali
    b = v3(1.420, 0.020, 0.430)
    O.metti(tornio([(0.075, 0.0), (0.062, 0.020), (0.066, 0.030), (0.048, 0.050), (0.052, 0.060), (0.032, 0.085), (0.015, 0.105)], b, (0, 0, 1), "pelle_volante", 24, angolo=35), lod=1)
    O.metti(tubo([b + v3(0, 0, 0.09), CAMBIO - v3(0, 0, 0.02)], 0.0085, "acciaio", 12), lod=1)
    O.metti(tornio(profilo_tondo([(0, -0.030), (0.013, -0.028), (0.020, 0.0), (0.024, 0.016), (0.018, 0.034), (0, 0.040)], 0.006, 4), CAMBIO, (-0.10, 0, 1), "alluminio", 24, angolo=70), lod=1)
    f = v3(1.320, 0.105, 0.420)
    O.metti(scatola(f + v3(0.01, 0, 0.018), (0.130, 0.050, 0.050), 0.008, "alluminio_nero"), lod=1)
    O.metti(tubo([f + v3(0, 0, 0.03), f + v3(-0.004, 0, 0.14), FRENO_MANO - v3(0, 0, 0.04)], 0.0105, "alluminio", 12), lod=1)
    O.metti(tornio(profilo_tondo([(0.012, -0.075), (0.0185, -0.070), (0.0185, 0.040), (0.015, 0.048), (0, 0.049)], 0.003, 3), FRENO_MANO, (-0.03, 0, 1), "cintura", 18), lod=1)
    O.metti(cilindro(f + v3(0.05, 0, 0.040), f + v3(0.130, 0, 0.040), 0.013, "alluminio_nero", 14, 0.002), lod=0)
    for nome, p in PEDALI.items():
        largo = 0.050 if nome == "gas" else 0.066
        alto = 0.150 if nome == "gas" else 0.075
        d = unita(v3(-0.80, 0, 0.60))
        A = np.stack([Y, unita(np.cross(d, Y)) * (1 if np.cross(d, Y)[2] > 0 else -1), d], 1)
        if np.linalg.det(A) < 0:
            A[:, 0] *= -1
        O.metti(lastra(raccorda([(-largo / 2, -alto / 2), (largo / 2, -alto / 2), (largo / 2, alto / 2), (-largo / 2, alto / 2)], 0.010, 4), [], 0.006, "alluminio", 0.0015, p, A), lod=1)
        for a in (-1, 0, 1):
            for b_ in np.linspace(-alto / 2 + 0.014, alto / 2 - 0.014, 6 if nome == "gas" else 3):
                O.metti(tornio([(0.0040, 0), (0.0040, 0.003), (0.0020, 0.0032)], p + A @ v3(a * largo * 0.30, b_, 0.003), d, "gomma", 8), lod=0)
        O.metti(tubo([p - d * 0.006, p + v3(0.055, 0, 0.060), p + v3(0.060, 0, 0.230)], 0.0085, "alluminio_nero", 10), lod=1)
    O.metti(scatola((1.900, 0.590, 0.330), (0.020, 0.080, 0.200), 0.006, "alluminio", giro((0, 1, 0), -36)), lod=1)


def gabbia():
    """Rollbar: arco dietro i sedili, diagonali e barre alle porte."""
    M = "gabbia"
    r = 0.0205
    arco_ = [(0.600, 0.625, 0.260), (0.600, 0.640, 0.700), (0.600, 0.615, 1.000), (0.600, 0.560, 1.180), (0.600, 0.430, 1.236), (0.600, 0.0, 1.250)]
    O.metti(tubo(arco_ + [(x, -y, z) for x, y, z in arco_[-2::-1]], r, M, 14, passo=0.05), lod=1)
    O.metti(cilindro((0.600, -0.630, 0.880), (0.600, 0.630, 0.880), r * 0.9, M, 14), lod=1)
    O.metti(cilindro((0.600, 0.560, 1.170), (0.600, -0.620, 0.320), r * 0.85, M, 14), lod=1)
    for l in (1, -1):
        O.metti(tubo([(0.590, 0.500 * l, 1.215), (0.20, 0.500 * l, 1.020), (-0.10, 0.490 * l, 0.620), (-0.14, 0.490 * l, 0.440)], r * 0.9, M, 12, passo=0.06), lod=1)
        O.metti(tubo([(0.610, 0.560 * l, 1.185), (0.900, 0.560 * l, 1.225), (1.200, 0.550 * l, 1.195), (1.560, 0.600 * l, 1.050), (1.860, 0.645 * l, 0.880), (1.900, 0.660 * l, 0.500), (1.900, 0.660 * l, 0.270)], r * 0.9, M, 12, passo=0.06), lod=1)
        O.metti(tubo([(0.620, 0.640 * l, 0.640), (1.250, 0.690 * l, 0.440), (1.880, 0.662 * l, 0.390)], r * 0.85, M, 12, passo=0.08), lod=1)
        O.metti(scatola((0.600, 0.625 * l, 0.245), (0.110, 0.110, 0.008), 0.002, "alluminio_nero"), lod=0)


def pannello_porta(l):
    """Rivestimento della porta visto da dentro, con maniglia e tirante."""
    x = np.linspace(0.84, 1.96, O.n(12, 5))
    G = np.array([[(a, l * (0.735 - 0.020 * b - 0.012 * math.sin(b * math.pi)), 0.300 + 0.610 * b) for b in (0, 0.25, 0.5, 0.75, 1.0)] for a in x])
    O.metti(guscio(verso(G, (0, -l, 0)), 0.004, "plastica_interni"), lod=1)
    O.metti(scatola((1.36, 0.700 * l, 0.640), (0.360, 0.040, 0.046), 0.014, "tessuto", None, 3), lod=1)
    O.metti(tubo([(1.62, 0.712 * l, 0.760), (1.66, 0.690 * l, 0.768), (1.72, 0.690 * l, 0.768), (1.75, 0.712 * l, 0.760)], 0.0065, "alluminio", 10), lod=0)
    O.metti(tubo([(1.06, 0.712 * l, 0.560), (1.10, 0.685 * l, 0.548), (1.20, 0.683 * l, 0.545), (1.24, 0.712 * l, 0.556)], 1.0, "cintura", sezione=raccorda([(-0.0015, -0.012), (0.0015, -0.012), (0.0015, 0.012), (-0.0015, 0.012)], 0.0006, 2), su=(0, 0, 1)), lod=0)
