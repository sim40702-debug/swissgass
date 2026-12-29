# Il pilota: corpo in tuta di pelle, guanti, stivali e casco, con scheletro.
#
# Le forme sono "fuse" (sdf.py); colori, cuciture, pieghe, pannelli elastici e protezioni sono calcolati punto per punto
# e cotti in un atlante unico: colore, normali, ORM (R = ombra nelle fessure, G = ruvidita', B = metallo).

import math
import sys

import bpy
import numpy as np
from PIL import Image
from scipy import ndimage

import finitura
import foglio
import sdf
from forme import O, Pezzo, guscio, officina, raccorda, spline, superficie, terna, tornio, tubo, unita, v3, giro, lofto, vite, unisci
from foglio import direzione, zone
from glb import Glb, dir_gioco, nel_gioco, quaternione
from misure import *

LATO = 2048
Y = v3(0, 1, 0)

# ------------------------------------------------------------------ scheletro (lato sinistro; il destro e' specchiato)

BAC = v3(0.503, 0, 1.030)
C1, C2, C3 = v3(0.502, 0, 1.085), v3(0.527, 0, 1.205), v3(0.584, 0, 1.330)
COLLO, TESTA, CIMA = v3(0.708, 0, 1.485), v3(0.764, 0, 1.562), v3(0.810, 0, 1.780)
CLAV, SPALLA = v3(0.716, 0.028, 1.448), v3(0.702, 0.198, 1.428)
ANCA, CAVIGLIA = v3(0.513, 0.092, 1.020), v3(0.512, 0.208, 0.498)
PALLA, PUNTA = v3(0.652, 0.216, 0.424), v3(0.722, 0.218, 0.418)
L_BRACCIO, L_AVAMB, L_COSCIA, L_STINCO = 0.295, 0.262, 0.445, 0.442
D_MAN = unita(v3(-0.03, 1, 0.02))                          # asse della manopola sinistra (verso fuori)
F_MAN = unita(v3(1, 0, 0) - D_MAN * D_MAN[0])
U_MAN = np.cross(F_MAN, D_MAN)
POLSO = MANOPOLA - F_MAN * 0.080 + U_MAN * 0.026 - D_MAN * 0.004
NOCCHE = MANOPOLA + U_MAN * 0.040


def rampa(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def due_ossa(a, c, l1, l2, verso):
    """Posizione del gomito o del ginocchio (triangolo di lati l1, l2) piegato verso `verso`."""
    d = c - a
    L = min(np.linalg.norm(d), l1 + l2 - 1e-4)
    d = d / np.linalg.norm(d)
    x = (l1 * l1 - l2 * l2 + L * L) / (2 * L)
    h = math.sqrt(max(l1 * l1 - x * x, 0))
    v = v3(verso)
    v = unita(v - d * np.dot(v, d))
    return a + d * x + v * h


GOMITO = due_ossa(SPALLA, POLSO, L_BRACCIO, L_AVAMB, (-0.25, 1.0, -0.42))
GINOCCHIO = due_ossa(ANCA, CAVIGLIA, L_COSCIA, L_STINCO, (1.0, 0.10, 0.10))
GINOCCHIO = GINOCCHIO + v3(0, 0.0, 0)


def sp(p, l):
    return v3(p) * v3(1, l, 1)


def ossa():
    """nome: (padre, inizio, fine)"""
    r = {"bacino": (None, BAC, C1), "colonna_1": ("bacino", C1, C2), "colonna_2": ("colonna_1", C2, C3), "colonna_3": ("colonna_2", C3, COLLO),
         "collo": ("colonna_3", COLLO, TESTA), "testa": ("collo", TESTA, CIMA)}
    for s, l in (("s", 1), ("d", -1)):
        r["clavicola_" + s] = ("colonna_3", sp(CLAV, l), sp(SPALLA, l))
        r["braccio_" + s] = ("clavicola_" + s, sp(SPALLA, l), sp(GOMITO, l))
        r["avambraccio_" + s] = ("braccio_" + s, sp(GOMITO, l), sp(POLSO, l))
        r["mano_" + s] = ("avambraccio_" + s, sp(POLSO, l), sp(NOCCHE, l))
        r["coscia_" + s] = ("bacino", sp(ANCA, l), sp(GINOCCHIO, l))
        r["stinco_" + s] = ("coscia_" + s, sp(GINOCCHIO, l), sp(CAVIGLIA, l))
        r["piede_" + s] = ("stinco_" + s, sp(CAVIGLIA, l), sp(PALLA, l))
        r["punta_" + s] = ("piede_" + s, sp(PALLA, l), sp(PUNTA, l))
    return r


def assi_osso(nome):
    """Colonne x, y, z dell'osso: y verso l'osso figlio, x = cerniera (rotazione positiva = piega di piu')."""
    _, a, b = ossa()[nome]
    y = unita(b - a)
    l = -1 if nome.endswith("_d") else 1
    if nome[:-2] in ("braccio", "avambraccio", "mano"):
        x = np.cross(sp(GOMITO - SPALLA, l), sp(POLSO - GOMITO, l))
    elif nome[:-2] in ("coscia", "stinco"):
        x = np.cross(sp(GINOCCHIO - ANCA, l), sp(CAVIGLIA - GINOCCHIO, l))
    else:
        x = Y                                        # busto, testa, piedi: positivo = in avanti / in giu'
    x = unita(x - y * np.dot(x, y))
    return np.stack([x, y, np.cross(x, y)], 1)


# ------------------------------------------------------------------ forma del corpo

SU_B = unita(COLLO - BAC)                              # verso l'alto lungo il busto
AV_B = v3(SU_B[2], 0, -SU_B[0])
R_B = np.stack([AV_B, Y, SU_B], 1)


def corpo_tronco(P):
    e, c, k = sdf.ellissoide, sdf.capsula, sdf.unione
    r1 = np.stack([AV_B, Y, SU_B], 1)
    d = e(P, (0.502, 0, 1.062), (0.112, 0.158, 0.116))
    for l in (1, -1):
        d = k(d, e(P, (0.462, 0.072 * l, 1.030), (0.080, 0.088, 0.086)), 0.06)                 # glutei
    d = k(d, e(P, (0.518, 0, 1.135), (0.114, 0.157, 0.105), r1), 0.06)                           # fianchi
    d = k(d, e(P, (0.545, 0, 1.205), (0.113, 0.161, 0.135), r1), 0.06)                           # pancia e vita
    d = k(d, e(P, (0.612, 0, 1.330), (0.120, 0.172, 0.165), r1), 0.05)                           # costato
    for l in (1, -1):
        d = k(d, e(P, (0.674, 0.070 * l, 1.372), (0.050, 0.094, 0.086), r1), 0.06)               # petto, largo e piatto
        d = k(d, e(P, (0.590, 0.096 * l, 1.395), (0.078, 0.098, 0.115), r1), 0.05)               # scapole e dorsali
        d = k(d, c(P, (0.698, 0.030 * l, 1.468), (0.702, 0.158 * l, 1.448), 0.060, 0.060), 0.05) # trapezi
    d = k(d, e(P, (0.606, 0, 1.448), (0.078, 0.078, 0.108), r1 @ giro((0, 1, 0), 10)), 0.035)    # gobbetta aerodinamica
    d = k(d, sdf.capsula_s(P, (0.704, 0, 1.462), (0.752, 0, 1.545), 0.070, 0.064, (0, 1, 0), 1.06), 0.03)    # collo
    d = np.maximum(d, -(sdf.disco(P, COLLO + (TESTA - COLLO) * 0.62, COLLO + (TESTA - COLLO) * 2.4, 0.052, 0.004)))   # colletto aperto
    return d


def corpo_braccio(P, l):
    s, g, w = sp(SPALLA, l), sp(GOMITO, l), sp(POLSO, l)
    k = sdf.unione
    su = unita(g - s)
    fuori = unita(v3(0, l, 0) - su * su[1] * l)
    d = sdf.capsula(P, s + su * 0.01, g, 0.0650, 0.0510)
    d = k(d, sdf.ellissoide(P, s + su * 0.045 + fuori * 0.010 + v3(0, 0, 0.006), (0.068, 0.066, 0.080)), 0.03)       # deltoide
    d = k(d, sdf.ellissoide(P, s + su * 0.155 + v3(0.012, 0, 0), (0.052, 0.050, 0.075), terna(su)), 0.03)             # bicipite
    d = k(d, sdf.capsula(P, g, g + (w - g) * 0.45, 0.0495, 0.0505), 0.025)
    d = k(d, sdf.capsula(P, g + (w - g) * 0.45, w, 0.0500, 0.0340), 0.025)
    est = unita(unita(g - s) - unita(w - g))                                                                            # punta del gomito
    d = k(d, sdf.ellissoide(P, g + est * 0.018, (0.034, 0.040, 0.044), terna(est)), 0.018)                              # protezione gomito
    d = k(d, sdf.ellissoide(P, s + fuori * 0.032 + v3(-0.004, 0, 0.006), (0.050, 0.042, 0.052)), 0.016)                 # coppa spalla
    return d


def corpo_gamba(P, l):
    a, g, c = sp(ANCA, l), sp(GINOCCHIO, l), sp(CAVIGLIA, l)
    k = sdf.unione
    t = unita(g - a)
    s = unita(c - g)
    av = unita(v3(0, 0, 1) - t * t[2])
    d = sdf.capsula(P, a, g, 0.0890, 0.0600)
    d = k(d, sdf.ellissoide(P, a + t * 0.20 + av * 0.012, (0.076, 0.082, 0.170), terna(t)), 0.04)                        # quadricipite
    d = k(d, sdf.ellissoide(P, a + t * 0.06 - av * 0.020, (0.086, 0.088, 0.120), terna(t)), 0.05)
    est = unita(t - s)
    d = k(d, sdf.ellissoide(P, g + est * 0.016 - s * -0.010, (0.052, 0.054, 0.066), terna(s)), 0.022)                    # ginocchiera
    d = k(d, sdf.capsula(P, g + s * 0.02, g + s * 0.26, 0.0600, 0.0530), 0.03)
    d = k(d, sdf.ellissoide(P, g + s * 0.120 - est * 0.016, (0.050, 0.050, 0.085), terna(s)), 0.03)                      # polpaccio
    slid = g + v3(0, 0.050 * l, 0.004) + est * 0.004
    d = k(d, sdf.ellissoide(P, slid, (0.036, 0.018, 0.044), giro((0, 1, 0), 35)), 0.006)                                 # saponetta
    return d


def corpo(P):
    d = corpo_tronco(P)
    for l in (1, -1):
        d = sdf.unione(d, corpo_braccio(P, l), 0.030)
        d = sdf.unione(d, corpo_gamba(P, l), 0.034)
    return d


def guanto(P, l):
    """Mano chiusa sulla manopola: palmo, quattro dita (l'indice sulla leva), pollice, polsino."""
    q = P * v3(1, l, 1) - MANOPOLA
    x, u, d = q @ F_MAN, q @ U_MAN, q @ D_MAN
    Q = np.stack([x, d, u], 1)                        # avanti, fuori, su
    k = sdf.unione
    p = lambda a, r: (math.cos(math.radians(a)) * r, math.sin(math.radians(a)) * r)
    c = lambda a, b, ra, rb: sdf.capsula(Q, a, b, ra, rb)
    # palmo e dorso
    m = sdf.capsula_s(Q, (-0.064, -0.002, 0.026), (-0.010, 0.0, 0.0345), 0.0150, 0.0135, (0, 1, 0), 2.45, 1.0)
    m = k(m, c((-0.055, -0.026, 0.012), (-0.026, -0.036, -0.004), 0.0185, 0.0150), 0.016)          # base del pollice
    m = k(m, c((-0.055, 0.024, 0.014), (-0.026, 0.030, 0.006), 0.0165, 0.0140), 0.016)             # taglio della mano
    dita = None
    for i, y in enumerate((-0.0330, -0.0112, 0.0106, 0.0320)):
        r = (0.0106, 0.0110, 0.0106, 0.0096)[i]
        n_ = p(98, 0.0385)
        if i == 0:
            giu = [(0.041, 0.030), (0.061, 0.010), (0.056, -0.014)]
            y2 = y - 0.004
        else:
            giu = [p(28, 0.0395), p(-42, 0.0335), p(-108, 0.0300)]
            y2 = y
        pt = [(n_[0], y * 0.98, n_[1])] + [(g[0], y2, g[1]) for g in giu]
        f = c(pt[0], pt[1], r * 1.08, r)
        f = k(f, c(pt[1], pt[2], r, r * 0.93), 0.003)
        f = k(f, c(pt[2], pt[3], r * 0.93, r * 0.84), 0.003)
        f = k(f, sdf.sfera(Q, pt[1], r * 1.10), 0.004)                                                # giunture
        dita = f if dita is None else k(dita, f, 0.0035)
    m = k(m, dita, 0.009)
    th = [(-0.030, -0.040, -0.004), (-0.012, -0.0475, -0.0265), (0.012, -0.0480, -0.0295), (0.030, -0.0440, -0.0185)]
    t = k(k(c(th[0], th[1], 0.0145, 0.0125), c(th[1], th[2], 0.0125, 0.0115), 0.004), c(th[2], th[3], 0.0115, 0.0098), 0.004)
    m = k(m, t, 0.007)
    # protezione nocche e polsino
    m = k(m, sdf.ellissoide(Q, (0.0, 0.004, 0.0500), (0.0170, 0.0340, 0.0085), giro((0, 1, 0), 24)), 0.003)
    pol, gom = (POLSO - MANOPOLA), (GOMITO - MANOPOLA)
    loc = lambda v: v3(v @ F_MAN, v @ D_MAN, v @ U_MAN)
    a, b = loc(pol), loc(gom)
    e = unita(b - a)
    m = k(m, c(a - e * 0.012, a + e * 0.03, 0.0300, 0.0360), 0.022)
    m = k(m, sdf.capsula(Q, a + e * 0.030, a + e * 0.080, 0.0415, 0.0465), 0.012)
    m = np.maximum(m, -(sdf.disco(Q, a + e * 0.080, a + e * 0.20, 0.0425, 0.003)))
    m = np.maximum(m, ((Q - (a + e * 0.088)) @ e))
    # foro della manopola: la mano non la attraversa
    man = sdf.disco(Q, (0, -0.2, 0), (0, 0.2, 0), 0.0162)
    return np.maximum(m, -man)


def stivale(P, l):
    Q = P * v3(1, l, 1)
    k = sdf.unione
    s = unita(CAVIGLIA - GINOCCHIO)
    av = unita(np.cross(Y, s)) * -1
    av = av if av[0] > 0 else -av
    c = CAVIGLIA
    pf = unita(PALLA - v3(0.470, 0.208, 0.442))                                                   # lungo la suola
    su = unita(np.cross(pf, Y))
    su = su if su[2] > 0 else -su
    R = np.stack([pf, np.cross(su, pf), su], 1)
    d = sdf.capsula_s(Q, c + s * 0.012, c - s * 0.235, 0.0480, 0.0720, Y, 0.95, 1.05)              # gambale
    d = k(d, sdf.ellissoide(Q, c - s * 0.150 - av * 0.016, (0.056, 0.052, 0.100), terna(s)), 0.03)
    tallone = v3(0.478, 0.208, 0.448)
    d = k(d, sdf.ellissoide(Q, tallone + su * 0.012, (0.046, 0.040, 0.050), R), 0.03)
    d = k(d, sdf.capsula_s(Q, c + v3(0.012, 0, -0.020), PALLA + su * 0.016 - pf * 0.01, 0.0440, 0.0330, Y, 1.0, 1.0), 0.03)   # collo del piede
    d = k(d, sdf.ellissoide(Q, PALLA + pf * 0.022 + su * 0.010, (0.068, 0.0475, 0.036), R), 0.022)  # punta
    d = k(d, sdf.ellissoide(Q, c - s * 0.085 + av * 0.030, (0.030, 0.036, 0.085), terna(s)), 0.012)  # tibiera
    d = k(d, sdf.sfera(Q, c + v3(-0.004, 0.030, 0.006), 0.026), 0.010)                               # malleolo
    d = k(d, sdf.sfera(Q, c + v3(-0.004, -0.026, 0.006), 0.024), 0.010)
    # suola: fondo piatto, bordo sporgente, tacco
    base = PALLA - su * 0.0285
    z = (Q - base) @ su
    x = (Q - PALLA) @ pf
    y = Q[:, 1] - 0.212
    d = sdf.interseca(d, -(z - 0.002), 0.004)
    pianta = raccorda([(-0.205, -0.030), (-0.150, -0.034), (-0.075, -0.030), (0.010, -0.044), (0.060, -0.040), (0.092, -0.012), (0.090, 0.018), (0.050, 0.047), (0.000, 0.050), (-0.080, 0.034), (-0.150, 0.036), (-0.205, 0.030)], 0.03, 4)
    sp2 = sdf.poligono(np.stack([x, y], 1), pianta)
    suola = sdf.estruso(sp2, z - 0.001, 0.0065, 0.002)
    tacco = sdf.estruso(np.maximum(sp2, x + 0.125), z + 0.008, 0.0085, 0.002)
    # tomaia: riempie tutta la pianta e si raccorda al collo del piede (niente vuoti tra piede e suola)
    alto = 0.030 + 0.020 * rampa(-x, -0.02, 0.10)
    tomaia = sdf.estruso(sp2 + 0.0035, z - alto / 2, alto / 2, 0.016)
    d = k(d, tomaia, 0.022)
    d = k(k(d, suola, 0.004), tacco, 0.002)
    # tre fibbie con cinturino sul lato esterno
    for t, inc in ((0.050, 0.10), (0.115, 0.0), (0.180, -0.05)):
        o = c - s * t
        q = Q - o
        h = np.abs(q @ unita(-s + av * inc))
        fascia = np.maximum(np.maximum(np.maximum(d - 0.0030, h - 0.0105), np.maximum(-(q @ av + 0.020), q @ av - 0.066)), 0.040 - z)
        d = np.minimum(d, fascia)
        d = np.minimum(d, sdf.scatola(Q, o + v3(0.012, 0.0575 + t * 0.045, 0), (0.030, 0.010, 0.026), 0.003, np.stack([av, Y, -s], 1)))
    # imbocco aperto
    d = np.maximum(d, -(sdf.disco(Q, c - s * 0.238, c - s * 0.40, 0.0640, 0.003)))
    return np.maximum(d, (Q - (c - s * 0.246)) @ (-s))


# ------------------------------------------------------------------ casco

# --integrale: casco da strada (mentoniera corta e tonda, niente frontino) in pilota_strada.glb
INTEGRALE = "--integrale" in sys.argv

C_CASCO = v3(0.788, 0, 1.654)
R_CASCO = giro((0, 1, 0), 4)


def nel_casco(P):
    return (P - C_CASCO) @ R_CASCO


def dal_casco(Q):
    return np.asarray(Q) @ R_CASCO.T + C_CASCO


def _mento(Q):
    """Mentoniera: arco dalle guance alla punta."""
    d = None
    pt = [(0.010, 0.106, -0.072), (0.070, 0.098, -0.082), (0.120, 0.068, -0.088), (0.148, 0.026, -0.090), (0.152, 0.0, -0.090)]
    r = [0.030, 0.027, 0.0245, 0.0245, 0.0250]
    if INTEGRALE:
        pt = [(0.010, 0.104, -0.070), (0.062, 0.096, -0.078), (0.102, 0.068, -0.082), (0.123, 0.030, -0.083), (0.127, 0.0, -0.083)]
        r = [0.032, 0.031, 0.030, 0.030, 0.030]
    A = Q * v3(1, 1, 1)
    A[:, 1] = np.abs(A[:, 1])
    for i in range(4):
        c = sdf.capsula_s(A, pt[i], pt[i + 1], r[i], r[i + 1], (0, 0, 1), 1.15, 0.80)
        d = c if d is None else sdf.unione(d, c, 0.008)
    return d


def casco(P):
    Q = nel_casco(P)
    k = sdf.unione
    d = sdf.ellissoide(Q, (-0.006, 0, 0.010), (0.1430, 0.1235, 0.1330))
    d = k(d, sdf.ellissoide(Q, (-0.018, 0, -0.040), (0.1270, 0.1140, 0.0980)), 0.03)
    d = k(d, _mento(Q), 0.022)
    # cresta centrale e codino aerodinamico dietro
    d = k(d, sdf.capsula_s(Q, (0.060, 0, 0.128), (-0.100, 0, 0.098), 0.012, 0.016, (0, 1, 0), 2.6), 0.018)
    for l in (1, -1):
        d = k(d, sdf.capsula_s(Q, (-0.075, 0.060 * l, 0.090), (-0.146, 0.040 * l, 0.034), 0.011, 0.008, (0, 1, 0), 1.8), 0.012)
        d = k(d, sdf.ellissoide(Q, (0.004, 0.1130 * l, 0.034), (0.030, 0.012, 0.026)), 0.006)                        # attacco visiera
    d = k(d, sdf.capsula_s(Q, (-0.128, -0.045, -0.070), (-0.128, 0.045, -0.070), 0.011, 0.011, (0, 0, 1), 1.6), 0.014)
    # vuoto interno, collo, finestra
    d = sdf.togli(d, sdf.ellissoide(Q, (-0.004, 0, 0.0), (0.118, 0.100, 0.112)), 0.004)
    d = sdf.togli(d, sdf.capsula_s(Q, (0.0, 0, -0.05), (0.02, 0, -0.30), 0.090, 0.110, (0, 1, 0), 0.95), 0.010)
    fin = sdf.estruso(sdf.poligono(Q[:, [1, 2]], FINESTRA), Q[:, 0] - 0.20, 0.155, 0.0)
    d = sdf.togli(d, fin, 0.006)
    # prese d'aria
    A = Q.copy()
    A[:, 1] = np.abs(A[:, 1])
    d = sdf.togli(d, sdf.capsula_s(A, (0.150, 0.030, -0.080), (0.128, 0.066, -0.076), 0.0065, 0.0050, (0, 0, 1), 1.1), 0.002)
    for z in (-0.078,) if INTEGRALE else (-0.082, -0.092, -0.102):
        d = sdf.togli(d, sdf.scatola(Q, (0.176, 0, z), (0.030, 0.036, 0.0050), 0.002), 0.001)
    d = sdf.togli(d, sdf.capsula_s(A, (0.092, 0.030, 0.108), (0.064, 0.044, 0.122), 0.0060, 0.0050, (0, 1, 0), 1.3), 0.002)
    d = sdf.togli(d, sdf.capsula_s(A, (-0.128, 0.030, 0.062), (-0.142, 0.022, 0.020), 0.0050, 0.0060, (0, 1, 0), 1.4), 0.002)
    return d


FINESTRA = raccorda([(-0.118, 0.012), (-0.112, 0.044), (-0.060, 0.062), (0.060, 0.062), (0.112, 0.044), (0.118, 0.012), (0.104, -0.034), (0.050, -0.056), (-0.050, -0.056), (-0.104, -0.034)], 0.022, 5)


def imbottitura(P):
    """Interno scuro: guanciali e bordo del collo."""
    Q = nel_casco(P)
    d = sdf.ellissoide(Q, (-0.004, 0, -0.002), (0.1195, 0.1010, 0.1130))
    d = np.maximum(d, -sdf.ellissoide(Q, (0.030, 0, -0.004), (0.108, 0.074, 0.098)))
    return np.maximum(d, -(Q[:, 2] + 0.112))


def visiera():
    a = np.linspace(-1, 1, O.n(24, 8))
    b = np.linspace(-1, 1, O.n(8, 4))
    G = []
    for t in b:
        riga = []
        for s in a:
            th = s * math.radians(66)
            z = 0.003 + t * 0.062
            rz = math.sqrt(max(0, 1 - ((z - 0.006) / 0.150) ** 2))
            riga.append((-0.004 + math.cos(th) * 0.1370 * rz, math.sin(th) * 0.1185 * rz, z))
        G.append(riga)
    p = guscio(np.array(G), 0.002, "visiera", bordo=False)
    p.V = dal_casco(p.V)
    c = p.V[0] - C_CASCO
    p.angolo = 80
    return p


def frontino():
    """Frontino da motard: ali ai lati, colmo al centro, tre viti."""
    ctrl = []
    for x, z, w, ali in ((-0.020, 0.112, 0.100, 0.052), (0.040, 0.128, 0.106, 0.044), (0.100, 0.136, 0.104, 0.032), (0.165, 0.138, 0.096, 0.022), (0.220, 0.134, 0.084, 0.015), (0.252, 0.129, 0.066, 0.011)):
        riga = []
        for t in (-1, -0.80, -0.42, 0, 0.42, 0.80, 1):
            a_ = abs(t)
            riga.append((x - 0.028 * a_ ** 3, -w * t, z + 0.006 * (1 - a_) - ali * a_ ** 2.6 - (0.0045 if 0.3 < a_ < 0.5 else 0)))
        ctrl.append(riga)
    G = superficie(np.array(ctrl), O.n(16, 5), O.n(20, 6))
    p = guscio(G[::-1], 0.003, "casco")
    p.V = dal_casco(p.V)
    return p


# ------------------------------------------------------------------ pezzi

PARTI = [p for p in ["tuta", "guanto_s", "guanto_d", "stivale_s", "stivale_d", "casco", "interno", "frontino", "visiera"] if not (INTEGRALE and p == "frontino")]
MAT = {"tuta": "pelle_tuta", "guanto_s": "guanti", "guanto_d": "guanti", "stivale_s": "stivali", "stivale_d": "stivali", "casco": "casco", "interno": "stivali", "frontino": "casco", "visiera": "visiera"}
MATERIALI = {
    "pelle_tuta": dict(ruvido=1.0, metallo=0.0, tex="pilota_colore", normale="pilota_normale", orm="pilota_orm"),
    "guanti": dict(ruvido=1.0, metallo=0.0, tex="pilota_colore", normale="pilota_normale", orm="pilota_orm"),
    "stivali": dict(ruvido=1.0, metallo=1.0, tex="pilota_colore", normale="pilota_normale", orm="pilota_orm"),
    "casco": dict(ruvido=1.0, metallo=0.0, tex="pilota_colore", normale="pilota_normale", orm="pilota_orm", vernice=1.0, vernice_ruvida=0.04),
    "visiera": dict(colore=(0.020, 0.016, 0.022), metallo=0.65, ruvido=0.06, vernice=1.0, vernice_ruvida=0.02),
}


def forme():
    """Le parti del pilota a piena definizione: nome -> Pezzo (con normali dalla forma vera)."""
    f = {}
    f["tuta"] = sdf.fondi(corpo, (0.32, -0.56, 0.55), (1.06, 0.56, 1.60), 0.0045, 15500, "tuta", organico=True)
    # quello che sta dentro guanti, stivali e casco non serve
    t = f["tuta"]
    c = t.V[t.F].mean(axis=1)
    via = np.zeros(len(c), bool)
    for l in (1, -1):
        e = unita(GOMITO - POLSO)
        s = unita(CAVIGLIA - GINOCCHIO)
        q = c * v3(1, l, 1)
        via |= ((q - POLSO) @ e < 0.055) & (np.linalg.norm(q - POLSO, axis=1) < 0.11)
        via |= ((q - CAVIGLIA) @ -s < 0.215) & (np.linalg.norm(q - CAVIGLIA, axis=1) < 0.26) & (q[:, 2] < 0.80)
    t.F = t.F[~via]
    usati, inv = np.unique(t.F, return_inverse=True)
    t.V, t.normali, t.F, t.uv = t.V[usati], t.normali[usati], inv.reshape(-1, 3), None
    g = sdf.fondi(lambda P: guanto(P, 1), MANOPOLA - v3(0.19, 0.12, 0.09), MANOPOLA + v3(0.09, 0.14, 0.11), 0.0019, 3200, "guanto", organico=True)
    s = sdf.fondi(lambda P: stivale(P, 1), (0.40, 0.13, 0.36), (0.82, 0.30, 0.74), 0.0024, 4200, "stivale", organico=False, angolo=48)
    from forme import specchio
    f["guanto_s"], f["guanto_d"] = g, specchio(g)
    f["stivale_s"], f["stivale_d"] = s, specchio(s)
    f["casco"] = sdf.fondi(casco, C_CASCO - v3(0.18, 0.15, 0.17), C_CASCO + v3(0.21, 0.15, 0.17), 0.0026, 6400, "casco", organico=True)
    f["interno"] = sdf.fondi(imbottitura, C_CASCO - v3(0.15, 0.13, 0.14), C_CASCO + v3(0.15, 0.13, 0.13), 0.0045, 700, "interno", organico=True)
    if not INTEGRALE:
        f["frontino"] = frontino()
    f["visiera"] = visiera()
    for n, p in f.items():
        p.nome = n
        if p.normali is None:
            # stesse normali per tutti i triangoli del vertice (serve per cuocere l'atlante)
            N = finitura.normali_angoli(p)
            p.V, p.normali, p.F = p.V[p.F].reshape(-1, 3), N.reshape(-1, 3), np.arange(len(p.F) * 3).reshape(-1, 3)
            primo, inv = finitura.salda(p.V, p.normali, decimali=3)
            p.V, p.normali, p.F = p.V[primo], p.normali[primo], inv.reshape(-1, 3)
            p.uv = None
    return f


# ------------------------------------------------------------------ coordinate della grafica

DENSITA = {"casco": 1.45, "frontino": 1.3, "guanto_s": 1.25, "guanto_d": 1.25, "interno": 0.5, "visiera": 0.12}


def zone_parte(n, p):
    """Prima divisione in zone, a mano: dove si taglierebbe la pelle per stenderla."""
    C = p.V[p.F].mean(axis=1)
    N = unita(np.cross(p.V[p.F[:, 1]] - p.V[p.F[:, 0]], p.V[p.F[:, 2]] - p.V[p.F[:, 0]]))
    l = 1 if n.endswith("_s") else -1
    if n == "tuta":
        A = np.stack([corpo_tronco(C)] + [g(C, k) for g in (corpo_braccio, corpo_gamba) for k in (1, -1)], 1)
        z = A.argmin(axis=1)
        E = np.zeros(len(C), int)
        E[z == 0] = ((C - BAC) @ AV_B > 0)[z == 0]
        for i, k in ((1, 1), (2, -1)):
            s_, g, w = sp(SPALLA, k), sp(GOMITO, k), sp(POLSO, k)
            est = unita(unita(g - s_) - unita(w - g))
            sotto = (C - g) @ unita(unita(g - s_) + unita(w - g)) > 0
            asse = np.where(sotto[:, None], unita(w - g), unita(g - s_))
            q = C - g
            f = np.sum((q - asse * np.sum(q * asse, 1)[:, None]) * est, 1) > 0
            m = z == i
            E[m] = (10 * i + 2 * sotto + f)[m]
        for i, k in ((3, 1), (4, -1)):
            a_, g, c = sp(ANCA, k), sp(GINOCCHIO, k), sp(CAVIGLIA, k)
            m = z == i
            asse_y = a_[1] + (g[1] - a_[1]) * np.clip((C - a_) @ unita(g - a_) / L_COSCIA, 0, 1)
            sotto = (C - g) @ unita(unita(g - a_) + unita(c - g)) > 0
            E[m] = (10 * i + 2 * sotto + ((C[:, 1] - asse_y) * k > 0))[m]
        return zone(p.V, p.F, E, 120)
    if n.startswith("guanto"):
        R = np.stack([F_MAN, D_MAN, U_MAN], 1) * v3(1, l, 1)[:, None]
        q = C * v3(1, l, 1) - MANOPOLA
        dito = np.clip(np.floor((q @ D_MAN + 0.0440) / 0.0217), 0, 3) * (q @ F_MAN > 0.004) * (np.hypot(q @ F_MAN, q @ U_MAN) > 0.02)
        d = direzione(N, R)
        d = np.where(np.isin(d, (2, 3)) & (q @ F_MAN > 0.004), d, np.where(np.isin(d, (1, 4, 5)), 5, d))
        return zone(p.V, p.F, d * 10 + dito, 60)
    if n.startswith("stivale"):
        y = C[:, 1] * l - 0.208
        d = np.where(N[:, 2] < -0.75, 2, (y > 0).astype(int))
        s_ = unita(CAVIGLIA - GINOCCHIO)
        q = C * v3(1, l, 1) - CAVIGLIA
        n_ = N * v3(1, l, 1)
        r = q - s_ * (q @ s_)[:, None]
        d = np.where((q @ -s_ > 0.215) & ((n_ @ -s_ > 0.6) | (np.sum(n_ * r, 1) < 0)), 5, d)      # imbocco
        return zone(p.V, p.F, d, 70)
    if n == "casco":
        Q = nel_casco(C)
        dentro_ = sdf.ellissoide(Q, (-0.004, 0, 0.0), (0.123, 0.105, 0.117)) < 0
        d = np.where(Q[:, 2] > 0.075, 4, (Q[:, 1] > 0).astype(int))
        d = np.where((Q[:, 0] > 0.085) & (Q[:, 2] < -0.03), 5 + direzione(N, R_CASCO), d)
        return zone(p.V, p.F, d + 20 * dentro_, 30, 3)
    if n == "frontino":
        return zone(p.V, p.F, (N[:, 2] > 0).astype(int), 60)
    return zone(p.V, p.F, direzione(N), 60)


def stendi(f):
    """Apre tutte le parti sullo stesso foglio. Restituisce uv per angolo di triangolo."""
    V, F, Z, base, chi, nz = [], [], [], 0, [], 0
    for i, n in enumerate(PARTI):
        p = f[n]
        # le pelli con spigoli hanno vertici doppi: qui servono uniti
        _, primo, inv = np.unique(np.round(p.V, 6), axis=0, return_index=True, return_inverse=True)
        p.salda_V, p.salda_F = p.V[primo], inv.reshape(-1)[p.F]
        q = Pezzo(p.salda_V, p.salda_F, "x")
        z = zone_parte(n, q)
        V.append(q.V * DENSITA.get(n, 1.0) + v3(i * 3.0, 0, 0))
        F.append(q.F + base)
        Z.append(z + nz)
        chi.append(np.full(len(q.F), i))
        base += len(q.V)
        nz += z.max() + 1
    V, F, Z, chi = map(np.concatenate, (V, F, Z, chi))
    N = unita(np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]))
    for _ in range(4):
        uv = foglio.stendi(V, F, Z)
        # se una zona si accavalla su se stessa la divido per direzione e riprovo
        ar = 0.5 * ((uv[:, 1, 0] - uv[:, 0, 0]) * (uv[:, 2, 1] - uv[:, 0, 1]) - (uv[:, 1, 1] - uv[:, 0, 1]) * (uv[:, 2, 0] - uv[:, 0, 0]))
        vera = 0.5 * np.linalg.norm(np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]), axis=1)
        k = np.median(np.abs(ar) / np.maximum(vera, 1e-12))
        male = (ar <= 0) | (np.abs(ar) > 4 * k * vera) | (np.abs(ar) < 0.12 * k * vera)
        quota = np.bincount(Z, male * vera) / np.maximum(np.bincount(Z, vera), 1e-12)
        brutte = np.nonzero(quota > 0.03)[0]
        print("foglio: %d zone, %d da rifare" % (len(np.unique(Z)), len(brutte)), flush=True)
        if len(brutte) == 0:
            break
        m = np.isin(Z, brutte)
        Z = np.where(m, nz + Z * 7 + direzione(N), Z)
        Z = zone(V, F, Z, 12, 1)
        nz = Z.max() + 1
    uv[..., 1] = 1 - uv[..., 1]                       # nel glb v va verso il basso
    return {n: uv[chi == i] for i, n in enumerate(PARTI)}


# ------------------------------------------------------------------ scheletro: pesi

def pesi(P, parte):
    """Fino a 4 ossa per punto, con passaggi morbidi alle giunture."""
    nomi = list(ossa())
    O_ = ossa()
    W = np.zeros((len(P), len(nomi)))
    if parte in ("casco", "interno", "frontino", "visiera"):
        W[:, nomi.index("testa")] = 1
        return W
    raggi = {"bacino": 0.13, "colonna_1": 0.13, "colonna_2": 0.13, "colonna_3": 0.13, "collo": 0.055, "testa": 0.05, "clavicola": 0.055, "braccio": 0.055, "avambraccio": 0.043, "mano": 0.036,
             "coscia": 0.078, "stinco": 0.055, "piede": 0.042, "punta": 0.040}
    D = np.full_like(W, 1e3)
    for i, n in enumerate(nomi):
        base = n[:-2] if n[-2] == "_" and n[-1] in "sd" else n
        if parte.startswith("guanto") and (base not in ("mano", "avambraccio") or n[-1] != parte[-1]):
            continue
        if parte.startswith("stivale") and (base not in ("stinco", "piede", "punta") or n[-1] != parte[-1]):
            continue
        if parte == "tuta" and base in ("mano", "piede", "punta", "testa"):
            continue
        _, a, b = O_[n]
        if n == "bacino":
            a = a - v3(0.01, 0, 0.03)
        D[:, i] = sdf.capsula(P, a, b, raggi[base])
        if base == "mano":
            D[:, i] = np.minimum(D[:, i], sdf.capsula(P, sp(POLSO, 1 if n[-1] == "s" else -1), sp(MANOPOLA, 1 if n[-1] == "s" else -1), 0.05))
    m = D.argmin(axis=1)
    vicini = np.zeros((len(nomi), len(nomi)), bool)
    for i, n in enumerate(nomi):
        vicini[i, i] = True
        pa = O_[n][0]
        if pa:
            j = nomi.index(pa)
            vicini[i, j] = vicini[j, i] = True
    tau = np.where(D.min(axis=1) > -1, 0.017, 0.017)
    busto = np.isin(m, [nomi.index(x) for x in ("bacino", "colonna_1", "colonna_2", "colonna_3")])
    tau = np.where(busto, 0.026, tau)
    W = np.exp(-(D - D.min(axis=1)[:, None]) / tau[:, None]) * vicini[m]
    ordine = np.argsort(-W, axis=1)
    for r in range(4, W.shape[1]):
        W[np.arange(len(P)), ordine[:, r]] = 0
    W[W < 0.01] = 0
    return W / W.sum(axis=1, keepdims=True)


# ------------------------------------------------------------------ colori e rilievi, punto per punto

NERO, GRIGIO, ROSSO, BIANCO = v3(0.030, 0.030, 0.034), v3(0.13, 0.13, 0.14), v3(0.56, 0.012, 0.016), v3(0.80, 0.80, 0.78)
_R3 = np.random.default_rng(7).random((24, 24, 24))


def rumore(P, passo):
    q = (P / passo) % 24
    return ndimage.map_coordinates(_R3, q.T, order=1, mode="grid-wrap")


class Tela:
    """Accumula colore, ruvidita', metallo e altezza per una lista di punti."""

    def __init__(self, P, colore, ruvido):
        n = len(P)
        self.P = P
        self.c = np.repeat(np.asarray(colore)[None], n, 0)
        self.r = np.full(n, float(ruvido))
        self.m = np.zeros(n)
        self.h = np.zeros(n)
        self.o = np.ones(n)

    def tinta(self, dove, colore, ruvido=None, metallo=None):
        """dove: distanza con segno (positivo = dentro il pannello), sfumata su mezzo millimetro."""
        k = np.clip(dove / 0.0008 + 0.5, 0, 1)
        self.c += (np.asarray(colore) - self.c) * k[:, None]
        if ruvido is not None:
            self.r += (ruvido - self.r) * k
        if metallo is not None:
            self.m += (metallo - self.m) * k

    def cucitura(self, d, lungo, maschera=None, doppia=True):
        """d = distanza dalla linea; lungo = coordinata lungo la linea (per i punti del filo)."""
        k = np.ones(len(d)) if maschera is None else maschera
        a = np.abs(d)
        self.h += k * (-0.0013 * np.exp(-(a / 0.0011) ** 2) + 0.0007 * np.exp(-((a - 0.0040) / 0.0028) ** 2))
        self.o *= 1 - 0.6 * k * np.exp(-(a / 0.0014) ** 2)
        punto = (np.sin(lungo * math.tau / 0.0042) > -0.35).astype(float)
        f = np.exp(-(((d if not doppia else a) - 0.0036) / 0.0007) ** 2) * punto * k
        self.h += 0.0004 * f
        self.c += (v3(0.20, 0.20, 0.20) - self.c) * (f * 0.55)[:, None]

    def elastico(self, k, lungo, passo=0.0085, alto=0.0020):
        """Pannello elastico a coste."""
        s = 0.5 + 0.5 * np.cos(lungo * math.tau / passo)
        self.h += k * alto * (s ** 0.7 - 0.6)
        self.c += (v3(0.018, 0.018, 0.020) - self.c) * (k * 0.92)[:, None]
        self.r += (0.80 - self.r) * k
        self.o *= 1 - 0.55 * k * (1 - s) ** 2

    def fori(self, k, u, v, passo=0.0062, raggio=0.0011):
        """Pelle traforata."""
        x = (u / passo + 0.5 * (np.floor(v / passo) % 2)) % 1 - 0.5
        y = (v / passo) % 1 - 0.5
        r = np.hypot(x, y) * passo
        f = k * np.clip((raggio - r) / 0.0006 + 0.5, 0, 1)
        self.h -= 0.0007 * f
        self.o *= 1 - 0.7 * f
        self.c *= (1 - 0.7 * f)[:, None]

    def pieghe(self, k, lungo, giro_, passo=0.026, alto=0.0026):
        """Pieghe della pelle di traverso all'arto, irregolari."""
        w = lungo + 0.010 * (rumore(self.P, 0.035) - 0.5) + 0.006 * np.sin(giro_ / 0.03)
        s = np.sin(w * math.tau / passo)
        a = k * (0.35 + 0.9 * rumore(self.P + 3.3, 0.028))
        self.h += a * alto * (1 - np.abs(s)) ** 1.6
        self.o *= 1 - 0.22 * np.clip(a, 0, 1) * np.clip(s * s, 0, 1)

    def scritta(self, masc, u, v, colore, davanti):
        """masc: immagine 0-1; u, v in 0-1 (v verso il basso)."""
        ok = (u > 0) & (u < 1) & (v > 0) & (v < 1) & davanti
        q = np.zeros(len(u))
        H, W = masc.shape
        q[ok] = ndimage.map_coordinates(masc, [v[ok] * (H - 1), u[ok] * (W - 1)], order=1)
        self.c += (np.asarray(colore) - self.c) * q[:, None]
        self.h += 0.0004 * q


def maschera(testo, alto=160, font="InterDisplay-BlackItalic.otf"):
    from grafica import _font
    from PIL import ImageDraw
    f = _font(int(alto / 0.727), font)
    b = f.getbbox(testo)
    im = Image.new("L", (b[2] - b[0] + 8, b[3] - b[1] + 8), 0)
    ImageDraw.Draw(im).text((4 - b[0], 4 - b[1]), testo, 255, font=f)
    return np.asarray(im, float) / 255


SCRITTE = {}


def scritta(testo):
    if testo not in SCRITTE:
        SCRITTE[testo] = maschera(testo)
    return SCRITTE[testo]


def telaio_arto(P, a, b, davanti):
    """Coordinate lungo un arto: t (m da a), x (davanti), y (di lato), angolo."""
    d = unita(b - a)
    f = unita(v3(davanti) - d * np.dot(v3(davanti), d))
    s = np.cross(d, f)
    q = P - a
    t, x, y = q @ d, q @ f, q @ s
    return t, x, y, np.arctan2(y, x)


def pelle_tuta(P):
    T = Tela(P, NERO, 0.46)
    dt = corpo_tronco(P)
    db = {l: corpo_braccio(P, l) for l in (1, -1)}
    dg = {l: corpo_gamba(P, l) for l in (1, -1)}
    A = np.stack([dt, db[1], db[-1], dg[1], dg[-1]], 1)
    zona = A.argmin(axis=1)
    q = P - BAC
    su, av, y = q @ SU_B, q @ AV_B, P[:, 1]
    ay = np.abs(y)
    H = 0.50
    # ---------------- busto
    m = zona == 0
    if m.any():
        # petto e spalle rossi con freccia bianca, fianchi neri elastici
        dav = av > (0.012 + 0.10 * (su - 0.2) * 0)
        k = np.where(m, 1.0, -1.0)
        linea = np.where(dav, su - (0.265 + 0.42 * ay), su - (0.300 - 0.30 * ay + 0.05))
        T.tinta(np.minimum(np.where(m, 1, -1), linea * 0.9), ROSSO, 0.42)
        T.tinta(np.minimum(np.where(m, 1, -1), np.minimum(linea * 0.9 + 0.026, -linea * 0.9)), BIANCO, 0.44)
        T.tinta(np.minimum(np.where(m, 1, -1), np.minimum(linea * 0.9 + 0.034, -(linea * 0.9 + 0.030))), ROSSO, 0.42)
        mm = m.astype(float)
        T.cucitura(linea * 0.9, y, mm)
        T.cucitura(linea * 0.9 + 0.026, y, mm)
        # cerniera centrale
        kz = mm * dav
        z = np.exp(-(y / 0.0042) ** 6) * kz
        T.h += 0.0012 * z + 0.0006 * z * np.sign(np.sin(su * math.tau / 0.0040))
        T.c += (v3(0.34, 0.34, 0.35) - T.c) * (z * 0.9)[:, None]
        T.r += (0.35 - T.r) * z
        T.cucitura(ay - 0.012, su, kz)
        # fianchi e zona lombare: elastico
        fia = np.clip((0.016 - np.abs(av + 0.010 - 0.10 * (su - 0.10))) / 0.002, 0, 1) * rampa(su, 0.06, 0.07) * (1 - rampa(su, 0.29, 0.30)) * mm
        T.elastico(fia, su)
        lom = mm * (av < 0) * np.clip((0.088 - ay) / 0.002, 0, 1) * rampa(su, 0.050, 0.054) * (1 - rampa(su, 0.176, 0.180))
        T.elastico(lom, su, 0.0105, 0.0026)
        T.cucitura(ay - 0.090, su, mm * (av < 0) * (su < 0.30) * (su > 0.02))
        # traforo sul petto
        T.fori(mm * dav * rampa(-(linea * 0.9 + 0.045), 0, 0.004) * rampa(su, 0.12, 0.13) * rampa(ay, 0.020, 0.024) * (1 - rampa(ay, 0.088, 0.092)), y, su)
        # pieghe in vita e sotto le ascelle
        T.pieghe(mm * (av > 0) * np.exp(-((su - 0.09) / 0.06) ** 2) * 0.9, su, y, 0.030, 0.0034)
        T.pieghe(mm * np.exp(-((ay - 0.13) / 0.05) ** 2) * np.exp(-((su - 0.33) / 0.07) ** 2) * 0.7, su + ay * 0.8, y, 0.026, 0.0024)
        # scritte: schiena e petto
        lar = 0.205
        im = scritta("MRW")
        alt = lar * im.shape[0] / im.shape[1]
        T.scritta(im, 0.5 - y / lar, 0.5 - (su - 0.392) / alt, BIANCO, m & (av < 0.0))
        im = scritta("SM 450")
        lar = 0.120
        alt = lar * im.shape[0] / im.shape[1]
        T.scritta(im, 0.5 - y / lar, 0.5 - (su - 0.330) / alt, NERO, m & (av < 0.0))
        for l in (1, -1):
            im = scritta("GASS")
            lar = 0.070
            alt = lar * im.shape[0] / im.shape[1]
            T.scritta(im, 0.5 + (y - 0.076 * l) / lar, 0.5 - (su - 0.375) / alt, BIANCO, m & (av > 0.02))
        # colletto
        co = su - 0.492
        T.tinta(np.minimum(np.where(m, 1, -1), co), NERO, 0.6)
        T.cucitura(co, y, mm)
    # ---------------- braccia
    for i, l in ((1, 1), (2, -1)):
        m = zona == i
        if not m.any():
            continue
        s, g, w = sp(SPALLA, l), sp(GOMITO, l), sp(POLSO, l)
        mm = m.astype(float)
        dn = np.where(m, 1.0, -1.0)
        est = unita(unita(g - s) - unita(w - g))
        t, x, yy, th = telaio_arto(P, s, g, est)                    # x = lato esterno del gomito
        t2, x2, y2, _ = telaio_arto(P, g, w, est)
        sotto = ((P - g) @ unita(unita(g - s) + unita(w - g))) > 0   # oltre il gomito
        r1, r2 = np.where(sotto, -1.0, 1.0), np.where(sotto, 1.0, -1.0)
        # braccio: rosso fuori, nero dentro; avambraccio: bianco fuori con punta nera
        T.tinta(np.minimum(np.minimum(dn, r1), x + 0.006), ROSSO, 0.42)
        T.tinta(np.minimum(np.minimum(np.minimum(dn, r1), x + 0.006), 0.013 - np.abs(yy + 0.10 * (t - 0.15) * l)), BIANCO, 0.44)
        T.tinta(np.minimum(np.minimum(dn, r2), np.minimum(x2 + 0.004, t2 - 0.050 - 0.5 * np.abs(y2))), BIANCO, 0.44)
        T.tinta(np.minimum(np.minimum(dn, r2), np.minimum(x2 + 0.004, t2 - 0.150 - 0.6 * np.abs(y2))), ROSSO, 0.42)
        T.cucitura(x + 0.006, t, mm * ~sotto)
        T.cucitura(x2 + 0.004, t2, mm * sotto)
        T.cucitura(t2 - 0.050 - 0.5 * np.abs(y2), y2, mm * sotto * (x2 > 0))
        T.cucitura(t2 - 0.150 - 0.6 * np.abs(y2), y2, mm * sotto * (x2 > 0))
        # elastico sopra il gomito e nell'incavo
        T.elastico(mm * ~sotto * np.clip((x - 0.004) / 0.002, 0, 1) * rampa(t, 0.196, 0.199) * (1 - rampa(t, 0.240, 0.243)), t)
        inc = mm * np.exp(-(((P - g) @ -est) / 0.030 - 1.2) ** 2) * np.exp(-(((P - g) @ unita(unita(g - s) + unita(w - g))) / 0.055) ** 2)
        T.pieghe(inc * 1.2, (P - g) @ unita(unita(g - s) + unita(w - g)), yy, 0.021, 0.0034)
        T.pieghe(mm * ~sotto * np.exp(-((t - 0.13) / 0.05) ** 2) * 0.55, t, yy, 0.032, 0.0022)
        T.pieghe(mm * sotto * np.exp(-((t2 - 0.17) / 0.05) ** 2) * 0.6, t2, y2, 0.024, 0.0022)
        # coppa della spalla e del gomito: guscio rigido con bordo
        su_ = unita(g - s)
        fuori = unita(v3(0, l, 0) - su_ * su_[1] * l)
        for cc, rr in ((s + fuori * 0.060 + v3(-0.004, 0, 0.018), 0.044), (g + est * 0.050, 0.034)):
            d = rr - np.linalg.norm(P - cc, axis=1)
            T.h += 0.0022 * rampa(d, -0.001, 0.0012) * (d > -0.002) * mm
            T.tinta(np.minimum(dn, d), v3(0.022, 0.022, 0.025), 0.26)
            T.tinta(np.minimum(dn, np.minimum(d - 0.006, 0.0085 - d)), GRIGIO * 1.6, 0.30)
            T.cucitura(d + 0.004, np.arctan2(P[:, 2] - cc[2], P[:, 0] - cc[0]) * rr, mm, doppia=False)
        im = scritta("450")
        lar = 0.060
        alt = lar * im.shape[0] / im.shape[1]
        f2 = P[:, 0]
        T.scritta(im, 0.5 + l * ((P - (s + su_ * 0.125)) @ unita(np.cross(fuori, v3(0, 0, 1)) * -l * 1.0)) / lar * 1.0, 0.5 - ((P - (s + su_ * 0.125)) @ unita(v3(0, 0, 1) - fuori * fuori[2])) / alt, BIANCO, m & ~sotto & (((P - s) @ fuori) > 0.02))
    # attaccatura delle maniche e delle gambe: cucitura dove le due forme si incontrano
    for j, l in ((1, 1), (2, -1)):
        d = (A[:, 0] - A[:, j]) * 0.62
        T.cucitura(d, P[:, 2] + P[:, 0], ((zona == 0) | (zona == j)).astype(float))
        T.pieghe(((zona == 0) | (zona == j)) * np.exp(-((d - 0.012) / 0.020) ** 2) * (P[:, 2] < SPALLA[2] + 0.01) * 0.9, np.arctan2(P[:, 2] - SPALLA[2], P[:, 0] - SPALLA[0]) * 0.06, d, 0.022, 0.0028)
    # ---------------- gambe
    for i, l in ((3, 1), (4, -1)):
        m = zona == i
        if not m.any():
            continue
        a, g, c = sp(ANCA, l), sp(GINOCCHIO, l), sp(CAVIGLIA, l)
        mm = m.astype(float)
        dn = np.where(m, 1.0, -1.0)
        est = unita(unita(g - a) - unita(c - g))
        t, x, yy, th = telaio_arto(P, a, g, est)                    # x = sopra la coscia (verso il ginocchio)
        t2, x2, y2, _ = telaio_arto(P, g, c, est)
        yy, y2 = P[:, 1] * l - (a[1] + (g[1] - a[1]) * np.clip(t / L_COSCIA, 0, 1)) * l, P[:, 1] * l - g[1] * l   # verso fuori
        sotto = ((P - g) @ unita(unita(g - a) + unita(c - g))) > 0
        r1, r2 = np.where(sotto, -1.0, 1.0), np.where(sotto, 1.0, -1.0)
        # fascia laterale rossa con filetto bianco che scende verso il ginocchio
        asse_f = x - 0.012 + 0.10 * (t - 0.22)
        lat = np.minimum(np.minimum(dn, r1), yy - 0.018)
        T.tinta(np.minimum(lat, 0.034 - np.abs(asse_f)), ROSSO, 0.42)
        T.tinta(np.minimum(lat, 0.0055 - np.abs(asse_f - 0.0395)), BIANCO, 0.44)
        T.tinta(np.minimum(lat, 0.0055 - np.abs(asse_f + 0.0395)), BIANCO, 0.44)
        for o in (0.034, -0.034, 0.045, -0.045):
            T.cucitura(asse_f - o, t, mm * ~sotto * (yy > 0.018))
        T.cucitura(yy + 0.030, t, mm * ~sotto * (x > 0))
        T.cucitura(yy + 0.036, t, mm * ~sotto * (x < 0))
        im = scritta("GASS")
        lar = 0.150
        alt = lar * im.shape[0] / im.shape[1]
        # leggibile da fuori: a sinistra si legge andando verso il bacino, a destra verso il ginocchio
        u_ = (t - 0.225) / lar
        T.scritta(im, 0.5 - u_ * l, 0.5 - asse_f / alt, BIANCO, m & ~sotto & (yy > 0.03))
        # traforo sulla coscia, elastico sopra e sotto il ginocchio, dietro al ginocchio
        T.fori(mm * ~sotto * rampa(x, 0.040, 0.044) * rampa(t, 0.10, 0.104) * (1 - rampa(t, 0.300, 0.304)) * rampa(yy, -0.026, -0.022) * (1 - rampa(yy, 0.014, 0.018)), t, yy)
        T.elastico(mm * ~sotto * np.clip((x - 0.012) / 0.002, 0, 1) * rampa(t, 0.335, 0.338) * (1 - rampa(t, 0.392, 0.395)), t, 0.0095, 0.0024)
        T.elastico(mm * sotto * np.clip((x2 - 0.010) / 0.002, 0, 1) * rampa(t2, 0.072, 0.075) * (1 - rampa(t2, 0.118, 0.121)), t2, 0.0095, 0.0022)
        v = unita(unita(g - a) + unita(c - g))
        T.pieghe(mm * np.exp(-(((P - g) @ -est) / 0.040 - 1.1) ** 2) * np.exp(-(((P - g) @ v) / 0.085) ** 2) * 1.3, (P - g) @ v, yy, 0.026, 0.0042)
        T.pieghe(mm * ~sotto * np.exp(-((t - 0.06) / 0.05) ** 2) * (x > -0.02) * 1.1, t + 0.4 * yy, yy, 0.030, 0.0040)       # piega dell'anca
        T.pieghe(mm * sotto * rampa(t2, 0.14, 0.20) * 0.8, t2, y2, 0.024, 0.0028)
        # ginocchiera e saponetta
        cc = g + est * 0.052
        d = 0.050 - np.linalg.norm((P - cc) * v3(1, 1.05, 1), axis=1)
        T.h += 0.0024 * rampa(d, -0.001, 0.0014) * mm
        T.tinta(np.minimum(dn, d), v3(0.022, 0.022, 0.025), 0.28)
        T.tinta(np.minimum(dn, np.minimum(d - 0.007, 0.010 - d)), GRIGIO * 1.5, 0.3)
        cc = g + v3(0, 0.066 * l, 0.004)
        d = 0.034 - np.linalg.norm((P - cc) * v3(1, 0.6, 1), axis=1)
        T.h += 0.0030 * rampa(d, -0.001, 0.0012) * mm
        T.tinta(np.minimum(dn, d), BIANCO * 0.9, 0.36)
        T.tinta(np.minimum(dn, d - 0.010), NERO, 0.5)
        T.cucitura(t2 - 0.140 + 0.3 * np.abs(y2), y2, mm * sotto)
        T.tinta(np.minimum(np.minimum(dn, r2), np.minimum(t2 - 0.140 + 0.3 * np.abs(y2), 0.024 - np.abs(y2 - 0.005))), BIANCO, 0.44)
    for j, l in ((3, 1), (4, -1)):
        d = (A[:, 0] - A[:, j]) * 0.62
        T.cucitura(d, P[:, 1] * 1.2 + P[:, 0], ((zona == 0) | (zona == j)).astype(float))
    # grana e leggera usura
    n = rumore(P, 0.0035) + 0.6 * rumore(P + 1.7, 0.0017)
    T.h += 0.00016 * n
    T.r += 0.10 * (rumore(P, 0.05) - 0.5) + 0.05 * (n - 0.8)
    return T


def pelle_guanto(P, l):
    T = Tela(P, NERO, 0.52)
    q = P * v3(1, l, 1) - MANOPOLA
    x, u, d = q @ F_MAN, q @ U_MAN, q @ D_MAN
    dorso = (u > 0.036) & (x < 0.02)
    T.tinta(np.minimum(np.where(dorso, 1, -1), np.minimum(0.040 - np.abs(d), x + 0.075)), ROSSO, 0.44)
    T.tinta(np.minimum(np.where(dorso, 1, -1), 0.0045 - np.abs(np.abs(d) - 0.012 - 0.12 * (x + 0.05))), BIANCO, 0.44)
    T.cucitura(np.abs(d) - 0.040, x, (u > 0.02).astype(float) * (x < 0.0))
    # nocche in carbonio
    k = 1 - np.linalg.norm((np.stack([x, d - 0.004, u - 0.050], 1)) / v3(0.0185, 0.0345, 0.0120), axis=1)
    T.h += 0.0014 * rampa(k, -0.02, 0.04)
    T.tinta(k * 0.02, v3(0.028, 0.028, 0.031), 0.22)
    # cuciture lungo le dita e pieghe alle giunture
    r = np.hypot(x, u)
    ang = np.arctan2(u, x)
    dito = np.abs(((d + 0.0440) / 0.0217) % 1 - 0.5) * 0.0217
    T.cucitura(dito - 0.0065, ang * 0.035, ((x > 0.004) & (r > 0.036)).astype(float) * 0.6, doppia=False)
    for a in (math.radians(28), math.radians(-42)):
        T.pieghe(np.exp(-((ang - a) / 0.22) ** 2) * (x > 0) * 1.0, ang * 0.035, d, 0.0065, 0.0012)
    # polsino: cinturino e bordo
    e = unita(GOMITO - POLSO)
    t = (P * v3(1, l, 1) - POLSO) @ e
    T.tinta(np.minimum(t - 0.036, 0.066 - t), v3(0.050, 0.050, 0.055), 0.6)
    T.h += 0.0014 * rampa(t, 0.036, 0.0372) * (1 - rampa(t, 0.0648, 0.066))
    T.tinta(np.minimum(t - 0.043, 0.059 - t) - 0.0 * d, ROSSO * 0.9, 0.5)
    T.pieghe(np.exp(-((t - 0.010) / 0.016) ** 2) * 1.0, t, d, 0.012, 0.0020)
    T.cucitura(t - 0.078, d, np.ones(len(P)))
    im = scritta("MRW")
    T.h += 0.00012 * rumore(P, 0.003)
    T.r += 0.10 * (rumore(P, 0.02) - 0.5)
    return T


def pelle_stivale(P, l):
    T = Tela(P, NERO, 0.40)
    Q = P * v3(1, l, 1)
    s = unita(CAVIGLIA - GINOCCHIO)
    av = unita(np.cross(Y, s)) * -1
    av = av if av[0] > 0 else -av
    pf = unita(PALLA - v3(0.470, 0.208, 0.442))
    su = unita(np.cross(pf, Y))
    su = su if su[2] > 0 else -su
    z = (Q - (PALLA - su * 0.0285)) @ su
    x = (Q - PALLA) @ pf
    t = (Q - CAVIGLIA) @ -s
    a = (Q - CAVIGLIA) @ av
    y = Q[:, 1] - 0.208
    gamba = t > 0.02
    # tibiera bianca, fianco rosso, punta bianca
    T.tinta(np.minimum(np.where(gamba, 1, -1), np.minimum(np.minimum(a - 0.024, t - 0.022), 0.030 - np.abs(y))), BIANCO, 0.34)
    T.cucitura(np.where(gamba, np.minimum(np.minimum(a - 0.022, t - 0.020), 0.036 - np.abs(y)), 1), t, gamba.astype(float), doppia=False)
    T.tinta(np.minimum(np.where(gamba & (y > 0), 1, -1), np.minimum(0.012 - np.abs(a + 0.026 - 0.05 * t), t - 0.03)), ROSSO, 0.42)
    T.tinta(np.minimum(x - 0.030 - 0.35 * np.abs(y - 0.005), z - 0.012), BIANCO, 0.36)
    T.cucitura(x - 0.028 - 0.35 * np.abs(y - 0.005), y, (z > 0.01).astype(float) * ~gamba)
    T.cucitura(z - 0.018, x, (~gamba).astype(float) * (x < 0.0))
    T.pieghe(np.exp(-((t - 0.002) / 0.022) ** 2) * (a > -0.01) * 1.2, t, y, 0.012, 0.0026)
    # suola
    T.tinta(0.0085 - z, v3(0.020, 0.020, 0.021), 0.85)
    T.h += 0.0008 * (z < 0.007) * np.sign(np.sin(x * math.tau / 0.007))
    # fibbie d'alluminio e cinturini grigi
    for tt, inc in ((0.050, 0.10), (0.115, 0.0), (0.180, -0.05)):
        h = (Q - (CAVIGLIA - s * tt)) @ unita(-s + av * inc)
        T.tinta(np.minimum(np.minimum(0.0105 - np.abs(h), np.where((a > -0.021) & (a < 0.067), 1, -1)), z - 0.040), v3(0.075, 0.075, 0.080), 0.45)
        cc = CAVIGLIA - s * tt + v3(0.012, 0.0575 + tt * 0.045, 0)
        w = np.stack([(Q - cc) @ av, (Q - cc) @ Y, (Q - cc) @ -s], 1)
        d = 0.0005 - sdf.scatola(w, (0, 0.002, 0), (0.032, 0.012, 0.028), 0.003)
        T.tinta(d + 0.0004, v3(0.60, 0.60, 0.61), 0.32, 1.0)
        T.h += 0.0010 * (np.abs(w[:, 2]) < 0.004) * (d > -0.0005) - 0.0006 * (np.abs(w[:, 0]) < 0.0015) * (d > -0.0005)
    T.h += 0.00010 * rumore(P, 0.003)
    T.r += 0.12 * (rumore(P, 0.03) - 0.5)
    return T


def pelle_casco(P, frontino_=False):
    Q = nel_casco(P)
    x, y, z = Q.T
    ay = np.abs(y)
    T = Tela(P, BIANCO * 1.02, 0.22)
    if frontino_:
        T.tinta(ay - 0.036 - 0.10 * (0.25 - x), ROSSO, 0.22)
        T.tinta(np.minimum(ay - 0.030 - 0.10 * (0.25 - x), 0.036 + 0.10 * (0.25 - x) - ay), NERO, 0.22)
        T.tinta(-(z - 0.060) - 10 * 0, ROSSO, 0.22)
        im = scritta("MRW")
        lar = 0.052
        alt = lar * im.shape[0] / im.shape[1]
        T.scritta(im, 0.5 + y / lar, 0.5 + (x - 0.150) / alt * 1.0, NERO, z > 0.10)
        return T
    # grafica: fascia rossa che parte dalla fronte e avvolge la nuca, filetti neri, mento nero
    l1 = z - (0.070 - 0.42 * (x + 0.02) * 0 - 0.30 * np.clip(-x, 0, 1) + 0.25 * np.clip(x, 0, 1))
    onda = z - 0.052 + 0.55 * np.clip(-x - 0.02, 0, 1) - 0.25 * np.clip(x, 0, 1)
    T.tinta(np.minimum(onda, ay - 0.026), ROSSO, 0.2)
    T.tinta(np.minimum(np.minimum(onda + 0.010, -(onda + 0.003)), ay - 0.026), NERO, 0.2)
    basso = -(z + 0.052) - 0.42 * (x - 0.02)
    T.tinta(basso, NERO, 0.24)
    T.tinta(np.minimum(basso + 0.014, -(basso + 0.004)), ROSSO, 0.2)
    T.tinta(np.minimum(ay - 0.021, 0.026 - ay) + np.where(z > 0.03, 0, -1), NERO, 0.2)
    for l in (1, -1):
        im = scritta("MRW")
        lar = 0.092
        alt = lar * im.shape[0] / im.shape[1]
        T.scritta(im, 0.5 - l * (x + 0.050) / lar, 0.5 - (z + 0.006 + 0.0 * x) / alt, NERO, (y * l > 0.05))
        im = scritta("450")
        lar = 0.052
        alt = lar * im.shape[0] / im.shape[1]
    # interno delle prese d'aria e del guscio: nero opaco
    d = sdf.ellissoide(Q, (-0.004, 0, 0.0), (0.1215, 0.1035, 0.1155))
    T.tinta(-d, v3(0.015, 0.015, 0.016), 0.85)
    A = np.stack([x, ay, z], 1)
    pre = np.minimum(np.minimum(sdf.capsula_s(A, (0.150, 0.030, -0.080), (0.128, 0.066, -0.076), 0.0065, 0.0050, (0, 0, 1), 1.1),
                                sdf.capsula_s(A, (0.092, 0.030, 0.108), (0.064, 0.044, 0.122), 0.0060, 0.0050, (0, 1, 0), 1.3)),
                     np.minimum(sdf.capsula_s(A, (-0.128, 0.030, 0.062), (-0.142, 0.022, 0.020), 0.0050, 0.0060, (0, 1, 0), 1.4), sdf.scatola(Q, (0.176, 0, -0.092), (0.040, 0.037, 0.026), 0.003)))
    T.tinta(0.0010 - pre, v3(0.012, 0.012, 0.013), 0.6)
    # guarnizione di gomma attorno alla finestra e vite del perno visiera
    f = sdf.poligono(np.stack([y, z], 1), FINESTRA)
    T.tinta(np.minimum(0.0045 - np.abs(f - 0.001), np.where(x > 0.02, 1, -1)), v3(0.016, 0.016, 0.017), 0.6)
    p = 0.0115 - np.hypot(x - 0.004, z - 0.034)
    T.tinta(np.minimum(p, ay - 0.10), v3(0.05, 0.05, 0.055), 0.3)
    T.h -= 0.0012 * np.exp(-(np.hypot(x - 0.004, z - 0.034) / 0.0035) ** 4) * (ay > 0.1)
    T.h -= 0.0006 * np.exp(-((z + 0.112 + 0.1 * x) / 0.0012) ** 2)
    return T


def dipingi(parte, P):
    if parte == "tuta":
        return pelle_tuta(P)
    l = 1 if parte.endswith("_s") else -1
    if parte.startswith("guanto"):
        return pelle_guanto(P, l)
    if parte.startswith("stivale"):
        return pelle_stivale(P, l)
    if parte in ("casco", "frontino"):
        return pelle_casco(P, parte == "frontino")
    return Tela(P, (0.02, 0.02, 0.022), 0.9)


def cuoci(f, uv, cartella):
    """Riempie l'atlante: per ogni pixel trova il punto del corpo e calcola colore, rilievo e finitura."""
    N = LATO
    chi = np.full((N, N), -1, dtype=np.int16)
    pos = np.zeros((N, N, 3), dtype=np.float32)
    tan = np.zeros((N, N, 3), dtype=np.float32)
    bit = np.zeros((N, N, 3), dtype=np.float32)
    for i, n in enumerate(PARTI):
        p, w = f[n], uv[n] * N
        T3 = p.V[p.F]
        d1, d2 = w[:, 1] - w[:, 0], w[:, 2] - w[:, 0]
        e1, e2 = T3[:, 1] - T3[:, 0], T3[:, 2] - T3[:, 0]
        det = d1[:, 0] * d2[:, 1] - d1[:, 1] * d2[:, 0]
        det = np.where(np.abs(det) < 1e-9, 1e-9, det)
        du = (e1 * d2[:, 1:2] - e2 * d1[:, 1:2]) / det[:, None]
        dv = (e2 * d1[:, 0:1] - e1 * d2[:, 0:1]) / det[:, None]
        nt = unita(np.cross(e1, e2))
        t = unita(du - nt * np.sum(du * nt, 1)[:, None])
        b = -dv
        b = unita(b - nt * np.sum(b * nt, 1)[:, None])
        lo = np.maximum(np.floor(w.min(axis=1) - 1.2), 0).astype(int)
        hi = np.minimum(np.ceil(w.max(axis=1) + 1.2), N - 1).astype(int)
        for k in range(len(w)):
            x0, y0 = lo[k]
            x1, y1 = hi[k]
            if x1 < x0 or y1 < y0:
                continue
            X, Y_ = np.meshgrid(np.arange(x0, x1 + 1) + 0.5, np.arange(y0, y1 + 1) + 0.5)
            px, py = X - w[k, 0, 0], Y_ - w[k, 0, 1]
            a = (px * d2[k, 1] - py * d2[k, 0]) / det[k]
            c = (py * d1[k, 0] - px * d1[k, 1]) / det[k]
            m = 1.0 / max(abs(det[k]) ** 0.5, 1.0)
            ok = (a > -m) & (c > -m) & (a + c < 1 + m)                 # un filo oltre il bordo
            dentro_ = (a > -1e-6) & (c > -1e-6) & (a + c < 1 + 1e-6)
            yy, xx = np.nonzero(ok)
            gy, gx = yy + y0, xx + x0
            libero = (chi[gy, gx] < 0) | dentro_[yy, xx]
            yy, xx, gy, gx = yy[libero], xx[libero], gy[libero], gx[libero]
            chi[gy, gx] = i
            pos[gy, gx] = T3[k, 0] + a[yy, xx, None] * e1[k] + c[yy, xx, None] * e2[k]
            tan[gy, gx] = t[k]
            bit[gy, gx] = b[k]
    col = np.zeros((N, N, 3), dtype=np.float32)
    nor = np.zeros((N, N, 3), dtype=np.float32)
    nor[..., 2] = 1
    orm = np.ones((N, N, 3), dtype=np.float32) * [1, 0.6, 0]
    e = 0.0005
    for i, n in enumerate(PARTI):
        yy, xx = np.nonzero(chi == i)
        if n == "visiera" or len(yy) == 0:
            continue
        for s in range(0, len(yy), 400000):
            y, x = yy[s:s + 400000], xx[s:s + 400000]
            P = pos[y, x].astype(np.float64)
            T = dipingi(n, P)
            hx = dipingi(n, P + tan[y, x] * e).h - dipingi(n, P - tan[y, x] * e).h
            hy = dipingi(n, P + bit[y, x] * e).h - dipingi(n, P - bit[y, x] * e).h
            nn = np.stack([-hx / (2 * e), -hy / (2 * e), np.ones(len(P))], 1)
            nn[:, :2] = np.clip(nn[:, :2], -1.6, 1.6)
            nor[y, x] = unita(nn)
            col[y, x] = T.c
            orm[y, x] = np.stack([np.clip(T.o, 0, 1), np.clip(T.r, 0.05, 1), np.clip(T.m, 0, 1)], 1)
    vuoto = chi < 0
    idx = ndimage.distance_transform_edt(vuoto, return_distances=False, return_indices=True)
    for A in (col, nor, orm):
        A[:] = A[idx[0], idx[1]]
    print("atlante pilota: occupato %.0f%%" % (100 * (1 - vuoto.mean())))
    srgb = np.where(col <= 0.0031308, col * 12.92, 1.055 * np.power(np.clip(col, 0.0031308, 1), 1 / 2.4) - 0.055)
    salva = lambda A, nome, q: Image.fromarray(np.round(np.clip(A, 0, 1) * 255).astype(np.uint8)).save(cartella / nome, quality=q, subsampling=0)
    salva(srgb, "pilota_colore.jpg", 85)
    salva(nor * 0.5 + 0.5, "pilota_normale.jpg", 84)
    salva(orm, "pilota_orm.jpg", 78)


# ------------------------------------------------------------------ uscita

def crea(fuori, tmp, aggiungi_materiali):
    officina(1.0, 0)
    f = forme()
    uv = stendi(f)
    cuoci(f, uv, tmp)
    base = []
    for n in PARTI:
        p = f[n]
        base.append((n, p.V[p.F].reshape(-1, 3), p.normali[p.F].reshape(-1, 3), uv[n].reshape(-1, 2)))
    g = Glb()
    aggiungi_materiali(g, ["pelle_tuta", "guanti", "stivali", "casco", "visiera"], MATERIALI)
    radice = g.nodo("pilota", extra={"nota": "stessa origine della moto: a terra a meta' del passo"})
    # scheletro
    O_ = ossa()
    nodi, M = {}, {}
    for n, (pa, a, b) in O_.items():
        R = dir_gioco(assi_osso(n).T).T                                   # colonne nel riferimento del gioco
        M[n] = (nel_gioco(a), R)
        if pa is None:
            nodi[n] = g.nodo(n, radice, M[n][0], quaternione(R))
        else:
            p0, R0 = M[pa]
            nodi[n] = g.nodo(n, nodi[pa], R0.T @ (M[n][0] - p0), quaternione(R0.T @ R))
    inv = np.zeros((len(O_), 4, 4), dtype=np.float32)
    for i, n in enumerate(O_):
        p0, R = M[n]
        inv[i, :3, :3], inv[i, :3, 3], inv[i, 3, 3] = R.T, -R.T @ p0, 1
    acc = g.accessor(inv.transpose(0, 2, 1).reshape(-1, 16), "MAT4", 5126)
    g.g["skins"] = [{"name": "scheletro_pilota", "inverseBindMatrices": acc, "joints": [nodi[n] for n in O_], "skeleton": nodi["bacino"]}]
    conteggi = {}
    for lod, meta in ((0, 1.0), (1, 10000), (2, 2000)):
        tot = sum(len(P) // 3 for _, P, _, _ in base)
        ost, pronti = [], []
        for n, P, N, U in base:
            primo, i2 = finitura.salda(P, U, decimali=6)
            V, F, U1, N1 = P[primo], i2.reshape(-1, 3), U[primo], N[primo]
            if lod:
                obiettivo = max(24, int(len(F) * meta / tot * (0.4 if n == "interno" else 1.0)))
                print('  riduco', n, len(F), '->', obiettivo, flush=True)
                V, F, u2 = sdf.alleggerisci(V, F, obiettivo, U1)
                from scipy.spatial import cKDTree
                j = cKDTree(P).query(V)[1]
                Nv = N[j]
                V, N1, U1 = V[F].reshape(-1, 3), Nv[F].reshape(-1, 3), u2.reshape(-1, 2)
                primo, i2 = finitura.salda(V, N1, U1, decimali=5)
                V, N1, U1, F = V[primo], N1[primo], U1[primo], i2.reshape(-1, 3)
            F = F[(F[:, 0] != F[:, 1]) & (F[:, 1] != F[:, 2]) & (F[:, 0] != F[:, 2])]
            pronti.append((n, V, N1, U1, F))
            if n != "visiera":
                ost.append((V, F))
        parti = {}
        for n, V, N1, U1, F in pronti:
            a = finitura.ombra(V, N1, ost, (40, 28, 20)[lod], 0.20)[:, None]
            W = pesi(V, n)
            top = np.argsort(-W, axis=1)[:, :4]
            w = np.take_along_axis(W, top, 1)
            w = w / w.sum(axis=1, keepdims=True)
            top[w <= 0] = 0
            k = 0.30 + 0.70 * a ** 1.1
            parti.setdefault(MAT[n], []).append((V, N1, U1, F, np.concatenate([k, k, k, a], 1), top, w))
        lista = []
        for m, L in parti.items():
            off = np.cumsum([0] + [len(x[0]) for x in L])
            c = lambda i: np.concatenate([x[i] for x in L])
            lista.append(dict(mat=m, P=nel_gioco(c(0)), N=unita(dir_gioco(c(1))), uv=None if m == "visiera" else c(2),
                              F=np.concatenate([x[3] + o for x, o in zip(L, off)]), col=c(4), giunti=c(5), pesi=c(6)))
        nome = "pilota_lod%d" % lod
        conteggi["lod%d" % lod] = sum(len(p["F"]) for p in lista)
        g.nodo(nome, radice, mesh=g.mesh(nome, lista), skin=0)
        print(nome, conteggi["lod%d" % lod], {p["mat"]: len(p["F"]) for p in lista}, flush=True)
    nome = "pilota_strada.glb" if INTEGRALE else "pilota.glb"
    byte = g.scrivi(fuori / nome)
    print("%s %.2f MB" % (nome, byte / 1e6))
    return conteggi
