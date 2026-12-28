# MRW Naked 890: bicilindrica, telaio a traliccio giallo, muso basso a LED.
import math

import numpy as np

import avantreno as av
import meccanica as me
import motore as mot
from corpi import *
from ciclistica import catena, comandi, etichetta
from forme import O, TAU, giro, guscio, lastra_lato, asola
from grafica import uv_zona

NOME = "MRW Naked 890"
GOMME = (0.120, 0.180)
GRAFICA = dict(targa="0890", motore=("MRW", "890 L2"), silenziatore=("GASS", "SCARICO"), accento=(235, 170, 0))
GIALLO, GRIGIO = (0.80, 0.42, 0.002), (0.062, 0.076, 0.094)
MATERIALI = {
    "vernice_carena": dict(colore=GRIGIO, metallo=0.35, ruvido=0.34, vernice=0.9, vernice_ruvida=0.05),
    "vernice_fascia": dict(colore=GIALLO, ruvido=0.32, vernice=0.8, vernice_ruvida=0.06),
    "vernice_telaio": dict(colore=GIALLO, ruvido=0.34, vernice=0.7, vernice_ruvida=0.08),
    "cerchio": dict(colore=(0.022, 0.022, 0.024), metallo=0.5, ruvido=0.30, vernice=0.5),
    "alluminio_rosso": dict(colore=(0.72, 0.40, 0.03), metallo=0.95, ruvido=0.28),
    "filo": dict(colore=GIALLO, ruvido=0.7),
}
GARAGE = {
    "nota": "nella 0.18.0 il garage fa scegliere solo il veicolo; colori come in moto_modelli.js, voce per voce",
    "colori": {"telaio": ["vernice_telaio"], "carena": ["vernice_carena"], "grafica": ["vernice_fascia", "scritte", "filo"], "sella": ["sella"], "cerchi": ["cerchio"], "forcella": ["oro_anodizzato"]},
    "pezzi_staccabili": {"silenziatore": "scarico finale", "specchi": "specchietti", "portatarga": "portatarga con targa e frecce dietro", "ruota_davanti": "ruota", "ruota_dietro": "ruota"},
}
NODI_IN_PIU = {"silenziatore": ("telaio", None, False), "portatarga": ("telaio", None, False), "specchi": ("sterzo", PERNO_STERZO, True)}
POSA = dict(busto=2, schiena=8, testa=2, polso=6, piede=10, gomiti=(1.0, 0.10, 0.25))
USCITA = {}
PUNTI = dict(faro=(1.300, 0, 0.850), stop=(-0.205, 0, 0.925), targa=(-0.330, 0, 0.640), frecce_d=(1.215, 0.185, 0.800), frecce_p=(-0.335, 0.062, 0.745),
             scarichi=lambda: [USCITA["s"]], sterzo=36.0, corsa=(0.13, 0.13))


def costruisci():
    with O.nodo("ruota_davanti"):
        av.ruota_lega(DAVANTI, R_DAV, 0.120, 0.092, 17, True, 5, "y", filetto="vernice_fascia")
    with O.nodo("ruota_dietro"):
        av.ruota_lega(DIETRO, R_DIE, 0.180, 0.142, 17, False, 5, "y", filetto="vernice_fascia")
    with O.nodo("catena"):
        catena()
    with O.nodo("forcellone"):
        me.forcellone("alluminio", h0=0.042, gobba=0.034, y_fuori=0.134, y_perno=0.094)
        av.freno_dietro()
        me.parafango_dietro(da=62, a=140, w=0.098)
        cavo([(-0.075, -0.112, 0.385), (0.10, -0.150, 0.400), (0.30, -0.150, 0.440), (0.46, -0.126, 0.470)], 0.0033, "tubo_freno")
    with O.nodo("forcella_bassa"):
        av.forcella_usd(2, "oro_anodizzato")
        parafango_davanti()
    with O.nodo("sterzo"):
        av.foderi_usd("oro_anodizzato")
        av.piastre("alluminio_nero")
        av.manubrio("alluminio_nero")
        comandi(paramani=False, specchi=False)
        muso()
        cavi()
    with O.nodo("specchi"):
        for l in (1, -1):
            m = MANOPOLA * v3(1, l, 1) - unita(D_MANOPOLA * v3(1, l, 1)) * 0.120
            av.specchio_stradale(l, m + v3(0.02, 0, 0.018), m + v3(0.050, 0.055 * l, 0.165))
    with O.nodo("telaio"):
        telaio()
        serbatoio()
        coda()
    with O.nodo("silenziatore"):
        s = me.silenziatore((0.400, -0.165, 0.265), (0.110, -0.212, 0.372), 0.052, 0.064, 3.2, "alluminio_nero", "carbonio", uscite=2, uscita=0.018, obliquo=0.25)
        USCITA["s"] = (s[0], s[1])
        O.metti(tubo([(0.250, -0.180, 0.390), (0.300, -0.150, 0.440), (0.420, -0.140, 0.470)], 1.0, "alluminio_nero", sezione=raccorda([(-0.0025, -0.012), (0.0025, -0.012), (0.0025, 0.012), (-0.0025, 0.012)], 0.001, 2), su=(0, 1, 0)), lod=1)
    with O.nodo("portatarga"):
        me.portatarga((-0.075, 0, 0.892), (-0.330, 0, 0.640), 24)


def cavi():
    g = MANOPOLA
    t = S_TESTA[0]
    for l, r, m in ((-1, 0.0034, "tubo_freno"), (1, 0.0031, "plastica_nera"), (-1, 0.0030, "plastica_nera")):
        k = 0.012 if m == "plastica_nera" and l < 0 else 0
        cavo([(g[0] + 0.045, 0.230 * l, g[2] - 0.002 - k), (g[0] + 0.125, 0.150 * l, g[2] - 0.02 - k), forc(S_TESTA[1] - 0.02, 0.060, 0.060 * l + k), forc(t + 0.03, 0.052, 0.040 * l + k), forc(t - 0.05, -0.030, 0.042 * l + k)], r, m)


def parafango_davanti():
    c = DAVANTI
    fn, ct = parafango(c, R_DAV, 0.150, 58, 122, "vernice_carena", fianco=0.046, punta=0.045, coda=0.030)
    for l in (1, -1):               # gambette alla forcella
        O.metti(tubo([forc(0.150, 0.020, (Y_STELI - 0.012) * l), forc(0.215, 0.030, 0.090 * l), forc(0.262, 0.030, 0.080 * l)], 1.0, "plastica_nera", sezione=raccorda([(-0.004, -0.022), (0.004, -0.022), (0.004, 0.022), (-0.004, 0.022)], 0.003, 3), su=(0, 1, 0)), lod=1)
        O.metti(vite(forc(0.262, 0.030, 0.0855 * l), Y * l, 0.0050, rondella=True), lod=0)


def telaio():
    M = "vernice_telaio"
    m = me.Motore(2, 0.094, 0.126, 14, mat_valvole="motore_nero", tappo="oro_anodizzato")
    m.costruisci()
    h1, h0 = asse_sterzo(0.672), asse_sterzo(0.598)
    A, B = (1.000, 0.100, 0.850), (1.030, 0.098, 0.735)
    me.cannotto(M, [(h1, A, 0.019, 0.0165), (h0, B, 0.019, 0.0165)])
    T = me.tubi_specchiati
    T([A, (0.880, 0.142, 0.785), (0.720, 0.152, 0.700), (0.600, 0.140, 0.600), (0.560, 0.130, 0.540)], 0.0155, M)
    T([B, (0.960, 0.140, 0.690), (0.905, 0.152, 0.630)], 0.0150, M)
    T([(0.905, 0.152, 0.632), (0.760, 0.158, 0.560), (0.600, 0.140, 0.500)], 0.0150, M)
    # traverse a zig zag
    for a, b in (((0.985, 0.124, 0.705), (0.900, 0.137, 0.797)), ((0.900, 0.139, 0.795), (0.880, 0.153, 0.622)), ((0.755, 0.151, 0.722), (0.870, 0.154, 0.617)), ((0.750, 0.152, 0.718), (0.720, 0.156, 0.545)), ((0.640, 0.146, 0.635), (0.700, 0.154, 0.538))):
        T([a, b], 0.0115, M)
        for l in (1, -1):
            for p, q in ((a, b), (b, a)):
                p, q = v3(p) * v3(1, l, 1), v3(q) * v3(1, l, 1)
                d = unita(q - p)
                me.nodo_saldato(p + d * 0.013, d, 0.0118, M)
    me.piastra_perno("alluminio_fuso", y=0.122, sp=0.022)
    for l in (1, -1):               # attacchi al motore
        for x, z in ((0.905, 0.628), (0.605, 0.497)):
            O.metti(cilindro((x, 0.095 * l, z), (x, 0.168 * l, z), 0.0150, "alluminio_nero", 16, 0.002), lod=1)
            O.metti(vite(v3(x, 0.168 * l, z), Y * l, 0.0080, rondella=True), lod=0)
    # telaietto
    T([(0.640, 0.146, 0.640), (0.480, 0.118, 0.740), (0.250, 0.095, 0.800), (-0.060, 0.070, 0.858)], 0.0125, M)
    T([(0.560, 0.132, 0.545), (0.420, 0.118, 0.650), (0.200, 0.092, 0.785)], 0.0110, M)
    mot.ammortizzatore((0.400, 0, 0.420), (0.560, 0, 0.690), leveraggio=False, molla="vernice_fascia")
    giu, su = me.radiatore((1.092, 0, 0.660), 0.330, 0.215, -20, 0.040)
    m.manicotti(giu, su)
    me.collettori(m, giu=1.020, z_sotto=0.240, x_racc=0.800, y_racc=-0.030, z_racc=0.175)
    # camera sotto il motore e tubo verso il silenziatore
    camera = lambda P: sdf.unione(sdf.scatola(P, (0.660, -0.030, 0.178), (0.300, 0.190, 0.092), 0.034), sdf.capsula(P, (0.53, -0.09, 0.190), (0.46, -0.145, 0.228), 0.026), 0.03)
    O.metti(sdf.fondi(camera, (0.40, -0.19, 0.11), (0.84, 0.09, 0.27), 0.005, 1500, "acciaio_scarico"), lod=2)
    for x in (0.56, 0.64, 0.72):
        O.metti(scatola((x, -0.030, 0.1335), (0.040, 0.150, 0.004), 0.002, "acciaio_scarico"), lod=0)
    O.metti(tubo([(0.500, -0.115, 0.208), (0.440, -0.150, 0.238), (0.395, -0.166, 0.267)], 0.0245, "acciaio_scarico", 18), lod=2)
    # scatola filtro, batteria, fianchi interni
    O.metti(scatola((0.700, 0, 0.775), (0.300, 0.190, 0.120), 0.030, "plastica_nera", giro((0, 1, 0), 6), 3), lod=1)
    O.metti(scatola((0.430, 0, 0.745), (0.180, 0.130, 0.090), 0.015, "plastica_nera", giro((0, 1, 0), 14)), lod=1)
    me.pedane("alluminio_nero", (0.092, 0.052), 0.132, passeggero=(0.250, 0.170, 0.545))
    me.cavalletto((0.590, 0.112, 0.262), (0.330, 0.160, 0.222))
    # sensori e cavi in vista
    cavo([(0.840, 0.120, 0.520), (0.790, 0.128, 0.580), (0.720, 0.110, 0.640), (0.660, 0.090, 0.700)], 0.0042)
    cavo([(0.760, -0.110, 0.500), (0.740, -0.125, 0.570), (0.680, -0.105, 0.660)], 0.0038, lod=0)
    # puntale
    w = tabella([0.50, 0.70, 0.90, 1.04], [0.10, 0.18, 0.26, 0.34], [[0.10, 0.125, 0.135, 0.135], [0.115, 0.150, 0.160, 0.160], [0.10, 0.140, 0.155, 0.155], [0.05, 0.085, 0.100, 0.105]])
    sag = Sagoma(tondo([(0.52, 0.125), (0.92, 0.120), (1.045, 0.210), (1.060, 0.380), (0.52, 0.380)], 0.03), 0.005)
    fn = lambda P: cuscino(P, sag, w, 0.032)
    C = tondo([(0.560, 0.150, 0.02), (0.860, 0.128, 0.05), (0.985, 0.170, 0.05), (1.040, 0.262, 0.015), (0.965, 0.262, 0.04), (0.860, 0.232, 0.05), (0.600, 0.215, 0.02)], 0.02)
    fiancata(fn, C, passo=0.018, zone=[(tondo([(0.600, 0.188), (0.860, 0.198), (0.975, 0.236), (0.960, 0.218), (0.865, 0.180), (0.600, 0.172)], 0.004, 3), "vernice_fascia")])
    viti_su(fn, [(0.590, 0.200), (0.985, 0.240)])


def serbatoio():
    sag = Sagoma(tondo([(0.590, 0.838, 0.02), (0.655, 0.862, 0.10), (0.760, 0.950, 0.12), (0.870, 1.000, 0.10), (0.985, 0.985, 0.08), (1.058, 0.925, 0.03), (1.075, 0.850, 0.03), (1.020, 0.775, 0.05), (0.760, 0.765, 0.05), (0.600, 0.795, 0.02)], 0.03))
    W = tabella([0.58, 0.68, 0.78, 0.88, 0.98, 1.08], [0.76, 0.84, 0.90, 0.96, 1.01],
                [[0.088, 0.092, 0.085, 0.07, 0.06], [0.104, 0.108, 0.098, 0.085, 0.07], [0.122, 0.132, 0.132, 0.118, 0.09], [0.135, 0.156, 0.166, 0.152, 0.115], [0.130, 0.158, 0.172, 0.155, 0.110], [0.100, 0.125, 0.135, 0.120, 0.080]])
    taglio = curva([(0.60, 0.815), (0.74, 0.846), (0.90, 0.880), (1.06, 0.868)])

    def fn(P):
        # scalino: sotto la linea il fianco rientra (ginocchia)
        d = P[:, 2] - taglio(P[:, 0])
        w = lambda x, z: W(x, z) - 0.016 * (1 - liscio((d + 0.006) / 0.016)) * liscio((P[:, 0] - 0.60) / 0.08)
        return cuscino(P, sag, w, 0.040)
    T = lato(1)
    # fuga tra il pannello di sopra e i fianchi
    cuc = morbida([(0.640, 0.866), (0.740, 0.908), (0.860, 0.948), (0.980, 0.946), (1.050, 0.915)], 26)
    p3 = proietta(fn, T, cuc)
    s2 = sopra().inv(p3)
    alto = np.vstack([s2, s2[::-1] * [1, -1]])
    tappo = np.stack([np.cos(np.linspace(0, TAU, 28, endpoint=False)) * 0.041 + 0.905, np.sin(np.linspace(0, TAU, 28, endpoint=False)) * 0.041], 1)
    O.metti(pannello(fn, sopra(), alto, "vernice_carena", 0.003, 0.003, 0.0012, 0.018, fori=[tappo] if O.lod < 2 else [], mat_retro="plastica_nera"))
    basso = [(1.056, 0.880), (1.020, 0.800), (0.900, 0.792), (0.760, 0.788), (0.632, 0.806), (0.622, 0.842)]
    C = np.vstack([cuc, tondo(basso, 0.02, 5)])
    linea = np.column_stack([np.linspace(0.64, 1.05, 40), taglio(np.linspace(0.64, 1.05, 40))])
    zona = fascia_tra([(0.690, 0.872), (0.800, 0.908), (0.920, 0.926), (1.070, 0.900)], [(0.690, 0.862), (0.800, 0.889), (0.920, 0.902), (1.070, 0.882)], 24)
    fiancata(fn, C, mat_retro="plastica_nera", fuga=0.0012, passo=0.014, pieghe=[linea], bordo=0.003, zone=[(zona, "vernice_fascia")])
    scritte_lati(fn, "MRW", (0.770, 0.848), 0.026, "scritte", largo=1.15, angolo=9, alza=0.0014)
    # tappo a scatto incassato
    c = v3(0.905, 0, float(proietta(fn, sopra(), [[0.905, 0]])[0, 2]) - 0.004)
    n = normale(fn, proietta(fn, sopra(), [[0.905, 0]]))[0]
    O.metti(tornio(profilo_tondo([(0.041, -0.010), (0.0400, 0.001), (0.0375, 0.0035), (0.0180, 0.0035), (0.0170, 0.0015), (0.0, 0.0015)], 0.001, 3), c, n, "alluminio_nero", 36), lod=1)
    for i in range(6):
        a = i / 6 * TAU
        O.metti(vite(c + n * 0.0035 + terna(n) @ v3(math.cos(a) * 0.028, math.sin(a) * 0.028, 0), n, 0.0026), lod=0)
    # convogliatori: ali che coprono i lati del radiatore
    wa = tabella([0.86, 0.96, 1.06, 1.16, 1.24], [0.62, 0.72, 0.82, 0.90], [[0.170, 0.172, 0.168, 0.160], [0.186, 0.192, 0.184, 0.168], [0.200, 0.210, 0.204, 0.180], [0.202, 0.216, 0.212, 0.188], [0.190, 0.206, 0.204, 0.182]])

    def ala(P):
        x, z = P[:, 0], P[:, 2]
        d = z - (0.800 - (x - 0.90) * 0.22)
        return np.abs(P[:, 1]) - wa(x, z) - 0.0065 * (1 - liscio((d + 0.004) / 0.012)) + 0.010 * (1 - liscio((z - 0.655 - (x - 0.95) * 0.35 + 0.004) / 0.012))
    C = tondo([(0.862, 0.846, 0.02), (1.000, 0.868, 0.06), (1.130, 0.862, 0.05), (1.212, 0.818, 0.014), (1.176, 0.730, 0.05), (1.096, 0.610, 0.014), (1.052, 0.620, 0.03), (0.990, 0.716, 0.06), (0.885, 0.792, 0.03)], 0.03)
    x = np.linspace(0.87, 1.20, 30)
    pg = [np.column_stack([x, 0.796 - (x - 0.90) * 0.22]), np.column_stack([x, 0.655 + (x - 0.95) * 0.35])]
    k = 0.792 - (x - 0.90) * 0.22
    z2 = np.vstack([np.column_stack([x, k])[2:], [(1.25, 0.70), (1.25, 0.60)], np.column_stack([x, 0.662 + (x - 0.95) * 0.35])[::-1][:20]])
    fiancata(ala, C, passo=0.012, pieghe=pg, zone=[(z2, "vernice_fascia")])
    scritte_lati(ala, "890", (1.045, 0.822), 0.040, "scritte", largo=1.1, angolo=-3)
    viti_su(ala, [(0.890, 0.830), (1.095, 0.632), (1.180, 0.828)])


def coda():
    sella([(0.625, 0.862, 0.02), (0.560, 0.846, 0.05), (0.440, 0.838, 0.08), (0.330, 0.850, 0.05), (0.285, 0.880, 0.02), (0.250, 0.880, 0.02), (0.240, 0.820, 0.02), (0.600, 0.795, 0.02)],
          tabella([0.24, 0.36, 0.50, 0.62], [0.80, 0.84, 0.88], [[0.110, 0.108, 0.100], [0.128, 0.130, 0.118], [0.112, 0.116, 0.104], [0.080, 0.080, 0.070]]), 0.026, cuciture=(0.30, 0.345, 0.555))
    # sella del passeggero
    sella([(0.250, 0.888, 0.015), (0.140, 0.918, 0.05), (0.020, 0.938, 0.05), (-0.040, 0.940, 0.015), (-0.030, 0.905, 0.02), (0.240, 0.860, 0.02)],
          tabella([-0.05, 0.05, 0.15, 0.26], [0.86, 0.90, 0.94], [[0.055, 0.055, 0.050], [0.072, 0.074, 0.066], [0.086, 0.088, 0.076], [0.090, 0.090, 0.080]]), 0.022, cuciture=(0.09,))
    sag = Sagoma(tondo([(0.480, 0.815, 0.01), (0.300, 0.862, 0.06), (0.100, 0.905, 0.06), (-0.060, 0.942, 0.05), (-0.190, 0.955, 0.012), (-0.205, 0.930, 0.012), (-0.120, 0.880, 0.05), (0.080, 0.828, 0.06), (0.300, 0.782, 0.05), (0.460, 0.768, 0.01)], 0.03), 0.004, 0.15)
    w = tabella([-0.22, -0.10, 0.05, 0.25, 0.48], [0.76, 0.82, 0.88, 0.94], [[0.040, 0.044, 0.046, 0.044], [0.062, 0.070, 0.072, 0.066], [0.082, 0.094, 0.096, 0.086], [0.108, 0.118, 0.118, 0.106], [0.112, 0.118, 0.116, 0.10]])

    def fn(P):
        d = P[:, 2] - (0.905 - 0.21 * P[:, 0])
        return cuscino(P, sag, lambda x, z: w(x, z) - 0.008 * liscio((d + 0.040) / 0.012), 0.014)
    su = morbida([(0.462, 0.812), (0.300, 0.852), (0.100, 0.897), (-0.060, 0.932), (-0.180, 0.946)], 30)
    C = np.vstack([su, tondo([(-0.196, 0.930), (-0.120, 0.888), (0.080, 0.838), (0.300, 0.792), (0.450, 0.780)], 0.012, 4)])
    x = np.linspace(-0.17, 0.45, 30)
    fiancata(fn, C, passo=0.015, pieghe=[np.column_stack([x, 0.871 - 0.21 * x])], zone=[(np.array([(0.47, 0.700), (0.47, 0.772), (0.100, 0.850), (-0.150, 0.903), (-0.150, 0.800)]), "vernice_fascia")])
    scritte_lati(fn, "MRW RACING", (0.215, 0.842), 0.0125, "scritte", largo=1.1, angolo=12)
    # ponte sopra la coda, dietro la sella
    k = sopra()
    b = proietta(fn, lato(1), np.array([(-0.045, 0.930), (-0.185, 0.947)]))
    y0, y1 = 0.040, 0.026
    O.metti(pannello(fn, k, tondo([(-0.048, y0), (-0.196, y1), (-0.196, -y1), (-0.048, -y0)], 0.008, 4), "plastica_nera", 0.003, 0.002, passo=0.02, alza=0.0015), lod=1)
    # sotto: guscio nero e fanale a LED a V
    G = superficie(np.array([[(x, y, z + (0.018 if abs(y) > 0.05 else 0)) for y in (-q, -q * 0.6, 0, q * 0.6, q)] for x, z, q in ((0.420, 0.760, 0.090), (0.250, 0.782, 0.090), (0.080, 0.822, 0.078), (-0.100, 0.876, 0.058), (-0.185, 0.920, 0.040))]), O.n(18, 6), O.n(9, 4))
    O.metti(guscio(G[::-1], 0.003, "plastica_nera"), lod=1)
    for l in (1, -1):
        P = [(-0.205, 0.004 * l, 0.918), (-0.207, 0.022 * l, 0.930), (-0.196, 0.043 * l, 0.941)]
        O.metti(tubo(P, 1.0, "luce_stop", sezione=raccorda([(-0.006, -0.0055), (0.006, -0.0055), (0.006, 0.0055), (-0.006, 0.0055)], 0.003, 3), su=(1, 0, 0), passo=0.01), lod=2)
    O.metti(scatola((-0.186, 0, 0.928), (0.024, 0.064, 0.020), 0.006, "plastica_nera"), lod=1)


def muso():
    """Mascherina con due lenti sovrapposte e due lame di luce."""
    sag = Sagoma(tondo([(1.150, 0.930, 0.02), (1.215, 0.925, 0.03), (1.262, 0.880, 0.03), (1.318, 0.795, 0.025), (1.290, 0.758, 0.02), (1.200, 0.765, 0.03), (1.130, 0.820, 0.02)], 0.02), 0.003, 0.15)
    w = tabella([1.12, 1.20, 1.26, 1.32], [0.75, 0.80, 0.86, 0.93], [[0.075, 0.098, 0.110, 0.085], [0.072, 0.098, 0.112, 0.078], [0.055, 0.082, 0.092, 0.06], [0.030, 0.050, 0.050, 0.04]])

    def fn(P):
        d = P[:, 2] - (0.852 + np.abs(P[:, 1]) * 0.42)                         # ciglio
        return cuscino(P, sag, w, 0.020) - 0.005 * liscio((d + 0.004) / 0.010)
    F = fronte(1.6, 0.9)
    base = proietta(fn, F, np.array([(0.0, 0.80)]))
    # contorno di tutta la mascherina vista da davanti, con la finestra delle luci
    C = tondo([(0.0, 0.921, 0.02), (0.058, 0.917, 0.02), (0.096, 0.880, 0.02), (0.094, 0.838, 0.03), (0.062, 0.782, 0.02), (0.030, 0.764, 0.015), (-0.030, 0.764, 0.015), (-0.062, 0.782, 0.02), (-0.094, 0.838, 0.03), (-0.096, 0.880, 0.02), (-0.058, 0.917, 0.02)], 0.02)
    fin = tondo([(0.0, 0.846, 0.01), (0.070, 0.872, 0.010), (0.074, 0.848, 0.012), (0.040, 0.790, 0.014), (-0.040, 0.790, 0.014), (-0.074, 0.848, 0.012), (-0.070, 0.872, 0.010)], 0.01, 6)
    O.metti(pannello(fn, F, C, "vernice_carena", 0.004, 0.003, passo=0.010, fori=[fin], fondo=0.030))
    vasca(fn, F, fin, 0.048, "plastica_nera", fondo_scala=0.80, lontano="luce_anteriore")
    xf = lambda y, z: float(proietta(fn, F, [[y, z]])[0, 0])
    modulo_led((xf(0, 0.826) - 0.010, 0, 0.8285), (1, 0, -0.03), 0.0185)
    modulo_led((xf(0, 0.80) - 0.014, 0, 0.7985), (1, 0, -0.03), 0.0115)
    for l in (1, -1):
        P = np.array([(xf(y, z) - 0.006, y * l, z) for y, z in ((0.012, 0.8445), (0.040, 0.8560), (0.066, 0.8655))])
        O.metti(tubo(P, 1.0, "luce_anteriore", sezione=raccorda([(-0.0035, -0.0030), (0.0035, -0.0030), (0.0035, 0.0030), (-0.0035, 0.0030)], 0.0015, 2), su=(1, 0, 0), passo=0.012), lod=1)
        P = np.array([(xf(y, z) - 0.007, y * l, z) for y, z in ((0.069, 0.856), (0.066, 0.838), (0.044, 0.800))])
        O.metti(tubo(P, 0.0024, "luce_anteriore", 6, passo=0.012), lod=1)
    O.metti(pannello(fn, F, fin * [0.985, 1] + [0, 0], "vetro_faro", 0.001, 0.001, 0.0015, 0.012, retro=False, alza=-0.0015), lod=1)
    # fianchi neri fino alla forcella e unghia trasparente
    C = tondo([(1.150, 0.905, 0.01), (1.226, 0.898, 0.01), (1.268, 0.846, 0.02), (1.256, 0.792, 0.02), (1.180, 0.790, 0.03), (1.142, 0.830, 0.02)], 0.01)
    fiancata(lambda P: fn(P) + 0.0035, C, "plastica_nera", y0=0.4, passo=0.014)
    righe = [[(1.236 - 0.030 * t, y * (1 - 0.35 * t), 0.905 + 0.105 * t - 0.4 * y * y * 2) for y in (-0.075, -0.045, 0, 0.045, 0.075)] for t in (0, 0.3, 0.6)]
    for r in righe:
        for i, y in enumerate((-0.075, -0.045, 0, 0.045, 0.075)):
            x, a, z = r[i]
            r[i] = (x - 5.0 * a * a, a, z)
    G = superficie(np.array(righe), O.n(12, 4), O.n(16, 5))
    n = np.cross(G[0, 1] - G[0, 0], G[1, 0] - G[0, 0])
    O.metti(guscio(G if n[0] > 0 else G[::-1], 0.003, "plastica_nera"), lod=1)
    # strumento sopra la mascherina
    av.strumento_tft(v3(1.150, 0, 0.992), (-0.62, 0, 0.78), 0.112, 0.066)
    O.metti(tubo([(1.158, 0, 0.965), (1.165, 0, 0.920)], 0.010, "plastica_nera", 10), lod=1)
    for l in (1, -1):
        for s in (S_TESTA[0] + 0.02, S_TESTA[1] - 0.03):
            p = forc(s, 0.030, Y_STELI * l * 0.95)
            O.metti(tubo([p, v3(max(p[0] + 0.02, 1.165), 0.085 * l, min(max(p[2], 0.82), 0.90))], 0.0060, "plastica_nera", 8), lod=1)
        p = v3(1.205, 0.112 * l, 0.800)
        O.metti(tubo([p, p + v3(0, 0.050 * l, 0)], 0.0050, "gomma", 8), lod=1)
        freccia(v3(1.205, 0.182 * l, 0.800), l, 1)
