# MRW Sport 1000 RR: quattro cilindri, carena intera, semimanubri, telaio a doppia trave d'alluminio.
import math

import numpy as np

import avantreno as av
import meccanica as me
import motore as mot
from corpi import *
from ciclistica import catena, comandi, etichetta
from forme import O, TAU, giro, guscio, lastra_lato

NOME = "MRW Sport 1000 RR"
GOMME = (0.120, 0.190)
GRAFICA = dict(targa="0100", motore=("MRW", "1000 RR"), silenziatore=("GASS", "TITANIO"), accento=(60, 130, 235))
BLU = (0.012, 0.070, 0.34)
MATERIALI = {
    "vernice_carena": dict(colore=BLU, metallo=0.30, ruvido=0.26, vernice=1.0, vernice_ruvida=0.03),
    "vernice_fascia": dict(colore=(0.84, 0.84, 0.83), ruvido=0.30, vernice=0.9, vernice_ruvida=0.04),
    "vernice_telaio": dict(colore=(0.50, 0.505, 0.52), metallo=0.95, ruvido=0.33),
    "cerchio": dict(colore=(0.020, 0.020, 0.022), metallo=0.6, ruvido=0.28, vernice=0.6),
    "filo": dict(colore=(0.05, 0.15, 0.55), ruvido=0.7),
    "alluminio_rosso": dict(colore=(0.02, 0.10, 0.42), metallo=0.9, ruvido=0.28),
}
GARAGE = {
    "nota": "nella 0.18.0 il garage fa scegliere solo il veicolo; colori come in moto_modelli.js, voce per voce",
    "colori": {"telaio": ["vernice_telaio"], "carena": ["vernice_carena"], "grafica": ["vernice_fascia", "scritte"], "sella": ["sella"], "cerchi": ["cerchio"], "forcella": ["oro_anodizzato"]},
    "pezzi_staccabili": {"silenziatore": "scarico finale", "specchi": "specchietti", "portatarga": "portatarga con targa e frecce dietro", "cupolino": "parabrezza", "ruota_davanti": "ruota", "ruota_dietro": "ruota"},
}
NODI_IN_PIU = {n: ("telaio", None, False) for n in ("silenziatore", "portatarga", "specchi", "cupolino")}
POSA = dict(busto=14, schiena=20, testa=6, polso=10, piede=14, gomiti=(0.75, -0.55, 0.45), ginocchia=(0.55, 0.3, -1.0))
USCITA = {}
PUNTI = dict(faro=(1.420, 0, 0.800), stop=(-0.245, 0, 1.000), targa=(-0.330, 0, 0.690), frecce_d=(1.235, 0.335, 0.975), frecce_p=(-0.335, 0.062, 0.790),
             scarichi=lambda: [USCITA["s"]], sterzo=25.0, corsa=(0.12, 0.12))

# --- forma della carena -----------------------------------------------------------------
_SAG = Sagoma(tondo([(0.560, 0.200, 0.03), (0.640, 0.115, 0.05), (0.930, 0.098, 0.08), (1.040, 0.160, 0.08), (1.120, 0.330, 0.10), (1.175, 0.520, 0.10), (1.300, 0.690, 0.05), (1.440, 0.752, 0.030), (1.432, 0.800, 0.05),
                      (1.330, 0.905, 0.10), (1.215, 1.000, 0.05), (1.130, 0.985, 0.03), (1.060, 0.900, 0.03), (0.940, 0.850, 0.05), (0.800, 0.760, 0.06), (0.620, 0.600, 0.05), (0.560, 0.400, 0.05)], 0.05), 0.004)
_W = tabella([0.55, 0.66, 0.78, 0.90, 1.02, 1.14, 1.26, 1.36, 1.45], [0.10, 0.20, 0.32, 0.46, 0.60, 0.72, 0.84, 0.98],
             [[0.055, 0.115, 0.165, 0.185, 0.190, 0.185, 0.17, 0.15], [0.070, 0.135, 0.190, 0.212, 0.212, 0.204, 0.190, 0.17], [0.078, 0.148, 0.206, 0.232, 0.232, 0.222, 0.206, 0.18],
              [0.080, 0.150, 0.208, 0.240, 0.246, 0.238, 0.218, 0.18], [0.070, 0.135, 0.190, 0.232, 0.250, 0.250, 0.228, 0.175], [0.055, 0.100, 0.150, 0.200, 0.236, 0.246, 0.222, 0.155],
              [0.045, 0.070, 0.105, 0.150, 0.196, 0.214, 0.192, 0.130], [0.030, 0.050, 0.070, 0.105, 0.146, 0.164, 0.142, 0.09], [0.02, 0.03, 0.04, 0.05, 0.080, 0.092, 0.070, 0.04]])


def _riga1(x):
    return 0.560 + (x - 0.60) * 0.30            # piega lunga che sale verso il muso


def _riga2(x):
    return 0.330 + (x - 0.60) * 0.16


def carena(P):
    x, z = P[:, 0], P[:, 2]
    w = _W(x, z)
    d1, d2 = z - _riga1(x), z - _riga2(x)
    w = w - 0.013 * (1 - liscio((d1 + 0.005) / 0.014)) * liscio((d2 + 0.13) / 0.12) * liscio((1.30 - x) / 0.15)      # sotto la prima piega si incava
    w = w + 0.007 * (1 - liscio((d2 + 0.005) / 0.014)) * liscio((x - 0.58) / 0.08) * liscio((1.12 - x) / 0.1)
    return angolo_tondo(_SAG(x, z), np.abs(P[:, 1]) - w, 0.030)


def costruisci():
    with O.nodo("ruota_davanti"):
        av.ruota_lega(DAVANTI, R_DAV, 0.120, 0.092, 17, True, 5, "doppia", filetto="vernice_carena", r_disco=0.165)
    with O.nodo("ruota_dietro"):
        av.ruota_lega(DIETRO, R_DIE, 0.190, 0.152, 17, False, 5, "doppia", filetto="vernice_carena")
    with O.nodo("catena"):
        catena()
    with O.nodo("forcellone"):
        me.forcellone("alluminio", h0=0.050, h1=0.026, gobba=0.044, w=0.0160, y_fuori=0.140, y_perno=0.092)
        av.freno_dietro(yd=-0.082, r=0.110)
        me.parafango_dietro("carbonio", da=62, a=138, w=0.102)
        cavo([(-0.075, -0.112, 0.385), (0.10, -0.158, 0.400), (0.30, -0.158, 0.450), (0.46, -0.126, 0.480)], 0.0033, "tubo_freno")
    with O.nodo("forcella_bassa"):
        av.forcella_usd(2, "oro_anodizzato", s_alto=0.28)
        parafango(DAVANTI, R_DAV, 0.152, 55, 140, "vernice_carena", fianco=0.052, punta=0.055, coda=0.028)
        for l in (1, -1):
            O.metti(tubo([forc(0.150, 0.020, (Y_STELI - 0.012) * l), forc(0.215, 0.030, 0.092 * l), forc(0.262, 0.030, 0.082 * l)], 1.0, "carbonio", sezione=raccorda([(-0.004, -0.026), (0.004, -0.026), (0.004, 0.026), (-0.004, 0.026)], 0.003, 3), su=(0, 1, 0)), lod=1)
            O.metti(vite(forc(0.262, 0.030, 0.087 * l), Y * l, 0.0050, rondella=True), lod=0)
    with O.nodo("sterzo"):
        av.foderi_usd("oro_anodizzato", s0=0.246, sporge=0.030)
        av.piastre("alluminio")
        av.semimanubri("alluminio_nero")
        comandi(paramani=False, specchi=False)
        g = MANOPOLA
        for l, r, m in ((-1, 0.0034, "tubo_freno"), (1, 0.0031, "plastica_nera")):
            cavo([(g[0] + 0.090, 0.185 * l, g[2] + 0.010), (g[0] + 0.150, 0.130 * l, g[2] - 0.02), forc(S_TESTA[0] + 0.03, 0.045, 0.060 * l), forc(S_TESTA[0] - 0.05, -0.030, 0.050 * l)], r, m)
        # ammortizzatore di sterzo
        a, b = asse_sterzo(S_TESTA[1] + 0.030) + v3(-0.04, -0.075, 0), asse_sterzo(S_TESTA[1] + 0.030) + v3(-0.04, 0.075, 0)
        O.metti(cilindro(a, b, 0.0115, "oro_anodizzato", 18), lod=1)
        O.metti(cilindro(b, b + Y * 0.035, 0.0045, "cromo", 10), lod=0)
    with O.nodo("telaio"):
        telaio()
        plastiche()
        serbatoio()
        coda()
    with O.nodo("cupolino"):
        cupolino()
    with O.nodo("specchi"):
        for l in (1, -1):
            b = v3(1.225, 0.128 * l, 0.955)
            c = v3(1.205, 0.330 * l, 1.005)
            av.specchio_stradale(l, b, c, "vernice_carena", misura=1.05, braccio=0.0095)
            O.metti(lastra(raccorda([(-0.030, -0.006), (0.030, -0.006), (0.026, 0.006), (-0.030, 0.006)], 0.004, 3), [], 0.003, "freccia", 0.001, c + v3(0.0315, 0.004 * l, -0.012), np.stack([Y, v3(0, 0, 1), v3(1, 0, 0)], 1)), lod=1)
    with O.nodo("silenziatore"):
        s = me.silenziatore((0.355, -0.172, 0.305), (0.045, -0.226, 0.485), 0.047, 0.062, 3.0, "acciaio_scarico", "carbonio", uscita=0.026)
        USCITA["s"] = (s[0], s[1])
        O.metti(tubo([(0.190, -0.190, 0.460), (0.250, -0.160, 0.520), (0.330, -0.140, 0.560)], 1.0, "carbonio", sezione=raccorda([(-0.0025, -0.014), (0.0025, -0.014), (0.0025, 0.014), (-0.0025, 0.014)], 0.001, 2), su=(0, 1, 0)), lod=1)
    with O.nodo("portatarga"):
        me.portatarga((-0.110, 0, 0.928), (-0.330, 0, 0.690), 26)


def telaio():
    M = "vernice_telaio"
    m = me.Motore(4, 0.078, 0.150, 26, base=(0.835, 0, 0.470), mat_valvole="motore_nero", tappo="alluminio_rosso", mat_testa="alluminio_fuso")
    m.costruisci()
    # doppia trave fusa: larga, con nervature e tasche
    h = asse_sterzo((S_TESTA[0] + S_TESTA[1]) / 2)
    q = [(h[0] - 0.02, 0.030, h[2] - 0.004, 0.034), (1.060, 0.085, 0.790, 0.044), (0.960, 0.140, 0.755, 0.052), (0.820, 0.166, 0.700, 0.054), (0.680, 0.162, 0.620, 0.050), (0.585, 0.140, 0.530, 0.044)]

    def trave(P):
        p = P * [1, 1, 1]
        p[:, 1] = np.abs(p[:, 1])
        c = np.full(len(P), 9.0)
        for a, b in zip(q[:-1], q[1:]):
            c = sdf.unione(c, sdf.capsula_s(p, a[:3], b[:3], a[3], b[3], (0, 1, 0), 0.36, 1.0), 0.012)
        c = sdf.unione(c, sdf.disco(P, asse_sterzo(S_TESTA[0] + 0.024), asse_sterzo(S_TESTA[1] - 0.016), 0.036, 0.003), 0.025)
        for a, b in ((1.00, 0.90), (0.88, 0.78), (0.76, 0.67)):                      # tasche
            za, zb = np.interp([a, b], [r[0] for r in q][::-1], [r[2] for r in q][::-1])
            ya, yb = np.interp([a, b], [r[0] for r in q][::-1], [r[1] for r in q][::-1])
            c = sdf.togli(c, sdf.capsula(p, (a, ya + 0.026, za), (b, yb + 0.026, zb), 0.0175), 0.006)
        # attacchi motore
        c = sdf.unione(c, sdf.capsula_s(p, (0.905, 0.158, 0.715), (0.915, 0.150, 0.560), 0.030, 0.020, (0, 1, 0), 0.45), 0.02)
        return sdf.togli(c, sdf.disco(P, asse_sterzo(0.40), asse_sterzo(0.75), 0.0245), 0.001)
    O.metti(sdf.fondi(trave, (0.53, -0.20, 0.46), (1.20, 0.20, 0.92), 0.0050, 7000, M))
    me.piastra_perno(M, y=0.122, sp=0.026, su=0.14, giu=0.13, avanti=0.080)
    for l in (1, -1):
        for x, z, y in ((0.915, 0.560, 0.158), (0.600, 0.520, 0.146)):
            O.metti(cilindro((x, 0.09 * l, z), (x, y * l, z), 0.0150, "alluminio_nero", 14), lod=1)
            O.metti(vite(v3(x, y * l, z), Y * l, 0.0080, rondella=True), lod=0)
        O.metti(tubo([(0.610, 0.120 * l, 0.640), (0.440, 0.100 * l, 0.770), (0.200, 0.075 * l, 0.865), (-0.080, 0.050 * l, 0.930)], 0.0125, "alluminio_nero", sezione=me.QUADRA, su=(0, 1, 0), passo=0.03), lod=1)
        O.metti(tubo([(0.560, 0.120 * l, 0.560), (0.400, 0.100 * l, 0.700), (0.200, 0.075 * l, 0.845)], 0.0105, "alluminio_nero", sezione=me.QUADRA, su=(0, 1, 0), passo=0.03), lod=1)
    mot.ammortizzatore((0.405, 0, 0.440), (0.565, 0, 0.710), leveraggio=False, molla="alluminio_rosso")
    giu, su = me.radiatore((1.078, 0, 0.560), 0.350, 0.260, -10, 0.035)
    m.manicotti(giu, su)
    me.collettori(m, giu=1.012, z_sotto=0.215, x_racc=0.800, y_racc=0.0, z_racc=0.170, r=0.0170, stretta=0.040)
    camera = lambda P: sdf.unione(sdf.scatola(P, (0.690, 0, 0.170), (0.240, 0.180, 0.080), 0.034), sdf.capsula(P, (0.58, -0.06, 0.180), (0.48, -0.135, 0.235), 0.028), 0.03)
    O.metti(sdf.fondi(camera, (0.42, -0.18, 0.11), (0.84, 0.11, 0.28), 0.005, 1300, "acciaio_scarico"), lod=2)
    O.metti(tubo([(0.500, -0.120, 0.222), (0.420, -0.155, 0.265), (0.350, -0.172, 0.308)], 0.0270, "acciaio_scarico", 18), lod=2)
    O.metti(scatola((0.720, 0, 0.800), (0.340, 0.230, 0.110), 0.03, "plastica_nera", giro((0, 1, 0), 4), 3), lod=1)
    me.pedane("alluminio_nero", (0.130, 0.040), 0.134, leva_z=0.006)
    me.cavalletto((0.580, 0.120, 0.270), (0.330, 0.165, 0.225))


def plastiche():
    x = np.linspace(0.57, 1.34, 60)
    p1, p2 = np.column_stack([x, _riga1(x)]), np.column_stack([x, _riga2(x)])
    # fianco: grande pannello con lo sfogo d'aria; sopra il cupolino, sotto la vasca. Le fughe seguono linee comuni
    fuga_alta = [(0.905, 0.800), (1.020, 0.772), (1.150, 0.748), (1.255, 0.690)]
    fuga_bassa = [(1.120, 0.390), (0.960, 0.300), (0.780, 0.262), (0.590, 0.262)]
    a, b = morbida(fuga_alta, 26), morbida(fuga_bassa, 30)
    fianco = np.vstack([a, tondo([(1.240, 0.640, 0.03), (1.165, 0.520, 0.08)], 0.05), b, tondo([(0.600, 0.330, 0.03), (0.700, 0.430, 0.05), (0.800, 0.560, 0.06), (0.770, 0.680, 0.05), (0.830, 0.760, 0.03)], 0.04)])
    sfogo = tondo([(0.900, 0.610, 0.02), (1.010, 0.652, 0.02), (0.985, 0.560, 0.03), (0.905, 0.440, 0.015), (0.862, 0.440, 0.015), (0.880, 0.520, 0.03)], 0.02)
    z1 = np.vstack([np.column_stack([x, _riga1(x) - 0.012])[12:], np.column_stack([x, _riga1(x) - 0.012 - 0.070 * (x - 0.60) / 0.7])[::-1][:-12]])
    z2 = np.array([(0.55, 0.20), (0.55, 0.352), (0.74, 0.352), (0.93, 0.386), (1.20, 0.470), (1.20, 0.20)])
    fiancata(carena, fianco, passo=0.018, spessore=0.0065, fori=[sfogo], pieghe=[p1, p2], fuga=0.0012, bordo=0.0032, zone=[(z1, "vernice_fascia"), (z2, "vernice_fascia")], mat_retro="plastica_nera")
    for k in range(4):                    # lamelle nello sfogo
        t = k / 3
        y = lambda X, Z: float(proietta(carena, lato(1), [[X, Z]])[0, 1])
        A, B = (0.895 + 0.012 * t, 0.470 + 0.045 * k), (0.950 + 0.035 * t, 0.500 + 0.042 * k)
        for l in (1, -1):
            O.metti(tubo([(A[0], (y(*A) - 0.016) * l, A[1]), (B[0], (y(*B) - 0.004) * l, B[1])], 1.0, "plastica_nera", sezione=raccorda([(-0.0015, -0.014), (0.0015, -0.014), (0.0015, 0.014), (-0.0015, 0.014)], 0.001, 2), su=(0, 1, 0)), lod=1)
    scritte_lati(carena, "MRW", (0.905, 0.318), 0.058, "scritte_nere", largo=1.2, angolo=6)
    scritte_lati(carena, "1000 RR", (1.120, 0.672), 0.021, "scritte_nere", largo=1.1, angolo=-14, alza=0.0014)
    scritte_lati(carena, "GASS", (0.735, 0.304), 0.018, "scritte_nere", largo=1.2, angolo=4)
    scritte_lati(carena, "AuraPostale", (0.735, 0.395), 0.0135, "scritte", angolo=8, font="InterDisplay-BoldItalic.otf")
    viti_su(carena, [(0.640, 0.300), (0.785, 0.600), (0.850, 0.742), (1.215, 0.665), (1.115, 0.430)])
    # vasca sotto il motore: gira da un lato all'altro
    fascio = giro_x(0.0, 0.34, 0.20, 1)
    s3 = proietta(carena, lato(1), b)
    bordo_s = fascio.inv(s3)                                   # lato sinistro (arco vicino a 0 o negativo)
    # carta attorno all'asse: arco 0 a sinistra, -90 gradi sotto, -180 a destra
    destro = np.column_stack([bordo_s[:, 0], -math.pi * 0.20 - bordo_s[:, 1]])
    vasca_ = np.vstack([bordo_s, tondo([(0.578, bordo_s[-1, 1] - 0.05), (0.578, destro[-1, 1] + 0.05)], 0.02, 3), destro[::-1], tondo([(1.092, destro[0, 1] + 0.05), (1.050, -0.314 - 0.12), (1.000, -0.314), (1.050, -0.314 + 0.12), (1.092, bordo_s[0, 1] - 0.05)], 0.05)])
    ca = Carta(fascio.raggi, lambda P: np.column_stack([P[:, 0], np.where(np.arctan2(P[:, 2] - 0.34, P[:, 1]) > 1.6, np.arctan2(P[:, 2] - 0.34, P[:, 1]) - TAU, np.arctan2(P[:, 2] - 0.34, P[:, 1])) * 0.20]), fascio.segno)
    O.metti(pannello(carena, ca, vasca_, "vernice_carena", passo=0.022, fuga=0.0012, bordo=0.0032, mat_retro="plastica_nera"))
    # muso con prese d'aria e fari
    muso()


def muso():
    ct = giro_z(1.02, 0.30, 1)
    alta = proietta(carena, lato(1), morbida([(0.905, 0.800), (1.020, 0.772), (1.150, 0.748), (1.255, 0.690)], 26))
    u = ct.inv(alta)
    sx = np.vstack([u, tondo([(ct.inv(np.array([[1.330, 0.10, 0.692]]))[0, 0], 0.700, 0.02), (0.06, 0.728, 0.03)], 0.02)])
    # bordo di sopra, dove appoggia il parabrezza
    v = ct.inv(np.vstack([proietta(carena, lato(1), np.array([(0.930, 0.838), (0.985, 0.852)])), _bordo_vetro()]))
    C = np.vstack([sx, sx[::-1] * [-1, 1], v * [-1, 1], v[::-1]])
    C = C[np.r_[True, np.linalg.norm(np.diff(C, axis=0), axis=1) > 0.004]]
    faro = tondo([(0.062, 0.806, 0.010), (0.150, 0.846, 0.012), (0.176, 0.838, 0.010), (0.160, 0.806, 0.018), (0.075, 0.776, 0.012)], 0.012)
    presa = tondo([(-0.046, 0.794, 0.010), (0.046, 0.794, 0.010), (0.036, 0.744, 0.012), (-0.036, 0.744, 0.012)], 0.01)
    fari = [faro, faro[::-1] * [-1, 1]]
    zona = np.array([(0.05, 0.60), (0.05, 0.752), (0.20, 0.782), (0.45, 0.800), (0.45, 0.60)])
    O.metti(pannello(carena, ct, C, "vernice_carena", passo=0.016, fori=fari + [presa], fuga=0.0012, bordo=0.0030, zone=[(zona, "vernice_fascia"), (zona * [-1, 1], "vernice_fascia")], mat_retro="plastica_nera", fondo=0.007))
    vasca(carena, ct, presa, 0.120, "plastica_nera", fondo_scala=0.75, direzione=(1, 0, 0.02))
    for l, f in zip((1, -1), fari):
        vasca(carena, ct, f, 0.050, "plastica_nera", fondo_scala=0.80, direzione=(0.92, 0.38 * l, 0.05), bordo=0.004, lontano="luce_anteriore")
        for uu, zz, r in ((0.095, 0.803, 0.0150), (0.137, 0.822, 0.0115)):
            p = proietta(carena, ct, [[uu * l, zz]])[0]
            modulo_led(p - v3(0.92, 0.38 * l, 0) * 0.016, (1, 0, -0.03), r, 0.022)
        P = proietta(carena, ct, np.array([(0.072 * l, 0.8055), (0.110 * l, 0.8225), (0.152 * l, 0.8405)])) - v3(0.012, 0.005 * l, 0)
        O.metti(tubo(P, 0.0026, "luce_anteriore", 7, passo=0.01), lod=1)
        O.metti(pannello(carena, ct, f, "vetro_faro", 0.001, 0.001, 0.0015, 0.012, retro=False, alza=-0.0008), lod=1)
    O.metti(scritta(carena, ct, "1", (0.0, 0.823), 0.030, "scritte", destra=(1, 0)), lod=1)
    # telaietto del muso e cruscotto
    av.strumento_tft(v3(1.170, 0, 0.955), (-0.72, 0, 0.69), 0.118, 0.070)
    O.metti(tubo([(1.180, 0, 0.930), (1.200, 0, 0.850), (1.140, 0, 0.790)], 0.012, "alluminio_nero", 10), lod=1)
    for l in (1, -1):
        O.metti(tubo([(1.150, 0.02 * l, 0.800), (1.230, 0.080 * l, 0.860), (1.215, 0.118 * l, 0.930)], 0.0075, "alluminio_nero", 8), lod=1)
        O.metti(tubo([(1.090, 0.080 * l, 0.800), (1.140, 0.165 * l, 0.770), (1.170, 0.205 * l, 0.740)], 0.0065, "alluminio_nero", 8), lod=0)


def _bordo_vetro(n=26):
    """Linea dove il parabrezza appoggia sul muso, da dietro a sinistra fino al centro."""
    q = morbida([(1.060, 0.158), (1.150, 0.150), (1.245, 0.122), (1.315, 0.075), (1.345, 0.0)], n)
    return proietta(carena, sopra(), q)


def cupolino():
    """Parabrezza a doppia bolla: nasce sul bordo del muso e sale all'indietro."""
    B = _bordo_vetro(22)
    B = np.vstack([B, B[-2::-1] * [1, -1, 1]])
    k = len(B)
    s = np.linspace(-1, 1, k)
    a = np.abs(s)
    T = np.column_stack([1.118 - 0.135 * a ** 1.7, -0.122 * np.sign(s) * a ** 0.85, 1.082 - 0.040 * a ** 2])
    righe = []
    for t in np.linspace(0, 1, 7):
        P = B * (1 - t) + T * t
        P = P + v3(0.030, 0, 0.034)[None] * (math.sin(math.pi * t) ** 0.9 * (1 - a ** 3))[:, None]
        P[:, 1] *= 1 + 0.10 * math.sin(math.pi * t)
        righe.append(P + v3(0, 0, 0.0025))
    G = superficie(np.array(righe), O.n(22, 6), O.n(44, 13))
    n = np.cross(G[1, len(G[0]) // 2 + 1] - G[1, len(G[0]) // 2], G[2, len(G[0]) // 2] - G[1, len(G[0]) // 2])
    G = G if n[0] > 0 else G[::-1]
    O.metti(guscio(G, 0.0028, "plexiglass"), lod=1)
    for r in (G[0], G[-1]):
        O.metti(tubo(r, 0.0024, "gomma", 6, morbido=False), lod=1)
    base = G[1] if abs(G[0][0][2] - B[0][2]) < 0.02 else G[-2]
    for q in (0.10, 0.24, 0.38, 0.62, 0.76, 0.90):
        p = base[int(q * (len(base) - 1))]
        O.metti(vite(p + v3(0.0015, 0.001 * np.sign(p[1]), 0.0015), (0.5, 0.6 * np.sign(p[1]), 0.6), 0.0045, "alluminio_rosso", rondella=True), lod=0)


def serbatoio():
    sag = Sagoma(tondo([(0.565, 0.862, 0.02), (0.640, 0.900, 0.10), (0.760, 0.985, 0.10), (0.880, 1.005, 0.12), (1.000, 0.968, 0.08), (1.055, 0.905, 0.03), (1.040, 0.820, 0.04), (0.700, 0.770, 0.05), (0.575, 0.800, 0.02)], 0.03))
    W = tabella([0.56, 0.68, 0.80, 0.92, 1.06], [0.78, 0.86, 0.92, 1.00], [[0.075, 0.080, 0.070, 0.055], [0.108, 0.112, 0.098, 0.078], [0.142, 0.156, 0.146, 0.112], [0.158, 0.176, 0.162, 0.118], [0.140, 0.150, 0.130, 0.09]])
    taglio = curva([(0.58, 0.868), (0.72, 0.900), (0.90, 0.918), (1.06, 0.895)])

    def fn(P):
        d = P[:, 2] - taglio(P[:, 0])
        return cuscino(P, sag, lambda x, z: W(x, z) - 0.013 * (1 - liscio((d + 0.006) / 0.014)) * liscio((P[:, 0] - 0.58) / 0.10), 0.045)
    T = lato(1)
    cuc = morbida([(0.615, 0.884), (0.720, 0.940), (0.860, 0.968), (0.980, 0.948), (1.040, 0.912)], 26)
    p3 = proietta(fn, T, cuc)
    s2 = sopra().inv(p3)
    a = np.linspace(0, TAU, 28, endpoint=False)
    tappo = np.column_stack([np.cos(a) * 0.041 + 0.900, np.sin(a) * 0.041])
    O.metti(pannello(fn, sopra(), np.vstack([s2, s2[::-1] * [1, -1]]), "vernice_carena", 0.003, 0.002, 0.0, 0.018, fori=[tappo] if O.lod < 2 else [], retro=False,
                     zone=[(np.array([(0.55, -0.030), (1.10, -0.052), (1.10, 0.052), (0.55, 0.030)]), "vernice_fascia")] if O.lod < 2 else []))
    x = np.linspace(0.61, 1.04, 40)
    C = np.vstack([cuc, tondo([(1.040, 0.862), (1.010, 0.815), (0.860, 0.800), (0.700, 0.795), (0.590, 0.815), (0.590, 0.858)], 0.02, 5)])
    fiancata(fn, C, retro=False, passo=0.015, pieghe=[np.column_stack([x, taglio(x)])], bordo=0.002)
    # tampone antiscivolo al centro e ai lati
    pad = tondo([(0.625, 0.030, 0.01), (0.640, 0.048, 0.01), (0.755, 0.036, 0.02), (0.770, 0.0, 0.02), (0.755, -0.036, 0.02), (0.640, -0.048, 0.01), (0.625, -0.030, 0.01)], 0.012)
    O.metti(pannello(lambda P: fn(P) - 0.0022, sopra(), pad, "carbonio", 0.0022, 0.0012, passo=0.014, retro=False), lod=1)
    scritte_lati(fn, "MRW", (0.905, 0.862), 0.034, "scritte", largo=1.15, angolo=2)
    p0 = proietta(fn, sopra(), [[0.900, 0]])
    n = normale(fn, p0)[0]
    c = p0[0] - n * 0.004
    O.metti(tornio(profilo_tondo([(0.041, -0.010), (0.0400, 0.001), (0.0375, 0.0035), (0.0180, 0.0035), (0.0170, 0.0015), (0.0, 0.0015)], 0.001, 3), c, n, "alluminio_nero", 36), lod=1)
    for i in range(6):
        t = i / 6 * TAU
        O.metti(vite(c + n * 0.0035 + terna(n) @ v3(math.cos(t) * 0.028, math.sin(t) * 0.028, 0), n, 0.0026), lod=0)


def coda():
    sella([(0.600, 0.878, 0.02), (0.520, 0.858, 0.05), (0.400, 0.858, 0.06), (0.300, 0.880, 0.03), (0.268, 0.915, 0.015), (0.245, 0.915, 0.015), (0.250, 0.845, 0.02), (0.580, 0.815, 0.02)],
          tabella([0.24, 0.36, 0.50, 0.60], [0.82, 0.86, 0.90], [[0.108, 0.106, 0.098], [0.126, 0.128, 0.114], [0.104, 0.106, 0.094], [0.070, 0.072, 0.064]]), 0.024, cuciture=(0.30, 0.345))
    C0 = [(0.470, 0.830, 0.01), (0.290, 0.905, 0.03), (0.240, 0.952, 0.03), (0.080, 1.000, 0.06), (-0.100, 1.028, 0.05), (-0.235, 1.030, 0.012), (-0.248, 1.004, 0.012), (-0.160, 0.945, 0.05), (0.040, 0.868, 0.06), (0.260, 0.800, 0.05), (0.450, 0.772, 0.01)]
    sag = Sagoma(tondo(C0, 0.03), 0.004, 0.15)
    w = tabella([-0.25, -0.12, 0.04, 0.22, 0.47], [0.76, 0.84, 0.92, 1.02], [[0.034, 0.038, 0.046, 0.044], [0.054, 0.066, 0.076, 0.068], [0.080, 0.094, 0.102, 0.090], [0.104, 0.118, 0.122, 0.106], [0.108, 0.114, 0.110, 0.10]])
    riga = lambda x: 0.930 - 0.24 * (x - 0.10)

    def fn(P):
        d = P[:, 2] - riga(P[:, 0])
        return cuscino(P, sag, lambda x, z: w(x, z) - 0.009 * (1 - liscio((d + 0.005) / 0.013)), 0.024)
    # codone in un pezzo: fianchi e parte alta divisi da una fuga
    cuc = morbida([(0.262, 0.920), (0.200, 0.945), (0.060, 0.982), (-0.100, 1.010), (-0.222, 1.018)], 26)
    s2 = sopra().inv(proietta(fn, lato(1), cuc))
    O.metti(pannello(fn, sopra(), np.vstack([s2, s2[::-1] * [1, -1]]), "vernice_carena", 0.003, 0.0025, 0.001, 0.018, retro=False,
                     zone=[(np.array([(0.30, -0.030), (-0.30, -0.008), (-0.30, 0.008), (0.30, 0.030)]), "vernice_fascia")]))
    x = np.linspace(-0.22, 0.44, 40)
    C = np.vstack([cuc, tondo([(-0.240, 1.004), (-0.160, 0.950), (0.040, 0.876), (0.260, 0.808), (0.445, 0.782), (0.460, 0.824), (0.300, 0.890)], 0.012, 4)])
    zz = np.vstack([np.column_stack([x, riga(x) - 0.010]), [(0.46, 0.70), (-0.24, 0.90)]])
    fiancata(fn, C, passo=0.015, bordo=0.0028, fuga=0.001, pieghe=[np.column_stack([x, riga(x)])], zone=[(zz, "vernice_fascia")])
    scritte_lati(fn, "1", (0.140, 0.948), 0.040, "scritte")
    scritte_lati(fn, "RR", (0.250, 0.858), 0.026, "scritte_nere", angolo=13)
    # sottocoda e fanale
    G = superficie(np.array([[(x, y, z + (0.018 if abs(y) > 0.05 else 0)) for y in (-q, -q * 0.6, 0, q * 0.6, q)] for x, z, q in ((0.400, 0.780, 0.090), (0.230, 0.812, 0.086), (0.060, 0.865, 0.074), (-0.120, 0.932, 0.054), (-0.228, 0.990, 0.036))]), O.n(18, 6), O.n(9, 4))
    O.metti(guscio(G[::-1], 0.003, "plastica_nera"), lod=1)
    for z, k in ((1.012, 0.036), (0.999, 0.030)):
        O.metti(tubo([(-0.236, -k, z), (-0.2475, -k * 0.5, z - 0.001), (-0.2495, 0, z - 0.002), (-0.2475, k * 0.5, z - 0.001), (-0.236, k, z)], 1.0, "luce_stop", sezione=raccorda([(-0.0045, -0.0045), (0.0045, -0.0045), (0.0045, 0.0045), (-0.0045, 0.0045)], 0.002, 3), su=(0, 0, 1), passo=0.01), lod=2)
    O.metti(scatola((-0.232, 0, 1.006), (0.020, 0.074, 0.030), 0.006, "plastica_nera"), lod=1)
