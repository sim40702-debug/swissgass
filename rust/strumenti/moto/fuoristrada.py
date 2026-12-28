# Pezzi comuni a SM 690 ed Enduro 450: usano telaio, motore e ciclistica della SM 450 con plastiche proprie.

import math

import numpy as np

import carene
import ciclistica as cic
import motore as mot
from corpi import *
from forme import O, TAU, giro, guscio, lastra_lato

NODI_IN_PIU = {"silenziatore": ("telaio", None, False), "portatarga": ("telaio", None, False), "specchi": ("sterzo", PERNO_STERZO, True), "paramani": ("sterzo", PERNO_STERZO, True)}


def con_materiali(fa, mappa, nodi=None):
    """Chiama una funzione della SM 450 e cambia i materiali dei pezzi appena creati."""
    i = len(O.pezzi)
    r = fa()
    for p in O.pezzi[i:]:
        p.mat = mappa.get(p.mat, p.mat)
    return r


def leve():
    cic.comandi(paramani=False, specchi=False)


def specchi_e_paramani(mat):
    for l in (1, -1):
        d = unita(D_MANOPOLA * v3(1, l, 1))
        gc = MANOPOLA * v3(1, l, 1)
        with O.nodo("specchi"):
            cic.specchietto(l, gc - d * 0.112, d)
        with O.nodo("paramani"):
            con_materiali(lambda: cic.paramano(l, gc, d, unita(v3(0.93, 0, -0.30))), {"vernice_grafica": mat})


def parafango_alto(st, mat, mat_punta=None, taglio=None, sotto_mat="plastica_nera", z_piastra=0.79):
    """Parafango alto sotto la piastra. st: x, z del colmo, mezza larghezza, quanto scendono i fianchi (da dietro a davanti)."""
    ctrl = []
    for x, z, w, h in st:
        riga = []
        for t in (-1, -0.93, -0.62, -0.25, 0, 0.25, 0.62, 0.93, 1):
            a = abs(t)
            giu = h * (0.0 if a < 0.01 else (0.10 if a < 0.3 else (0.30 if a < 0.7 else (0.66 if a < 0.95 else 1.0))))
            riga.append((x - 0.010 * a ** 2.4, -w * (t if a < 0.95 else (1.0 if t > 0 else -1.0)), z - giu + (0.004 if a < 0.01 else 0)))
        ctrl.append(riga)
    n = O.n(46, 10)
    G = superficie(np.array(ctrl), n, O.n(28, 7))[::-1]
    if mat_punta:
        k = int(np.argmin(np.abs(G[:, len(G[0]) // 2, 0] - taglio)))
        O.metti(guscio(G[k:], 0.003, mat))
        O.metti(guscio(G[:k + 1], 0.003, mat_punta))
    else:
        O.metti(guscio(G, 0.003, mat))
    O.metti(scatola(v3(1.245, 0, z_piastra - 0.006), (0.10, 0.075, 0.030), 0.010, sotto_mat, giro((0, 1, 0), -8), 2), lod=1)
    for x in (1.215, 1.275):
        for l in (1, -1):
            O.metti(vite(v3(x, 0.028 * l, float(np.interp(x, [s[0] for s in st], [s[1] for s in st])) - 0.004), (0, 0, 1), 0.0045, rondella=True), lod=0)


def attacchi_mascherina(fn, zz=(0.55, 0.735)):
    for l in (1, -1):
        for s in zz:
            O.metti(tornio([(0.0300, -0.008), (0.0335, -0.008), (0.0335, 0.008), (0.0300, 0.008)], forc(s, 0, Y_STELI * l), ASSE, "gomma", 20), lod=0)
            p = forc(s, 0.030, Y_STELI * l * 0.96)
            q = proietta(fn, lato(l), np.array([[p[0] + 0.045, max(p[2], 0.90)]]))[0]
            O.metti(tubo([p, q - Y * 0.004 * l], 0.0055, "plastica_nera", 7), lod=0)


def strumentino(c=(1.182, 0, 1.095)):
    import avantreno as av
    av.strumento_tft(v3(c), (-0.72, 0, 0.69), 0.092, 0.052)
    O.metti(tubo([v3(c) - v3(-0.01, 0, 0.02), asse_sterzo(0.80) + AVANTI * 0.030], 0.008, "plastica_nera", 8), lod=0)


def frecce_davanti(p):
    for l in (1, -1):
        q = v3(p) * v3(1, l, 1)
        O.metti(tubo([q - Y * l * 0.050, q - Y * l * 0.018], 0.0050, "gomma", 8), lod=1)
        freccia(q, l, 1)
