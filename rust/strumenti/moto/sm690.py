# MRW SM 690: supermotard bianca e rossa, telaio chiaro, un solo scarico a destra.
import meccanica as me
from fuoristrada import *
from pelle import *

NOME = "MRW SM 690"
GOMME = (0.122, 0.150)
GRAFICA = dict(targa="0690", motore=("MRW", "690 4T"), silenziatore=("GASS", "TITANIO"), accento=(214, 24, 26))
MATERIALI = {
    "vernice_carena": dict(colore=(0.80, 0.80, 0.79), ruvido=0.32, vernice=0.8, vernice_ruvida=0.06),
    "vernice_fascia": dict(colore=(0.52, 0.006, 0.008), ruvido=0.32, vernice=0.8, vernice_ruvida=0.06),
    "vernice_telaio": dict(colore=(0.60, 0.605, 0.62), metallo=0.55, ruvido=0.34, vernice=0.5, vernice_ruvida=0.10),
    "oro_anodizzato": dict(colore=(0.030, 0.030, 0.033), metallo=0.85, ruvido=0.30),
    "motore_nero": dict(colore=(0.120, 0.118, 0.115), metallo=0.85, ruvido=0.40),
    "mozzo": dict(colore=(0.028, 0.028, 0.031), metallo=0.8, ruvido=0.32),
    "scritte": dict(colore=(0.012, 0.012, 0.013), ruvido=0.34, vernice=0.4),
    "scritte_bianche": dict(colore=(0.85, 0.85, 0.84), ruvido=0.34, vernice=0.4),
}
GARAGE = {
    "nota": "nella 0.18.0 il garage fa scegliere solo il veicolo; colori come in moto_modelli.js, voce per voce",
    "colori": {"telaio": ["vernice_telaio"], "carena": ["vernice_carena"], "grafica": ["vernice_fascia", "vernice_rossa", "scritte"], "sella": ["sella"], "cerchi": ["cerchio"], "forcella": ["oro_anodizzato"]},
    "pezzi_staccabili": {"silenziatore": "scarico finale", "specchi": "specchietti", "paramani": "paramani", "portatarga": "portatarga con targa e frecce dietro", "ruota_davanti": "ruota", "ruota_dietro": "ruota"},
}
POSA = dict(busto=0, schiena=0, testa=0, polso=0, piede=0)
PUNTI = dict(faro=(1.392, 0, 0.930), stop=(-0.330, 0, 1.005), targa=(-0.405, 0, 0.770), frecce_d=(1.285, 0.160, 0.900), frecce_p=(-0.402, 0.062, 0.870),
             scarichi=lambda: [(mot.SIL_B * v3(1, -1, 1) + unita(mot.SIL_B - mot.SIL_A) * v3(1, -1, 1) * 0.030, (mot.SIL_B - mot.SIL_A) * v3(1, -1, 1))], sterzo=40.0, corsa=(0.20, 0.20))


def costruisci():
    with O.nodo("ruota_davanti"):
        cic.ruota(DAVANTI, R_DAV, 0.122, 0.089, 17, True)
    with O.nodo("ruota_dietro"):
        cic.ruota(DIETRO, R_DIE, 0.150, 0.120, 17, False)
    with O.nodo("catena"):
        cic.catena()
    with O.nodo("forcellone"):
        cic.forcellone()
    with O.nodo("forcella_bassa"):
        con_materiali(cic.forcella_bassa, {"vernice_grafica": "vernice_carena"})
    with O.nodo("sterzo"):
        con_materiali(lambda: cic.sterzo(davanti, leve), {"vernice_grafica": "plastica_nera"})
    specchi_e_paramani("vernice_fascia")
    with O.nodo("telaio"):
        mot.telaio()
        mot.motore()
        mot.radiatori()
        mot.ammortizzatore(molla="vernice_fascia")
        i = len(O.pezzi)
        mot.scarico(doppio=False)
        # il silenziatore va nel suo nodo: tutto cio' che sta dietro x = 0.34
        for p in O.pezzi[i:]:
            if p.V[:, 0].max() < 0.345:
                p.nodo = "silenziatore"
        mot.pedane()
        plastiche()
        con_materiali(carene.sella, {})
    with O.nodo("portatarga"):
        me.portatarga((-0.255, 0, 0.930), (-0.405, 0, 0.770), 20)


# --- mascherina: due fari uno sopra l'altro in una fessura verticale
_SAGM = Sagoma(tondo([(1.200, 1.115, 0.02), (1.240, 1.112, 0.02), (1.330, 1.020, 0.08), (1.398, 0.925, 0.05), (1.402, 0.860, 0.03), (1.360, 0.818, 0.03), (1.200, 0.850, 0.03), (1.150, 0.980, 0.05)], 0.03), 0.003, 0.15)
_WM = tabella([1.15, 1.24, 1.32, 1.41], [0.81, 0.87, 0.95, 1.03, 1.12], [[0.085, 0.120, 0.132, 0.118, 0.080], [0.080, 0.118, 0.130, 0.112, 0.068], [0.060, 0.096, 0.104, 0.086, 0.05], [0.035, 0.050, 0.050, 0.04, 0.03]])


def masc(P):
    a = np.abs(P[:, 1])
    d = a - (0.052 + 0.35 * np.abs(P[:, 2] - 0.93))
    return cuscino(P, _SAGM, _WM, 0.030) + 0.006 * liscio((d + 0.004) / 0.010) * liscio((P[:, 0] - 1.20) / 0.06)


def davanti():
    F = fronte(1.8, 1.0)
    C = tondo([(0.050, 1.108, 0.02), (0.088, 1.030, 0.04), (0.116, 0.945, 0.03), (0.100, 0.868, 0.03), (0.055, 0.824, 0.02), (-0.055, 0.824, 0.02), (-0.100, 0.868, 0.03), (-0.116, 0.945, 0.03), (-0.088, 1.030, 0.04), (-0.050, 1.108, 0.02)], 0.02)
    fin = tondo([(0.034, 0.990, 0.012), (0.040, 0.930, 0.03), (0.034, 0.852, 0.014), (-0.034, 0.852, 0.014), (-0.040, 0.930, 0.03), (-0.034, 0.990, 0.012)], 0.012, 6)
    z = np.array([(0.060, 1.130), (0.050, 0.990), (0.058, 0.930), (0.050, 0.850), (0.060, 0.800), (0.200, 0.800), (0.200, 1.130)])
    O.metti(pannello(masc, F, C, "vernice_carena", 0.0035, 0.004, passo=0.011, fori=[fin], fondo=0.024, zone=[(z, "vernice_fascia"), (z * [-1, 1], "vernice_fascia")]))
    vasca(masc, F, fin, 0.045, "plastica_nera", fondo_scala=0.82, direzione=(1, 0, -0.1), lontano="luce_anteriore")
    x = lambda q: float(proietta(masc, F, [[0, q]])[0, 0])
    for q in (0.952, 0.890):
        modulo_led((x(q) - 0.012, 0, q), (1, 0, -0.03), 0.0225, 0.024)
    for l in (1, -1):
        P = proietta(masc, F, np.array([(0.028 * l, 0.982), (0.0335 * l, 0.930), (0.028 * l, 0.860)])) - v3(0.006, 0, 0)
        O.metti(tubo(P, 0.0024, "luce_anteriore", 6, passo=0.012), lod=1)
    O.metti(pannello(masc, F, fin, "vetro_faro", 0.001, 0.001, 0.0015, 0.012, retro=False, alza=-0.0008), lod=1)
    O.metti(scritta(masc, F, "690", (0, 1.030), 0.036, "scritte", destra=(1, 0)), lod=1)
    O.metti(scritta(masc, F, "MRW", (0, 1.078), 0.013, "scritte", destra=(1, 0), largo=1.15), lod=0)
    attacchi_mascherina(masc)
    strumentino()
    frecce_davanti((1.285, 0.160, 0.900))
    parafango_alto([(1.095, 0.700, 0.046, 0.018), (1.150, 0.738, 0.058, 0.028), (1.220, 0.768, 0.070, 0.034), (1.300, 0.785, 0.076, 0.032), (1.400, 0.790, 0.072, 0.026), (1.480, 0.784, 0.062, 0.019), (1.540, 0.772, 0.045, 0.012), (1.575, 0.762, 0.022, 0.005)],
                   "vernice_carena", "vernice_fascia", 1.44)


# --- convogliatori, fianchetti e coda
_YC = tabella([0.68, 0.78, 0.88, 0.98, 1.08, 1.18], [0.56, 0.68, 0.80, 0.90, 1.00], [[0.118, 0.120, 0.118, 0.114, 0.10], [0.128, 0.130, 0.130, 0.124, 0.106], [0.138, 0.146, 0.146, 0.136, 0.114], [0.150, 0.166, 0.168, 0.154, 0.122], [0.158, 0.180, 0.184, 0.170, 0.136], [0.160, 0.180, 0.186, 0.172, 0.144]])
_LC = curva([(0.70, 0.868), (0.86, 0.842), (1.00, 0.800), (1.20, 0.775)])


def conv(P):
    x, z = P[:, 0], P[:, 2]
    d = z - _LC(x)
    e = z - (0.700 + (x - 1.0) * 0.55)
    return np.abs(P[:, 1]) - _YC(x, z) - 0.008 * (1 - liscio((d + 0.004) / 0.010)) * liscio((x - 0.70) / 0.08) + 0.007 * (1 - liscio((e + 0.004) / 0.010)) * liscio((x - 0.90) / 0.05)


_SAGF = Sagoma(tondo([(0.700, 0.905, 0.01), (0.400, 0.900, 0.05), (0.120, 0.930, 0.05), (-0.150, 0.985, 0.05), (-0.330, 1.022, 0.010), (-0.345, 0.998, 0.010), (-0.200, 0.930, 0.05), (0.100, 0.850, 0.08), (0.330, 0.770, 0.08), (0.440, 0.640, 0.05), (0.560, 0.560, 0.02), (0.620, 0.580, 0.02), (0.690, 0.700, 0.05)], 0.03), 0.004, 0.15)
_WF = tabella([-0.35, -0.20, 0.0, 0.20, 0.42, 0.58, 0.70], [0.56, 0.70, 0.82, 0.92, 1.02], [[0.04, 0.04, 0.042, 0.046, 0.044], [0.05, 0.06, 0.066, 0.070, 0.066], [0.075, 0.084, 0.088, 0.090, 0.084], [0.100, 0.108, 0.108, 0.104, 0.095], [0.128, 0.132, 0.124, 0.112, 0.10], [0.137, 0.137, 0.126, 0.110, 0.10], [0.136, 0.136, 0.124, 0.110, 0.10]])


def fian(P):
    d = P[:, 2] - (0.905 - 0.16 * P[:, 0] + 0.10 * np.clip(-P[:, 0], 0, 1))
    return cuscino(P, _SAGF, lambda x, z: _WF(x, z) - 0.008 * (1 - liscio((d + 0.045) / 0.012)) * liscio((0.55 - x) / 0.15), 0.014)


def plastiche():
    carene_serbatoio()
    x = np.linspace(0.71, 1.18, 40)
    C = tondo([(0.700, 0.898, 0.012), (0.800, 0.938, 0.08), (0.930, 0.985, 0.08), (1.060, 1.000, 0.05), (1.150, 0.975, 0.02), (1.186, 0.900, 0.03), (1.160, 0.800, 0.05), (1.070, 0.610, 0.03), (1.010, 0.545, 0.012), (0.972, 0.600, 0.04), (0.930, 0.690, 0.06), (0.850, 0.752, 0.06), (0.735, 0.806, 0.03), (0.700, 0.850, 0.012)], 0.03)
    sf = tondo([(0.845, 0.822, 0.008), (0.960, 0.785, 0.010), (0.985, 0.720, 0.012), (0.945, 0.735, 0.02)], 0.01)
    xx = np.linspace(0.65, 1.25, 30)
    z = np.vstack([np.column_stack([xx, _LC(xx) - 0.006]), [(1.25, 0.50), (0.65, 0.50)]])
    fiancata(conv, C, passo=0.014, bordo=0.004, fori=[sf], pieghe=[np.column_stack([x, _LC(x)]), np.column_stack([x[20:], 0.700 + (x[20:] - 1.0) * 0.55])], zone=[(z, "vernice_fascia")])
    scritte_lati(conv, "690", (1.030, 0.888), 0.058, "scritte", largo=1.1, angolo=5, alza=0.0014)
    scritte_lati(conv, "MRW", (1.092, 0.735), 0.024, "scritte_bianche", largo=1.15, angolo=-6, alza=0.0014)
    viti_su(conv, [(0.735, 0.868), (1.080, 0.960), (1.020, 0.580)])
    # fianco e coda in un unico pannello
    su = morbida([(0.676, 0.890), (0.400, 0.890), (0.120, 0.918), (-0.150, 0.972), (-0.322, 1.010)], 40)
    C = np.vstack([su, tondo([(-0.334, 0.998), (-0.200, 0.940), (0.100, 0.862), (0.330, 0.780), (0.450, 0.650), (0.562, 0.572), (0.610, 0.590), (0.676, 0.712)], 0.014, 5)])
    x = np.linspace(-0.32, 0.52, 50)
    lp = 0.860 - 0.16 * x + 0.10 * np.clip(-x, 0, 1)
    z = np.vstack([np.column_stack([x, lp - 0.004]), [(0.44, 0.58), (0.30, 0.70), (0.05, 0.80), (-0.36, 0.90)]])
    z2 = np.array([(0.600, 0.92), (0.560, 0.74), (0.600, 0.54), (0.720, 0.54), (0.720, 0.92)])
    fiancata(fian, C, passo=0.017, bordo=0.0035, pieghe=[np.column_stack([x, lp])], zone=[(z, "vernice_fascia"), (z2, "vernice_fascia")])
    scritte_lati(fian, "690", (0.510, 0.745), 0.062, "scritte", largo=1.0, angolo=2, alza=0.0014)
    scritte_lati(fian, "SM 690", (-0.090, 0.946), 0.018, "scritte", largo=1.1, angolo=14, alza=0.0014)
    scritte_lati(fian, "GASS FACTORY", (0.180, 0.812), 0.0125, "scritte_bianche", angolo=14, alza=0.0014)
    viti_su(fian, [(0.640, 0.862), (0.570, 0.600), (0.150, 0.892)])
    chiusura_coda(fian, (0.10, -0.318), su)
    fanale(-0.330, 1.004)


def carene_serbatoio():
    con_materiali(carene.serbatoio, {"vernice_rossa": "vernice_carena"})


def chiusura_coda(fn, xs, su):
    """Parte alta della coda tra i due fianchi e sottocoda nero."""
    x = np.linspace(xs[0], xs[1], 16)
    P = proietta(fn, lato(1), np.column_stack([x, np.interp(x, su[::-1, 0], su[::-1, 1])]))
    C = np.vstack([P[:, :2], P[::-1, :2] * [1, -1]])
    C = tondo(C, 0.004, 3)
    O.metti(pannello(fn, sopra(), C, "vernice_carena", 0.003, 0.002, passo=0.018, retro=False, zone=[(np.array([(0.2, -0.016), (-0.4, -0.016), (-0.4, 0.016), (0.2, 0.016)]), "vernice_fascia")]))
    G = superficie(np.array([[(a, y, z + (0.022 if abs(y) > 0.05 else 0)) for y in (-w, -w * 0.6, 0, w * 0.6, w)] for a, z, w in ((0.335, 0.640, 0.070), (0.300, 0.730, 0.074), (0.200, 0.810, 0.076), (0.050, 0.855, 0.076), (-0.120, 0.905, 0.064), (-0.300, 0.968, 0.042))]), O.n(20, 6), O.n(10, 4))
    O.metti(guscio(G[::-1], 0.003, "plastica_nera"), lod=1)


def fanale(x, z, w=0.036):
    A = []
    for dx, k in ((0.012, 1.0), (-0.006, 1.0), (-0.014, 0.86), (-0.018, 0.55)):
        A.append([(x + dx, y * k, z + q * k) for y, q in raccorda([(-w, -0.0085), (w, -0.0085), (w * 0.8, 0.0100), (-w * 0.8, 0.0100)], 0.006, O.n(4, 2))])
    O.metti(lofto(np.array(A), "luce_stop", inverti=True, angolo=50))
