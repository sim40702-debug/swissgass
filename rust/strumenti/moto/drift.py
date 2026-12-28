# MRW Drift GT: coupe' da drift, sei cilindri turbo, trazione dietro. Bianca con fasce rosse.
import json
import math

import numpy as np

import avantreno as av
import drift_interni as inte
import motore as mot
import posa
import sdf
from ciclistica import gomma
from corpi import modulo_led, nastro, vasca
from drift_forma import *
from drift_forma import F as SC
from forme import (O, TAU, Pezzo, asola, cerchio2, cilindro, dado, giro, guscio, lastra, lofto, profilo_tondo, raccorda, scatola, specchio, spline,
                   superficie, terna, tinta_piena, tornio, tubo, unita, vite)
from glb import dir_gioco, nel_gioco
from grafica import uv_zona
from meccanica import silenziatore
from pelle import adesivo, normale, pannello, scritta

AUTO = True
NOME = "MRW Drift GT"
GRAFICA = dict(targa="0340", motore=("MRW", "3.0 T6"), silenziatore=("GASS", "TITANIO"), accento=(214, 24, 26), auto=True)
BIANCO, ROSSO = (0.70, 0.71, 0.73), (0.46, 0.006, 0.012)
MATERIALI = {
    "vernice_carena": dict(colore=BIANCO, metallo=0.15, ruvido=0.24, vernice=1.0, vernice_ruvida=0.03),
    "vernice_fascia": dict(colore=ROSSO, metallo=0.10, ruvido=0.26, vernice=1.0, vernice_ruvida=0.03),
    "vernice_telaio": dict(colore=(0.030, 0.031, 0.034), metallo=0.35, ruvido=0.45),
    "vetro": dict(colore=(0.045, 0.055, 0.060), ruvido=0.02, alfa=0.30),
    "vetro_faro": dict(colore=(0.75, 0.80, 0.84), ruvido=0.03, alfa=0.14),
    "scritte": dict(colore=(0.012, 0.012, 0.013), ruvido=0.32, vernice=0.5),
    "scritte_bianche": dict(colore=(0.85, 0.85, 0.84), ruvido=0.32, vernice=0.5),
    "cerchio": dict(colore=(0.055, 0.056, 0.060), metallo=0.85, ruvido=0.28, vernice=0.5),
    "bordo_cerchio": dict(colore=(0.74, 0.745, 0.755), metallo=1.0, ruvido=0.16),
    "pinza": dict(colore=ROSSO, metallo=0.2, ruvido=0.30, vernice=0.8),
    "luce_retromarcia": dict(colore=(0.80, 0.80, 0.80), ruvido=0.12, luce=(0.10, 0.10, 0.10), vernice=1.0),
    "luce_giorno": dict(colore=(0.92, 0.94, 0.96), ruvido=0.12, luce=(1.0, 0.98, 0.95)),
    "tessuto": dict(colore=(0.022, 0.022, 0.024), ruvido=0.88, normale="grana_sella", forza_normale=0.6),
    "plastica_interni": dict(colore=(0.026, 0.026, 0.028), ruvido=0.72, normale="grana_plastica", forza_normale=0.6),
    "cintura": dict(colore=ROSSO, ruvido=0.75),
    "pelle_volante": dict(colore=(0.020, 0.019, 0.019), ruvido=0.60, normale="grana_plastica", forza_normale=0.5),
    "gabbia": dict(colore=ROSSO, ruvido=0.35, vernice=0.5),
}
GARAGE = {
    "nota": "nella 0.18.0 il garage fa scegliere solo il veicolo; colori come in moto_modelli.js, voce per voce",
    "colori": {"telaio": ["vernice_telaio"], "carena": ["vernice_carena"], "grafica": ["vernice_fascia", "scritte"], "sella": ["tessuto"], "cerchi": ["cerchio", "bordo_cerchio"], "pinze": ["pinza"], "gabbia": ["gabbia"], "cinture": ["cintura"]},
    "pezzi_staccabili": {"alettone": "ala dietro", "cofano": "cofano (perno sul bordo dietro)", "porta_s": "porta sinistra (perno davanti)", "porta_d": "porta destra (perno davanti)", "silenziatore": "terminale di scarico", "ruota_as": "ruota", "ruota_ad": "ruota", "ruota_ps": "ruota", "ruota_pd": "ruota"},
}
M2 = CARREGGIATA / 2
VOL_C, VOL_N = v3(1.470, 0.380, 0.835), unita(v3(-math.cos(math.radians(24)), 0, math.sin(math.radians(24))))      # centro e asse del volante (verso il pilota)


def _assi_volante():
    y = dir_gioco(VOL_N)
    x = np.array([1.0, 0, 0])
    return np.stack([x, y, np.cross(x, y)], 1)


NODI = {   # nome: (padre, perno, orientamento)
    "corpo": ("auto", None, False), "cristalli": ("corpo", None, False), "interni": ("corpo", None, False),
    "cofano": ("corpo", (2.10, 0, 0.93), False), "porta_s": ("corpo", (1.985, 0.80, 0.55), False), "porta_d": ("corpo", (1.985, -0.80, 0.55), False),
    "alettone": ("corpo", None, False), "silenziatore": ("corpo", None, False),
    "fari": ("corpo", None, False), "stop": ("corpo", None, False), "retromarcia": ("corpo", None, False), "frecce": ("corpo", None, False), "targa": ("corpo", None, False),
    "volante": ("corpo", VOL_C, _assi_volante()),
    "sterzo_as": ("auto", (2.55, M2, 0.32), False), "sterzo_ad": ("auto", (2.55, -M2, 0.32), False), "mozzo_ps": ("auto", (0, M2, 0.32), False), "mozzo_pd": ("auto", (0, -M2, 0.32), False),
    "ruota_as": ("sterzo_as", (2.55, M2, 0.32), False), "ruota_ad": ("sterzo_ad", (2.55, -M2, 0.32), False), "ruota_ps": ("mozzo_ps", (0, M2, 0.32), False), "ruota_pd": ("mozzo_pd", (0, -M2, 0.32), False),
}
CLONI = {"ruota_ad": "ruota_as", "ruota_pd": "ruota_ps"}          # stessa forma, girata di mezzo giro
BUDGET = {0: 128000, 1: 22000, 2: 4600}
PUNTI = {}


def flip(P):
    r = []
    for p in (P if isinstance(P, list) else [P]):
        q = p.copia()
        q.F = q.F[:, ::-1].copy()
        if q.normali is not None:
            q.normali = -q.normali
        r.append(q)
    return r


def due(p, lod=2):
    O.metti(p, lod)
    O.metti(specchio(p), lod)


def unisci_c(*pezzi):
    """Contorno chiuso da tratti consecutivi, senza punti doppi."""
    C = np.vstack(pezzi)
    d = np.linalg.norm(C - np.roll(C, 1, axis=0), axis=1)
    return C[d > 0.0015]


# ------------------------------------------------------------------ linee comuni (punti 3D)

def linee():
    L = {}
    L["HF"] = su_sopra(morbida([(3.340, 0.0), (3.322, 0.300), (3.262, 0.520), (3.130, 0.655)], 26))
    L["H"] = su_sopra(morbida([(3.130, 0.655), (2.750, 0.692), (2.400, 0.700), (2.075, 0.700)], 30))
    L["HB"] = su_sopra(morbida([(2.075, 0.700), (2.125, 0.450), (2.150, 0.0)], 20))
    L["cinta"] = su_sopra(morbida([(1.985, 0.752), (1.500, 0.780), (0.805, 0.790), (0.150, 0.772)], 50))
    L["W"] = su_sopra(morbida([(2.012, 0.678), (1.620, 0.628), (1.270, 0.572)], 24))
    L["RF"] = su_sopra(morbida([(1.270, 0.572), (0.950, 0.578), (0.550, 0.570), (0.200, 0.548)], 26))
    L["RG"] = su_sopra(morbida([(0.200, 0.548), (-0.100, 0.580), (-0.410, 0.598)], 18))
    L["TR"] = su_sopra(morbida([(-0.410, 0.598), (-0.620, 0.612), (-0.842, 0.590)], 16))
    L["TL"] = su_sopra(morbida([(-0.842, 0.590), (-0.866, 0.300), (-0.870, 0.0)], 20))
    c = CODA.inv(L["TR"][-1:])[0]
    L["S"] = proietta(SC, CODA, morbida([tuple(c), (0.690, 0.900), (0.745, 0.760), (0.735, 0.640)], 18), 90)
    a0 = su_lato(arco(RUOTA_P, 143, 143, 1))
    c1 = CODA.inv(a0)[0]
    L["BS"] = proietta(SC, CODA, morbida([(0.735, 0.640), (0.960, 0.598), tuple(c1)], 14), 90)
    L["AP"] = su_lato(arco(RUOTA_P, 143, -9, 60))                       # arco dietro: parte del fianco
    L["APb"] = su_lato(arco(RUOTA_P, 143, 196, 18))                     # arco dietro: parte del paraurti
    a1 = su_lato(arco(RUOTA_D, 24, 24, 1))
    c0 = MUSO.inv(L["H"][:1])[0]
    L["BF"] = proietta(SC, MUSO, morbida([tuple(c0), tuple((np.array(c0) + MUSO.inv(a1)[0]) / 2 + [0.010, 0.012]), tuple(MUSO.inv(a1)[0])], 14), 90)
    L["AD"] = su_lato(arco(RUOTA_D, 24, 189, 62))
    L["ADb"] = su_lato(arco(RUOTA_D, 24, -17, 16))
    L["DF"] = np.vstack([su_lato(morbida([(1.968, 0.262), (1.985, 0.500), (2.000, 0.720), (1.996, 0.850)], 24)), L["cinta"][:1]])
    L["DR"] = np.vstack([su_lato(morbida([(0.930, 0.262), (0.895, 0.420), (0.832, 0.640), (0.803, 0.820)], 24)), su_sopra([(0.805, 0.790)])])
    return L


BASSO_Z = 0.262


def costruisci():
    global L
    L = linee()
    with O.nodo("corpo"):
        fianchi()
        muso()
        coda()
        tetto()
        sottoscocca()
        accessori()
    cofano()
    porte()
    cristalli()
    alettone()
    with O.nodo("interni"):
        inte.interni()
    with O.nodo("volante"):
        inte.volante(VOL_C, VOL_N)
    scarico()
    ruote()


# la linea della fascia rossa bassa
FASCIA = np.array([(2.30, 0.150), (1.90, 0.290), (1.40, 0.415), (0.60, 0.545), (-0.30, 0.640), (-1.10, 0.690)])


def zona_bassa(carta=None):
    q = morbida(FASCIA, 40)
    q = q[q[:, 0] > -0.78]
    if carta is None:
        q = in_fianco(q)
    return [(np.vstack([q, [(q[-1, 0], -1.2), (2.30, -1.2)]]), "vernice_fascia")]


def fianchi():
    inv = FIANCO.inv
    # parafango davanti
    C = unisci_c(inv(L["H"]), inv(L["W"][:1]) + [0.012, -0.004], inv(L["DF"][::-1]), in_fianco([(2.168, BASSO_Z)]), inv(L["AD"][::-1]), inv(L["BF"][::-1]))
    x = np.linspace(2.0, 3.1, 40)
    pg = [in_fianco(np.column_stack([x, linea_alta(x)]))]
    due(pannello(SC, FIANCO, C, "vernice_carena", passo=0.045, bordo=0.0025, fuga=0.0018, fondo=0.024, pieghe=pg, retro=False, zone=zona_bassa()))
    # fianco dietro con montanti e profilo del tetto: un pezzo unico, come nella lamiera vera
    k = int(np.argmin(np.abs(L["cinta"][:, 0] - 0.805)))
    fin_alta = morbida([(0.140, 0.985), (0.215, 1.080), (0.420, 1.196), (0.800, 1.236), (0.980, 1.240), (1.260, 1.206), (1.600, 1.075), (1.925, 0.935)], 44)
    C = unisci_c(inv(L["cinta"][k:]), in_fianco(fin_alta), inv(L["cinta"][:1]), inv(L["W"]), inv(L["RF"][1:]), inv(L["RG"][1:]), inv(L["TR"][1:]), inv(L["S"][1:]), inv(L["BS"][1:]), inv(L["AP"][1:]), in_fianco([(0.400, BASSO_Z)]), inv(L["DR"]))
    x = np.linspace(-0.76, 0.80, 50)
    due(pannello(SC, FIANCO, C, "vernice_carena", passo=0.043, bordo=0.0025, fuga=0.0018, fondo=0.024, pieghe=[in_fianco(np.column_stack([x, linea_alta(x)]))], retro=False, zone=zona_bassa()))
    L["fin_alta"] = fin_alta
    # minigonna: profilo che segue il fianco
    q = su_lato(np.column_stack([np.linspace(0.372, 2.182, 24), np.full(24, 0.268)]))
    A = []
    for i, p in enumerate(q):
        t = i / 23
        s = 0.010 * math.sin(math.pi * t)
        y = p[1]
        fuori = 0.024 + 0.016 * (1 - math.sin(math.pi * t))
        A.append([(p[0], y + a, z) for a, z in raccorda([(-0.060, 0.268), (0.003, 0.268), (fuori * 0.55, 0.236), (fuori, 0.176 - s), (fuori - 0.004, 0.158 - s), (-0.060, 0.158 - s)], 0.008, O.n(4, 2))])
    A = np.array(A)
    p = lofto(A, "carbonio", angolo=40)
    due(p)
    for l in (1, -1):
        for xx in (0.50, 0.90, 1.30, 1.70, 2.05):
            i = int(np.argmin(np.abs(q[:, 0] - xx)))
            O.metti(vite(q[i] * v3(1, l, 1) + v3(0, 0.012 * l, -0.020), (0, 0.85 * l, 0.5), 0.0060, rondella=True), lod=0)
    # passaruota neri dentro
    for c, y1 in ((RUOTA_D, 0.852), (RUOTA_P, 0.862)):
        a = np.radians(np.linspace(-14, 194, O.n(30, 9)))
        G = np.array([[(c[0] + math.cos(t) * 0.392, y, c[2] + math.sin(t) * 0.392) for y in (y1 - 0.33, y1 - 0.15, y1)] for t in a])
        n = np.cross(G[0, 1] - G[0, 0], G[1, 0] - G[0, 0])
        p = guscio(G if n @ (v3(c) - G[0, 0]) > 0 else G[::-1], 0.003, "plastica_nera")
        due(p, 2)
        b = np.array([(math.cos(t) * 0.392 + c[0], math.sin(t) * 0.392 + c[2]) for t in a])
        q3, tri = np.vstack([b, b.mean(axis=0)]), np.stack([np.arange(len(b)), (np.arange(len(b)) + 1) % len(b), np.full(len(b), len(b))], 1)
        P = np.column_stack([q3[:, 0], np.full(len(q3), y1 - 0.33), q3[:, 1]])
        m = np.cross(P[tri[3][1]] - P[tri[3][0]], P[tri[3][2]] - P[tri[3][0]])
        due(Pezzo(P, tri if m[1] > 0 else tri[:, ::-1], "plastica_nera", None, None, 40), 2)
    # scritte sul parafango
    for l in (1, -1):
        c = lato(l, 1.3, 0.2)
        O.metti(scritta(SC, c, "GASS", (2.105, 0.505), 0.026, "scritte", destra=(-l, 0), alza=0.0012), lod=0)
        O.metti(scritta(SC, c, "3.0 TURBO", (2.108, 0.468), 0.016, "vernice_fascia", destra=(-l, 0), alza=0.0012), lod=0)
        O.metti(scritta(SC, c, "AuraPostale", (0.560, 0.862), 0.026, "scritte", destra=(-l, 0), alza=0.0012, font="InterDisplay-BoldItalic.otf"), lod=1)
    # tappo del carburante a destra
    t = np.linspace(0, TAU, 26, endpoint=False)
    c = lato(-1, 1.3, 0.2)
    O.metti(pannello(lambda P: SC(P) - 0.0018, c, np.column_stack([0.330 + np.cos(t) * 0.058, 0.885 + np.sin(t) * 0.058]), "vernice_carena", 0.004, 0.003, passo=0.03, retro=False), lod=1)
    P = proietta(SC, c, [[0.330, 0.885]])[0]
    O.metti(vite(P + v3(0, -0.002, 0), (0, -1, 0.2), 0.006), lod=0)


def cofano():
    with O.nodo("cofano"):
        i2 = lambda P: P[:, :2]
        m = v3(1, -1, 1)
        C = unisci_c(i2(L["HF"]), i2(L["H"][1:]), i2(L["HB"][1:]), i2(L["HB"][::-1] * m)[1:], i2(L["H"][::-1] * m)[1:], i2(L["HF"][::-1] * m)[1:-1])
        # due sfoghi d'aria con lamelle
        sf = tondo([(2.880, 0.230, 0.03), (2.920, 0.440, 0.03), (2.700, 0.500, 0.04), (2.640, 0.270, 0.03)], 0.03)
        fori = [sf, sf[::-1] * [1, -1]]
        x = np.linspace(2.06, 3.26, 40)
        y = 0.330 + (x - 2.1) * -0.09
        pg = [np.column_stack([x, y - 0.002]), np.column_stack([x, -(y - 0.002)])]
        st = lambda a, b: np.array([(3.6, a), (3.6, b), (2.0, b * 1.12), (2.0, a * 1.12)])
        O.metti(pannello(SC, SOPRA, C, "vernice_carena", passo=0.048, bordo=0.0028, fuga=0.0020, fondo=0.020, fori=fori if O.lod < 2 else [], pieghe=pg if O.lod < 2 else [], retro=False,
                         zone=[(st(0.045, 0.185), "vernice_fascia"), (st(-0.185, -0.045), "vernice_fascia")]))
        for l, f in zip((1, -1), fori):
            vasca(SC, SOPRA, f, 0.040, "plastica_nera", direzione=(0, 0, 1))
            for k in range(5):
                xx = 2.695 + k * 0.044
                P = proietta(SC, SOPRA, np.array([(xx, 0.262 * l), (xx + 0.012, 0.360 * l), (xx + 0.024, 0.470 * l)]))
                O.metti(tubo(P - v3(0, 0, 0.008), 1.0, "carbonio", sezione=(giro((0, 0, 1), 28)[:2, :2] @ raccorda([(-0.0018, -0.019), (0.0018, -0.019), (0.0018, 0.019), (-0.0018, 0.019)], 0.001, 2).T).T, su=(1, 0, 0)), lod=1)
        # sotto il cofano: tutto nero (chiude le fughe)
        S2 = C.mean(axis=0) + (C - C.mean(axis=0)) * 1.025
        O.metti(pannello(lambda P: SC(P) + 0.026, SOPRA, S2, "plastica_nera", passo=0.16, bordo=0.002, retro=False), lod=2)
        for l in (1, -1):               # fermi del cofano
            p = proietta(SC, SOPRA, [[3.200, 0.480 * l]])[0]
            n = normale(SC, p[None])[0]
            O.metti(tornio(profilo_tondo([(0.026, -0.001), (0.026, 0.003), (0.010, 0.004), (0.009, 0.016), (0, 0.018)], 0.001, 3), p, n, "alluminio", 24), lod=1)
            O.metti(tubo([p + n * 0.011 + v3(0, -0.015, 0), p + n * 0.011 + v3(0, 0.018, 0)], 0.0018, "acciaio", 6), lod=0)
        O.metti(_scritta_cofano(), lod=1)


def _scritta_cofano():
    """Si legge da davanti: destra di chi guarda = sinistra della macchina."""
    from pelle import Carta
    c = sopra(1.8, 0.2)
    ruotata = Carta(lambda q: c.raggi(np.column_stack([-q[:, 1], q[:, 0]])), None, 1)
    return scritta(SC, ruotata, "MRW", (0.0, -3.215), 0.050, "scritte", destra=(1, 0), alza=0.0012, largo=1.15)


def porte():
    inv = LATO.inv
    for l, nome in ((1, "porta_s"), (-1, "porta_d")):
        with O.nodo(nome):
            c = lato(l, 1.3, 0.2)
            k = int(np.argmin(np.abs(L["cinta"][:, 0] - 0.805)))
            C = unisci_c(inv(L["DF"][::-1]), inv(L["DR"]), inv(L["cinta"][1:k][::-1]))
            x = np.linspace(0.75, 2.02, 50)
            man = tondo([(1.010, 0.800, 0.014), (1.175, 0.797, 0.014), (1.172, 0.762, 0.016), (1.013, 0.765, 0.016)], 0.014)
            mano_l = O.lod < 2
            O.metti(pannello(SC, c, C, "vernice_carena", passo=0.043, bordo=0.0025, fuga=0.0018, fondo=0.024, fori=[man] if mano_l else [],
                             pieghe=[np.column_stack([x, linea_alta(x)]), np.column_stack([x[6:-6], linea_bassa(x[6:-6]) + 0.010])], retro=False, zone=zona_bassa(c)))
            C2 = C.mean(axis=0) + (C - C.mean(axis=0)) * [1.03, 1.03]
            O.metti(pannello(lambda P: SC(P) + 0.030, c, C2, "plastica_nera", passo=0.15, bordo=0.002, retro=False), lod=2)
            if mano_l:
                vasca(SC, c, man, 0.022, "plastica_nera", direzione=(0, l, 0))
                P = proietta(SC, c, np.array([(1.020, 0.7825), (1.060, 0.784), (1.130, 0.783), (1.168, 0.780)])) + v3(0, 0.006 * l, 0)
                O.metti(tubo(P, 1.0, "vernice_carena", sezione=raccorda([(-0.0055, -0.010), (0.0055, -0.010), (0.0055, 0.010), (-0.0055, 0.010)], 0.004, 4), su=(0, 1, 0), passo=0.01), lod=1)
                p = proietta(SC, c, [[0.975, 0.775]])[0]
                O.metti(tornio(profilo_tondo([(0.0115, -0.002), (0.0115, 0.002), (0.0040, 0.0025), (0.0035, 0.0005), (0, 0.0005)], 0.0008, 2), p, Y_ * l, "cromo", 18), lod=0)
            O.metti(scritta(SC, c, "MRW", (1.480, 0.630), 0.150, "scritte", destra=(-l, 0), alza=0.0015, largo=1.18), lod=1)
            O.metti(scritta(SC, c, "DRIFT GT", (1.130, 0.352), 0.046, "scritte_bianche", destra=(-l, 0), angolo=0, alza=0.0015, largo=1.1), lod=1)
            specchio_auto(l)
            inte.pannello_porta(l)


Y_ = v3(0, 1, 0)


def specchio_auto(l):
    """Retrovisore: guscio fuso, piedino, freccia e vetro."""
    c = v3(1.800, 0.985 * l, 0.985)

    def f(P):
        q = (P - c) * [1, l, 1]
        g = sdf.ellissoide(q, (0.0, 0, 0), (0.078, 0.112, 0.066))
        g = sdf.interseca(g, sdf.scatola(q, (0.030, 0, 0), (0.130, 0.24, 0.13), 0.012), 0.012)
        g = sdf.unione(g, sdf.capsula_s(q, (0.012, -0.070, -0.040), (0.030, -0.215, -0.066), 0.016, 0.019, (1, 0, 0), 1.7, 0.8), 0.030)
        return sdf.togli(g, sdf.scatola(q, (-0.046, 0.002, 0.002), (0.030, 0.186, 0.100), 0.016), 0.003)
    O.metti(sdf.fondi(f, c - 0.27, c + 0.27, 0.0060, 2200, "carbonio", angolo=45), lod=2)
    C = raccorda([(-0.086, -0.044), (0.086, -0.040), (0.090, 0.040), (-0.086, 0.044)], 0.022, O.n(6, 3))
    n = unita(v3(-1, -0.10 * l, 0.02))
    A = np.stack([Y_, np.cross(n, Y_), n], 1)
    O.metti(lastra(C, [], 0.003, "specchio", 0.0008, c + v3(-0.031, 0.002 * l, 0.002), A), lod=1)
    O.metti(tubo([c + v3(0.050, 0.070 * l, -0.006), c + v3(0.020, 0.106 * l, -0.004)], 0.0045, "freccia", 8), lod=1)


def tetto():
    m = v3(1, -1, 1)
    i2 = lambda P: P[:, :2]
    # tetto: bordo davanti e dietro curvi
    ant = su_sopra(morbida([(1.270, 0.572), (1.318, 0.300), (1.335, 0.0)], 18))
    post = su_sopra(morbida([(0.200, 0.548), (0.160, 0.280), (0.148, 0.0)], 18))
    L["ant"], L["post"] = ant, post
    C = unisci_c(i2(ant[::-1]), i2(L["RF"][1:]), i2(post[1:]), i2(post[::-1] * m)[1:], i2(L["RF"][::-1] * m)[1:], i2(ant * m)[1:-1])
    st = lambda a, b: np.array([(1.6, a), (1.6, b), (-0.4, b), (-0.4, a)])
    O.metti(pannello(SC, SOPRA, C, "vernice_carena", passo=0.050, bordo=0.0022, fuga=0.0015, fondo=0.014, retro=False, zone=[(st(0.052, 0.205), "vernice_fascia"), (st(-0.205, -0.052), "vernice_fascia")]))
    # cielo interno
    O.metti(flip(pannello(lambda P: SC(P) + 0.030, SOPRA, C, "plastica_interni", passo=0.10, bordo=0.002, retro=False)), lod=1)
    # montanti visti da dentro
    inv = LATO.inv
    k = int(np.argmin(np.abs(L["cinta"][:, 0] - 0.805)))
    giu = lambda A: inv(A - normale(SC, A) * 0.044)                 # le stesse linee, spostate sulla faccia interna
    C = unisci_c(inv(L["cinta"][k:]), L["fin_alta"], inv(L["cinta"][:1]), giu(L["W"]), giu(L["RF"][1:]), giu(L["RG"][1:]), [(-0.38, 0.90), (-0.30, 0.70), (0.35, 0.70), (0.805, 0.70)])
    p = flip(pannello(lambda P: SC(P) + 0.044, LATO, C, "plastica_interni", passo=0.045, bordo=0.002, retro=False))
    due(p, 1)
    # antenna
    p = su_sopra([[0.260, 0.0]])[0]
    O.metti(sdf.fondi(lambda P: sdf.interseca(sdf.capsula_s(P, p + v3(0.045, 0, 0), p + v3(-0.045, 0, 0.034), 0.016, 0.009, (0, 1, 0), 0.7), sdf.scatola(P, p + v3(0, 0, 0.055), (0.3, 0.1, 0.11), 0.002), 0.003), p - v3(0.08, 0.03, 0.02), p + v3(0.08, 0.03, 0.07), 0.004, 260, "plastica_nera"), lod=1)
    # griglia sotto il parabrezza e tergicristalli
    gl = L["vetro_giu"] = su_sopra(morbida([(2.012, 0.672), (2.060, 0.400), (2.085, 0.0)], 18))
    hb = L["HB"]
    C = unisci_c(i2(hb), i2(hb[::-1] * m)[1:], [tuple((L["W"][0] * m)[:2])], i2(gl * m), i2(gl[::-1])[1:], [tuple(L["W"][0][:2])])
    O.metti(pannello(lambda P: SC(P) + 0.006, SOPRA, C, "plastica_nera", passo=0.05, bordo=0.002, retro=False), lod=2)
    for y0, y1, x1 in ((0.120, 0.560, 1.925), (-0.420, 0.040, 1.950)):
        P = su_sopra(np.array([(2.085, y0), (2.030, y0 + (y1 - y0) * 0.5), (x1, y1)])) + v3(0.004, 0, 0.012)
        O.metti(tubo(P, [0.0065, 0.0050, 0.0035], "plastica_nera", 8), lod=1)
        a = su_sopra(morbida([(1.985, y0 + 0.02), (1.965, (y0 + y1) / 2 + 0.06), (1.885, y1 + 0.075)], 9)) + v3(0.002, 0, 0.006)
        O.metti(tubo(a, 1.0, "gomma", sezione=raccorda([(-0.0035, -0.007), (0.0035, -0.007), (0.0020, 0.007), (-0.0020, 0.007)], 0.001, 2), su=(0, 0, 1)), lod=0)
        O.metti(cilindro(P[0] - v3(0, 0, 0.02), P[0] + v3(0, 0, 0.008), 0.011, "plastica_nera", 12, 0.002), lod=0)


def cristalli():
    m = v3(1, -1, 1)
    i2 = lambda P: P[:, :2]
    with O.nodo("cristalli"):
        V = lambda P: SC(P) + 0.0045
        C = unisci_c(i2(L["ant"][::-1]) + [0.004, 0], i2(L["W"][::-1])[1:], i2(L["vetro_giu"])[1:], i2(L["vetro_giu"][::-1] * m)[1:], i2(L["W"] * m)[1:], i2(L["ant"] * m)[1:-1] + [0.004, 0])
        dentro_ = C.mean(axis=0) + (C - C.mean(axis=0)) * [0.955, 0.945]
        O.metti(pannello(V, SOPRA, C, "vetro", passo=0.07, bordo=0.001, fuga=0.004, retro=False), lod=2)
        O.metti(pannello(V, SOPRA, C, "plastica_nera", passo=0.08, bordo=0.0012, fuga=0.003, fori=[dentro_], alza=0.0012, retro=False), lod=1)      # serigrafia nera
        O.metti(flip(pannello(V, SOPRA, C, "plastica_nera", passo=0.08, bordo=0.001, fuga=0.004, fori=[dentro_], alza=-0.004, retro=False)), lod=1)
        # lunotto
        giu = su_sopra(morbida([(-0.410, 0.598), (-0.462, 0.350), (-0.480, 0.0)], 18))
        L["lun_giu"] = giu
        C = unisci_c(i2(L["post"][::-1]), i2(L["RG"][1:]), i2(giu[1:]), i2(giu[::-1] * m)[1:], i2(L["RG"][::-1] * m)[1:], i2(L["post"] * m)[1:-1])
        dentro_ = C.mean(axis=0) + (C - C.mean(axis=0)) * [0.90, 0.93]
        O.metti(pannello(V, SOPRA, C, "vetro", passo=0.07, bordo=0.001, fuga=0.004, retro=False), lod=2)
        O.metti(pannello(V, SOPRA, C, "plastica_nera", passo=0.08, bordo=0.0012, fuga=0.003, fori=[dentro_], alza=0.0012, retro=False), lod=1)
        O.metti(flip(pannello(V, SOPRA, C, "plastica_nera", passo=0.08, bordo=0.001, fuga=0.004, fori=[dentro_], alza=-0.004, retro=False)), lod=1)
        O.metti(scritta(lambda P: V(P) - 0.001, _da_dietro(), "GAS GAS GAS", (0.0, 0.075), 0.060, "scritte_bianche", destra=(1, 0), alza=0.002), lod=1)
        # vetri laterali
        cin = LATO.inv(L["cinta"])
        k = int(np.argmin(np.abs(cin[:, 0] - 0.805)))
        fa = L["fin_alta"]
        su = lambda a, b: fa[(fa[:, 0] > a) & (fa[:, 0] < b)]
        zt = lambda x: float(np.interp(x, fa[:, 0], fa[:, 1]))
        zb = lambda x: float(np.interp(-x, -cin[:, 0], cin[:, 1]))
        porta = unisci_c([(0.822, zb(0.822)), (0.815, zt(0.815))], su(0.815, 1.99), cin[:k][:-1])
        terzo = unisci_c(su(0.0, 0.752), [(0.755, zt(0.755)), (0.768, zb(0.768))], cin[k + 2:])
        montante = np.array([(0.760, zb(0.760) + 0.004), (0.826, zb(0.826) + 0.004), (0.820, zt(0.820)), (0.748, zt(0.748))])
        for C, mat in ((porta, "vetro"), (terzo, "vetro"), (montante, "plastica_nera")):
            p = pannello(V, LATO, C, mat, passo=0.07, bordo=0.001, fuga=0.001 if mat != "vetro" else 0.003, retro=False, alza=0.001 if mat != "vetro" else 0.0)
            due(p, 2)
        due(flip(pannello(V, LATO, montante, "plastica_nera", passo=0.07, bordo=0.001, alza=-0.004, retro=False)), 1)
    with O.nodo("corpo"):
        # guarnizioni: lungo la cinta e attorno ai finestrini, parabrezza e lunotto
        g = L["cinta"]
        n = normale(SC, g)
        due(tubo(g + n * 0.0015, 1.0, "gomma", sezione=raccorda([(-0.004, -0.010), (0.004, -0.010), (0.004, 0.010), (-0.004, 0.010)], 0.003, 3), su=(0, 0, 1), passo=0.04), 1)
        f3 = su_lato(L["fin_alta"])
        due(tubo(f3 - normale(SC, f3) * 0.0010, 0.0052, "gomma", 7, passo=0.03), 1)
        for a in (L["ant"], L["post"], L["lun_giu"]):
            P = np.vstack([a, a[-2::-1] * m])
            O.metti(tubo(P - normale(SC, P) * 0.0025, 0.0050, "gomma", 7, passo=0.04), lod=1)
        for a in (L["W"], L["RG"]):
            due(tubo(a - normale(SC, a) * 0.0025, 0.0050, "gomma", 7, passo=0.04), 1)


def _da_dietro():
    """Carta per scritte che si leggono da dietro sul lunotto: destra di chi guarda = destra della macchina."""
    from pelle import Carta
    c = sopra(1.8, 0.2)
    return Carta(lambda q: c.raggi(np.column_stack([q[:, 1], -q[:, 0]])), None, 1)


def muso():
    inv = MUSO.inv
    sp = lambda A: A[::-1] * [-1, 1]
    lato_s = unisci_c(inv(L["HF"]), inv(L["BF"][1:]), inv(L["ADb"][1:]))
    zf = 0.205
    giu = morbida([(lato_s[-1, 0], lato_s[-1, 1]), (lato_s[-1, 0] - 0.05, zf + 0.004), (0.50, zf), (0.0, zf)], 24)
    C = np.vstack([lato_s, giu[1:], sp(giu)[1:], sp(lato_s)[1:-1]])
    C = unisci_c(C)
    faro = tondo([(0.395, 0.578, 0.012), (0.420, 0.622, 0.014), (0.640, 0.652, 0.03), (0.850, 0.662, 0.03), (0.930, 0.640, 0.014), (0.830, 0.596, 0.03), (0.620, 0.578, 0.03)], 0.02)
    griglia = tondo([(0.330, 0.545, 0.018), (0.350, 0.490, 0.014), (0.290, 0.458, 0.02), (-0.290, 0.458, 0.02), (-0.350, 0.490, 0.014), (-0.330, 0.545, 0.018)], 0.02)
    bocca = tondo([(0.400, 0.400, 0.03), (0.500, 0.262, 0.025), (-0.500, 0.262, 0.025), (-0.400, 0.400, 0.03)], 0.03)
    presa = tondo([(0.585, 0.420, 0.025), (0.880, 0.440, 0.02), (0.900, 0.360, 0.03), (0.700, 0.262, 0.02), (0.640, 0.268, 0.025)], 0.02)
    fori = [faro, sp(faro), griglia, bocca, presa, sp(presa)]
    st = lambda a, b: np.array([(a, 0.0), (b, 0.0), (b, 0.80), (a, 0.80)])
    zone = [(np.array([(-1.4, 0.1), (1.4, 0.1), (1.4, 0.248), (-1.4, 0.248)]), "vernice_fascia"), (st(0.045, 0.176) + [0, 0.249], "vernice_fascia"), (st(-0.176, -0.045) + [0, 0.249], "vernice_fascia")]
    O.metti(pannello(SC, MUSO, C, "vernice_carena", passo=0.042, bordo=0.0030, fuga=0.0018, fondo=0.026, fori=fori if O.lod < 2 else [], retro=False, zone=zone))
    if O.lod == 2:
        for f, mat in ((griglia, "plastica_nera"), (bocca, "plastica_nera"), (presa, "plastica_nera"), (sp(presa), "plastica_nera")):
            O.metti(adesivo(SC, MUSO, f, mat), lod=2)
        with O.nodo("fari"):
            for f in (faro, sp(faro)):
                O.metti(adesivo(SC, MUSO, f, "luce_anteriore"), lod=2)
        splitter()
        return
    for f, d, k in ((griglia, 0.070, 0.96), (bocca, 0.110, 0.96)):
        vasca(SC, MUSO, f, d, "plastica_nera", fondo_scala=k, direzione=(1, 0, 0))
        rete(f, d * 0.45)
    # scambiatore d'aria del turbo dietro la bocca bassa
    O.metti(scatola((3.345, 0, 0.330), (0.050, 0.740, 0.120), 0.006, "alluminio"), lod=1)
    for k in range(9):
        O.metti(scatola((3.372, 0, 0.278 + k * 0.013), (0.006, 0.730, 0.0045), 0.0015, "alluminio", None, 1), lod=0)
    for l, f in ((1, presa), (-1, sp(presa))):
        vasca(SC, MUSO, f, 0.075, "plastica_nera", fondo_scala=0.90, direzione=(0.86, 0.5 * l, 0))
        # luce di giorno verticale dentro la presa
        P = proietta(SC, MUSO, np.array([(0.862 * l, 0.425), (0.872 * l, 0.390), (0.845 * l, 0.345)])) - v3(0.014, 0.010 * l, 0)
        with O.nodo("fari"):
            O.metti(tubo(P, 0.0060, "luce_giorno", 8, passo=0.015), lod=1)
        for k in range(2):
            P = proietta(SC, MUSO, np.array([(0.610 * l, 0.375 - k * 0.050), (0.720 * l, 0.372 - k * 0.046), (0.840 * l, 0.375 - k * 0.030)])) - v3(0.016, 0.006 * l, 0)
            O.metti(tubo(P, 1.0, "carbonio", sezione=raccorda([(-0.0025, -0.016), (0.0025, -0.016), (0.0025, 0.016), (-0.0025, 0.016)], 0.001, 2), su=(1, 0, 0)), lod=1)
    # fari: vasca nera, due proiettori con parabola, barra a LED, lente trasparente
    for l, f in ((1, faro), (-1, sp(faro))):
        vasca(SC, MUSO, f, 0.085, "plastica_nera", fondo_scala=0.86, direzione=(0.90, 0.38 * l, 0.12), bordo=0.004)
        with O.nodo("fari"):
            for a, z, r in ((0.520, 0.606, 0.0205), (0.640, 0.617, 0.0245)):
                p = proietta(SC, MUSO, [[a * l, z]])[0]
                q = p - v3(0.038, 0.012 * l, 0.0)
                modulo_led(q, (1, 0, -0.02), r, 0.040)
                O.metti(tornio([(r * 1.65, 0.004), (r * 1.55, 0.002), (r * 1.30, -0.014), (r * 1.20, -0.016)], q, (1, 0.12 * l, 0.02), "parabola", 26, angolo=60), lod=1)
            P = proietta(SC, MUSO, np.array([(0.430 * l, 0.617), (0.640 * l, 0.6455), (0.840 * l, 0.6545), (0.905 * l, 0.640)])) - v3(0.012, 0.006 * l, 0)
            O.metti(tubo(P, 0.0050, "luce_giorno", 8, passo=0.02), lod=1)
            O.metti(pannello(SC, MUSO, f, "vetro_faro", 0.001, 0.0015, fuga=0.0025, passo=0.03, retro=False, alza=-0.001), lod=1)
        with O.nodo("frecce"):
            P = proietta(SC, MUSO, np.array([(0.740 * l, 0.608), (0.800 * l, 0.618), (0.860 * l, 0.632)])) - v3(0.020, 0.012 * l, 0)
            O.metti(tubo(P, 0.0080, "freccia", 8, passo=0.02), lod=1)
    splitter()
    # gancio di traino e marchio
    p = proietta(SC, MUSO, [[0.440, 0.436]])[0]
    O.metti(cilindro(p - v3(0.03, 0, 0), p + v3(0.022, 0, 0), 0.008, "vernice_fascia", 12), lod=0)
    t = np.linspace(0, TAU, 20)
    O.metti(tubo(np.column_stack([p[0] + 0.044 + np.cos(t) * 0.022, np.full(20, p[1]), p[2] + np.sin(t) * 0.022]), 0.0060, "vernice_fascia", 8, morbido=False), lod=1)
    O.metti(scritta(SC, MUSO, "MRW", (0.0, 0.598), 0.030, "scritte", destra=(1, 0), alza=0.0012, largo=1.15), lod=0)


def rete(f, dietro_):
    """Rete a rombi dentro una bocca d'aria."""
    from forme import dentro
    C = np.asarray(f)
    (a0, z0), (a1, z1) = C.min(axis=0), C.max(axis=0)
    p = 0.030
    for s in (1, -1):
        for k in np.arange(-(z1 - z0), (a1 - a0), p):
            t = np.linspace(0, 1, 40)
            q = np.column_stack([a0 + k + t * (z1 - z0) * 1.0, (z0 + t * (z1 - z0)) if s > 0 else (z1 - t * (z1 - z0))])
            q = q[dentro(q, C)]
            if len(q) < 4:
                continue
            q = q[[0, len(q) // 2, -1]]
            P = proietta(SC, MUSO, q) - v3(dietro_, 0, 0)
            O.metti(tubo(P, 0.0017, "plastica_nera", 4, morbido=False), lod=0)


def splitter():
    a = np.linspace(-1.02, 1.02, O.n(40, 14))
    P = proietta(SC, MUSO, np.column_stack([a, np.full(len(a), 0.215)]))
    d = unita((P - v3(2.25, 0, 0)) * v3(1, 1, 0))
    fuori = P + d * (0.055 * np.cos(np.clip(a / 1.02, -1, 1) * math.pi / 2) ** 0.4)[:, None]
    C = np.vstack([fuori[:, :2], [(2.92, -0.70), (2.92, 0.70)][::-1] if fuori[0, 1] > 0 else [(2.92, 0.70), (2.92, -0.70)]])
    from forme import area2
    C = C if area2(C) > 0 else C[::-1]
    O.metti(lastra(C, [], 0.012, "carbonio", 0.004, (0, 0, 0.176), None))
    for l in (1, -1):
        O.metti(tubo([(3.455, 0.270 * l, 0.182), (3.385, 0.265 * l, 0.262)], 0.0045, "acciaio", 8), lod=0)
        # alette ai lati del paraurti
        for k in range(2):
            q = np.array([(0.930 * l, 0.330 + 0.085 * k), (1.030 * l, 0.352 + 0.092 * k)])
            P = proietta(SC, MUSO, morbida(q, 6))
            n = normale(SC, P)
            G = np.array([[p + m * h * (0.45 + 0.55 * t) + v3(0, 0, -0.004 * h / 0.055) for h in (-0.006, 0.025, 0.052)] for t, (p, m) in zip(np.linspace(1, 0.2, 6), zip(P, n))])
            m_ = np.cross(G[0, 1] - G[0, 0], G[1, 0] - G[0, 0])
            O.metti(guscio(G if m_[2] > 0 else G[::-1], 0.003, "carbonio"), lod=1)


def coda():
    inv = CODA.inv
    m = v3(1, -1, 1)
    sp = lambda A: A[::-1] * [-1, 1]
    i2 = lambda P: P[:, :2]
    # portellone
    giu = su_sopra(morbida([(-0.410, 0.598), (-0.462, 0.350), (-0.480, 0.0)], 18))
    C = unisci_c(i2(giu[::-1]), i2(L["TR"][1:]), i2(L["TL"][1:]), i2(L["TL"][::-1] * m)[1:], i2(L["TR"][::-1] * m)[1:], i2(giu * m)[1:-1])
    st = lambda a, b: np.array([(-0.3, a), (-0.3, b), (-1.1, b), (-1.1, a)])
    O.metti(pannello(SC, SOPRA, C, "vernice_carena", passo=0.042, bordo=0.0025, fuga=0.0018, fondo=0.020, retro=False, zone=[(st(0.052, 0.205), "vernice_fascia"), (st(-0.205, -0.052), "vernice_fascia")]))
    O.metti(pannello(lambda P: SC(P) + 0.026, SOPRA, C.mean(axis=0) + (C - C.mean(axis=0)) * 1.03, "plastica_nera", passo=0.16, bordo=0.002, retro=False), lod=2)
    # faccia dietro con i fanali
    s = inv(L["S"])
    su = inv(L["TL"])
    giu = np.column_stack([np.linspace(0.735, 0.0, 16), np.full(16, 0.640)])
    C = unisci_c(su[::-1], s[1:], giu[1:], sp(giu)[1:], sp(s)[1:], sp(su[::-1])[1:-1])
    fan = tondo([(0.255, 0.862, 0.014), (0.600, 0.870, 0.03), (0.700, 0.840, 0.02), (0.712, 0.770, 0.02), (0.600, 0.746, 0.03), (0.275, 0.752, 0.014)], 0.02)
    fori = [fan, sp(fan)]
    fascia_n = tondo([(0.262, 0.850), (-0.262, 0.850), (-0.262, 0.764), (0.262, 0.764)], 0.006, 3)
    O.metti(pannello(SC, CODA, C, "vernice_carena", passo=0.044, bordo=0.0028, fuga=0.0018, fondo=0.024, fori=fori if O.lod < 2 else [], retro=False, zone=[(fascia_n, "plastica_nera")]))
    if O.lod == 2:
        with O.nodo("stop"):
            for f in fori:
                O.metti(adesivo(SC, CODA, f, "luce_stop"), lod=2)
    else:
        for l, f in zip((1, -1), fori):
            vasca(SC, CODA, f, 0.045, "plastica_nera", fondo_scala=0.92, direzione=(-0.95, 0.25 * l, 0))
            q = lambda pts, r=0.008: tondo([(a * l, z) for a, z in pts], r, 4)
            dietro_ = lambda k: (lambda P: SC(P) + k)
            # anello rosso esagonale e barra: stop; al centro freccia e retromarcia
            est = q([(0.300, 0.846), (0.590, 0.853), (0.680, 0.828), (0.690, 0.782), (0.595, 0.763), (0.310, 0.768)], 0.012)
            int_ = q([(0.330, 0.830), (0.580, 0.836), (0.652, 0.816), (0.660, 0.792), (0.585, 0.780), (0.336, 0.785)], 0.010)
            with O.nodo("stop"):
                O.metti(pannello(dietro_(0.012), CODA, est, "luce_stop", 0.006, 0.003, passo=0.03, fori=[int_], retro=False), lod=1)
                O.metti(pannello(dietro_(0.016), CODA, q([(0.350, 0.820), (0.440, 0.822), (0.440, 0.794), (0.354, 0.794)], 0.006), "luce_stop", 0.006, 0.003, passo=0.03, retro=False), lod=1)
            with O.nodo("retromarcia"):
                O.metti(pannello(dietro_(0.016), CODA, q([(0.452, 0.822), (0.520, 0.824), (0.520, 0.791), (0.452, 0.793)], 0.006), "luce_retromarcia", 0.006, 0.003, passo=0.03, retro=False), lod=1)
            with O.nodo("frecce"):
                O.metti(pannello(dietro_(0.016), CODA, q([(0.532, 0.824), (0.580, 0.825), (0.640, 0.810), (0.645, 0.797), (0.582, 0.790), (0.532, 0.791)], 0.006), "freccia", 0.006, 0.003, passo=0.03, retro=False), lod=1)
            with O.nodo("stop"):
                O.metti(pannello(SC, CODA, f, "vetro_faro", 0.001, 0.002, fuga=0.0025, passo=0.035, retro=False, alza=-0.001), lod=1)
    O.metti(scritta(SC, CODA, "DRIFT GT", (0.0, 0.807), 0.040, "scritte_bianche", destra=(-1, 0), alza=0.0014, largo=1.25), lod=1)
    O.metti(scritta(SC, CODA, "MRW", (0.0, 0.915), 0.028, "scritte", destra=(-1, 0), alza=0.0012, largo=1.15), lod=0)
    # paraurti: rosso, con sede della targa e diffusore
    a = unisci_c(inv(L["BS"]), inv(L["APb"][1:]))
    giu2 = morbida([tuple(a[-1]), (a[-1, 0] - 0.05, 0.226), (0.66, 0.226)], 10)
    fondo_ = np.vstack([giu2[1:], tondo([(0.60, 0.226), (0.520, 0.350), (0.0, 0.352)], 0.03, 4)[4:]])
    meta = unisci_c(giu[::-1][:-1], a, fondo_)
    C = unisci_c(meta, sp(meta))
    tg = tondo([(0.290, 0.590), (-0.290, 0.590), (-0.275, 0.448), (0.275, 0.448)], 0.02)
    O.metti(pannello(SC, CODA, C, "vernice_fascia", passo=0.044, bordo=0.0030, fuga=0.0018, fondo=0.026, fori=[tg] if O.lod < 2 else [], retro=False))
    if O.lod < 2:
        vasca(SC, CODA, tg, 0.030, "vernice_fascia", fondo_scala=0.95, direzione=(-1, 0, 0.05))
    with O.nodo("targa"):
        c = v3(-0.905, 0, 0.518)
        n, u, v = unita(v3(-1, 0, 0.06)), v3(0, -1, 0), unita(v3(0.06, 0, 1))
        A = np.stack([u, v, n], 1)
        O.metti(lastra(raccorda([(-0.258, -0.062), (0.258, -0.062), (0.258, 0.062), (-0.258, 0.062)], 0.008, 4), [], 0.006, "plastica_nera", 0.0015, c - n * 0.004, A), lod=1)
        t = lastra(raccorda([(-0.250, -0.055), (0.250, -0.055), (0.250, 0.055), (-0.250, 0.055)], 0.006, O.n(4, 2)), [], 0.0016, "targa", 0.0003, c, A)
        t.uv = uv_zona("targa_lunga", t.uv[:, 0] / 0.500 + 0.5, 0.5 - t.uv[:, 1] / 0.110)
        O.metti(t)
        for x in (-0.200, 0.200):
            O.metti(vite(c + u * x + v * 0.046 + n * 0.0008, n, 0.0045), lod=0)
            O.metti(scatola(c + u * x * 0.45 + v * 0.070 + n * 0.012, (0.060, 0.010, 0.022), 0.003, "plastica_nera", A), lod=1)
            O.metti(scatola(c + u * x * 0.45 + v * 0.0645 + n * 0.012, (0.046, 0.002, 0.014), 0.0008, "luce_targa", A), lod=0)
    # diffusore in carbonio con pinne e catarifrangenti
    G = superficie(np.array([[(x, y, z) for y in (-0.62, -0.31, 0, 0.31, 0.62)] for x, z in ((-0.330, 0.150), (-0.560, 0.176), (-0.780, 0.262), (-0.900, 0.352))]), O.n(10, 4), O.n(9, 4))
    n = np.cross(G[0, 1] - G[0, 0], G[1, 0] - G[0, 0])
    O.metti(guscio(G if n[2] < 0 else G[::-1], 0.005, "carbonio"), lod=2)
    for y in (-0.36, -0.18, 0.0, 0.18, 0.36):
        q = raccorda([(-0.42, 0.168), (-0.62, 0.196), (-0.80, 0.276), (-0.905, 0.350), (-0.915, 0.262), (-0.80, 0.196), (-0.55, 0.148)], 0.012, O.n(4, 2))
        from forme import lastra_lato
        O.metti(lastra_lato(q, [], y, 0.006, "carbonio", smusso=0.002), lod=1)
    for l in (1, -1):
        P = tondo([(0.560 * l, 0.415), (0.730 * l, 0.418), (0.730 * l, 0.392), (0.566 * l, 0.389)], 0.008, 4)
        O.metti(pannello(lambda P_: SC(P_) - 0.002, CODA, P, "catarifrangente", 0.003, 0.002, passo=0.04, retro=False), lod=1)
    PUNTI.update(stop=(-0.900, 0.480, 0.810), targa=(-0.905, 0, 0.518), retro=(-0.905, 0.486, 0.807))


def alettone():
    with O.nodo("alettone"):
        # profilo alare vero, con piantane ed estremita'
        prof = raccorda([(0.135, 0.010, 0.006), (0.060, 0.026, 0.06), (-0.040, 0.020, 0.06), (-0.150, 0.034, 0.002), (-0.150, 0.029, 0.002), (-0.040, 0.002, 0.06), (0.070, -0.006, 0.05), (0.132, 0.000, 0.006)], 0.01, O.n(6, 2))
        A = []
        for y in np.linspace(-0.74, 0.74, O.n(20, 6)):
            k = abs(y / 0.74)
            A.append([(-0.690 + a + 0.020 * k * k, y, 1.245 - 0.028 * k ** 3 + b * (1 + 0.15 * (1 - k))) for a, b in prof])
        A = np.array(A)
        v = np.cross(A[0, 1] - A[0, 0], A[-1, 0] - A[0, 0]) @ (A[0, 0] - A[0].mean(axis=0))
        O.metti(lofto(A, "carbonio", inverti=v < 0, angolo=40))
        from forme import lastra_lato
        for l in (1, -1):
            C = raccorda([(-0.530, 1.215), (-0.540, 1.275), (-0.680, 1.295), (-0.865, 1.300), (-0.870, 1.180), (-0.800, 1.150), (-0.640, 1.160)], 0.018, O.n(5, 2))
            O.metti(lastra_lato(C, [], 0.745 * l, 0.005, "vernice_fascia", smusso=0.0018))
            base = su_sopra([[-0.640, 0.400 * l]])[0]
            C = raccorda([(-0.560, base[2] - 0.004), (-0.720, base[2] - 0.004), (-0.735, base[2] + 0.04), (-0.745, 1.235), (-0.665, 1.243), (-0.640, base[2] + 0.13)], 0.014, O.n(5, 2))
            fo = [raccorda([(-0.625, base[2] + 0.035), (-0.700, base[2] + 0.035), (-0.712, base[2] + 0.13), (-0.668, base[2] + 0.12)], 0.012, 4)] if O.lod == 0 else []
            O.metti(lastra_lato(C, fo, 0.400 * l, 0.008, "alluminio_nero", smusso=0.002))
            O.metti(scatola(base + v3(0, 0, 0.001), (0.180, 0.045, 0.008), 0.003, "alluminio_nero"), lod=1)
            for x in (-0.575, -0.705):
                O.metti(vite(v3(x, 0.414 * l, base[2] + 0.006), (0, 0, 1), 0.0055, rondella=True), lod=0)


def sottoscocca():
    """Fondo piatto, lame, scarico e bracci: semplice ma chiuso."""
    C = np.array([(2.95, 0.70), (2.95, -0.70), (2.17, -0.70), (2.10, -0.80), (0.42, -0.80), (0.36, -0.52), (-0.36, -0.52), (-0.36, 0.52), (0.36, 0.52), (0.42, 0.80), (2.10, 0.80), (2.17, 0.70)][::-1])
    O.metti(lastra(C, [], 0.010, "plastica_nera", 0.002, (0, 0, 0.158), None), lod=2)
    # passaggio ruote: chiusura del muso e della coda da sotto
    O.metti(scatola((3.12, 0, 0.170), (0.40, 1.20, 0.012), 0.004, "plastica_nera"), lod=1)
    for l in (1, -1):
        for x in (0.75, 1.75):
            O.metti(scatola((x, 0.55 * l, 0.148), (0.60, 0.055, 0.020), 0.006, "vernice_telaio"), lod=1)
        # semiassi e bracci dietro
        O.metti(cilindro((0, 0.12 * l, 0.300), (0, 0.660 * l, 0.320), 0.018, "acciaio", 14), lod=1)
        O.metti(tornio([(0.020, -0.05), (0.034, -0.045), (0.028, -0.025), (0.036, -0.012), (0.030, 0.008), (0.038, 0.025), (0.038, 0.05), (0.018, 0.05)], (0, 0.60 * l, 0.318), Y_ * l, "gomma", 20), lod=0)
        O.metti(tubo([(0.30, 0.30 * l, 0.240), (0.14, 0.46 * l, 0.225), (0.02, 0.650 * l, 0.225)], 0.022, "vernice_telaio", 10), lod=1)
        O.metti(tubo([(2.80, 0.32 * l, 0.225), (2.66, 0.50 * l, 0.215), (2.56, 0.650 * l, 0.215)], 0.022, "vernice_telaio", 10), lod=1)
        O.metti(tubo([(2.34, 0.30 * l, 0.225), (2.46, 0.50 * l, 0.215), (2.54, 0.650 * l, 0.215)], 0.020, "vernice_telaio", 10), lod=1)
        for x, z in ((2.55, 0.400), (0.0, 0.400)):
            mot.ammortizzatore((x, 0.56 * l, 0.235), (x - 0.02, 0.50 * l, 0.640), leveraggio=False, serbatoio=False, molla="vernice_fascia")
    O.metti(sdf.fondi(lambda P: sdf.unione(sdf.ellissoide(P, (0, 0, 0.300), (0.135, 0.125, 0.115)), sdf.capsula(P, (0.05, 0, 0.300), (0.24, 0, 0.300), 0.055, 0.040), 0.05), (-0.16, -0.15, 0.17), (0.32, 0.15, 0.43), 0.010, 700, "alluminio_fuso"), lod=1)
    O.metti(cilindro((0.24, 0, 0.300), (1.60, 0, 0.300), 0.033, "vernice_telaio", 16), lod=1)


def accessori():
    # adesivi piccoli ed estintore/stacco batteria sul parafango: come nelle macchine da gara
    for l in (1, -1):
        c = lato(l, 1.3, 0.2)
        O.metti(scritta(SC, c, "MRW RACING", (-0.52, 0.700), 0.022, "scritte", destra=(-l, 0), alza=0.0012), lod=0)
    p = su_sopra([[2.110, 0.560]])[0]
    O.metti(cilindro(p - v3(0, 0, 0.01), p + v3(0, 0, 0.006), 0.012, "vernice_fascia", 14, 0.002), lod=0)


def scarico():
    with O.nodo("silenziatore"):
        for z, y in ((0.262, -0.545),):
            a, b = v3(-0.330, y, z - 0.030), v3(-0.800, y, z)
            silenziatore(a, b, 0.082, 0.066, 2.6, "acciaio_scarico", "acciaio_scarico", uscita=0.020, r_in=0.030, scritta=False, rivetti=False)
            for dy in (-0.052, 0.052):
                q = v3(-0.800, y + dy, z)
                O.metti(tornio(profilo_tondo([(0.036, -0.02), (0.040, 0.0), (0.043, 0.135), (0.0465, 0.150), (0.0430, 0.153), (0.0385, 0.140), (0.0360, 0.02), (0.0360, 0.0)], 0.002, 3), q, (-1, 0, 0.03), "acciaio_scarico", 30, angolo=45), lod=2)
                O.metti(tinta_piena(tornio([(0.0365, 0.030), (0, 0.030)], q, (-1, 0, 0.03), "plastica_nera", 20), 0.1), lod=1)
    with O.nodo("corpo"):
        O.metti(tubo([(-0.330, -0.545, 0.232), (-0.10, -0.330, 0.200), (0.30, -0.160, 0.205), (0.90, -0.120, 0.205), (1.80, -0.120, 0.215)], 0.034, "acciaio_scarico", 16), lod=1)
    PUNTI["scarichi"] = [((-0.955, -0.597, 0.267), (-1, 0, 0.03)), ((-0.955, -0.493, 0.267), (-1, 0, 0.03))]


# ------------------------------------------------------------------ ruote

def ruota_auto(c, largo, l, campana):
    """Cerchio da 18 con canale lucido, dieci razze sdoppiate, viti attorno al bordo; gomma larga."""
    c = v3(c)
    rc = 0.2405
    for p in gomma(c, 0.32, largo, largo - 0.022, 10, rc, "MRW  DRIFT"):
        O.metti(p)
    w = largo / 2 - 0.011
    f = Y_ * l                                          # verso fuori
    # canale: bordo esterno lucido e profondo
    prof = [(rc - 0.0005, w), (rc + 0.0015, w + 0.004), (rc - 0.004, w + 0.007), (rc - 0.014, w + 0.003), (rc - 0.021, w - 0.012), (rc - 0.026, w - 0.045), (rc - 0.028, w - 0.060)]
    O.metti(tornio(prof, c, f, "bordo_cerchio", 64, angolo=45))
    prof = [(rc - 0.028, w - 0.060), (rc - 0.034, 0.0), (rc - 0.030, -w * 0.5), (rc - 0.014, -w * 0.8), (rc - 0.010, -w), (rc + 0.0015, -w - 0.004), (rc - 0.0005, -w)]
    O.metti(tornio(prof, c, f, "cerchio", 48, angolo=45), lod=2)
    yf = w - campana                                   # piano delle razze
    r1 = rc - 0.030

    def razze(P):
        q = (P - c) * [1, l, 1]
        s = av.piega_settore(q, 10)
        s[:, 2] = np.abs(s[:, 2])
        a = sdf.capsula_s(s, (0.050, yf - 0.010, 0.0015), (r1 * 0.62, yf + 0.006, 0.0070), 0.0105, 0.0085, (0, 1, 0), 1.5, 1.0)
        b = sdf.capsula_s(s, (r1 * 0.58, yf + 0.006, 0.0065), (r1, yf + 0.004, 0.0290), 0.0080, 0.0078, (0, 1, 0), 1.7, 1.0)
        g = sdf.unione(a, b, 0.012)
        g = sdf.unione(g, sdf.disco(q, (0, yf - 0.050, 0), (0, yf + 0.004, 0), 0.066, 0.008), 0.014)
        an = np.maximum(np.abs(np.hypot(q[:, 0], q[:, 2]) - (r1 + 0.001)) - 0.0060, np.abs(q[:, 1] - yf) - 0.014)
        g = sdf.unione(g, an, 0.010)
        g = sdf.togli(g, sdf.disco(q, (0, yf - 0.012, 0), (0, yf + 0.05, 0), 0.028, 0.003), 0.003)
        t5 = av.piega_settore(q, 5)
        return sdf.togli(g, sdf.disco(t5, (0.0535, yf - 0.012, 0), (0.0535, yf + 0.05, 0), 0.0115, 0.001), 0.002)
    d = v3(r1 + 0.02, 0.09, r1 + 0.02)
    O.metti(sdf.fondi(razze, c + f * yf - d, c + f * yf + d, 0.0042, 7000, "cerchio", angolo=42))
    n = 30
    for i in range(n if O.lod == 0 else 0):
        a = i / n * TAU
        O.metti(tornio([(0.0036, 0.0), (0.0036, 0.0030), (0.0020, 0.0038), (0, 0.0034)], c + v3(math.cos(a) * (r1 + 0.001), 0, math.sin(a) * (r1 + 0.001)) + f * (yf + 0.0135), f, "acciaio", 6, angolo=20), lod=0)
    for i in range(5):
        a = i / 5 * TAU
        O.metti(dado(c + v3(math.cos(a) * 0.0535, 0, math.sin(a) * 0.0535) + f * (yf - 0.012), f, 0.0095, 0.024, "vernice_fascia", 0.004), lod=0)
    O.metti(tornio(profilo_tondo([(0.0275, -0.012), (0.0275, 0.000), (0.024, 0.004), (0, 0.005)], 0.002, 3), c + f * yf, f, "vernice_fascia", 28), lod=1)
    O.metti(cilindro(c + v3(r1 - 0.004, 0, 0) + f * (yf + 0.02), c + v3(r1 - 0.022, 0, 0) + f * (yf + 0.034), 0.0035, "gomma", 8, 0.0006), lod=0)
    # disco autoventilante: due piste, fori, campana
    yd = yf - 0.105
    base = c + f * yd
    R = 0.166
    fori = [cerchio2(math.cos(a) * r, math.sin(a) * r, 0.0040, 6) for k in range(24) for a, r in ((k / 24 * TAU, 0.118), (k / 24 * TAU + 0.07, 0.134), (k / 24 * TAU + 0.14, 0.150))] if O.lod == 0 else []
    A = np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float)
    O.metti(lastra(cerchio2(0, 0, R, 64), fori + [cerchio2(0, 0, 0.090, 36)], 0.007, "disco", 0.0006, base + f * 0.010, A), lod=1)
    O.metti(lastra(cerchio2(0, 0, R, 48), [cerchio2(0, 0, 0.090, 30)], 0.007, "disco", 0.0006, base - f * 0.010, A), lod=1)
    for i in range(20 if O.lod == 0 else 0):
        a = i / 20 * TAU
        O.metti(scatola(base + v3(math.cos(a), 0, math.sin(a)) * 0.128, (0.068, 0.013, 0.004), 0.0005, "disco", giro((0, 1, 0), -math.degrees(a) + 24), 1), lod=0)
    O.metti(tornio(profilo_tondo([(0.092, 0.006), (0.092, 0.012), (0.078, 0.014), (0.074, 0.050), (0.060, 0.054), (0, 0.054)], 0.003, 3), base, f, "alluminio_nero", 40), lod=1)


def pinza_auto(c, l, campana, largo, gradi, mat="pinza"):
    c = v3(c)
    yf = largo / 2 - 0.011 - campana - 0.105
    a = math.radians(gradi)
    n = v3(math.cos(a), 0, math.sin(a))
    cc = c + n * 0.140 + Y_ * l * yf
    R = np.stack([v3(-n[2], 0, n[0]), Y_, n], 1)

    def f(P):
        q = (P - cc) @ R
        g = sdf.scatola(q, (0, 0, 0.004), (0.190, 0.110, 0.074), 0.016)
        g = sdf.interseca(g, sdf.disco(q, (0, -0.1, -0.140), (0, 0.1, -0.140), 0.186, 0.006), 0.010)
        for x in (-0.054, 0.0, 0.054):
            for s in (1, -1):
                g = sdf.unione(g, sdf.disco(q, (x, 0.034 * s, -0.004), (x, 0.0600 * s, -0.004), 0.0225, 0.004), 0.007)
        g = sdf.togli(g, sdf.scatola(q, (0, 0, -0.010), (0.30, 0.040, 0.080), 0.001), 0.002)
        return sdf.togli(g, sdf.scatola(q, (0, 0, 0.034), (0.100, 0.052, 0.060), 0.008), 0.003)
    O.metti(sdf.fondi(f, cc - 0.115, cc + 0.115, 0.0046, 1700, mat), lod=2)
    for s in (1, -1):
        O.metti(scatola(cc + R @ v3(0, s * 0.018, -0.010), (0.130, 0.012, 0.046), 0.003, "acciaio", R), lod=0)
    # scritta sulla faccia esterna
    p0 = cc + Y_ * l * 0.0585 + n * 0.014
    from pelle import lettere
    P, F = lettere("GASS", 0.016, largo=1.3)
    e1 = np.cross(n, Y_ * l)
    V = p0 + np.outer(P[:, 0], e1) + np.outer(P[:, 1], n) + Y_ * l * 0.0032
    q = Pezzo(V, F, "scritte_bianche", None, None, 60)
    if np.cross(V[F[0][1]] - V[F[0][0]], V[F[0][2]] - V[F[0][0]])[1] * l < 0:
        q.F = F[:, ::-1]
    O.metti(q, lod=0)


def ruote():
    specs = (("as", RUOTA_D + v3(0, M2, 0), 0.225, 0.058, 1, 150), ("ps", RUOTA_P + v3(0, M2, 0), 0.245, 0.076, 1, 25))
    for nome, c, largo, camp, l, g in specs:
        with O.nodo("ruota_" + nome):
            ruota_auto(c, largo, 1, camp)
    for nome, c, largo, camp, g in (("sterzo_as", RUOTA_D + v3(0, M2, 0), 0.225, 0.058, 158), ("sterzo_ad", RUOTA_D - v3(0, M2, 0), 0.225, 0.058, 158), ("mozzo_ps", RUOTA_P + v3(0, M2, 0), 0.245, 0.076, 22), ("mozzo_pd", RUOTA_P - v3(0, M2, 0), 0.245, 0.076, 22)):
        l = 1 if c[1] > 0 else -1
        with O.nodo(nome):
            pinza_auto(c, l, camp, largo, g)
            yi = c[1] - l * 0.115
            O.metti(sdf.fondi(lambda P, c=c, yi=yi, l=l: sdf.unione(sdf.disco(P, (c[0], yi - 0.03 * l, c[2]), (c[0], yi + 0.045 * l, c[2]), 0.048, 0.006), sdf.capsula(P, (c[0], yi, c[2] - 0.095), (c[0] - 0.01, yi, c[2] + 0.10), 0.018, 0.020), 0.02),
                              (c[0] - 0.08, min(yi - 0.06, yi + 0.06), c[2] - 0.13), (c[0] + 0.08, max(yi - 0.06, yi + 0.06), c[2] + 0.14), 0.006, 500, "alluminio_fuso"), lod=1)
            O.metti(tubo([(c[0] + (0.10 if g < 90 else -0.10), yi, c[2] + 0.05), (c[0], yi - 0.07 * l, c[2] + 0.12), (c[0], yi - 0.13 * l, c[2] + 0.20)], 0.0050, "tubo_freno", 8), lod=0)


# ------------------------------------------------------------------ json

def dati_json(rif, t):
    import crea
    L_ = {"sinistra": 1, "destra": -1}
    # mani alle nove e alle tre sul volante, piedi sui pedali
    su_v = unita(np.cross(np.cross(VOL_N, v3(0, 0, 1)), VOL_N))
    mani = {}
    for k, l in L_.items():
        c = VOL_C + Y_ * l * inte.R_VOL * math.cos(0.12) + su_v * inte.R_VOL * math.sin(0.12)
        mani[k] = (nel_gioco(c), dir_gioco(-su_v), dir_gioco(-VOL_N + Y_ * -l * 0.35))
    piedi = {"sinistra": nel_gioco(inte.PEDALI["frizione"] + v3(-0.02, 0, -0.02)), "destra": nel_gioco(inte.PEDALI["gas"] + v3(-0.02, 0, -0.02))}
    ossa, occhi, avvisi = posa.posa(rif, nel_gioco(BACINO), mani, piedi, **POSA)
    if avvisi:
        print("ATTENZIONE posa:", avvisi)
    P = PUNTI
    g = lambda q: t(nel_gioco(v3(q)))
    due_ = lambda q: [g(v3(q) * v3(1, l, 1)) for l in (1, -1)]
    fy = proietta(SC, MUSO, [[0.58, 0.612]])[0]
    fr = proietta(SC, MUSO, [[0.80, 0.618]])[0]
    fp = proietta(SC, CODA, [[0.585, 0.808]])[0]
    st = proietta(SC, CODA, [[0.48, 0.808]])[0]
    return {
        "nome": NOME, "tipo": "auto", "assi": "metri; +X destra, +Y su, -Z avanti; origine a terra a meta' del passo",
        "passo": PASSO, "carreggiata": CARREGGIATA, "raggio_davanti": R_DAV, "raggio_dietro": R_DIE, "larghezza_gomma_davanti": 0.225, "larghezza_gomma_dietro": 0.245,
        "perni_ruote": {k: g(NODI["ruota_" + k][1]) for k in ("as", "ad", "ps", "pd")},
        "sterzo": {"nodi": ["sterzo_as", "sterzo_ad"], "asse": [0, 1, 0], "massimo_gradi": 42.0, "nota": "girare attorno a Y; positivo = a sinistra. Le pinze stanno su questi nodi, le ruote sono figlie"},
        "volante": {"centro": g(VOL_C), "asse_verso_pilota": t(dir_gioco(VOL_N)), "raggio": inte.R_VOL, "giro_massimo_gradi": 540, "nota": "il nodo gira attorno al suo Y; positivo = a sinistra"},
        "mani": {k: {"centro": t(mani[k][0]), "asse_verso_fuori": t(mani[k][1]), "polso": ossa["mano_" + k[0]]["inizio"], "si_muove_con": "volante"} for k in L_},
        "piedi": {k: {"pedana": t(piedi[k]), "caviglia": ossa["piede_" + k[0]]["inizio"]} for k in L_},
        "pedali": {k: g(v) for k, v in inte.PEDALI.items()}, "leva_cambio": g(inte.CAMBIO), "freno_a_mano": g(inte.FRENO_MANO),
        "sella": g(SELLA), "bacino": g(BACINO), "occhi": occhi,
        "fari": {"centri": due_(fy - v3(0.03, 0, 0)), "direzione": t(dir_gioco(unita(v3(1.0, 0, -0.03))))},
        "luci_stop": due_(st), "luci_retromarcia": due_(proietta(SC, CODA, [[0.486, 0.808]])[0]), "frecce": {"davanti": due_(fr), "dietro": due_(fp)}, "targa": g(P["targa"]),
        "scarichi": [{"uscita": g(a), "direzione": t(dir_gioco(unita(v3(b))))} for a, b in P["scarichi"]],
        "ingombro": {"lunghezza": 4.44, "larghezza": 1.81, "larghezza_con_specchi": 2.24, "altezza_tetto": 1.33, "altezza_alettone": 1.30, "luce_da_terra": 0.14},
        "nodi": {n: {"padre": q, "perno": g(c) if c is not None else [0, 0, 0]} for n, (q, c, _) in crea.NODI.items()},
        "trasparenti": ["vetro", "vetro_faro"],
        "pilota": {"modello": "../moto/pilota.glb", "nota": "posa di riposo seduta al posto di guida: stesse ossa e lunghezze di sm450.json", "ossa": ossa},
        "distanze_lod": [15.0, 55.0],
    }


POSA = dict(busto=-46, schiena=-6, testa=-2, polso=0, piede=-42, gomiti=(0.9, -0.9, 0.2), ginocchia=(0.12, 1.0, -0.35))
