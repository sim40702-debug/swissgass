# MRW Scooter 125: scocca verde menta, pedana piatta, motore a cinghia che oscilla con la ruota.
import math

import numpy as np

import avantreno as av
import meccanica as me
import motore as mot
from corpi import *
from ciclistica import comandi, etichetta
from forme import O, TAU, dado, giro, guscio, lastra_lato

NOME = "MRW Scooter 125"
GOMME = (0.110, 0.120)
GRAFICA = dict(targa="0125", motore=("MRW", "125 4T"), silenziatore=("GASS", "CITTA"), accento=(143, 211, 193))
MENTA = (0.235, 0.560, 0.450)
MATERIALI = {
    "vernice_carena": dict(colore=MENTA, ruvido=0.26, vernice=1.0, vernice_ruvida=0.03),
    "vernice_fascia": dict(colore=(0.80, 0.79, 0.75), ruvido=0.28, vernice=1.0, vernice_ruvida=0.03),
    "scritte": dict(colore=(0.62, 0.62, 0.63), metallo=1.0, ruvido=0.16),
    "sella": dict(colore=(0.105, 0.048, 0.023), ruvido=0.62, normale="grana_plastica", forza_normale=0.7),
    "manopole": dict(colore=(0.085, 0.040, 0.020), ruvido=0.78),
    "filo": dict(colore=(0.75, 0.72, 0.65), ruvido=0.7),
    "cerchio": dict(colore=(0.52, 0.525, 0.53), metallo=0.95, ruvido=0.30),
    "alluminio_rosso": dict(colore=(0.40, 0.40, 0.41), metallo=0.95, ruvido=0.34),
}
GARAGE = {
    "nota": "nella 0.18.0 il garage fa scegliere solo il veicolo; colori come in moto_modelli.js, voce per voce",
    "colori": {"telaio": ["vernice_telaio"], "carena": ["vernice_carena"], "grafica": ["vernice_fascia"], "sella": ["sella", "manopole"], "cerchi": ["cerchio"]},
    "pezzi_staccabili": {"silenziatore": "marmitta (si muove col motore)", "specchi": "specchietti", "portatarga": "portatarga con targa", "ruota_davanti": "ruota", "ruota_dietro": "ruota"},
}
NODI_IN_PIU = {"silenziatore": ("forcellone", PERNO_FORCELLONE, False), "portatarga": ("telaio", None, False), "specchi": ("sterzo", PERNO_STERZO, True)}
NODI = None
POSA = dict(busto=-4, schiena=-4, testa=0, polso=0, piede=0, gomiti=(0.8, -0.8, 0.5), ginocchia=(0.10, 0.9, -1.0))
FARO = v3(1.040, 0, 0.948)
PUNTI = dict(faro=(1.055, 0, 0.948), stop=(-0.318, 0, 0.668), targa=(-0.375, 0, 0.500), frecce_d=(1.085, 0.150, 0.800), frecce_p=(-0.265, 0.110, 0.655),
             scarichi=lambda: [USCITA["s"]], sterzo=42.0, corsa=(0.09, 0.09), catena=False)
USCITA = {}
import crea as _crea  # noqa: E402

NODI = {k: v for k, v in _crea.NODI.items() if k != "catena"}
NODI.update(NODI_IN_PIU)


def costruisci():
    with O.nodo("ruota_davanti"):
        av.ruota_lega(DAVANTI, R_DAV, 0.110, 0.070, 13, True, 5, "raggiera", rc=0.1735, r_disco=0.108, y_av=0.056, scritta="MRW CITTA")
    with O.nodo("ruota_dietro"):
        av.ruota_lega(DIETRO, R_DIE, 0.120, 0.080, 13, False, 5, "raggiera", rc=0.1735, rd=0.105, trasmissione="cinghia", scritta="MRW CITTA")
    with O.nodo("forcellone"):
        motore()
    with O.nodo("silenziatore"):
        marmitta()
    with O.nodo("forcella_bassa"):
        forcella()
    with O.nodo("sterzo"):
        sterzo()
    with O.nodo("specchi"):
        for l in (1, -1):
            m = MANOPOLA * v3(1, l, 1) - unita(D_MANOPOLA * v3(1, l, 1)) * 0.118
            av.specchio_stradale(l, m + v3(0.015, 0, 0.018), m + v3(0.035, 0.050 * l, 0.180), "cromo", tondo=True, braccio=0.0045)
    with O.nodo("telaio"):
        scudo()
        pedana()
        dietro()
    with O.nodo("portatarga"):
        targa()


def targa():
    from grafica import uv_zona
    c, g = v3(-0.378, 0, 0.498), math.radians(14)
    n, u, v = v3(-math.cos(g), 0, math.sin(g)), v3(0, -1, 0), v3(math.sin(g), 0, math.cos(g))
    A = np.stack([u, v, n], 1)
    G = superficie(np.array([[(x, y, z) for y in (-w, -w * 0.5, 0, w * 0.5, w)] for x, z, w in ((-0.215, 0.600, 0.080), (-0.290, 0.592, 0.085), (-0.345, 0.560, 0.090), (-0.372, 0.480, 0.096), (-0.392, 0.400, 0.092), (-0.400, 0.360, 0.080))]), O.n(16, 6), O.n(8, 4))
    q = np.cross(G[0, 1] - G[0, 0], G[1, 0] - G[0, 0])
    O.metti(guscio(G if q[2] > 0 else G[::-1], 0.004, "plastica_nera"), lod=2)
    t = lastra(raccorda([(-0.090, -0.070), (0.090, -0.070), (0.090, 0.070), (-0.090, 0.070)], 0.007, O.n(4, 2)), [], 0.0016, "targa", 0.0003, c + n * 0.004, A)
    t.uv = uv_zona("targa", t.uv[:, 0] / 0.180 + 0.5, 0.5 - t.uv[:, 1] / 0.140)
    O.metti(t)
    for x in (-0.06, 0.06):
        O.metti(vite(c + u * x + v * 0.060 + n * 0.0048, n, 0.0042), lod=0)
    O.metti(scatola(c + v * 0.084 + n * 0.014, (0.050, 0.014, 0.028), 0.004, "plastica_nera", A), lod=1)
    O.metti(scatola(c + v * 0.0765 + n * 0.016, (0.036, 0.002, 0.014), 0.0008, "luce_targa", A), lod=0)
    O.metti(lastra(raccorda([(-0.030, -0.012), (0.030, -0.012), (0.030, 0.012), (-0.030, 0.012)], 0.005, 4), [], 0.005, "catarifrangente", 0.0012, c - v * 0.094 + n * 0.004, A), lod=1)


def motore():
    """Blocco motore e trasmissione: carter della cinghia a sinistra, cilindro sdraiato, ventola a destra, ammortizzatori."""
    p = PERNO_FORCELLONE
    # carter della cinghia
    asse = [(0.330, 0.285, 0.082), (0.170, 0.270, 0.062), (0.010, 0.248, 0.074)]

    def ov(P, dr):
        c = np.full(len(P), 9.0)
        for (x0, z0, r0), (x1, z1, r1) in zip(asse[:-1], asse[1:]):
            c = sdf.unione(c, sdf.capsula(P * [1, 0, 1], (x0, 0, z0), (x1, 0, z1), r0 + dr, r1 + dr), 0.03)
        return c

    def carter(P):
        c = sdf.estruso(ov(P, 0.0), P[:, 1] - 0.112, 0.030, 0.006)
        c = sdf.unione(c, sdf.scatola(P, (0.345, 0.020, 0.285), (0.150, 0.200, 0.150), 0.035), 0.03)
        c = sdf.unione(c, sdf.disco(P, (0.0, 0.055, 0.24), (0.0, 0.10, 0.24), 0.045, 0.006), 0.02)
        for l in (1, -1):
            c = sdf.unione(c, sdf.capsula_s(P, (0.37, 0.062 * l, 0.345), (0.425, 0.062 * l, 0.365), 0.018, 0.016, (0, 1, 0), 0.9), 0.02)
        c = sdf.togli(c, sdf.disco(P, (0, -0.2, 0.24), (0, 0.066, 0.24), 0.262), 0.004)
        return c
    O.metti(sdf.fondi(carter, (-0.10, -0.10, 0.15), (0.46, 0.16, 0.41), 0.0040, 4200, "alluminio_fuso"))
    vit = [(-0.055, 0.205), (-0.060, 0.280), (0.010, 0.330), (0.110, 0.340), (0.215, 0.348), (0.320, 0.372), (0.408, 0.310), (0.396, 0.230), (0.310, 0.198), (0.200, 0.197), (0.100, 0.186), (0.015, 0.168)]

    def cop(P):
        c = sdf.estruso(ov(P, -0.004), P[:, 1] - 0.152, 0.013, 0.008)
        c = sdf.unione(c, sdf.disco(P, (0.330, 0.15, 0.285), (0.330, 0.174, 0.285), 0.058, 0.008), 0.010)
        c = sdf.unione(c, sdf.disco(P, (0.012, 0.15, 0.248), (0.012, 0.172, 0.248), 0.044, 0.007), 0.010)
        for k in range(5):                      # nervature lunghe
            c = sdf.unione(c, sdf.capsula(P, (0.085, 0.164, 0.236 + k * 0.015), (0.262, 0.164, 0.250 + k * 0.016), 0.0036), 0.004)
        for x, z in vit:
            c = sdf.unione(c, sdf.disco(P, (x, 0.140, z), (x, 0.161, z), 0.0092, 0.0015), 0.006)
        return c
    O.metti(sdf.fondi(cop, (-0.09, 0.132, 0.15), (0.43, 0.182, 0.39), 0.0036, 4200, "motore_nero"))
    for x, z in vit:
        O.metti(vite(v3(x, 0.161, z), Y, 0.0046), lod=0)
    O.metti(etichetta(v3(0.330, 0.1745, 0.285), (-1, 0, 0), (0, 0, 1), 0.060, 0.030, "motore"), lod=0)
    # cilindro sdraiato con cuffia dell'aria e testa
    O.metti(scatola((0.470, 0.0, 0.330), (0.110, 0.130, 0.120), 0.022, "motore_nero", giro((0, 1, 0), -10), 3), lod=1)
    for i in range(6):
        O.metti(scatola((0.430 + i * 0.013, 0.0, 0.323 + i * 0.0023), (0.004, 0.146, 0.136), 0.012, "alluminio_fuso", giro((0, 1, 0), -10), 2), lod=0)
    O.metti(scatola((0.545, 0.0, 0.343), (0.050, 0.108, 0.104), 0.016, "alluminio_fuso", giro((0, 1, 0), -10), 3), lod=1)
    # ventola a destra: griglia a raggiera
    c = v3(0.330, -0.082, 0.285)
    O.metti(tornio(profilo_tondo([(0.078, -0.012), (0.080, 0.020), (0.070, 0.034), (0.052, 0.036), (0.050, 0.030)], 0.005, 4), c, -Y, "plastica_nera", 40), lod=1)
    O.metti(tinta_piena(tornio([(0.052, 0.020), (0, 0.020)], c, -Y, "plastica_nera", 24), 0.25), lod=1)
    for i in range(14):
        a = i / 14 * TAU
        O.metti(scatola(c + v3(math.cos(a) * 0.036, -0.033, math.sin(a) * 0.036), (0.034, 0.003, 0.0030), 0.001, "plastica_nera", giro((0, 1, 0), -math.degrees(a)), 1), lod=0)
    O.metti(cilindro(c - Y * 0.024, c - Y * 0.037, 0.020, "plastica_nera", 20, 0.003), lod=1)
    # freno dietro, perno, ammortizzatori, scatola filtro sopra il carter
    av.freno_dietro(yd=-0.082, r=0.105, a=118)
    O.metti(cilindro((0, -0.128, 0.24), (0, 0.150, 0.24), 0.0095, "acciaio", 14), lod=1)
    O.metti(dado((0, -0.122, 0.24), -Y, 0.0170, 0.012, "acciaio", 0.009), lod=1)
    O.metti(tubo([(0.300, -0.060, 0.290), (0.190, -0.108, 0.292), (0.080, -0.118, 0.270), (0.0, -0.118, 0.240)], 1.0, "alluminio_fuso", sezione=raccorda([(-0.009, -0.022), (0.009, -0.022), (0.009, 0.022), (-0.009, 0.022)], 0.005, 3), su=(0, 1, 0)), lod=1)
    f = Sagoma(tondo([(-0.040, 0.350), (0.020, 0.400), (0.200, 0.418), (0.275, 0.395), (0.260, 0.362), (0.100, 0.352)], 0.02), 0.004, 0.1)
    fn = lambda P: angolo_tondo(f(P[:, 0], P[:, 2]), np.abs(P[:, 1] - 0.120) - 0.038, 0.014)
    O.metti(sdf.fondi(fn, (-0.06, 0.07, 0.33), (0.29, 0.17, 0.43), 0.0050, 900, "plastica_nera"), lod=1)
    for x, z in ((-0.012, 0.372), (0.110, 0.402), (0.230, 0.398)):
        O.metti(vite(v3(x, 0.1580, z), Y, 0.0042), lod=0)
    for l in (1, -1):
        mot.ammortizzatore((-0.030, 0.118 * l, 0.318 if l > 0 else 0.300), (0.030, 0.118 * l, 0.560), leveraggio=False, serbatoio=False, molla="motore_nero")
    cavo([(0.420, 0.060, 0.370), (0.500, 0.050, 0.420), (0.470, 0.030, 0.480), (0.400, 0.030, 0.520)], 0.0045)


def marmitta():
    O.metti(tubo([(0.565, -0.020, 0.300), (0.590, -0.050, 0.250), (0.560, -0.100, 0.205), (0.460, -0.140, 0.190), (0.330, -0.158, 0.205)], 0.0145, "acciaio_scarico", 16, passo=0.012), lod=2)
    a, b = (0.330, -0.160, 0.210), (-0.110, -0.178, 0.292)
    s = me.silenziatore(a, b, 0.043, 0.062, 2.4, "alluminio_nero", "alluminio_nero", uscita=0.012, rivetti=False, scritta=False)
    USCITA["s"] = (s[0], s[1])
    # paracalore cromato con feritoie
    d, R = s[1], s[2]
    A = []
    L = np.linalg.norm(v3(b) - v3(a))
    for t in np.linspace(0.20, 0.86, O.n(16, 5)):
        k = 1 - 0.35 * abs((t - 0.53) / 0.33) ** 4
        A.append([v3(a) + d * L * t + R @ v3(-math.cos(q) * 0.0495, math.sin(q) * 0.0680, 0) for q in np.linspace(-0.95 * k, 0.95 * k, O.n(12, 5))])
    A = np.array(A)
    n = np.cross(A[0, 1] - A[0, 0], A[1, 0] - A[0, 0])
    O.metti(guscio(A if n[1] < 0 else A[::-1], 0.0018, "cromo"), lod=1)
    for k in range(7):
        q = v3(a) + d * L * (0.34 + k * 0.062) + R @ v3(-0.0503, 0, 0)
        O.metti(tinta_piena(scatola(q, (0.003, 0.050, 0.0075), 0.001, "plastica_nera", R, 1), 0.2), lod=0)
    for t in (0.25, 0.81):
        O.metti(vite(v3(a) + d * L * t + R @ v3(-0.0505, 0, 0), R @ v3(-1, 0, 0), 0.0050, rondella=True), lod=0)


def forcella():
    for l in (1, -1):
        y = Y_STELI * l

        def fodero(P, y=y, l=l):
            c = sdf.disco(P, forc(0.0, 0, y), forc(0.170, 0, y), 0.0225, 0.004)
            c = sdf.unione(c, sdf.disco(P, forc(0.150, 0, y), forc(0.175, 0, y), 0.0255, 0.003), 0.005)
            c = sdf.unione(c, sdf.disco(P, forc(0, 0, y - l * 0.022), forc(0, 0, y + l * 0.020), 0.0225, 0.002), 0.008)
            if l > 0:
                c = sdf.unione(c, sdf.capsula(P, forc(0.030, -0.010, y), forc(0.052, -0.082, y - 0.012), 0.0120, 0.0100), 0.012)
            return sdf.togli(c, sdf.disco(P, forc(0, 0, y - 0.1), forc(0, 0, y + 0.1), 0.0105), 0.0015)
        a, b = forc(-0.03, 0, y), forc(0.18, 0, y)
        O.metti(sdf.fondi(fodero, np.minimum(a, b) - v3(0.09, 0.04, 0.03), np.maximum(a, b) + v3(0.05, 0.04, 0.03), 0.0028, 1500, "alluminio_nero"))
    cp = forc(0, 0, 0)
    O.metti(cilindro(cp - Y * 0.114, cp + Y * 0.112, 0.0100, "acciaio", 16))
    O.metti(dado(cp + Y * 0.108, Y, 0.0145, 0.008, "acciaio", 0.006), lod=1)
    # pinza a sinistra, dietro lo stelo
    n = unita(forc(0.052, -0.082, 0) - cp)
    cc = cp + n * 0.098 + Y * 0.056
    R = np.stack([np.cross(Y, n), Y, n], 1)
    av.pinza_radiale(cc, R, "alluminio_nero", scala=0.72)
    cavo([cc + n * 0.02 + R[:, 0] * 0.02, forc(0.17, -0.040, 0.075), forc(0.26, -0.030, 0.050)], 0.0032, "tubo_freno")
    # parafango verde grande
    parafango(DAVANTI, R_DAV, 0.146, 16, 168, "vernice_carena", fianco=0.075, punta=0.035, coda=0.03, r=0.042)
    parafango_bordo()


def parafango_bordo():
    for l in (1, -1):
        O.metti(vite(forc(0.165, 0.020, 0.0) + Y * 0.0755 * l, Y * l, 0.0052, rondella=True), lod=0)


_X = curva([(0.26, 1.095), (0.34, 1.140), (0.42, 1.150), (0.55, 1.124), (0.70, 1.080), (0.85, 1.034), (0.96, 0.992)])
_L = curva([(0.26, 0.120), (0.36, 0.165), (0.50, 0.205), (0.66, 0.228), (0.80, 0.226), (0.90, 0.185), (0.955, 0.10)])


def _fuori_scudo(P):
    y, z = P[:, 1], P[:, 2]
    a = np.abs(y)
    cresta = 0.016 * np.exp(-(a / 0.040) ** 2) * liscio((z - 0.36) / 0.08) * liscio((0.93 - z) / 0.05)          # "cravatta" al centro
    return P[:, 0] - (_X(z) - 1.95 * a ** 2 - 6.0 * a ** 4 + cresta)


def scudo():
    F = fronte(2.0, 0.6)
    z = np.linspace(0.300, 0.945, 26)
    w = _L(z)
    C = np.vstack([np.column_stack([w, z]), np.column_stack([-w, z])[::-1]])
    C = tondo(C, 0.010, 3)
    # frecce incastonate e sfogo del clacson
    fr = tondo([(0.118, 0.826, 0.012), (0.186, 0.842, 0.014), (0.196, 0.800, 0.016), (0.130, 0.782, 0.012)], 0.01)
    fori = [fr, fr[::-1] * [-1, 1]]
    fn = _fuori_scudo
    O.metti(pannello(fn, F, C, "vernice_carena", passo=0.020, bordo=0.007, fondo=0.031, fori=fori))
    for l, f in zip((1, -1), fori):
        vasca(fn, F, f, 0.022, "parabola", fondo_scala=0.86, direzione=(0.9, 0.4 * l, 0), lontano="freccia")
        O.metti(pannello(fn, F, f, "freccia", 0.0015, 0.0015, 0.001, 0.012, retro=False, alza=-0.0006), lod=1)
        nastro(fn, F, np.array([(0.128 * l, 0.792), (0.160 * l, 0.800), (0.192 * l, 0.806)]), 0.003, "cromo", alza=-0.001, spesso=0.002, lod=0)
    # cravatta crema con griglia del clacson
    k = tondo([(0.026, 0.880, 0.01), (0.034, 0.640, 0.05), (0.022, 0.440, 0.015), (-0.022, 0.440, 0.015), (-0.034, 0.640, 0.05), (-0.026, 0.880, 0.01)], 0.02)
    O.metti(pannello(lambda P: fn(P) - 0.004, F, k, "vernice_fascia", 0.004, 0.003, passo=0.014, retro=False), lod=2)
    for i in range(7):
        q = 0.505 + i * 0.014
        P = proietta(lambda P: fn(P) - 0.0045, F, np.array([(-0.018, q), (0.018, q)]))
        O.metti(tinta_piena(tubo(P, 0.0028, "plastica_nera", 6), 0.4), lod=0)
    O.metti(scritta(lambda P: fn(P) - 0.004, F, "MRW", (0, 0.700), 0.0145, "scritte", destra=(1, 0), largo=1.0), lod=0)
    for l in (1, -1):
        nastro(fn, F, np.array([(_L(q) * l * 0.978, q) for q in np.linspace(0.33, 0.925, 16)]), 0.0055, "cromo", alza=0.0, spesso=0.0045, lod=1)
    # parte interna (verso le gambe): plastica crema con bauletto e gancio
    dentro_ = lambda P: -(_fuori_scudo(P) + 0.052 + 0.012 * np.exp(-(P[:, 1] / 0.10) ** 2))
    B = fronte(0.55, 1.4, -1)
    C2 = tondo(np.vstack([np.column_stack([w - 0.004, z]), np.column_stack([-w + 0.004, z])[::-1]]), 0.010, 3)
    buco = tondo([(0.150, 0.790, 0.02), (-0.150, 0.790, 0.02), (-0.135, 0.600, 0.03), (0.135, 0.600, 0.03)], 0.02)
    O.metti(pannello(dentro_, B, C2, "plastica_grigia", passo=0.024, bordo=0.007, fondo=0.031, fori=[buco] if O.lod < 2 else [], retro=False))
    if O.lod < 2:
        O.metti(pannello(dentro_, B, buco, "plastica_grigia", passo=0.022, bordo=0.0035, fuga=0.0016, retro=False))
    P = proietta(dentro_, B, np.array([(0.0, 0.765), (0.0, 0.840)]))
    O.metti(cilindro(P[0] + v3(0.004, 0, 0), P[0] - v3(0.006, 0, 0), 0.0105, "cromo", 18, 0.002), lod=0)
    O.metti(tubo([P[1] + v3(0.01, 0, 0.01), P[1] + v3(-0.028, 0, 0.004), P[1] + v3(-0.036, 0, -0.022), P[1] + v3(-0.022, 0, -0.034)], 0.0045, "cromo", 8), lod=0)
    P = proietta(dentro_, B, np.array([(-0.075, 0.850)]))
    O.metti(cilindro(P[0] + v3(0.004, 0, 0), P[0] - v3(0.007, 0, 0), 0.0125, "plastica_nera", 18, 0.002), lod=0)
    O.metti(cilindro(P[0] - v3(0.006, 0, 0), P[0] - v3(0.009, 0, 0), 0.0070, "cromo", 14, 0.001), lod=0)


def pedana():
    # corpo della pedana e pancia sotto
    sag = Sagoma(tondo([(1.075, 0.340, 0.02), (1.030, 0.322, 0.05), (0.560, 0.322, 0.03), (0.500, 0.420, 0.05), (0.470, 0.420, 0.02), (0.470, 0.235, 0.03), (0.560, 0.205, 0.05), (0.960, 0.205, 0.06), (1.085, 0.265, 0.03)], 0.03), 0.004, 0.15)
    w = tabella([0.46, 0.60, 0.80, 0.98, 1.10], [0.20, 0.27, 0.33, 0.42], [[0.130, 0.165, 0.172, 0.170], [0.130, 0.178, 0.190, 0.185], [0.120, 0.180, 0.196, 0.190], [0.100, 0.165, 0.186, 0.180], [0.070, 0.110, 0.130, 0.130]])
    fn = lambda P: cuscino(P, sag, w, 0.020)
    T = lato(1)
    C = tondo([(0.486, 0.330, 0.01), (0.560, 0.318, 0.02), (1.030, 0.318, 0.02), (1.078, 0.330, 0.01), (1.075, 0.262, 0.02), (0.960, 0.222, 0.05), (0.580, 0.222, 0.05), (0.486, 0.244, 0.01)], 0.02)
    fiancata(fn, C, passo=0.020, retro=False)
    s2 = np.array([(0.500, 0.166), (0.990, 0.166), (1.060, 0.120), (1.060, -0.120), (0.990, -0.166), (0.500, -0.166)])
    O.metti(pannello(fn, sopra(0.9), tondo(s2, 0.02), "plastica_grigia", passo=0.030, bordo=0.003, retro=False))
    for l in (1, -1):              # tappetini di gomma a righe
        c = tondo([(0.590, 0.020 * l), (0.985, 0.020 * l), (0.985, 0.150 * l), (0.590, 0.160 * l)], 0.015)
        O.metti(pannello(lambda P: fn(P) - 0.003, sopra(0.9), c, "gomma", 0.003, 0.002, passo=0.030, retro=False), lod=1)
        for i in range(9):
            y = (0.034 + i * 0.0138) * l
            O.metti(scatola((0.788, y, 0.3262), (0.360, 0.0055, 0.0034), 0.0014, "gomma", None, 1), lod=0)
    O.metti(pannello(fn, sotto(0.0, 0.6), tondo([(0.500, 0.130), (0.960, 0.105), (1.050, 0.070), (1.050, -0.070), (0.960, -0.105), (0.500, -0.130)], 0.03), "plastica_nera", passo=0.030, retro=False), lod=1)
    O.metti(scatola((0.488, 0, 0.272), (0.024, 0.270, 0.096), 0.010, "plastica_nera"), lod=1)          # chiude la pedana dietro
    # cavalletto centrale piegato
    for l in (1, -1):
        O.metti(tubo([(0.520, 0.075 * l, 0.210), (0.400, 0.110 * l, 0.150), (0.270, 0.125 * l, 0.135), (0.225, 0.150 * l, 0.135)], 0.0095, "alluminio_nero", 10), lod=1)
    O.metti(cilindro((0.400, -0.108, 0.152), (0.400, 0.108, 0.152), 0.0080, "alluminio_nero", 10), lod=1)
    O.metti(tubo([(0.300, 0.122, 0.138), (0.330, 0.165, 0.150), (0.320, 0.190, 0.165)], 0.0065, "alluminio_nero", 8), lod=0)


_SEAM = [(0.462, 0.748), (0.424, 0.620), (0.424, 0.480), (0.440, 0.350)]           # fuga tra il fianco e il pannello tra le gambe


def dietro():
    sag = Sagoma(tondo([(0.500, 0.735, 0.03), (0.478, 0.600, 0.10), (0.500, 0.420, 0.05), (0.500, 0.330, 0.02), (0.420, 0.330, 0.03), (0.300, 0.420, 0.08), (0.080, 0.480, 0.08), (-0.150, 0.545, 0.06), (-0.295, 0.632, 0.03), (-0.318, 0.690, 0.03), (-0.250, 0.752, 0.05), (0.000, 0.770, 0.06), (0.440, 0.760, 0.03)], 0.03), 0.004, 0.15)
    W = tabella([-0.32, -0.22, -0.08, 0.10, 0.30, 0.42, 0.50], [0.33, 0.45, 0.55, 0.65, 0.76], [[0.05, 0.055, 0.060, 0.062, 0.050], [0.10, 0.108, 0.115, 0.118, 0.095], [0.150, 0.162, 0.172, 0.168, 0.135], [0.178, 0.196, 0.206, 0.196, 0.152], [0.178, 0.192, 0.198, 0.186, 0.150], [0.165, 0.172, 0.168, 0.150, 0.130], [0.150, 0.152, 0.140, 0.120, 0.105]])
    piega = lambda x: 0.655 + 0.10 * (0.45 - x) ** 2

    def fn(P):
        d = P[:, 2] - piega(P[:, 0])
        return cuscino(P, sag, lambda x, z: W(x, z) - 0.007 * liscio((d + 0.004) / 0.012) * liscio((x + 0.30) / 0.10), 0.035)
    x = np.linspace(-0.27, 0.44, 40)
    pg = [np.column_stack([x, piega(x)])]
    su = morbida([(0.462, 0.748), (0.200, 0.756), (-0.080, 0.756), (-0.232, 0.738)], 26)
    C = np.vstack([su, tondo([(-0.268, 0.690), (-0.262, 0.640), (-0.150, 0.560), (0.080, 0.492), (0.300, 0.432), (0.400, 0.345), (0.440, 0.350)], 0.03, 5), morbida(_SEAM[::-1], 24)[1:-1]])
    zona = fascia_tra([(-0.30, piega(-0.30) - 0.014), (0.0, piega(0.0) - 0.014), (0.45, piega(0.45) - 0.014)], [(-0.30, piega(-0.30) - 0.022), (0.0, piega(0.0) - 0.040), (0.45, piega(0.45) - 0.050)], 24)
    fiancata(fn, C, passo=0.019, bordo=0.004, fondo=0.014, fuga=0.001, pieghe=pg, zone=[(zona, "vernice_fascia")], mat_retro="plastica_nera")
    scritte_lati(fn, "MRW", (0.075, 0.560), 0.030, "scritte", largo=1.15, alza=0.0022)
    scritte_lati(fn, "125", (0.255, 0.545), 0.022, "scritte", alza=0.0022)
    for l in (1, -1):                 # griglia d'aria dietro la gamba
        for k in range(4):
            P = proietta(fn, lato(l), np.array([(0.345 - k * 0.004, 0.455 + k * 0.017), (0.392, 0.470 + k * 0.017)]))
            O.metti(tinta_piena(tubo(P + Y * 0.0006 * l, 0.0032, "plastica_nera", 6), 0.35), lod=0)
    # pannello davanti sotto la sella (tra le gambe) con sportello del serbatoio
    F = fronte(1.4, 0.2)
    pt = proietta(fn, lato(1), morbida(_SEAM, 24))
    s1 = pt[:, 1:3]
    C = np.vstack([s1, s1[::-1] * [-1, 1]])
    # coperchio nero sotto la sella
    t3 = proietta(fn, lato(1), su)
    O.metti(pannello(fn, sopra(), np.vstack([t3[:, :2], t3[::-1, :2] * [1, -1]]), "plastica_nera", passo=0.035, bordo=0.002, retro=False), lod=2)
    sp = tondo([(0.055, 0.690), (0.055, 0.590), (-0.055, 0.590), (-0.055, 0.690)], 0.018)
    O.metti(pannello(fn, F, C, "plastica_grigia", passo=0.024, bordo=0.004, fuga=0.001, fori=[sp] if O.lod < 2 else [], retro=False))
    if O.lod < 2:
        O.metti(pannello(fn, F, sp, "plastica_grigia", passo=0.024, bordo=0.003, fuga=0.0016, retro=False))
    # coda con fanale rosso avvolgente e frecce
    D = giro_z(0.05, 0.33, -1)
    lim = proietta(fn, lato(1), np.array([(-0.232, 0.738), (-0.268, 0.690), (-0.262, 0.640), (-0.215, 0.598)]))
    u = D.inv(lim)
    y0 = abs(lim[0, 1])
    q = D.inv(proietta(fn, sopra(), np.array([(-0.232, y) for y in np.linspace(-y0, y0, 11)[1:-1]])))      # il bordo di sopra segue il coperchio
    C = np.vstack([u, u[::-1] * [-1, 1], q])
    fan = tondo([(0.066, 0.694, 0.012), (0.066, 0.648, 0.016), (-0.066, 0.648, 0.016), (-0.066, 0.694, 0.012)], 0.012)
    fc = tondo([(0.078, 0.692, 0.010), (0.116, 0.690, 0.010), (0.112, 0.654, 0.014), (0.078, 0.650, 0.010)], 0.01)
    fori = [fan, fc, fc[::-1] * [-1, 1]]
    O.metti(pannello(fn, D, C, "vernice_carena", passo=0.018, bordo=0.0035, fuga=0.001, fori=fori, fondo=0.012, retro=False))
    vasca(fn, D, fan, 0.020, "parabola", direzione=(-1, 0, 0.1), lontano="luce_stop")
    O.metti(pannello(fn, D, fan, "luce_stop", 0.002, 0.003, 0.001, 0.014, retro=False, alza=0.0015))
    for l, f in ((1, fori[1]), (-1, fori[2])):
        vasca(fn, D, f, 0.018, "parabola", direzione=(-0.9, 0.4 * l, 0.1), lontano="freccia")
        O.metti(pannello(fn, D, f, "freccia", 0.0015, 0.0025, 0.001, 0.014, retro=False, alza=0.0008), lod=1)
    nastro(fn, D, np.array([(-0.120, 0.706), (0, 0.710), (0.120, 0.706)]), 0.007, "cromo", spesso=0.003, lod=1)
    # sotto la coda: passaruota nero
    G = superficie(np.array([[(px, y, pz - 0.014 * (abs(y) / w) ** 2) for y in (-w, -w * 0.5, 0, w * 0.5, w)] for px, pz, w in ((0.400, 0.430, 0.150), (0.290, 0.500, 0.165), (0.120, 0.555, 0.180), (-0.060, 0.575, 0.150), (-0.200, 0.610, 0.105), (-0.270, 0.640, 0.060))]), O.n(18, 6), O.n(12, 5))
    n = np.cross(G[0, 1] - G[0, 0], G[1, 0] - G[0, 0])
    O.metti(guscio(G if n[2] < 0 else G[::-1], 0.003, "plastica_nera"), lod=1)
    for l in (1, -1):             # telaio in vista verso il motore
        O.metti(tubo([(0.500, 0.070 * l, 0.260), (0.440, 0.085 * l, 0.390), (0.300, 0.100 * l, 0.500), (0.050, 0.115 * l, 0.565)], 0.0135, "vernice_telaio", 12), lod=1)
    # sella
    s = sella([(0.520, 0.768, 0.02), (0.528, 0.800, 0.03), (0.430, 0.806, 0.06), (0.260, 0.792, 0.08), (0.120, 0.800, 0.05), (0.060, 0.828, 0.05), (-0.100, 0.842, 0.08), (-0.225, 0.826, 0.04), (-0.248, 0.770, 0.02), (-0.100, 0.756, 0.05), (0.300, 0.752, 0.05)],
              tabella([-0.25, -0.12, 0.05, 0.25, 0.42, 0.53], [0.75, 0.79, 0.84], [[0.075, 0.075, 0.060], [0.130, 0.132, 0.112], [0.152, 0.154, 0.132], [0.158, 0.162, 0.142], [0.125, 0.128, 0.112], [0.070, 0.072, 0.062]]), 0.026, cuciture=(0.075, 0.105))
    filo_su(s[0], lato(1), [(-0.215, 0.790), (0.050, 0.788), (0.280, 0.776), (0.500, 0.786)], lod=0)
    # maniglione cromato
    P = [(0.040, 0.150, 0.775), (-0.120, 0.158, 0.800), (-0.250, 0.115, 0.832), (-0.292, 0.0, 0.845)]
    O.metti(tubo(P + [(x, -y, z) for x, y, z in P[-2::-1]], 0.0095, "cromo", 14), lod=1)


def sterzo():
    a, b = asse_sterzo(0.27), asse_sterzo(0.80)
    for l in (1, -1):
        O.metti(tornio([(0.0, 0.10), (0.0165, 0.10), (0.0165, 0.300), (0.0, 0.300)], forc(0, 0, Y_STELI * l), ASSE, "cromo", 20, angolo=30), lod=2)
    O.metti(sdf.fondi(lambda P: sdf.unione(sdf.unione(sdf.capsula_s(P, forc(0.290, 0, Y_STELI), forc(0.290, 0, -Y_STELI), 0.022, 0.022, ASSE, 0.8, 1.2), sdf.disco(P, forc(0.265, 0, Y_STELI), forc(0.312, 0, Y_STELI), 0.026, 0.003), 0.01),
                                           sdf.unione(sdf.disco(P, forc(0.265, 0, -Y_STELI), forc(0.312, 0, -Y_STELI), 0.026, 0.003), sdf.disco(P, a, asse_sterzo(0.34), 0.024, 0.004), 0.02), 0.012),
                      forc(0.29) - v3(0.09, 0.13, 0.07), forc(0.29) + v3(0.07, 0.13, 0.08), 0.0036, 1000, "alluminio_nero"), lod=1)
    O.metti(cilindro(a, b, 0.0165, "alluminio_nero", 16), lod=1)
    # manubrio sotto il guscio
    g, d = MANOPOLA, unita(D_MANOPOLA)
    p = lambda y: g + d * (y - g[1]) / d[1]
    c = b + v3(0.0, 0, 0.010)
    M = [p(0.395), p(0.30), p(0.20), c + Y * 0.06]
    O.metti(tubo(M + [c] + [q * v3(1, -1, 1) for q in M[::-1]], 0.0110, "alluminio_nero", 14, passo=0.014), lod=2)
    comandi(paramani=False, specchi=False, gomma_manopola="manopole")

    # guscio del manubrio con la fuga tra parte davanti e parte dietro
    def fn(P):
        q = P * [1, 1, 1]
        q[:, 1] = np.abs(q[:, 1])
        k = sdf.ellissoide(q, (0.950, 0, 0.960), (0.098, 0.135, 0.062), giro((0, 1, 0), 16))
        k = sdf.unione(k, sdf.capsula_s(q, (0.945, 0.05, 0.975), p(0.215) + v3(0.004, 0, -0.002), 0.046, 0.0225, (1, 0, 0), 1.15), 0.05)
        k = sdf.unione(k, sdf.disco(P, FARO - v3(0.075, 0, 0), FARO + v3(0.004, 0, 0), 0.082, 0.012), 0.035)
        k = sdf.togli(k, sdf.disco(P, FARO - v3(0.030, 0, 0), FARO + v3(0.04, 0, 0), 0.0735, 0.002), 0.002)
        fuga = np.abs(P[:, 0] - (0.952 - 0.30 * (np.abs(P[:, 1])) + 0.55 * (P[:, 2] - 0.96))) - 0.0014
        return np.maximum(k, -np.maximum(fuga, -(k + 0.007)))
    O.metti(sdf.fondi(fn, (0.80, -0.25, 0.86), (1.06, 0.25, 1.06), 0.0034, 9500, "vernice_carena", simmetrico=True, angolo=40))
    faro_tondo(FARO + v3(-0.004, 0, 0), (1, 0, -0.04), 0.068, "plastica_nera", "cromo", 0.05, orlo=0.010)
    # cruscotto ovale con schermo
    n = unita(v3(-0.55, 0, 0.83))
    u, v = v3(0, -1, 0), unita(np.cross(n, v3(0, -1, 0)))
    v = v if v[2] > 0 else -v
    c = v3(0.918, 0, 1.0165)
    A = np.stack([u, v, np.cross(u, v)], 1)
    a_ = np.linspace(0, TAU, O.n(36, 12), endpoint=False)
    ov = np.column_stack([np.cos(a_) * 0.072, np.sin(a_) * 0.036])
    O.metti(lastra(ov * 1.12, [], 0.016, "plastica_nera", 0.004, c - n * 0.004, A), lod=1)
    O.metti(lastra(ov * 1.18, [ov * 1.10] if O.lod < 2 else [], 0.010, "cromo", 0.002, c - n * 0.002, A), lod=1)
    k = len(ov)
    P = np.vstack([[c + n * 0.0052], c + n * 0.0052 + (np.column_stack([ov, np.zeros(k)]) @ A.T)])
    uv = np.vstack([[0.5, 0.5], np.column_stack([0.5 + ov[:, 0] / 0.150, 0.5 - ov[:, 1] / 0.076])])
    F = np.stack([np.zeros(k, int), 1 + np.arange(k), 1 + (np.arange(k) + 1) % k], 1)
    if np.cross(P[2] - P[1], P[3] - P[1]) @ n < 0:
        F = F[:, ::-1]
    O.metti(Pezzo(P, F, "display", uv, None, 60), lod=1)
