# Pezzi di carrozzeria comuni alle moto stradali: parafanghi, fari, selle, codini, parabrezza.

import math

import numpy as np

import sdf
from ciclistica import freccia
from forme import (O, TAU, Pezzo, cilindro, lastra, lofto, profilo_tondo, pulisci, raccorda, scatola, specchio, spline, strisce,
                   superficie, terna, tinta_piena, tornio, triangola, tubo, unita, v3, vite, area2, rientra)
from misure import *
from pelle import (Carta, Sagoma, adesivo, angolo_tondo, cuscino, curva, due_lati, fronte, giro_x, giro_z, lato, liscio, morbida, normale,
                   pannello, proietta, scritta, sopra, sotto, tabella, tondo)

Y = v3(0, 1, 0)


def giro_toro(c, R0, rag, fuori=0.25):
    """(arco lungo la ruota, arco attorno alla sezione): per parafanghi. arco 0 = davanti, cresce verso l'alto."""
    c = v3(c)

    def raggi(q):
        a, f = q[:, 0] / (R0 + rag), q[:, 1] / rag
        e = np.column_stack([np.cos(a), np.zeros(len(q)), np.sin(a)])
        d = e * np.cos(f)[:, None] + Y * np.sin(f)[:, None]
        return c + e * R0 + d * fuori, -d, fuori

    def inv(P):
        q = P - c
        r = np.hypot(q[:, 0], q[:, 2])
        a = np.arctan2(q[:, 2], q[:, 0])
        return np.column_stack([a * (R0 + rag), np.arctan2(q[:, 1], r - R0) * rag])
    return Carta(raggi, inv, -1)


def parafango(centro, raggio, largo, da, a, mat="vernice_carena", fianco=0.055, punta=0.035, coda=0.03, r=0.030, attacco=True, attacco_a=78, fascia=None, spig=0.012):
    """Parafango aderente alla ruota. da/a in gradi (0 = davanti, 90 = sopra). fianco = quanto scendono i lati."""
    c = v3(centro)
    R0, rag = raggio - 0.055, 0.075
    Rt = raggio + 0.014
    k = R0 + rag

    def fn(P):
        q = P - c
        rr = np.hypot(q[:, 0], q[:, 2])
        yy = np.abs(q[:, 1])
        colmo = 0.006 * np.exp(-(yy / 0.016) ** 2) * spig / 0.012                    # nervatura al centro
        return angolo_tondo(rr - Rt - colmo, yy - largo / 2 - 0.004 * liscio((rr - R0) / 0.07), r)
    ct = giro_toro(c, R0, rag)
    g = lambda x: math.radians(x) * k
    fi = math.atan2(largo / 2, Rt - fianco - R0) * rag
    mid = (da + a) / 2
    C = raccorda([(g(da) - punta, 0, 0.03), (g(da) + 0.010, fi * 0.62, 0.05), (g(da) + 0.09, fi, 0.05), (g(mid) + 0.02, fi * 1.10, 0.08), (g(a) - 0.05, fi * 0.90, 0.04), (g(a) + coda, 0, 0.05),
                  (g(a) - 0.05, -fi * 0.90, 0.04), (g(mid) + 0.02, -fi * 1.10, 0.08), (g(da) + 0.09, -fi, 0.05), (g(da) + 0.010, -fi * 0.62, 0.05)], 0.04, O.n(7, 3))
    O.metti(pannello(fn, ct, C, mat, 0.0028, 0.003, passo=0.017))
    if fascia:
        for l in (1, -1):
            f = raccorda([(g(da) + 0.02, l * fi * 0.30), (g(a) - 0.02, l * fi * 0.30), (g(a) - 0.03, l * fi * 0.42), (g(da) + 0.03, l * fi * 0.42)], 0.004, 3)
            O.metti(adesivo(fn, ct, f, fascia), lod=1)
    return fn, ct


def attacchi_parafango(punto_forcella, raggio, y=0.080):
    for l in (1, -1):
        p = v3(punto_forcella) * v3(1, l, 1)
        O.metti(vite(p, Y * l, 0.0052, rondella=True), lod=0)


# ------------------------------------------------------------------ luci

def faro_tondo(c, d, r=0.085, guscio_mat="plastica_nera", ghiera="cromo", fondo=0.105, orlo=0.008):
    """Faro classico: calotta, ghiera, parabola lucida, lampada a LED al centro, vetro bombato."""
    c, d = v3(c), unita(v3(d))
    a = np.linspace(0, math.pi / 2, O.n(9, 4))
    calotta = [(max(math.sin(t), 0) * r * 1.02, -math.cos(t) * fondo) for t in a] + [(r * 1.04, 0.004)]
    O.metti(tornio(calotta, c, d, guscio_mat, 44, angolo=60))
    O.metti(tornio(profilo_tondo([(r * 1.03, -0.006), (r * 1.09, -0.004), (r * 1.10, orlo), (r * 1.00, orlo + 0.004), (r * 0.965, orlo - 0.002), (r * 0.955, -0.004)], 0.002, 3), c, d, ghiera, 44), lod=2)
    par = [(r * 0.955, -0.002)] + [(r * 0.94 * k, -0.002 - 0.058 * (1 - k * k)) for k in np.linspace(1, 0.24, O.n(7, 3))]
    O.metti(tornio(par, c, d, "parabola", 40, angolo=60), lod=1)
    # proiettore centrale: anello, lente bombata; arco di posizione tutto attorno
    p = c - d * 0.052
    O.metti(tornio(profilo_tondo([(r * 0.40, 0.0), (r * 0.42, 0.022), (r * 0.36, 0.026), (r * 0.34, 0.012)], 0.0015, 3), p, d, "plastica_nera", 28), lod=1)
    b = np.linspace(0, math.pi / 2, O.n(7, 3))
    O.metti(tornio([(math.cos(t) * r * 0.35, 0.010 + math.sin(t) * r * 0.20) for t in b], p, d, "luce_anteriore", 26, angolo=80), lod=2)
    O.metti(tornio([(r * 0.90, -0.004), (r * 0.90, 0.001), (r * 0.80, -0.001), (r * 0.80, -0.007)], c, d, "luce_anteriore", 40, angolo=60), lod=1)
    O.metti(tubo([p + d * 0.016 + terna(d) @ v3(-r * 0.62, 0, 0), p + d * 0.016 + terna(d) @ v3(r * 0.62, 0, 0)], 0.0022, "cromo", 6), lod=0)
    v = [(r * 0.96 * math.sin(t), orlo - 0.001 + (math.cos(t) - math.cos(0.9)) * 0.030) for t in np.linspace(0.9, 0, O.n(7, 3)) * 1.0]
    v = [(r * 0.96 * math.sin(t) / math.sin(0.9), q) for t, (_, q) in zip(np.linspace(0.9, 0, len(v)), v)]
    O.metti(tornio(v, c, d, "vetro_faro", 40, angolo=70), lod=1)
    return c + d * orlo


def modulo_led(c, d, r=0.021, profondo=0.026):
    """Lente a LED con parabolina e ghiera."""
    c, d = v3(c), unita(v3(d))
    O.metti(tornio(profilo_tondo([(r * 1.22, -profondo), (r * 1.22, 0.0), (r * 1.10, 0.002), (r * 1.00, -0.010)], 0.0012, 3), c, d, "cromo", 26, angolo=40), lod=1)
    a = np.linspace(0, math.pi / 2, O.n(7, 3))
    O.metti(tornio([(math.cos(t) * r, -0.012 + math.sin(t) * r * 0.55) for t in a], c, d, "luce_anteriore", 24, angolo=80), lod=2)


def vasca(fn, carta, contorno, profondo, mat="plastica_nera", mat_fondo=None, fondo_scala=0.86, direzione=None, bordo=0.0, lontano="plastica_nera"):
    """Incavo dietro un'apertura della carrozzeria: pareti che rientrano e fondo. Da lontano (livello 2) diventa una macchia
    piatta del materiale `lontano`: cosi' i fari si vedono accesi anche a cento metri."""
    if O.lod == 2:
        return O.metti(adesivo(fn, carta, contorno, lontano, passo=0.03)), None
    C = np.asarray(contorno, float)
    C = C if area2(C) > 0 else C[::-1]
    P = proietta(fn, carta, C)
    N = normale(fn, P)
    d = unita(N.mean(axis=0)) if direzione is None else unita(v3(direzione))
    m = P.mean(axis=0)
    giri = []
    for t, k in ((0.0, 1.0), (0.25, 0.985), (1.0, fondo_scala)):
        giri.append(m + (P - m) * k - d * (profondo * t + bordo))
    A = np.array(giri)
    k = len(C)
    F = strisce(3, k)
    F = F if carta.segno > 0 else F[:, ::-1]
    O.metti(pulisci(Pezzo(A.reshape(-1, 3), F, mat, None, None, 40)), lod=1)
    q, tri = triangola([carta.inv(P)])
    f = giri[-1][:len(q)] if len(q) == k else None
    if f is not None:
        O.metti(Pezzo(f, tri if carta.segno > 0 else tri[:, ::-1], mat_fondo or mat, None, None, 50), lod=1)
    return giri[-1], d


def nastro(fn, carta, linea, largo, mat, alza=0.0, spesso=0.004, lod=1):
    """Fascetta luminosa o modanatura che segue la forma lungo una linea della carta."""
    P = proietta(fn, carta, morbida(linea, O.n(40, 8)))
    N = normale(fn, P)
    T = unita(np.gradient(P, axis=0))
    S = np.cross(N, T)
    A = np.array([[p + n * (alza + spesso * h) + s * largo * w for h, w in ((-0.5, -0.5), (0.8, -0.42), (1.0, 0), (0.8, 0.42), (-0.5, 0.5))] for p, n, s in zip(P, N, S)])
    v = np.cross(A[0, 1] - A[0, 0], A[-1, 0] - A[0, 0]) @ (A[0, 0] - A[0].mean(axis=0))
    O.metti(lofto(A, mat, inverti=v < 0, angolo=50), lod=lod)


# ------------------------------------------------------------------ sella

def sella(sag_punti, largo, r=0.030, mat="sella", cuciture=(), filo="filo", passo=0.018, bordo=True, r_ang=0.02, taglio=None):
    """Imbottitura: forma piena dalla sagoma di lato e dalla larghezza, con cuciture vere. cuciture = quote x."""
    C = tondo(sag_punti, r_ang, 7)
    sag = Sagoma(C, 0.004, 0.12)
    fn = lambda P: cuscino(P, sag, largo, r)
    lo = np.array([C[:, 0].min() - 0.012, -0.20, C[:, 1].min() - 0.012])
    hi = np.array([C[:, 0].max() + 0.012, 0.20, C[:, 1].max() + 0.012])
    p = sdf.fondi(fn, lo, hi, 0.0065, 3400, mat, organico=True, simmetrico=True)
    O.metti(p)
    for x in cuciture:
        # taglio trasversale: una costura che segue la superficie da un lato all'altro
        a = np.linspace(-0.10, 1.10, O.n(40, 10)) * math.pi
        z0, y1 = sag_punti_medio(C, x), 0.2
        o = np.column_stack([np.full(len(a), x), np.zeros(len(a)), np.full(len(a), z0)])
        d = np.column_stack([np.zeros(len(a)), np.cos(a), np.sin(a)])
        ca = Carta(lambda q, o=o, d=d: (o + d * y1, -d, y1), None, 1)
        P = proietta(fn, ca, np.zeros((len(a), 2)))
        O.metti(tubo(P + d * 0.0003, 0.0013, filo, 5, morbido=False), lod=0)
    return fn, sag


def sag_punti_medio(C, x):
    from forme import dentro
    z = np.linspace(C[:, 1].min(), C[:, 1].max(), 60)
    ok = dentro(np.column_stack([np.full(60, x), z]), C)
    return float(z[ok].mean()) if ok.any() else float(C[:, 1].mean())


def filo_su(fn, carta, linea, mat="filo", r=0.0013, specchia=True, lod=0):
    P = proietta(fn, carta, morbida(linea, O.n(60, 12)))
    p = tubo(P + normale(fn, P) * 0.0003, r, mat, 5, morbido=False)
    O.metti(p, lod)
    if specchia:
        O.metti(specchio(p), lod)


def viti_su(fn, punti, r=0.0048, y0=0.6, mat="acciaio"):
    """Viti a brugola con rondella appoggiate sul fianco (tutti e due i lati)."""
    for l in (1, -1):
        c = lato(l, y0)
        P = proietta(fn, c, np.array(punti))
        for p, n in zip(P, normale(fn, P)):
            O.metti(vite(p, n, r, mat, rondella=True), lod=0)


def fiancata(fn, C, mat="vernice_carena", y0=0.6, **k):
    p = pannello(fn, lato(1, y0), C, mat, **k)
    lod = k.pop("lod", 2)
    O.metti(p, lod)
    O.metti(specchio(p), lod)
    return p


def adesivi_lati(fn, C, mat="vernice_fascia", y0=0.6, lod=2, **k):
    p = adesivo(fn, lato(1, y0), C, mat, **k)
    O.metti(p, lod)
    O.metti(specchio(p), lod)


def scritte_lati(fn, testo, dove, alto, mat="scritte", y0=0.6, angolo=0.0, lod=1, **k):
    for l in (1, -1):
        O.metti(scritta(fn, lato(l, y0), testo, dove, alto, mat, angolo=angolo * -l, destra=(-l, 0), **k), lod)


def linea_lati(fn, linea, mat, r=0.002, lod=0, y0=0.6):
    filo_su(fn, lato(1, y0), linea, mat, r, lod=lod)


def fascia_tra(alta, bassa, n=40):
    """Contorno chiuso tra due linee morbide (stesso verso)."""
    return np.vstack([morbida(alta, n), morbida(bassa, n)[::-1]])


def cavo(P, r=0.0031, mat="plastica_nera", lod=1):
    O.metti(tubo([v3(p) for p in P], r, mat, 8), lod)
