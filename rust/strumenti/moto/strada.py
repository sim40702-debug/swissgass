# MRW Strada 700: stradale classica, verde scuro, sella marrone, faro tondo, due ammortizzatori.
import math

import numpy as np

import avantreno as av
import meccanica as me
import motore as mot
from corpi import *
from ciclistica import catena, comandi, etichetta
from forme import O, TAU, giro, guscio, lastra_lato

NOME = "MRW Strada 700"
GOMME = (0.120, 0.160)
GRAFICA = dict(targa="0700", motore=("MRW", "700 L2"), silenziatore=("GASS", "CLASSICO"), accento=(217, 190, 140))
VERDE, CREMA = (0.022, 0.066, 0.034), (0.60, 0.50, 0.33)
MATERIALI = {
    "vernice_carena": dict(colore=VERDE, metallo=0.25, ruvido=0.26, vernice=1.0, vernice_ruvida=0.03),
    "vernice_fascia": dict(colore=CREMA, ruvido=0.30, vernice=0.9, vernice_ruvida=0.04),
    "scritte": dict(colore=CREMA, ruvido=0.30, vernice=0.6),
    "sella": dict(colore=(0.100, 0.046, 0.022), ruvido=0.62, normale="grana_plastica", forza_normale=0.7),
    "manopole": dict(colore=(0.085, 0.040, 0.020), ruvido=0.78),
    "alluminio_rosso": dict(colore=(0.40, 0.40, 0.41), metallo=0.95, ruvido=0.34),
    "filo": dict(colore=(0.42, 0.30, 0.18), ruvido=0.7),
    "cerchio": dict(colore=(0.030, 0.030, 0.032), metallo=0.6, ruvido=0.32, vernice=0.4),
}
GARAGE = {
    "nota": "nella 0.18.0 il garage fa scegliere solo il veicolo; colori come in moto_modelli.js, voce per voce",
    "colori": {"telaio": ["vernice_telaio"], "carena": ["vernice_carena"], "grafica": ["vernice_fascia", "scritte"], "sella": ["sella", "manopole"], "cerchi": ["cerchio"]},
    "pezzi_staccabili": {"silenziatore": "scarico finale", "specchi": "specchietti", "portatarga": "portatarga con targa e frecce dietro", "cupolino": "parabrezza piccolo", "ruota_davanti": "ruota", "ruota_dietro": "ruota"},
}
NODI_IN_PIU = {"silenziatore": ("telaio", None, False), "portatarga": ("telaio", None, False), "specchi": ("sterzo", PERNO_STERZO, True), "cupolino": ("sterzo", PERNO_STERZO, True)}
POSA = dict(busto=-4, schiena=-8, testa=0, polso=0, piede=-2, gomiti=(1.0, -0.15, 0.35))
USCITA = {}
FARO = v3(1.262, 0, 0.868)
PUNTI = dict(faro=(1.275, 0, 0.868), stop=(-0.345, 0, 0.640), targa=(-0.405, 0, 0.500), frecce_d=(1.190, 0.200, 0.835), frecce_p=(-0.340, 0.120, 0.605),
             scarichi=lambda: [USCITA["s"]], sterzo=38.0, corsa=(0.13, 0.12))


def costruisci():
    with O.nodo("ruota_davanti"):
        av.ruota_lega(DAVANTI, R_DAV, 0.120, 0.089, 17, True, 7, "doppia", filetto="vernice_fascia", scritta="GASS  CLASSIC")
    with O.nodo("ruota_dietro"):
        av.ruota_lega(DIETRO, R_DIE, 0.160, 0.125, 17, False, 7, "doppia", filetto="vernice_fascia", scritta="GASS  CLASSIC")
    with O.nodo("catena"):
        catena()
    with O.nodo("forcellone"):
        me.forcellone("alluminio_nero", h0=0.026, h1=0.021, gobba=0.0, w=0.0140, y_fuori=0.126, y_perno=0.098, ponte_x=(0.37, 0.43))
        av.freno_dietro(yd=-0.082, r=0.110, a=150)
        cavo([(-0.070, -0.108, 0.385), (0.10, -0.140, 0.385), (0.30, -0.138, 0.410), (0.46, -0.122, 0.440)], 0.0033, "tubo_freno")
        for l in (1, -1):          # attacco basso degli ammortizzatori
            O.metti(cilindro((0.075, 0.120 * l, 0.352), (0.075, 0.172 * l, 0.352), 0.0105, "alluminio_nero", 14), lod=1)
    with O.nodo("forcella_bassa"):
        av.forcella_tradizionale("alluminio", s_alto=0.385)
        c = DAVANTI
        fn, ct = parafango(c, R_DAV, 0.150, 58, 152, "vernice_carena", fianco=0.042, punta=0.055, coda=0.035, r=0.040)
        for l in (1, -1):
            O.metti(tubo([forc(0.100, 0.044, (Y_STELI - 0.010) * l), c + v3(0.02, 0.084 * l, 0.225), c + v3(0.010, 0.076 * l, R_DAV - 0.012)], 0.0050, "alluminio", 10), lod=1)
            O.metti(tubo([forc(0.100, 0.044, (Y_STELI - 0.010) * l), c + v3(-0.130, 0.088 * l, 0.175), c + v3(-0.210, 0.077 * l, R_DAV - 0.080)], 0.0050, "alluminio", 10), lod=1)
    with O.nodo("sterzo"):
        sterzo()
    with O.nodo("specchi"):
        for l in (1, -1):
            m = MANOPOLA * v3(1, l, 1) - unita(D_MANOPOLA * v3(1, l, 1)) * 0.120
            av.specchio_stradale(l, m + v3(0.02, 0, 0.018), m + v3(0.045, 0.045 * l, 0.175), "cromo", tondo=True, braccio=0.0042)
    with O.nodo("cupolino"):
        cupolino()
    with O.nodo("telaio"):
        telaio()
        carrozzeria()
    with O.nodo("silenziatore"):
        s = me.silenziatore((0.430, -0.158, 0.232), (-0.080, -0.190, 0.318), 0.045, 0.045, 2.0, "cromo", "cromo", testa="cromo", rivetti=False, uscita=0.024)
        USCITA["s"] = (s[0], s[1])
        O.metti(tubo([(0.180, -0.176, 0.320), (0.215, -0.160, 0.370), (0.250, -0.150, 0.415)], 1.0, "alluminio_nero", sezione=raccorda([(-0.0025, -0.014), (0.0025, -0.014), (0.0025, 0.014), (-0.0025, 0.014)], 0.001, 2), su=(0, 1, 0)), lod=1)
        for t in (0.25, 0.78):
            a, b = v3(0.430, -0.158, 0.232), v3(-0.080, -0.190, 0.318)
            O.metti(tornio([(0.0450, -0.006), (0.0466, -0.005), (0.0466, 0.005), (0.0450, 0.006)], a + (b - a) * t, b - a, "acciaio", 36), lod=0)
    with O.nodo("portatarga"):
        me.portatarga((-0.300, 0, 0.585), (-0.405, 0, 0.500), 16, frecce_z=0.108, frecce_y=0.120)


def sterzo():
    for l in (1, -1):
        b = forc(0, 0, Y_STELI * l)
        O.metti(tornio(profilo_tondo([(0.0, 0.25), (0.0205, 0.25), (0.0205, S_TESTA[1] + 0.016), (0.0190, S_TESTA[1] + 0.022), (0.0, S_TESTA[1] + 0.022)], 0.001, 2), b, ASSE, "cromo", 28, angolo=40))
        av.soffietto(Y_STELI * l, 0.392, S_TESTA[0] - 0.022, 0.0365, 0.0300, 10)
        # portafaro
        O.metti(tornio(profilo_tondo([(0.0210, 0.600), (0.0285, 0.602), (0.0285, 0.695), (0.0210, 0.697)], 0.002, 3), b, ASSE, "alluminio_nero", 26), lod=1)
        q = FARO + v3(-0.028, 0.100 * l, 0)
        O.metti(tubo([forc(0.645, 0.022, Y_STELI * l), (forc(0.645, 0.030, Y_STELI * l) + q) / 2, q], 1.0, "alluminio_nero", sezione=raccorda([(-0.0035, -0.017), (0.0035, -0.017), (0.0035, 0.017), (-0.0035, 0.017)], 0.002, 3), su=(0, 1, 0)), lod=1)
        O.metti(vite(q + v3(0, 0.003 * l, 0), Y * l, 0.0065, "cromo", rondella=True), lod=0)
        p = v3(1.186, 0.112 * l, 0.832)
        O.metti(tubo([p, p + v3(0, 0.060 * l, 0)], 0.0050, "alluminio_nero", 8), lod=1)
        O.metti(tornio(profilo_tondo([(0.0, -0.030), (0.012, -0.028), (0.021, -0.012), (0.0225, 0.0), (0.021, 0.003)], 0.002, 3), v3(1.190, 0.196 * l, 0.835), (1, 0, 0), "cromo", 24), lod=1)
        a = np.linspace(0, math.pi / 2, O.n(6, 3))
        O.metti(tornio([(0.0208 * math.cos(t), 0.002 + 0.008 * math.sin(t)) for t in a], v3(1.190, 0.196 * l, 0.835), (1, 0, 0), "freccia", 22, angolo=70), lod=1)
    av.piastre("alluminio")
    faro_tondo(FARO, (1, 0, -0.04), 0.086, "vernice_carena", "cromo", 0.110)
    av.manubrio("cromo", alzata=0.050, r=0.0125, y_piega=0.235)
    comandi(paramani=False, specchi=False, gomma_manopola="manopole")
    c = asse_sterzo(S_TESTA[1]) + AVANTI * 0.085 + ASSE * 0.066
    av.orologio(c, (-0.60, 0, 0.80), 0.046)
    O.metti(tubo([c - unita(v3(-0.60, 0, 0.80)) * 0.04, forc(S_TESTA[1] - 0.005, 0.030, 0)], 0.011, "alluminio_nero", 10), lod=1)
    g = MANOPOLA
    for l, r, m in ((-1, 0.0034, "tubo_freno"), (1, 0.0031, "plastica_nera"), (-1, 0.0030, "plastica_nera")):
        k = 0.012 if m == "plastica_nera" and l < 0 else 0
        cavo([(g[0] + 0.050, 0.225 * l, g[2] - 0.004 - k), (g[0] + 0.150, 0.150 * l, g[2] - 0.015 - k), forc(S_TESTA[1] + 0.01, 0.070, 0.062 * l + k), forc(S_TESTA[0] + 0.05, 0.055, 0.040 * l + k), forc(S_TESTA[0] - 0.05, -0.030, 0.044 * l + k)], r, m)


def cupolino():
    # lastra trasparente curva con cornice e quattro viti
    c = FARO
    righe = []
    for t in np.linspace(0, 1, 5):
        z = c[2] + 0.070 + 0.150 * t
        w = 0.112 + 0.020 * math.sin(t * math.pi * 0.8) - 0.028 * t
        x0 = c[0] + 0.045 - 0.085 * t - 0.030 * t * t
        righe.append([(x0 - 0.055 * (y / 0.12) ** 2, y, z + 0.016 * (1 - (y / w) ** 2) * t) for y in np.linspace(-w, w, 7)])
    G = superficie(np.array(righe), O.n(14, 5), O.n(20, 7))
    n = np.cross(G[0, 1] - G[0, 0], G[1, 0] - G[0, 0])
    O.metti(guscio(G if n[0] > 0 else G[::-1], 0.003, "plexiglass"), lod=1)
    q = G if n[0] > 0 else G[::-1]
    giro_ = np.vstack([G[0], G[:, -1], G[-1][::-1], G[:, 0][::-1]])
    O.metti(tubo(spline(giro_[np.r_[True, np.linalg.norm(np.diff(giro_, axis=0), axis=1) > 1e-6]], O.n(70, 20)), 0.0030, "plastica_nera", 6, morbido=False), lod=1)
    del q
    for l in (1, -1):
        O.metti(tubo([G[1, 0 if l < 0 else -1] * v3(1, 0.86, 1), c + v3(-0.028, 0.092 * l, 0.028)], 0.0045, "alluminio_nero", 8), lod=1)
        O.metti(vite(G[1, 0 if l < 0 else -1] * v3(1, 0.86, 1) + v3(0.006, 0, 0), (1, 0.3 * l, 0.2), 0.0050, rondella=True), lod=0)


def telaio():
    M = "vernice_telaio"
    m = me.Motore(2, 0.094, 0.124, 9, base=(0.860, 0, 0.475), mat_coperchi="alluminio_spazzolato", mat_valvole="alluminio_spazzolato", alette=True, tappo="motore_nero", mat_cil="motore_nero")
    m.costruisci()
    me.cannotto(M, [(asse_sterzo(0.680), (1.035, 0.048, 0.868), 0.0185, 0.0170), (asse_sterzo(0.610), (1.096, 0.045, 0.735), 0.0180, 0.0160)])
    T = me.tubi_specchiati
    T([(1.035, 0.048, 0.868), (0.900, 0.078, 0.825), (0.740, 0.098, 0.780), (0.600, 0.104, 0.752), (0.400, 0.108, 0.755), (0.150, 0.104, 0.765), (-0.090, 0.092, 0.775)], 0.0160, M)
    T([(1.096, 0.045, 0.735), (1.078, 0.082, 0.620), (1.052, 0.110, 0.460), (1.018, 0.122, 0.300), (0.950, 0.126, 0.205), (0.820, 0.128, 0.172), (0.660, 0.128, 0.182), (0.565, 0.126, 0.265), (0.540, 0.124, 0.360)], 0.0155, M)
    T([(0.545, 0.124, 0.480), (0.570, 0.120, 0.600), (0.610, 0.106, 0.740)], 0.0155, M)
    T([(0.520, 0.126, 0.360), (0.380, 0.128, 0.520), (0.180, 0.110, 0.755)], 0.0125, M)
    for p, d, r in (((0.605, 0.106, 0.732), (0.2, 0, -1), 0.0165), ((0.188, 0.111, 0.745), (0.5, 0, -0.6), 0.0130), ((1.096, 0.047, 0.728), (0, 0.3, -1), 0.0165)):
        for l in (1, -1):
            me.nodo_saldato(v3(p) * v3(1, l, 1), v3(d) * v3(1, l, 1), r, M)
    me.piastra_perno(M, y=0.117, sp=0.016, su=0.085, giu=0.10, avanti=0.060)
    for x, z in ((0.300, 0.757), (0.05, 0.770)):
        O.metti(cilindro((x, -0.105, z), (x, 0.105, z), 0.0110, M, 12), lod=1)
    for l in (1, -1):
        for x, z in ((1.020, 0.330), (0.970, 0.250), (0.640, 0.205)):       # attacchi motore
            O.metti(cilindro((x, 0.100 * l, z), (x, 0.140 * l, z), 0.0125, "alluminio_nero", 14, 0.002), lod=1)
            O.metti(vite(v3(x, 0.140 * l, z), Y * l, 0.0070, rondella=True), lod=0)
        mot.ammortizzatore((0.075, 0.152 * l, 0.352), (0.155, 0.142 * l, 0.690), leveraggio=False, serbatoio=False, molla="motore_nero")
        O.metti(cilindro((0.155, 0.100 * l, 0.690), (0.155, 0.178 * l, 0.690), 0.0090, "acciaio", 12), lod=1)
        O.metti(tubo([(0.155, 0.112 * l, 0.690), (0.165, 0.108 * l, 0.760)], 0.0120, M, 10), lod=1)
    giu, su = me.radiatore((1.118, 0, 0.625), 0.205, 0.225, -14, 0.020, vaschette="alluminio_nero")
    m.manicotti(giu, su)
    me.collettori(m, giu=1.012, z_sotto=0.225, x_racc=0.790, y_racc=-0.080, z_racc=0.160, r=0.0195, mat="cromo", tinta=False)
    O.metti(tubo([(0.800, -0.080, 0.160), (0.700, -0.105, 0.165), (0.560, -0.140, 0.195), (0.425, -0.158, 0.231)], [0.030, 0.031, 0.026, 0.0235], "cromo", 20), lod=2)
    # fianchi della scatola filtro e batteria sotto la sella
    O.metti(scatola((0.420, 0, 0.660), (0.260, 0.170, 0.170), 0.025, "plastica_nera", None, 3), lod=1)
    O.metti(scatola((0.655, 0, 0.690), (0.210, 0.180, 0.150), 0.030, "plastica_nera", giro((0, 1, 0), -12), 3), lod=1)
    me.pedane("alluminio", (0.060, 0.070), 0.140, gomma=True, passeggero=(0.300, 0.175, 0.430))
    me.cavalletto((0.590, 0.118, 0.215), (0.300, 0.160, 0.195))
    # clacson e regolatore
    O.metti(tornio(profilo_tondo([(0, -0.012), (0.030, -0.010), (0.036, 0.0), (0.034, 0.008), (0.012, 0.010), (0, 0.012)], 0.002, 3), v3(1.098, 0.090, 0.815), (1, 0.3, 0), "plastica_nera", 28), lod=1)
    cavo([(0.840, 0.120, 0.515), (0.790, 0.122, 0.580), (0.720, 0.100, 0.680), (0.660, 0.090, 0.740)], 0.0042)


def carrozzeria():
    # serbatoio a goccia: un guscio saldato, senza fughe
    C = tondo([(0.585, 0.812, 0.02), (0.610, 0.842, 0.04), (0.740, 0.922, 0.14), (0.880, 0.978, 0.12), (1.000, 0.972, 0.08), (1.068, 0.918, 0.05), (1.070, 0.846, 0.04), (1.010, 0.806, 0.05), (0.780, 0.792, 0.06), (0.600, 0.790, 0.02)], 0.03)
    sag = Sagoma(C)
    W = tabella([0.58, 0.68, 0.78, 0.90, 1.00, 1.08], [0.78, 0.85, 0.92, 0.98], [[0.080, 0.085, 0.080, 0.070], [0.108, 0.110, 0.104, 0.090], [0.136, 0.142, 0.134, 0.110], [0.146, 0.158, 0.150, 0.120], [0.130, 0.146, 0.140, 0.110], [0.095, 0.110, 0.105, 0.080]])

    def fn(P):
        x, z = P[:, 0], P[:, 2]
        inc = np.exp(-((x - 0.735) / 0.085) ** 2 - ((z - 0.865) / 0.055) ** 2)          # incavo per le ginocchia
        return cuscino(P, sag, lambda a, b: W(a, b) - 0.014 * inc, 0.062)
    O.metti(sdf.fondi(fn, (0.56, -0.18, 0.76), (1.10, 0.18, 1.00), 0.0075, 9000, "vernice_carena", organico=True, simmetrico=True))
    T = lato(1, 0.4)
    # tampone in gomma, fascia crema con filetto e nome
    pad = tondo([(0.660, 0.848, 0.02), (0.700, 0.892, 0.03), (0.812, 0.896, 0.03), (0.832, 0.845, 0.02), (0.790, 0.822, 0.03), (0.680, 0.822, 0.02)], 0.02)
    p = pannello(lambda P: fn(P) - 0.0035, T, pad, "gomma", 0.0035, 0.003, passo=0.013, retro=False)
    O.metti(p, 1), O.metti(specchio(p), 1)
    for k in range(5):
        z = 0.838 + k * 0.011
        filo_su(lambda P: fn(P) - 0.0038, T, [(0.690, z), (0.750, z + 0.001), (0.805, z)], "gomma", 0.0016)
    adesivi_lati(fn, fascia_tra([(0.690, 0.915), (0.800, 0.940), (0.940, 0.948), (1.060, 0.905)], [(0.690, 0.911), (0.800, 0.935), (0.940, 0.942), (1.060, 0.897)]), y0=0.4, alza=0.0012, passo=0.010)
    adesivi_lati(fn, fascia_tra([(0.660, 0.905), (0.800, 0.931), (0.940, 0.937), (1.062, 0.890)], [(0.660, 0.899), (0.800, 0.915), (0.940, 0.919), (1.062, 0.872)]), y0=0.4, alza=0.0012, passo=0.010)
    scritte_lati(fn, "MRW", (0.945, 0.874), 0.038, y0=0.4, largo=1.2, alza=0.0014)
    p0 = proietta(fn, sopra(), [[0.905, 0]])
    n = normale(fn, p0)[0]
    c = p0[0]
    O.metti(tornio(profilo_tondo([(0.041, -0.006), (0.041, 0.004), (0.036, 0.007), (0.034, 0.014), (0.030, 0.018), (0.0, 0.021)], 0.002, 3), c, n, "cromo", 40), lod=1)
    # sella lunga a coste
    seat = sella([(0.605, 0.845, 0.02), (0.560, 0.838, 0.05), (0.420, 0.816, 0.10), (0.270, 0.822, 0.06), (0.200, 0.846, 0.04), (0.050, 0.862, 0.10), (-0.120, 0.862, 0.05), (-0.180, 0.842, 0.02), (-0.170, 0.800, 0.02), (0.100, 0.782, 0.04), (0.580, 0.776, 0.02)],
                 tabella([-0.18, 0.0, 0.2, 0.42, 0.60], [0.77, 0.81, 0.86], [[0.095, 0.095, 0.080], [0.122, 0.124, 0.108], [0.130, 0.134, 0.118], [0.132, 0.138, 0.124], [0.088, 0.090, 0.080]]), 0.028,
                 cuciture=tuple(np.arange(-0.10, 0.50, 0.030)))
    filo_su(seat[0], lato(1, 0.4), [(-0.150, 0.812), (0.050, 0.812), (0.250, 0.796), (0.420, 0.790), (0.580, 0.800)], "cromo", 0.0024, lod=1)
    # fianchetti ovali
    w = tabella([0.24, 0.40, 0.58], [0.52, 0.62, 0.74], [[0.118, 0.128, 0.122], [0.130, 0.146, 0.138], [0.126, 0.138, 0.128]])
    f2 = lambda P: np.abs(P[:, 1]) - w(P[:, 0], P[:, 2])
    C = tondo([(0.285, 0.735, 0.03), (0.560, 0.728, 0.03), (0.545, 0.630, 0.05), (0.500, 0.560, 0.03), (0.435, 0.560, 0.05), (0.340, 0.650, 0.05)], 0.03)
    fiancata(f2, C, y0=0.4, passo=0.018, bordo=0.006)
    scritte_lati(f2, "700", (0.440, 0.665), 0.040, y0=0.4)
    adesivi_lati(f2, fascia_tra([(0.330, 0.703), (0.440, 0.705), (0.545, 0.700)], [(0.334, 0.698), (0.440, 0.700), (0.544, 0.695)]), y0=0.4, lod=1)
    viti_su(f2, [(0.312, 0.716), (0.535, 0.712), (0.470, 0.578)], y0=0.4, mat="cromo")
    # parafango dietro fisso con fanale tondo
    fnp, ctp = parafango(v3(0.010, 0, 0.372), 0.355, 0.185, 72, 166, "vernice_carena", fianco=0.060, punta=0.02, coda=0.02, r=0.045)
    c = v3(-0.318, 0, 0.640)
    d = unita(v3(-1, 0, 0.12))
    O.metti(tornio(profilo_tondo([(0.0, -0.030), (0.022, -0.028), (0.032, -0.012), (0.034, 0.008), (0.031, 0.013)], 0.002, 3), c, d, "cromo", 32), lod=1)
    a = np.linspace(0, math.pi / 2, O.n(7, 3))
    O.metti(tornio([(0.0305 * math.cos(t), 0.010 + 0.013 * math.sin(t)) for t in a], c, d, "luce_stop", 28, angolo=70), lod=2)
    # maniglia del passeggero
    P = [(0.050, 0.128, 0.800), (-0.120, 0.130, 0.812), (-0.225, 0.095, 0.822), (-0.250, 0.0, 0.826)]
    P = P + [(x, -y, z) for x, y, z in P[-2::-1]]
    O.metti(tubo(P, 0.0088, "cromo", 12), lod=1)
