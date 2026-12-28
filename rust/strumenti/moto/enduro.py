# MRW Enduro 450: ruote da 21 e 18 con tasselli, blu e bianca, parafanghi alti, numero 45.
import meccanica as me
from fuoristrada import *
from pelle import *
from sm690 import chiusura_coda, fanale

NOME = "MRW Enduro 450"
GOMME = (0.092, 0.120)
GRAFICA = dict(targa="0045", motore=("MRW", "450 4T"), silenziatore=("GASS", "ENDURO"), accento=(70, 120, 230))
BLU = (0.010, 0.036, 0.200)
MATERIALI = {
    "vernice_carena": dict(colore=BLU, ruvido=0.34, vernice=0.7, vernice_ruvida=0.08),
    "vernice_fascia": dict(colore=(0.80, 0.80, 0.79), ruvido=0.34, vernice=0.7, vernice_ruvida=0.08),
    "vernice_telaio": dict(colore=(0.062, 0.065, 0.074), metallo=0.45, ruvido=0.38, vernice=0.4, vernice_ruvida=0.10),
    "vernice_rossa": dict(colore=BLU, ruvido=0.36, vernice=0.6),
    "alluminio_rosso": dict(colore=(0.02, 0.09, 0.42), metallo=0.9, ruvido=0.30),
    "mozzo": dict(colore=(0.02, 0.09, 0.42), metallo=0.9, ruvido=0.32),
    "cerchio": dict(colore=(0.030, 0.030, 0.033), metallo=0.7, ruvido=0.32),
    "filo_rosso": dict(colore=(0.04, 0.16, 0.55), ruvido=0.7),
}
GARAGE = {
    "nota": "nella 0.18.0 il garage fa scegliere solo il veicolo; colori come in moto_modelli.js, voce per voce",
    "colori": {"telaio": ["vernice_telaio"], "carena": ["vernice_carena", "vernice_rossa"], "grafica": ["vernice_fascia", "scritte"], "sella": ["sella"], "cerchi": ["cerchio"], "forcella": ["oro_anodizzato"]},
    "pezzi_staccabili": {"silenziatore": "scarico finale", "specchi": "specchietti", "paramani": "paramani", "portatarga": "portatarga con targa e frecce dietro", "ruota_davanti": "ruota", "ruota_dietro": "ruota"},
}
POSA = dict(busto=0, schiena=-2, testa=0, polso=0, piede=0)
SA, SB = v3(0.300, -0.150, 0.690), v3(-0.115, -0.158, 0.842)
PUNTI = dict(faro=(1.388, 0, 0.955), stop=(-0.420, 0, 1.012), targa=(-0.470, 0, 0.800), frecce_d=(1.285, 0.160, 0.955), frecce_p=(-0.470, 0.062, 0.900),
             scarichi=lambda: [(SB + unita(SB - SA) * 0.028, SB - SA)], sterzo=42.0, corsa=(0.26, 0.26))


def gomma_tasselli(centro, raggio, larghezza, cerchio_l, passi_n, rc=cic.RC, *_):
    """Gomma da fuoristrada: carcassa liscia e file di tasselli smussati."""
    c = v3(centro)
    alto = 0.0125
    f, T, fianco = cic._profilo_gomma(raggio - alto, larghezza - 0.008, cerchio_l, rc)
    q, lod = O.q, O.lod
    k = {0: 13, 1: 7, 2: 5}[lod]
    t = np.linspace(-T, T, k)
    y, r, _, _ = f(t)
    if lod:
        r = r + alto * 0.75
    ff = fianco[1:] if lod < 2 else fianco[3::3]
    prof = [(b, -a) for a, b in reversed(ff)] + list(zip(r, y)) + [(b, a) for a, b in ff]
    O.q = 1.0
    p = tornio(prof, c, Y, "gomma", {0: 72, 1: 36, 2: 18}[lod], angolo=60)
    O.q = q
    fuori = [p]
    if lod == 2:
        return fuori
    n = {0: 40, 1: 26}[lod]
    V, F = [], []

    def blocco(a, t0, la, lt, h, storto=0.0, fondo_k=1.16):
        idx = sum(map(len, V))
        P = []
        for hh, s in ((-0.002, fondo_k), (h * 0.80, 1.0), (h, 0.86)):
            for u, w in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                tt = np.clip(t0 + w * lt / 2 * s, -T * 1.12, T * 1.12)
                aa = a + (u * la / 2 * s + storto * w * lt / 2) / raggio
                yy, rr, ny, nr = f(np.array(tt))
                yy, rr = yy + ny * hh, rr + nr * hh
                P.append(c + v3(math.cos(aa) * rr, yy, math.sin(aa) * rr))
        V.append(np.array(P))
        for g in (0, 4):
            for i in range(4):
                j = (i + 1) % 4
                F.append([idx + g + i, idx + g + j, idx + g + 4 + j])
                F.append([idx + g + i, idx + g + 4 + j, idx + g + 4 + i])
        F.append([idx + 8, idx + 9, idx + 10])
        F.append([idx + 8, idx + 10, idx + 11])
    for i in range(n):
        a = i / n * TAU
        p_ = TAU / n
        if i % 2:
            blocco(a, 0.0, 0.021, T * 0.44, alto)
            for l in (1, -1):
                blocco(a + p_ * 0.15, l * T * 0.60, 0.022, T * 0.34, alto, 0.25 * l)
        else:
            for l in (1, -1):
                blocco(a, l * T * 0.26, 0.021, T * 0.34, alto, -0.18 * l)
                blocco(a, l * T * 0.92, 0.026, T * 0.28, alto * 0.92)
    V_, F_ = np.concatenate(V), np.array(F)
    m = (V_[F_].mean(axis=1) - c)
    s = np.sum(np.cross(V_[F_[:, 1]] - V_[F_[:, 0]], V_[F_[:, 2]] - V_[F_[:, 0]]) * m, axis=1)
    if s[-1] < 0:
        F_ = F_[:, ::-1]
    fuori.append(Pezzo(V_, F_, "gomma", None, None, 30))
    if lod == 0:
        gg = fianco[::-1]
        y_f = lambda r_: np.interp(r_, [b for _, b in gg], [a for a, _ in gg])
        for l in (1, -1):
            fuori += cic.scritta_gomma("MRW  ENDURO", c, l, rc + 0.028, 0.0125, y_f, (math.pi / 2, -math.pi / 2))
    return fuori


def costruisci():
    with O.nodo("ruota_davanti"):
        cic.ruota(DAVANTI, R_DAV + ALZA, 0.092, 0.052, 17, True, rc=0.2755, fa_gomma=gomma_tasselli, filetto=False)
    with O.nodo("ruota_dietro"):
        cic.ruota(DIETRO, R_DIE + ALZA, 0.120, 0.070, 17, False, rc=0.2375, fa_gomma=gomma_tasselli, filetto=False)
    with O.nodo("catena"):
        cic.catena()
    with O.nodo("forcellone"):
        cic.forcellone()
    with O.nodo("forcella_bassa"):
        con_materiali(cic.forcella_bassa, {"vernice_grafica": "vernice_carena"})
    with O.nodo("sterzo"):
        con_materiali(lambda: cic.sterzo(davanti, leve), {"vernice_grafica": "plastica_nera"})
    specchi_e_paramani("vernice_carena")
    with O.nodo("telaio"):
        mot.telaio()
        mot.motore()
        mot.radiatori()
        mot.ammortizzatore(molla="vernice_fascia")
        i = len(O.pezzi)
        mot.scarico(doppio=False)
        O.pezzi[i:] = [p for p in O.pezzi[i:] if p.V[:, 0].max() >= 0.345]
        mot.pedane()
        plastiche()
        carene.sella()
        paramotore()
    with O.nodo("silenziatore"):
        me.silenziatore(SA, SB, 0.050, 0.058, 2.1, "alluminio_spazzolato", "alluminio_nero", uscita=0.016)
        O.metti(tubo([(0.090, -0.128, 0.835), (0.100, -0.100, 0.870)], 1.0, "alluminio_nero", sezione=raccorda([(-0.002, -0.013), (0.002, -0.013), (0.002, 0.013), (-0.002, 0.013)], 0.001, 2), su=(0, 1, 0)), lod=1)
    with O.nodo("portatarga"):
        me.portatarga((-0.365, 0, 0.965), (-0.470, 0, 0.800), 20)


def paramotore():
    """Piastra spessa sotto il motore con fori di alleggerimento e fianchi rialzati."""
    C = [[(x, y * w, z) for y, z in ((-0.132, zz + 0.085 * h), (-0.120, zz + 0.025 * h), (-0.085, zz), (0.085, zz), (0.120, zz + 0.025 * h), (0.132, zz + 0.085 * h))]
         for x, zz, w, h in ((0.610, 0.186, 0.96, 0.7), (0.700, 0.168, 1.0, 0.9), (0.800, 0.160, 1.0, 1.0), (0.930, 0.172, 1.0, 1.0), (1.020, 0.226, 0.94, 0.9), (1.075, 0.316, 0.78, 0.7), (1.104, 0.410, 0.60, 0.5))]
    G = superficie(np.array(C), O.n(18, 5), O.n(18, 6))
    O.metti(guscio(G, 0.0045, "plastica_nera"), lod=1)


# --- mascherina con faro largo
_SAGM = Sagoma(tondo([(1.200, 1.110, 0.02), (1.245, 1.108, 0.02), (1.330, 1.030, 0.06), (1.396, 0.960, 0.04), (1.398, 0.905, 0.03), (1.350, 0.868, 0.03), (1.200, 0.880, 0.03), (1.150, 0.990, 0.05)], 0.03), 0.003, 0.15)
_WM = tabella([1.15, 1.24, 1.32, 1.41], [0.86, 0.92, 0.98, 1.04, 1.12], [[0.110, 0.132, 0.136, 0.118, 0.080], [0.105, 0.130, 0.134, 0.112, 0.066], [0.088, 0.112, 0.112, 0.088, 0.05], [0.060, 0.080, 0.074, 0.05, 0.03]])
masc = lambda P: cuscino(P, _SAGM, _WM, 0.026)


def davanti():
    F = fronte(1.8, 1.0)
    C = tondo([(0.046, 1.106, 0.02), (0.084, 1.045, 0.03), (0.126, 0.985, 0.02), (0.122, 0.912, 0.03), (0.072, 0.874, 0.02), (-0.072, 0.874, 0.02), (-0.122, 0.912, 0.03), (-0.126, 0.985, 0.02), (-0.084, 1.045, 0.03), (-0.046, 1.106, 0.02)], 0.02)
    fin = tondo([(0.074, 0.980, 0.014), (0.080, 0.932, 0.018), (0.048, 0.896, 0.016), (-0.048, 0.896, 0.016), (-0.080, 0.932, 0.018), (-0.074, 0.980, 0.014)], 0.014, 6)
    z = np.array([(-0.2, 0.995), (0.2, 0.995), (0.2, 1.2), (-0.2, 1.2)])
    O.metti(pannello(masc, F, C, "vernice_carena", 0.0035, 0.004, passo=0.011, fori=[fin], fondo=0.024, zone=[(z, "vernice_fascia")]))
    vasca(masc, F, fin, 0.050, "parabola", mat_fondo="plastica_nera", fondo_scala=0.72, direzione=(1, 0, -0.1), lontano="luce_anteriore")
    x = lambda q: float(proietta(masc, F, [[0, q]])[0, 0])
    modulo_led((x(0.938) - 0.014, 0, 0.938), (1, 0, -0.03), 0.0290, 0.030)
    for l in (1, -1):
        P = proietta(masc, F, np.array([(0.042 * l, 0.970), (0.066 * l, 0.966), (0.071 * l, 0.934), (0.050 * l, 0.906)])) - v3(0.006, 0, 0)
        O.metti(tubo(P, 0.0026, "luce_anteriore", 6, passo=0.012), lod=1)
    O.metti(pannello(masc, F, fin, "vetro_faro", 0.001, 0.001, 0.0015, 0.012, retro=False, alza=-0.0008), lod=1)
    O.metti(scritta(masc, F, "45", (0, 1.042), 0.050, "scritte_nere", destra=(1, 0)), lod=1)
    attacchi_mascherina(masc)
    strumentino()
    frecce_davanti((1.285, 0.160, 0.955))
    parafango_alto([(1.060, 0.735, 0.042, 0.016), (1.130, 0.792, 0.056, 0.026), (1.210, 0.828, 0.068, 0.032), (1.300, 0.845, 0.075, 0.032), (1.420, 0.850, 0.072, 0.026), (1.540, 0.838, 0.064, 0.020), (1.640, 0.820, 0.052, 0.014), (1.700, 0.806, 0.034, 0.008), (1.725, 0.799, 0.016, 0.004)],
                   "vernice_fascia", "vernice_carena", 1.55, z_piastra=0.838)


_YC = tabella([0.68, 0.78, 0.88, 0.98, 1.08, 1.18], [0.60, 0.70, 0.80, 0.90, 1.00], [[0.116, 0.118, 0.117, 0.113, 0.10], [0.126, 0.130, 0.130, 0.122, 0.104], [0.134, 0.146, 0.148, 0.134, 0.110], [0.146, 0.164, 0.170, 0.152, 0.120], [0.154, 0.176, 0.184, 0.168, 0.134], [0.156, 0.176, 0.184, 0.170, 0.142]])
_LC = curva([(0.70, 0.858), (0.84, 0.872), (1.00, 0.888), (1.20, 0.930)])


def conv(P):
    x, z = P[:, 0], P[:, 2]
    d = z - _LC(x)
    return np.abs(P[:, 1]) - _YC(x, z) + 0.008 * liscio((d + 0.004) / 0.010) * liscio((x - 0.72) / 0.08)


_SAGF = Sagoma(tondo([(0.700, 0.905, 0.01), (0.400, 0.900, 0.05), (0.120, 0.920, 0.05), (-0.150, 0.975, 0.08), (-0.420, 1.028, 0.010), (-0.436, 1.006, 0.010), (-0.250, 0.945, 0.05), (0.050, 0.865, 0.06), (0.240, 0.780, 0.05), (0.330, 0.700, 0.04), (0.480, 0.660, 0.05), (0.560, 0.560, 0.02), (0.620, 0.580, 0.02), (0.690, 0.700, 0.05)], 0.03), 0.004, 0.15)
_WF = tabella([-0.44, -0.25, 0.0, 0.20, 0.42, 0.58, 0.70], [0.56, 0.70, 0.82, 0.92, 1.02], [[0.045, 0.048, 0.050, 0.052, 0.048], [0.06, 0.068, 0.072, 0.075, 0.070], [0.080, 0.090, 0.094, 0.094, 0.086], [0.105, 0.112, 0.112, 0.105, 0.095], [0.128, 0.134, 0.126, 0.112, 0.10], [0.137, 0.137, 0.126, 0.110, 0.10], [0.136, 0.136, 0.124, 0.110, 0.10]])
fian = lambda P: cuscino(P, _SAGF, _WF, 0.016)


def plastiche():
    con_materiali(carene.serbatoio, {"vernice_rossa": "plastica_nera"})
    x = np.linspace(0.72, 1.18, 40)
    C = tondo([(0.695, 0.893, 0.012), (0.800, 0.932, 0.08), (0.930, 0.980, 0.08), (1.060, 0.996, 0.05), (1.148, 0.990, 0.02), (1.184, 0.930, 0.02), (1.150, 0.830, 0.05), (1.080, 0.680, 0.05), (1.040, 0.620, 0.015), (0.985, 0.655, 0.04), (0.900, 0.735, 0.05), (0.760, 0.800, 0.05), (0.695, 0.845, 0.012)], 0.03)
    xx = np.linspace(0.65, 1.25, 30)
    z = np.vstack([np.column_stack([xx, _LC(xx) + 0.006]), [(1.25, 1.10), (0.65, 1.10)]])
    z3 = np.array([(0.940, 0.60), (0.985, 0.745), (1.20, 0.862), (1.20, 0.850), (1.005, 0.742), (0.965, 0.60)])
    fiancata(conv, C, passo=0.014, pieghe=[np.column_stack([x, _LC(x)])], zone=[(z, "vernice_fascia"), (z3, "vernice_fascia")])
    scritte_lati(conv, "MRW", (0.935, 0.822), 0.046, "scritte", largo=1.15, angolo=5, alza=0.0014)
    scritte_lati(conv, "ENDURO", (1.055, 0.932), 0.021, "scritte_nere", largo=1.1, angolo=10, alza=0.0014)
    viti_su(conv, [(0.735, 0.868), (1.090, 0.965), (1.045, 0.650)])
    su = morbida([(0.676, 0.890), (0.400, 0.890), (0.120, 0.908), (-0.150, 0.962), (-0.415, 1.016)], 40)
    C = np.vstack([su, tondo([(-0.424, 1.006), (-0.250, 0.955), (0.050, 0.875), (0.240, 0.790), (0.340, 0.712), (0.485, 0.672), (0.562, 0.572), (0.610, 0.590), (0.676, 0.712)], 0.014, 5)])
    tab = np.array([(0.115, 0.95), (0.130, 0.84), (0.300, 0.70), (0.520, 0.60), (0.575, 0.60), (0.590, 0.95)])
    fiancata(fian, C, passo=0.017, bordo=0.0035, zone=[(tab, "vernice_fascia")])
    scritte_lati(fian, "45", (0.415, 0.798), 0.094, "scritte_nere", largo=1.0, angolo=2, alza=0.0014)
    scritte_lati(fian, "MRW 450", (-0.105, 0.930), 0.020, "scritte", largo=1.1, angolo=14, alza=0.0014)
    viti_su(fian, [(0.640, 0.862), (0.570, 0.600), (0.090, 0.888)])
    chiusura_coda(fian, (0.10, -0.410), su)
    fanale(-0.420, 1.012)
