# Telaio, motore, scarico, radiatori, ammortizzatore, pedane e comandi a pedale.

import math

import numpy as np

import sdf
from ciclistica import etichetta
from forme import (O, TAU, Pezzo, asola, cerchio2, cilindro, dado, guscio, lastra, lastra_lato, lofto, profilo_tondo, raccorda,
                   scatola, spline, strisce, superficie, terna, tinta_piena, tornio, tubo, unita, v3, vite, giro, specchio)
from misure import *

Y = v3(0, 1, 0)
QUADRA = raccorda([(-1, -1), (1, -1), (1, 1), (-1, 1)], 0.45, 4)


def saldatura(punti, r=0.0028, mat="vernice_telaio"):
    """Cordone di saldatura a squamette."""
    P = spline(np.asarray(punti, float), 22 if LEGGERO else 40)
    k = np.arange(len(P))
    O.metti(tubo(P, r * (1 + 0.22 * np.sin(k * 1.9)), mat, 6, morbido=False), lod=0)


# ------------------------------------------------------------------ telaio

def telaio():
    T0 = asse_sterzo(0.700)
    basso, alto = asse_sterzo(0.632), asse_sterzo(0.768)
    M = "vernice_telaio"
    # cannotto con fazzoletti di rinforzo: un pezzo unico fuso
    def testa(P):
        c = sdf.disco(P, basso, alto, 0.0315, 0.002)
        for l in (1, -1):
            c = sdf.unione(c, sdf.capsula(P, asse_sterzo(0.742), (1.000, 0.070 * l, 0.930), 0.0175, 0.0175), 0.022)
            c = sdf.unione(c, sdf.capsula(P, asse_sterzo(0.668) + v3(-0.01, 0, 0), (1.010, 0.073 * l, 0.860), 0.0130, 0.0130), 0.018)
        c = sdf.unione(c, sdf.capsula(P, asse_sterzo(0.645) + v3(-0.010, 0, 0), (1.092, 0, 0.740), 0.0190, 0.0190), 0.022)
        c = sdf.unione(c, sdf.interseca(sdf.scatola(P, (1.085, 0, 0.865), (0.10, 0.012, 0.13), 0.003), sdf.sfera(P, (1.11, 0, 0.86), 0.075)), 0.008)
        return sdf.togli(c, sdf.disco(P, asse_sterzo(0.5), asse_sterzo(0.9), 0.0235), 0.001)
    O.metti(sdf.fondi(testa, (0.98, -0.11, 0.72), (1.22, 0.11, 1.02), 0.0026, 3600, M))
    for s, d in ((0.625, 1), (0.768, 1)):
        O.metti(tornio(profilo_tondo([(0.016, 0), (0.0335, 0), (0.0335, 0.008), (0.016, 0.008)], 0.0015, 3), asse_sterzo(s), ASSE, "alluminio_nero", 28), lod=1)
    sez = QUADRA
    for l in (1, -1):
        # trave perimetrale: ovale alto, scende fino alla piastra del forcellone
        P = [(1.005, 0.071, 0.928), (0.930, 0.094, 0.893), (0.850, 0.108, 0.838), (0.760, 0.114, 0.752), (0.670, 0.115, 0.640), (0.602, 0.110, 0.530), (0.578, 0.104, 0.450)]
        O.metti(tubo([(x, y * l, z) for x, y, z in P], [0.0195, 0.0205, 0.0215, 0.0215, 0.0210, 0.0200, 0.0190], M, sezione=np.column_stack([QUADRA[:, 0] * 1.05, QUADRA[:, 1] * 0.62]), su=np.cross(unita(v3(-0.9, 0.2 * l, -0.4)), Y), passo=0.018))
        P = [(1.012, 0.073, 0.858), (0.930, 0.093, 0.800), (0.840, 0.104, 0.742), (0.770, 0.110, 0.735)]
        O.metti(tubo([(x, y * l, z) for x, y, z in P], 0.0115, M, 12))
        # culla: dal tubo davanti, sotto il motore, fino alla piastra
        P = [(1.088, 0.004, 0.560), (1.076, 0.030, 0.480), (1.055, 0.060, 0.390), (1.015, 0.078, 0.285), (0.945, 0.085, 0.212), (0.850, 0.087, 0.192), (0.740, 0.088, 0.200), (0.640, 0.094, 0.255), (0.588, 0.102, 0.340)]
        O.metti(tubo([(x, y * l, z) for x, y, z in P], 0.0140, M, 14))
        # piastra del forcellone, fusa
        C = raccorda([(0.555, 0.480), (0.600, 0.545), (0.632, 0.545), (0.628, 0.460), (0.618, 0.380), (0.620, 0.310), (0.596, 0.285), (0.560, 0.330), (0.536, 0.395), (0.538, 0.440)], 0.016, O.n(5, 2))
        fo = [cerchio2(0.575, 0.415, 0.0155, 18)] + ([raccorda([(0.572, 0.470), (0.598, 0.510), (0.606, 0.470), (0.596, 0.446)], 0.008, 4), raccorda([(0.572, 0.372), (0.598, 0.384), (0.602, 0.330), (0.588, 0.318)], 0.008, 4)] if O.lod == 0 else [])
        O.metti(lastra_lato(C, fo, 0.1065 * l, 0.016, M, smusso=0.003))
        O.metti(tornio(profilo_tondo([(0.0085, 0), (0.0215, 0), (0.0215, 0.006), (0.0125, 0.010), (0.0085, 0.010), (0.0080, 0.002), (0, 0.002)], 0.001, 2), (0.575, 0.1145 * l, 0.415), Y * l, "acciaio", 20), lod=1)
        # telaietto posteriore d'alluminio
        O.metti(tubo([(0.735, 0.100 * l, 0.790), (0.60, 0.094 * l, 0.832), (0.40, 0.088 * l, 0.862), (0.15, 0.078 * l, 0.882), (-0.10, 0.060 * l, 0.915)], 0.0105, "alluminio", sezione=sez, su=(0, 1, 0), passo=0.03), lod=1)
        O.metti(tubo([(0.625, 0.103 * l, 0.560), (0.47, 0.098 * l, 0.660), (0.25, 0.088 * l, 0.790), (0.12, 0.080 * l, 0.872)], 0.0095, "alluminio", sezione=sez, su=(0, 1, 0), passo=0.03), lod=1)
        O.metti(vite(v3(0.735, 0.112 * l, 0.790), Y * l, 0.0065, rondella=True), lod=0)
        O.metti(vite(v3(0.625, 0.116 * l, 0.560), Y * l, 0.0065, rondella=True), lod=0)
        # saldature dove i tubi si incontrano
        for c, n, r in ((v3(0.770, 0.110 * l, 0.735), v3(-1, 0.1 * l, 0.1), 0.0125), (v3(0.594, 0.100 * l, 0.330), v3(-0.4, 0, 0.9), 0.0150), (v3(0.586, 0.107 * l, 0.480), v3(-0.3, 0, -0.95), 0.0195)):
            R = terna(n)
            saldatura([c + R @ v3(math.cos(a) * r, math.sin(a) * r, 0) for a in np.linspace(0, TAU, 10)])
        # attacchi motore in alto
        O.metti(lastra_lato(raccorda([(0.955, 0.800), (0.985, 0.835), (0.900, 0.780), (0.885, 0.735), (0.905, 0.730)], 0.008, 4), [], 0.070 * l, 0.005, "alluminio_nero", smusso=0.001), lod=1)
        O.metti(lastra_lato(raccorda([(1.060, 0.420), (1.045, 0.350), (0.955, 0.300), (0.940, 0.330), (0.985, 0.400)], 0.010, 4), [cerchio2(1.005, 0.360, 0.012, 12)] if O.lod == 0 else [], 0.066 * l, 0.006, "alluminio_nero", smusso=0.001), lod=1)
        O.metti(vite(v3(0.958, 0.069 * l, 0.322), Y * l, 0.0065, rondella=True), lod=0)
        O.metti(vite(v3(1.040, 0.069 * l, 0.382), Y * l, 0.0055, rondella=True), lod=0)
    # tubo centrale davanti
    O.metti(tubo([(1.094, 0, 0.760), (1.094, 0, 0.660), (1.086, 0, 0.545)], [0.0195, 0.0185, 0.0190], M, 16))
    O.metti(sdf.fondi(lambda P: sdf.unione(sdf.unione(sdf.capsula(P, (1.090, 0, 0.62), (1.086, 0, 0.545), 0.0185), sdf.capsula(P, (1.088, 0.006, 0.556), (1.071, 0.036, 0.465), 0.0142), 0.018), sdf.capsula(P, (1.088, -0.006, 0.556), (1.071, -0.036, 0.465), 0.0142), 0.018),
                      (1.04, -0.06, 0.44), (1.12, 0.06, 0.65), 0.0026, 900, M), lod=1)
    # traverse
    for a, r in (((0.690, 0, 0.665), 0.014), ((0.612, 0, 0.545), 0.013), ((0.700, 0, 0.205), 0.011)):
        O.metti(cilindro(v3(a[0], -0.105 if a[2] > 0.3 else -0.088, a[2]), v3(a[0], 0.105 if a[2] > 0.3 else 0.088, a[2]), r, M, 12), lod=1)
    O.metti(cilindro((0.05, -0.078, 0.888), (0.05, 0.078, 0.888), 0.008, "alluminio", 8), lod=0)
    # paramotore in alluminio
    C = [[(x, y * w, z) for y, z in ((-0.105, zz + 0.050 * h), (-0.099, zz + 0.012 * h), (-0.080, zz), (0.080, zz), (0.099, zz + 0.012 * h), (0.105, zz + 0.050 * h))]
         for x, zz, w, h in ((0.655, 0.200, 0.92, 0.4), (0.720, 0.176, 1.0, 0.9), (0.840, 0.168, 1.0, 1.0), (0.945, 0.186, 0.99, 0.9), (1.012, 0.242, 0.92, 0.6), (1.052, 0.318, 0.74, 0.25))]
    G = superficie(np.array(C), O.n(14, 4), O.n(16, 6))
    O.metti(guscio(G, 0.0035, "alluminio"), lod=1)


# ------------------------------------------------------------------ motore

CIL0 = v3(0.852, 0, 0.440)
CIL = unita(v3(0.13, 0, 0.99))            # il cilindro pende un po' in avanti


def cil(s, dx=0.0, y=0.0):
    av = v3(CIL[2], 0, -CIL[0])
    return CIL0 + CIL * s + av * dx + v3(0, y, 0)


def motore():
    F = "alluminio_fuso"
    sago = raccorda([(0.655, 0.480), (0.600, 0.450), (0.605, 0.360), (0.632, 0.275), (0.730, 0.222), (0.890, 0.222), (0.962, 0.268), (0.972, 0.360), (0.945, 0.430), (0.915, 0.478), (0.790, 0.492)], 0.030, 5)
    bulloni = [(0.665, 0.470), (0.612, 0.400), (0.640, 0.285), (0.735, 0.232), (0.885, 0.232), (0.957, 0.285), (0.962, 0.385), (0.915, 0.468)]

    def carter(P):
        q = P[:, [0, 2]]
        d = sdf.poligono(q, sago)
        c = sdf.estruso(d + 0.006, P[:, 1], 0.082, 0.014)
        c = sdf.unione(c, sdf.estruso(d, P[:, 1], 0.0055, 0.0015), 0.005)               # bordo dove si uniscono i due mezzi carter
        for x, z in bulloni:
            c = sdf.unione(c, sdf.disco(P, (x, -0.030, z), (x, 0.034, z), 0.0095, 0.0015), 0.007)
        for x in (0.70, 0.76, 0.82, 0.88):                                                # nervature sotto
            c = sdf.unione(c, sdf.scatola(P, (x, 0, 0.226), (0.006, 0.120, 0.016), 0.002), 0.006)
        # nervature a raggiera e tasche sui fianchi, come nelle fusioni vere
        for x, z in bulloni[:4] + [(0.655, 0.445), (0.700, 0.250), (0.800, 0.480)]:
            c = sdf.unione(c, sdf.capsula(P, (0.800, 0.0775, 0.362), (x + (0.800 - x) * 0.10, 0.0775, z + (0.362 - z) * 0.10), 0.0075, 0.0060), 0.007)
        for x, z, r in ((0.690, 0.325, 0.030), (0.735, 0.285, 0.022), (0.655, 0.375, 0.018)):
            c = sdf.togli(c, sdf.disco(P, (x, 0.0775, z), (x, 0.12, z), r, 0.004), 0.006)
        c = sdf.unione(c, sdf.disco(P, (0.700, 0.060, 0.352), (0.700, 0.090, 0.352), 0.0170, 0.003), 0.007)       # supporto albero del cambio
        c = sdf.unione(c, sdf.disco(P, (0.660, 0.060, 0.330), (0.660, 0.098, 0.330), 0.0150, 0.003), 0.007)
        c = sdf.unione(c, sdf.capsula(P, (0.905, -0.055, 0.430), (0.905, 0.055, 0.430), 0.0200), 0.018)               # contralbero davanti
        c = sdf.unione(c, sdf.scatola(P, cil(0.045), (0.128, 0.124, 0.050), 0.012, giro((0, 1, 0), math.degrees(math.atan2(CIL[0], CIL[2])))), 0.018)
        c = sdf.unione(c, sdf.disco(P, (0.728, -0.060, 0.520), (0.728, 0.052, 0.520), 0.030, 0.006), 0.016)   # motorino d'avviamento
        c = sdf.togli(c, sdf.disco(P, (0.728, 0.034, 0.520), (0.728, 0.037, 0.520), 0.034), 0.001)
        c = sdf.unione(c, sdf.disco(P, (0.575, -0.055, 0.415), (0.575, 0.055, 0.415), 0.028, 0.004), 0.020)
        return c
    O.metti(sdf.fondi(carter, (0.53, -0.10, 0.19), (1.0, 0.10, 0.58), 0.003, 6500, F))
    for x, z in bulloni:
        O.metti(vite(v3(x, 0.034, z), Y, 0.0048), lod=0)
        O.metti(vite(v3(x, -0.030, z), -Y, 0.0048), lod=0)

    # coperchio frizione (destra): primaria, frizione e pompa acqua in un'unica fusione
    fz, pr, pa = v3(0.742, 0, 0.372), v3(0.868, 0, 0.338), v3(0.925, 0, 0.283)
    sag = lambda P, dr: sdf.unione(sdf.unione(np.hypot(P[:, 0] - fz[0], P[:, 2] - fz[2]) - 0.0800 - dr, np.hypot(P[:, 0] - pr[0], P[:, 2] - pr[2]) - 0.0600 - dr, 0.05), np.hypot(P[:, 0] - pa[0], P[:, 2] - pa[2]) - 0.0300 - dr, 0.04)
    vit = []
    for a in np.linspace(math.radians(62), math.radians(262), 7):
        vit.append((fz[0] + math.cos(a) * 0.084, fz[2] + math.sin(a) * 0.084))
    vit += [(0.835, 0.268), (0.880, 0.262), (0.952, 0.302), (0.922, 0.374), (0.862, 0.404), (0.948, 0.262)]

    def cop_f(P):
        y = -P[:, 1]
        c = sdf.estruso(sag(P, 0.004), y - 0.088, 0.0085, 0.0015)
        c = sdf.unione(c, sdf.estruso(sag(P, -0.006), y - 0.095, 0.0185, 0.009), 0.007)
        c = sdf.unione(c, sdf.disco(P, fz - Y * 0.100, fz - Y * 0.1245, 0.0680, 0.006), 0.006)
        for x, z in vit:
            c = sdf.unione(c, sdf.disco(P, (x, -0.080, z), (x, -0.099, z), 0.0088, 0.0015), 0.006)
        c = sdf.unione(c, sdf.disco(P, pa - Y * 0.09, pa - Y * 0.128, 0.0290, 0.006), 0.008)
        c = sdf.unione(c, sdf.capsula(P, pa - Y * 0.116, pa + v3(0.030, -0.116, 0.032), 0.0135, 0.0115), 0.010)
        c = sdf.unione(c, sdf.capsula(P, pa - Y * 0.126, pa + v3(0.006, -0.146, 0.006), 0.0130, 0.0115), 0.006)
        for a in np.linspace(0, TAU, 5, endpoint=False):                                 # raggi in rilievo sulla primaria
            c = sdf.unione(c, sdf.capsula(P, pr - Y * 0.1115 + v3(math.cos(a), 0, math.sin(a)) * 0.012, pr - Y * 0.1105 + v3(math.cos(a), 0, math.sin(a)) * 0.040, 0.0040), 0.005)
        return c
    O.metti(sdf.fondi(cop_f, (0.64, -0.158, 0.23), (0.975, -0.074, 0.475), 0.0025, 5600, "motore_nero"))
    for x, z in vit:
        O.metti(vite(v3(x, -0.0988, z), -Y, 0.0044), lod=0)
    # tappo frizione smontabile
    n = 6
    C = cerchio2(0, 0, 0.0575, 60)
    O.metti(lastra_lato(C + [fz[0], fz[2]], [], -0.1262, 0.0055, "alluminio_rosso", smusso=0.0018), lod=1)
    for i in range(n):
        a = i / n * TAU + 0.3
        O.metti(vite(fz + v3(math.cos(a) * 0.0495, -0.1290, math.sin(a) * 0.0495), -Y, 0.0040), lod=0)
    O.metti(etichetta(fz - Y * 0.12925, (1, 0, 0), (0, 0, 1), 0.066, 0.034, "motore"), lod=0)
    # tappo olio e leva frizione idraulica
    O.metti(tornio(profilo_tondo([(0.0165, 0), (0.0165, 0.009), (0.013, 0.011), (0, 0.011)], 0.0015, 3), (0.822, -0.1080, 0.428), (0, -1, 0.25), "alluminio_rosso", 16), lod=0)

    # coperchio accensione (sinistra)
    ac = v3(0.868, 0, 0.338)
    vitA = [(ac[0] + math.cos(a) * 0.069, ac[2] + math.sin(a) * 0.069) for a in np.linspace(0.3, 0.3 + TAU, 7, endpoint=False)]

    def cop_a(P):
        r = np.hypot(P[:, 0] - ac[0], P[:, 2] - ac[2])
        s2 = sdf.unione(r - 0.066, np.hypot(P[:, 0] - 0.782, P[:, 2] - 0.442) - 0.030, 0.06)
        c = sdf.estruso(s2 - 0.004, P[:, 1] - 0.087, 0.0080, 0.0015)
        c = sdf.unione(c, sdf.estruso(s2 + 0.006, P[:, 1] - 0.096, 0.0150, 0.008), 0.006)
        c = sdf.unione(c, sdf.disco(P, ac + Y * 0.10, ac + Y * 0.1175, 0.0430, 0.004), 0.005)
        for x, z in vitA:
            c = sdf.unione(c, sdf.disco(P, (x, 0.080, z), (x, 0.0985, z), 0.0086, 0.0015), 0.006)
        for k in range(3):
            c = sdf.togli(c, sdf.scatola(P, (ac[0], 0.1185, ac[2] - 0.014 + k * 0.014), (0.052, 0.004, 0.005), 0.001), 0.001)
        return c
    O.metti(sdf.fondi(cop_a, (0.735, 0.072, 0.25), (0.95, 0.125, 0.49), 0.0025, 3200, "motore_nero"))
    for x, z in vitA:
        O.metti(vite(v3(x, 0.0984, z), Y, 0.0044), lod=0)

    # copri pignone, pignone, leva cambio
    from ciclistica import ingranaggio, ASSI_RUOTA, DENTI_PIGNONE, PASSO_CATENA
    Cg, _ = ingranaggio(DENTI_PIGNONE, PASSO_CATENA)
    p0 = v3(PIGNONE[0], Y_CATENA, PIGNONE[2])
    O.metti(lastra(Cg, [cerchio2(0, 0, 0.012, 14)] + ([cerchio2(math.cos(a) * 0.0195, math.sin(a) * 0.0195, 0.0038, 8) for a in np.linspace(0, TAU, 5, endpoint=False)] if O.lod == 0 else []), 0.0065, "acciaio", 0.0008, p0, ASSI_RUOTA), lod=1)
    O.metti(cilindro(p0 - Y * 0.02, p0 + Y * 0.008, 0.0125, "acciaio", 14), lod=1)
    O.metti(dado(p0 + Y * 0.004, Y, 0.0150, 0.007), lod=0)
    C = raccorda([(0.700, 0.475), (0.668, 0.480), (0.634, 0.462), (0.628, 0.430), (0.652, 0.432), (0.668, 0.446), (0.690, 0.440), (0.700, 0.415), (0.705, 0.375), (0.722, 0.385), (0.722, 0.450)], 0.008, 4)
    O.metti(lastra_lato(C, [], 0.104, 0.006, "plastica_nera", smusso=0.002), lod=1)
    for x, z in ((0.710, 0.458), (0.713, 0.392)):
        O.metti(vite(v3(x, 0.107, z), Y, 0.0042), lod=0)
        O.metti(cilindro(v3(x, 0.080, z), v3(x, 0.104, z), 0.0055, "alluminio", 8), lod=0)

    # cilindro alettato
    R = np.stack([v3(CIL[2], 0, -CIL[0]), Y, CIL], 1)
    O.metti(scatola(cil(0.125), (0.098, 0.106, 0.120), 0.020, F, R, 3))
    for i in range(8):
        s = 0.076 + i * 0.0135
        k = 0.004 * math.sin(i / 7 * math.pi)
        C = raccorda([(-0.070 - k, -0.067), (0.068 + k, -0.067), (0.068 + k, 0.067), (-0.070 - k, 0.067)], 0.022, O.n(5, 2))
        O.metti(lastra(C, [], 0.0036, F, 0.0008, cil(s), R), lod=1)
    # testa e coperchio valvole
    def testa(P):
        q = (P - cil(0)) @ R
        c = sdf.scatola(q, (0, 0, 0.222), (0.128, 0.122, 0.082), 0.012)
        c = sdf.unione(c, sdf.disco(q, (0.050, -0.012, 0.222), (0.086, -0.012, 0.214), 0.0290, 0.003), 0.010)     # bocca di scarico
        c = sdf.unione(c, sdf.disco(q, (-0.050, 0, 0.226), (-0.092, 0, 0.244), 0.0290, 0.003), 0.010)               # aspirazione
        for x in (-0.050, 0.050):
            for y in (-0.050, 0.050):
                c = sdf.unione(c, sdf.disco(q, (x, y, 0.18), (x, y, 0.268), 0.0120, 0.002), 0.006)
        c = sdf.unione(c, sdf.disco(q, (0.0, 0.050, 0.225), (0.0, 0.076, 0.225), 0.0260, 0.004), 0.008)            # tendicatena / camme
        for z in (0.196, 0.210, 0.224):
            c = sdf.togli(c, sdf.scatola(q, (0.0, -0.064, z), (0.070, 0.010, 0.0055), 0.001), 0.002)
        c = sdf.togli(c, sdf.disco(q, (0.0, -0.075, 0.245), (0.0, -0.030, 0.230), 0.0135, 0.001), 0.002)
        return c
    b = cil(0.222)
    O.metti(sdf.fondi(testa, b - 0.13, b + 0.13, 0.0027, 5200, F))

    def valvole(P):
        q = (P - cil(0)) @ R
        c = sdf.estruso(sdf.poligono(q[:, [0, 2]], [(-0.064, 0.262), (0.064, 0.262), (0.062, 0.284), (0.036, 0.310), (-0.036, 0.310), (-0.062, 0.284)]) + 0.004, q[:, 1], 0.0600, 0.009) - 0.004
        c = sdf.unione(c, sdf.scatola(q, (0, 0, 0.2655), (0.136, 0.130, 0.008), 0.002), 0.004)
        for y in (-0.030, 0.030):
            c = sdf.togli(c, sdf.scatola(q, (0, y, 0.316), (0.050, 0.012, 0.009), 0.002), 0.002)
        for x in (-0.055, 0.055):
            c = sdf.unione(c, sdf.disco(q, (x, 0, 0.262), (x, 0, 0.294), 0.0100, 0.002), 0.006)
        return c
    b = cil(0.285)
    O.metti(sdf.fondi(valvole, b - 0.10, b + 0.10, 0.0025, 2600, "vernice_rossa"))
    for x in (-0.055, 0.055):
        O.metti(vite(cil(0.2938, x), CIL, 0.0052, rondella=True), lod=0)
    for x, y in ((-0.05, -0.05), (0.05, -0.05), (-0.05, 0.05), (0.05, 0.05)):
        O.metti(vite(cil(0.2676, x * 1.18, y * 1.14), CIL, 0.0040), lod=0)
    # candela, cavo, sensore
    O.metti(tubo([cil(0.236, 0, -0.046), cil(0.246, -0.004, -0.076), cil(0.275, -0.020, -0.092), v3(0.800, -0.085, 0.800), v3(0.760, -0.060, 0.835)], 0.0042, "plastica_nera", 8), lod=1)
    O.metti(tornio(profilo_tondo([(0.0, 0.0), (0.0115, 0.0), (0.0115, 0.018), (0.0085, 0.034), (0.0, 0.034)], 0.002, 3), cil(0.240, 0, -0.050), unita(R @ v3(-0.05, -1, 0.30)), "gomma", 14), lod=1)

    # corpo farfallato, manicotti e scatola filtro
    a, c_, e = cil(0.246, -0.090), cil(0.262, -0.145), v3(0.655, 0, 0.735)
    O.metti(tubo([a, (a + c_) / 2 + v3(0, 0, 0.002), c_], [0.0300, 0.0310, 0.0290], "gomma", 20, passo=0.015), lod=1)
    d = unita(c_ - a)
    O.metti(cilindro(c_ - d * 0.004, c_ + d * 0.056, 0.0320, "alluminio", 24, 0.003), lod=1)
    O.metti(cilindro(c_ + d * 0.024 + Y * 0.030, c_ + d * 0.024 + Y * 0.052, 0.0170, "plastica_nera", 16, 0.003), lod=0)
    O.metti(cilindro(c_ + d * 0.024 - Y * 0.030, c_ + d * 0.024 - Y * 0.046, 0.0200, "alluminio_nero", 16, 0.003), lod=0)
    O.metti(cilindro(c_ + d * 0.012 + v3(0, 0, 0.026), c_ + d * 0.030 + v3(0, 0, 0.058), 0.0085, "plastica_nera", 10, 0.002), lod=0)
    for t in (0.006, 0.050):
        O.metti(tornio([(0.0325, -0.004), (0.0338, -0.004), (0.0338, 0.004), (0.0325, 0.004)], c_ + d * t, d, "acciaio", 24), lod=0)
    O.metti(tubo([c_ + d * 0.052, c_ + d * 0.085, v3(0.565, 0.0, 0.775), v3(0.46, 0, 0.785)], [0.0330, 0.0340, 0.0370, 0.0480], "gomma", 20, passo=0.02), lod=1)
    fil = [(0.475, 0.735, 0.875, 0.060), (0.430, 0.715, 0.885, 0.088), (0.330, 0.735, 0.888, 0.088), (0.230, 0.800, 0.890, 0.082), (0.180, 0.830, 0.888, 0.070)]
    A = [[(x, y, z) for y, z in raccorda([(-w, z0), (w, z0), (w, z1), (-w, z1)], 0.022, 4)] for x, z0, z1, w in fil]
    O.metti(lofto(np.array(A), "plastica_nera", angolo=45), lod=1)

    # liquido: manicotti con fascette
    def manicotto(P, r=0.0115):
        O.metti(tubo(P, r, "gomma", 12), lod=1)
        P = np.asarray(P, float)
        for p, q in ((P[0], P[1]), (P[-1], P[-2])):
            d = unita(q - p)
            O.metti(tornio([(r + 0.0004, -0.004), (r + 0.0018, -0.004), (r + 0.0018, 0.004), (r + 0.0004, 0.004)], p + d * 0.014, d, "acciaio", 16), lod=0)
    manicotto([pa + v3(0.030, -0.116, 0.032), pa + v3(0.058, -0.118, 0.072), v3(1.010, -0.112, 0.480), v3(1.022, -0.108, 0.555), v3(1.012, -0.104, 0.594)])
    manicotto([cil(0.235, 0.050, 0.040), cil(0.255, 0.100, 0.052), v3(1.000, 0.082, 0.735), v3(1.008, 0.096, 0.790)])
    manicotto([v3(1.030, 0.070, 0.600), v3(1.046, 0.035, 0.592), v3(1.046, -0.035, 0.592), v3(1.030, -0.070, 0.600)])
    # sfiati e cablaggi
    O.metti(tubo([cil(0.300, -0.03, 0.04), v3(0.830, 0.060, 0.800), v3(0.760, 0.070, 0.770), v3(0.700, 0.060, 0.720), v3(0.640, 0.066, 0.560), v3(0.632, 0.070, 0.470)], 0.0048, "gomma", 8), lod=0)
    O.metti(tubo([v3(0.728, 0.050, 0.535), v3(0.700, 0.075, 0.590), v3(0.650, 0.085, 0.680), v3(0.600, 0.080, 0.780)], 0.0045, "plastica_nera", 8), lod=0)
    O.metti(tubo([v3(0.800, 0.098, 0.450), v3(0.760, 0.100, 0.500), v3(0.720, 0.095, 0.580), v3(0.690, 0.092, 0.700)], 0.0040, "plastica_nera", 8), lod=0)


def radiatori():
    for l in (1, -1):
        c = v3(1.022, 0.112 * l, 0.695)
        R = giro((0, 1, 0), -12) @ giro((0, 0, 1), 10 * l)
        loc = lambda x, y, z: c + R @ v3(x, y, z)
        w, h, s = 0.098, 0.215, 0.030
        # pacco: fondo scuro + tubi piatti orizzontali + alette verticali
        O.metti(scatola(c, (s * 0.72, w, h), 0.001, "plastica_nera", R, 1), lod=1)
        for k in range(O.n(17, 5) if O.lod < 2 else 0):
            z = (k + 0.5) / O.n(17, 5) - 0.5
            O.metti(scatola(loc(0, 0, z * h), (s, w, 0.0042), 0.0012, "alluminio", R, 1), lod=1)
        for f in (1, -1):
            for k in range(26):
                O.metti(scatola(loc(f * s * 0.40, ((k + 0.5) / 26 - 0.5) * w, 0), (0.0025, 0.0007, h), 0.0, "alluminio", R, 1), lod=0)
        # vaschette saldate sopra e sotto e fiancate
        for t in (1, -1):
            O.metti(scatola(loc(0, 0, t * (h / 2 + 0.013)), (s + 0.006, w + 0.010, 0.028), 0.009, "alluminio", R, 3), lod=1)
        for t in (1, -1):
            O.metti(scatola(loc(0, t * (w / 2 + 0.002), 0), (s + 0.002, 0.005, h + 0.01), 0.0015, "alluminio", R, 1), lod=1)
        for x_, y_, z_ in ((-0.010, -0.040 * l, -h / 2 - 0.018), (-0.012, -0.018 * l, h / 2 - 0.012)):
            O.metti(cilindro(loc(x_, y_, z_), loc(x_ - 0.024, y_ - 0.004 * l, z_ - 0.004), 0.0105, "alluminio", 14, 0.002), lod=0)
        if l < 0:
            O.metti(tornio(profilo_tondo([(0.012, 0), (0.012, 0.012), (0.0205, 0.012), (0.0205, 0.020), (0.016, 0.022), (0, 0.022)], 0.001, 2), loc(0, 0.018, h / 2 + 0.026), R @ v3(0, 0, 1), "alluminio_nero", 16), lod=1)
        # griglia di protezione a lamelle inclinate
        for k in range(O.n(8, 4)):
            z = ((k + 0.5) / O.n(8, 4) - 0.5) * (h - 0.012)
            O.metti(scatola(loc(s * 0.5 + 0.013, 0, z), (0.020, w + 0.004, 0.0034), 0.0015, "plastica_nera", R @ giro((0, 1, 0), 32), 1), lod=1)
        for y_ in (-0.5, 0.5):
            O.metti(scatola(loc(s * 0.5 + 0.012, y_ * (w + 0.004), 0), (0.022, 0.0040, h), 0.0015, "plastica_nera", R, 1), lod=1)


def ammortizzatore(a=(0.520, 0, 0.395), b=(0.640, 0, 0.705), leveraggio=True, molla="oro_anodizzato", serbatoio=True, k=1.0):
    a, b = v3(a), v3(b)
    d = unita(b - a)
    L = np.linalg.norm(b - a)
    p = lambda s: a + d * s
    O.metti(cilindro(p(0.02), p(L * 0.62), 0.0080, "cromo", 14), lod=1)
    O.metti(tornio(profilo_tondo([(0, L * 0.52), (0.0235, L * 0.52), (0.0235, L - 0.030), (0.017, L - 0.018), (0, L - 0.018)], 0.002, 3), a, d, "alluminio_nero", 24), lod=1)
    O.metti(tornio(profilo_tondo([(0, 0.030), (0.0360, 0.030), (0.0360, 0.040), (0.0230, 0.046), (0, 0.046)], 0.0015, 2), a, d, "alluminio_nero", 28), lod=1)
    for s in (L - 0.052, L - 0.064):
        O.metti(tornio(profilo_tondo([(0.022, s - 0.0045), (0.0355, s - 0.0045), (0.0355, s + 0.0045), (0.022, s + 0.0045)], 0.0008, 2), a, d, "alluminio_rosso", 24, angolo=25), lod=1)
    s0, s1, giri_m = 0.045, L - 0.072, 6.5
    R = terna(d)
    n = int(giri_m * O.n(20, 7))
    pt = []
    for t in np.linspace(0, 1, n):
        ang = t * giri_m * TAU
        # le spire alle estremita' sono piu' strette, come nelle molle vere
        q = t + 0.055 * math.sin(TAU * t) * -1 * 0.55
        pt.append(p(s0 + (s1 - s0) * q) + R @ v3(math.cos(ang) * 0.0315, math.sin(ang) * 0.0315, 0))
    O.metti(tubo(np.array(pt), 0.0056, molla, 10, morbido=False), lod=1)
    for q in (0.0, L):
        O.metti(cilindro(p(q) - Y * 0.024, p(q) + Y * 0.024, 0.0150, "alluminio_nero", 16), lod=1)
        O.metti(cilindro(p(q) - Y * 0.032, p(q) + Y * 0.032, 0.0062, "acciaio", 10), lod=0)
    if serbatoio:
        _serbatoio_gas(p, L, d)
    if not leveraggio:
        return
    # leveraggio
    for l in (1, -1):
        O.metti(lastra_lato(raccorda([(0.505, 0.408), (0.535, 0.405), (0.560, 0.330), (0.530, 0.305), (0.495, 0.330)], 0.012, 5), [cerchio2(0.528, 0.350, 0.010, 10)] if O.lod == 0 else [], 0.036 * l, 0.008, "alluminio", smusso=0.001), lod=1)
    O.metti(cilindro((0.532, -0.044, 0.325), (0.532, 0.044, 0.325), 0.008, "acciaio", 12), lod=0)
    O.metti(tubo([(0.532, 0, 0.325), (0.640, 0, 0.290)], 0.011, "alluminio", 10), lod=1)


def _serbatoio_gas(p, L, d):
    g0, g1 = p(L - 0.035) + v3(0.0, 0.056, 0.0), p(L - 0.165) + v3(0.0, 0.056, 0)
    O.metti(cilindro(g0, g1, 0.0205, "oro_anodizzato", 22, 0.003), lod=1)
    O.metti(cilindro(g0 + d * 0.002, g0 + d * 0.012, 0.0190, "alluminio_nero", 20, 0.002), lod=1)
    O.metti(sdf.fondi(lambda P: sdf.capsula_s(P, p(L - 0.028), g0 - d * 0.006, 0.012, 0.012, d, 1.4, 1.0), p(L) - 0.10, p(L) + 0.10, 0.003, 300, "alluminio_nero"), lod=1)


# ------------------------------------------------------------------ scarico

SIL_A, SIL_B = v3(0.305, 0.150, 0.668), v3(-0.150, 0.158, 0.838)       # asse del silenziatore sinistro


def tinta_scarico(s):
    """Colori del calore: paglia, bronzo, viola e blu vicino alla testa, poi acciaio."""
    pal = [(0.00, (0.55, 0.50, 0.62)), (0.06, (0.50, 0.55, 0.80)), (0.13, (0.72, 0.55, 0.62)), (0.22, (0.86, 0.66, 0.42)), (0.36, (0.95, 0.84, 0.66)), (0.55, (0.96, 0.92, 0.86)), (1.0, (1, 1, 1))]
    t = [p[0] for p in pal]
    return tuple(np.interp(s, t, [p[1][i] for p in pal]) for i in range(3))


def scarico(doppio=True):
    M = "acciaio_scarico"
    boc = cil(0.214, 0.084, -0.012)
    d = unita(cil(0.214, 0.10, -0.012) - cil(0.222, 0.05, -0.012))
    # flangia con due dadi
    O.metti(tornio(profilo_tondo([(0.021, 0), (0.030, 0), (0.030, 0.007), (0.021, 0.007)], 0.001, 2), boc, d, "acciaio", 22), lod=1)
    for s in (1, -1):
        O.metti(cilindro(boc + Y * 0.036 * s - d * 0.01, boc + Y * 0.036 * s + d * 0.020, 0.0035, "acciaio", 8), lod=0)
        O.metti(dado(boc + Y * 0.036 * s + d * 0.007, d, 0.0068, 0.007), lod=0)
    O.metti(scatola(boc + d * 0.004, (0.007, 0.094, 0.024), 0.003, "acciaio", np.stack([d, Y, np.cross(d, Y)], 1)), lod=0)
    # collettore: esce, gira a destra davanti al motore e torna indietro lungo il fianco
    P = [boc, boc + d * 0.035, v3(1.022, -0.040, 0.560), v3(1.018, -0.088, 0.508), v3(0.970, -0.126, 0.492), v3(0.880, -0.139, 0.512), v3(0.780, -0.143, 0.548), v3(0.680, -0.146, 0.585), v3(0.570, -0.142, 0.612), v3(0.470, -0.132, 0.632)]
    r = [0.0195, 0.0195, 0.0198, 0.0200, 0.0202, 0.0205, 0.0212, 0.0222, 0.0232, 0.0240]
    O.metti(tubo(P, r, M, 22, passo=0.013, tinta=tinta_scarico))
    # anelli di saldatura e molle
    Q = spline(np.array(P), 200)
    for i in (28, 62, 96, 140, 186):
        t = unita(Q[i + 1] - Q[i - 1])
        rr = np.interp(i / 199, np.linspace(0, 1, 10), r)
        O.metti(tornio([(rr - 0.001, -0.0022), (rr + 0.0011, -0.0010), (rr + 0.0011, 0.0010), (rr - 0.001, 0.0022)], Q[i], t, M, 24, angolo=70), lod=0)
    # paracalore in carbonio sul collettore
    i0, i1 = 112, 172
    A = []
    for i in np.linspace(i0, i1, O.n(14, 4)).astype(int):
        t = unita(Q[i + 1] - Q[i - 1])
        f = unita(np.cross(v3(0, 0, 1), t))
        f = f if f[1] < 0 else -f
        s = np.cross(t, f)
        k = 1 - 0.25 * abs((i - (i0 + i1) / 2) / ((i1 - i0) / 2)) ** 3
        A.append([Q[i] + (f * math.cos(a) + s * math.sin(a)) * 0.0305 for a in np.linspace(-1.25 * k, 1.25 * k, O.n(12, 5))])
    A = np.array(A)
    n_ = np.cross(A[0, 1] - A[0, 0], A[1, 0] - A[0, 0])
    O.metti(guscio(A if n_ @ (A[0, 0] - Q[i0]) > 0 else A[::-1], 0.0016, "carbonio"), lod=1)
    for i in (122, 162):
        O.metti(vite(Q[i] + v3(0, -0.0310, 0.0), (0, -1, 0.05), 0.0045, rondella=True), lod=0)
    # sdoppiatore sotto la sella: un ramo per lato
    n = v3(0.470, -0.132, 0.632)
    O.metti(tubo([n + v3(0.006, 0, -0.001), n, v3(0.400, -0.138, 0.644), v3(0.330, -0.149, 0.660), SIL_A * v3(1, -1, 1)], [0.0240, 0.0240, 0.0225, 0.0215, 0.0215], M, 20, passo=0.02))
    if not doppio:
        return silenziatore(-1)
    O.metti(tubo([n + v3(-0.01, 0.010, 0.0), v3(0.410, -0.085, 0.652), v3(0.385, 0.0, 0.662), v3(0.375, 0.085, 0.660), v3(0.345, 0.138, 0.660), SIL_A], [0.0215] * 6, M, 18, passo=0.02), lod=1)
    for l in (1, -1):
        silenziatore(l)


def silenziatore(l):
    a, b = SIL_A * v3(1, l, 1), SIL_B * v3(1, l, 1)
    d = unita(b - a)
    L = np.linalg.norm(b - a)
    R = np.stack([unita(np.cross(d, v3(0, 0, 1))), np.zeros(3), d], 1)
    if R[:, 0][1] < 0:
        R[:, 0] *= -1                                     # x locale = sinistra
    R[:, 1] = np.cross(R[:, 2], R[:, 0])                  # y locale = su/giu'
    if R[2, 1] < 0:
        R[:, 1] *= -1
    # sezione: ovale con la faccia esterna quasi piatta
    n = O.n(40, 8)
    th = np.linspace(0, TAU, n, endpoint=False)
    def sez(k, kk=0.0):
        e = 2.6
        x = np.sign(np.cos(th)) * np.abs(np.cos(th)) ** (2 / e) * 0.0440
        y = np.sign(np.sin(th)) * np.abs(np.sin(th)) ** (2 / e) * 0.0530
        x = x * (1 + 0.10 * (y / 0.053) * l)
        return np.stack([x, y], 1) * k + 0 * kk
    def corpo(quote, mat, ang=30, lod=2):
        A = np.array([np.column_stack([sez(k), np.full(n, s)]) @ R.T + a for s, k in quote])
        v = np.cross(A[0, 1] - A[0, 0], A[-1, 0] - A[0, 0])
        O.metti(lofto(A, mat, tappi=False, inverti=(v @ (A[0, 0] - A[0].mean(axis=0)) < 0) != False, angolo=ang), lod=lod)
    # cono d'ingresso, corpo, fascette, fondello con bocca
    corpo([(-0.030, 0.40), (-0.022, 0.42), (0.000, 0.62), (0.030, 0.86), (0.052, 0.965)], "acciaio_scarico", 45)
    corpo([(0.050, 0.965), (0.052, 1.0), (0.062, 1.0)] + [(s, 1.0) for s in np.linspace(0.09, L - 0.085, 3)], "alluminio_spazzolato")
    for s in (0.052, L - 0.092):
        corpo([(s, 1.0), (s + 0.0008, 1.022), (s + 0.0165, 1.022), (s + 0.0173, 1.0)], "acciaio", lod=1)
    corpo([(L - 0.086, 1.0), (L - 0.085, 1.018), (L - 0.055, 1.018), (L - 0.030, 0.985), (L - 0.012, 0.90), (L - 0.002, 0.76), (L + 0.001, 0.62), (L + 0.0005, 0.545)], "carbonio", 50)
    for th_ in np.arange(8) / 8 * TAU + 0.2:
        for s in (0.060, L - 0.084):
            e = 2.6
            p = v3(np.sign(math.cos(th_)) * abs(math.cos(th_)) ** (2 / e) * 0.0440 * 1.02, np.sign(math.sin(th_)) * abs(math.sin(th_)) ** (2 / e) * 0.0530 * 1.02, s + 0.0004)
            p[0] *= 1 + 0.10 * (p[1] / 0.053) * l
            nn = unita(v3(p[0] / 0.044 ** 2, p[1] / 0.053 ** 2, 0))
            O.metti(tornio([(0.0030, -0.0005), (0.0026, 0.0010), (0.0012, 0.0018), (0, 0.0019)], a + R @ p, R @ nn, "acciaio", 8), lod=0)
    # terminale: tubo aperto con interno scuro
    t0 = a + d * (L - 0.012)
    O.metti(tornio(profilo_tondo([(0.0290, 0.0), (0.0290, 0.012), (0.0215, 0.016), (0.0215, 0.042), (0.0198, 0.042), (0.0190, 0.016), (0.0190, -0.060)], 0.001, 2), t0, d, "acciaio_scarico", 28), lod=1)
    f = tornio([(0.0190, -0.058), (0.0, -0.058)], t0, d, "plastica_nera", 16)
    O.metti(tinta_piena(f, 0.2), lod=1)
    for i in range(3):
        an = i / 3 * TAU + 0.5
        O.metti(vite(t0 + d * 0.0125 + terna(d) @ v3(math.cos(an), math.sin(an), 0) * 0.0252, d, 0.0026), lod=0)
    # targhetta GASS sulla faccia esterna
    c = a + d * (L * 0.50) + R[:, 0] * l * 0.0452
    asse_u = -d if l > 0 else d
    if (l > 0 and asse_u[0] < 0) or (l < 0 and asse_u[0] > 0):
        asse_u = -asse_u
    asse_u = v3(-1, 0, 0) if l > 0 else v3(1, 0, 0)
    asse_u = d * np.sign(d @ asse_u)
    O.metti(etichetta(c, asse_u, R[:, 1], 0.150, 0.034, "silenziatore"), lod=1)
    # staffa al telaietto
    q = a + d * (L * 0.60)
    O.metti(tubo([q + R[:, 1] * 0.052 - R[:, 0] * l * 0.010, v3(q[0] + 0.015, 0.110 * l, 0.850), v3(q[0] + 0.03, 0.080 * l, 0.885)], 1.0, "alluminio_nero", sezione=raccorda([(-0.002, -0.011), (0.002, -0.011), (0.002, 0.011), (-0.002, 0.011)], 0.001, 2), su=(0, 1, 0)), lod=1)


# ------------------------------------------------------------------ pedane, leve, cavalletto

def pedane():
    for l in (1, -1):
        c = v3(PEDANA[0], PEDANA[1] * l, PEDANA[2])
        # staffa
        O.metti(sdf.fondi(lambda P, l=l, c=c: sdf.togli(sdf.unione(sdf.capsula_s(P, (0.585, 0.108 * l, 0.330), (0.555, 0.128 * l, 0.372), 0.013, 0.012, (1, 0, 0), 1.4), sdf.scatola(P, (0.548, 0.146 * l, 0.378), (0.030, 0.034, 0.022), 0.006), 0.012),
                                                               sdf.scatola(P, (0.545, 0.160 * l, 0.380), (0.016, 0.040, 0.05), 0.002), 0.002),
                          (0.51, min(0.09 * l, 0.18 * l), 0.30), (0.62, max(0.09 * l, 0.18 * l), 0.41), 0.0025, 700, "vernice_telaio"), lod=1)
        O.metti(cilindro((0.520, 0.153 * l, 0.380), (0.575, 0.153 * l, 0.380), 0.0045, "acciaio", 10), lod=0)
        # pedana larga con denti
        y0, y1 = 0.158 * l, 0.252 * l
        fuori = raccorda([(-0.027, 0.012), (0.027, 0.012), (0.029, 0.088), (0.018, 0.097), (-0.018, 0.097), (-0.029, 0.088)], 0.008, 4)
        dentro_ = [raccorda([(-0.019, 0.022), (-0.004, 0.022), (-0.004, 0.086), (-0.020, 0.086)], 0.004, 3), raccorda([(0.004, 0.022), (0.019, 0.022), (0.020, 0.086), (0.004, 0.086)], 0.004, 3)] if O.lod < 2 else []
        assi = np.array([[1, 0, 0], [0, l, 0], [0, 0, l]], float)
        O.metti(lastra(fuori, dentro_, 0.013, "acciaio", 0.0015, (c[0], y0 - 0.006 * l, c[2] - 0.007), assi))
        for k in range(7):
            for x in (-0.0255, 0.0255, 0.0):
                p = v3(c[0] + x, y0 + (0.012 + k * 0.012) * l, c[2] - 0.0012)
                O.metti(tornio([(0.0035, 0), (0.0008, 0.0055), (0, 0.0056)], p, (0, 0, 1), "acciaio", 5, angolo=20), lod=0)
        O.metti(scatola((c[0], 0.160 * l, c[2] - 0.006), (0.015, 0.022, 0.018), 0.004, "acciaio"), lod=1)
    # leva del cambio (sinistra)
    O.metti(tubo([(0.660, 0.100, 0.330), (0.660, 0.128, 0.330)], 0.0075, "acciaio", 12), lod=1)
    O.metti(tubo([(0.660, 0.124, 0.330), (0.700, 0.131, 0.348), (0.760, 0.143, 0.372), (0.796, 0.150, 0.392)], [0.0095, 0.0075, 0.0070, 0.0068], "alluminio", sezione=QUADRA * [0.62, 1.1], su=(0, 1, 0)), lod=1)
    O.metti(cilindro((0.800, 0.146, 0.398), (0.800, 0.190, 0.398), 0.0085, "alluminio_nero", 14, 0.002), lod=1)
    for k in range(4):
        O.metti(tornio([(0.0084, -0.0018), (0.0095, 0), (0.0084, 0.0018)], (0.800, 0.156 + k * 0.008, 0.398), Y, "gomma", 12), lod=0)
    O.metti(vite(v3(0.660, 0.129, 0.330), Y, 0.0048), lod=0)
    # pedale del freno (destra)
    O.metti(tubo([(0.590, -0.128, 0.318), (0.650, -0.146, 0.300), (0.730, -0.160, 0.318), (0.782, -0.164, 0.352)], [0.0110, 0.0085, 0.0075, 0.0070], "alluminio", sezione=QUADRA * [0.62, 1.1], su=(0, 1, 0)), lod=1)
    O.metti(cilindro((0.590, -0.108, 0.318), (0.590, -0.138, 0.318), 0.0125, "alluminio", 14), lod=1)
    O.metti(scatola((0.795, -0.172, 0.362), (0.034, 0.030, 0.008), 0.003, "alluminio_nero", giro((0, 1, 0), -28)), lod=1)
    for x in (-0.010, 0.0, 0.010):
        for y in (-0.009, 0.0, 0.009):
            O.metti(tornio([(0.0022, 0), (0.0010, 0.0035), (0, 0.0036)], v3(0.795 + x, -0.172 + y, 0.3662 + x * 0.53), (-0.4, 0, 0.9), "acciaio", 5, angolo=20), lod=0)
    # pompa del freno dietro e suo serbatoietto
    O.metti(cilindro((0.560, -0.124, 0.350), (0.590, -0.124, 0.450), 0.0100, "alluminio_nero", 14), lod=1)
    O.metti(tornio(profilo_tondo([(0, 0), (0.0125, 0), (0.0125, 0.030), (0, 0.030)], 0.002, 3), (0.606, -0.128, 0.478), (0, 0, 1), "plastica_fumo", 16), lod=1)
    O.metti(tornio(profilo_tondo([(0, 0.030), (0.0138, 0.030), (0.0138, 0.038), (0, 0.038)], 0.0015, 3), (0.606, -0.128, 0.478), (0, 0, 1), "plastica_nera", 16), lod=0)
    # cavalletto laterale chiuso (sinistra)
    O.metti(tubo([(0.598, 0.118, 0.300), (0.540, 0.134, 0.286), (0.420, 0.140, 0.282), (0.315, 0.142, 0.290)], [0.0110, 0.0095, 0.0085, 0.0080], "alluminio_nero", 12), lod=1)
    O.metti(lastra(asola((-0.018, 0), (0.018, 0), 0.016), [], 0.006, "alluminio_nero", 0.0015, (0.303, 0.145, 0.292), np.stack([v3(0.2, 0, 1), v3(0.2, 0.98, 0), unita(np.cross(v3(0.2, 0, 1), v3(0.2, 0.98, 0)))], 1)), lod=1)
    O.metti(tubo([(0.590, 0.128, 0.330), (0.470, 0.138, 0.296)], 0.0048, "acciaio", 8), lod=0)
