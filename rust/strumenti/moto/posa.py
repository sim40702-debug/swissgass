# Mette il pilota esistente (pilota.glb) su un altro veicolo: stesse ossa e stesse lunghezze, posa nuova.
# Tutto negli assi del gioco (metri, +X destra, +Y su, -Z avanti). Il risultato va nel json del veicolo, "pilota" -> "ossa",
# con lo stesso formato di sm450.json: il gioco lo puo' usare come posa di riposo.

import json
import math
from pathlib import Path

import numpy as np

from glb import dir_gioco, nel_gioco, quaternione
from misure import *


def matrice(q):
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


def rx(g):
    c, s = math.cos(math.radians(g)), math.sin(math.radians(g))
    return np.array([[1, 0, 0], [0, c, -s], [0, s, c]])


def u(v):
    return np.asarray(v, float) / np.linalg.norm(v)


def due(a, c, l1, l2, verso):
    d = c - a
    L = np.linalg.norm(d)
    teso = L / (l1 + l2)
    L = min(L, (l1 + l2) * 0.999)
    e = d / np.linalg.norm(d)
    x = (l1 * l1 - l2 * l2 + L * L) / (2 * L)
    h = math.sqrt(max(l1 * l1 - x * x, 0))
    v = np.asarray(verso, float)
    v = u(v - e * (v @ e))
    return a + e * x + v * h, a + e * L, teso


def base(a, b, n):
    y = u(b - a)
    x = u(n - y * (n @ y))
    return np.stack([x, y, np.cross(x, y)], 1)


def posa(rif, bacino, mani, piedi, busto=0.0, schiena=0.0, testa=0.0, polso=0.0, piede=0.0, gomiti=(1.0, 0.25, 0.25), ginocchia=(0.35, 0.3, -1.0), piede_giro=0.0):
    """rif: sm450.json letto. bacino: punto (gioco). mani/piedi: {"sinistra": (centro, asse verso fuori)} / {"sinistra": pedana}.
    busto, schiena: gradi in piu' in avanti rispetto alla posa della SM 450 (bacino e colonna); testa: gradi in piu' (+ = in giu')."""
    R0 = {n: matrice(o["rotazione_mondo"]) for n, o in rif["pilota"]["ossa"].items()}
    A0 = {n: np.array(o["inizio"]) for n, o in rif["pilota"]["ossa"].items()}
    B0 = {n: np.array(o["fine"]) for n, o in rif["pilota"]["ossa"].items()}
    padre = {n: o["padre"] for n, o in rif["pilota"]["ossa"].items()}
    D, A = {"bacino": rx(-busto)}, {"bacino": np.asarray(bacino, float)}
    segue = lambda n: A[padre[n]] + D[padre[n]] @ (A0[n] - A0[padre[n]])
    tot = busto
    for n, k in (("colonna_1", 0.34), ("colonna_2", 0.33), ("colonna_3", 0.33)):
        tot += schiena * k
        A[n] = segue(n)
        D[n] = rx(-tot)
    A["collo"] = segue("collo")
    D["collo"] = rx(-(tot * 0.45 + testa * 0.5))
    A["testa"] = segue("testa")
    D["testa"] = rx(-testa)
    avviso = []
    for s, nome, l in (("s", "sinistra", -1), ("d", "destra", 1)):
        c, b, a, m = ("clavicola_" + s, "braccio_" + s, "avambraccio_" + s, "mano_" + s)
        A[c], D[c] = segue(c), D["colonna_3"]
        # clavicola un po' verso la mano
        A[b] = segue(b)
        g0, d0 = np.array(rif["mani"][nome]["centro"]), u(rif["mani"][nome]["asse_verso_fuori"])
        g1, d1 = np.asarray(mani[nome][0], float), u(mani[nome][1])
        av = mani[nome][2] if len(mani[nome]) > 2 else (0, 0, -1)
        f0 = np.array([0, 0, -1.0])
        f0 = u(f0 - d0 * (f0 @ d0))
        f1 = u(np.asarray(av, float) - d1 * (np.asarray(av, float) @ d1))
        k = math.radians(polso)
        f1 = f1 * math.cos(k) - np.array([0, 1, 0]) * math.sin(k)
        f1 = u(f1 - d1 * (f1 @ d1))
        Rg = np.stack([d1, f1, np.cross(d1, f1)], 1) @ np.stack([d0, f0, np.cross(d0, f0)], 1).T
        w = g1 + Rg @ (A0[m] - g0)
        l1, l2 = np.linalg.norm(A0[a] - A0[b]), np.linalg.norm(A0[m] - A0[a])
        e, w, teso = due(A[b], w, l1, l2, (l * gomiti[0], gomiti[1], gomiti[2]))
        if teso > 0.985:
            avviso.append("braccio %s teso %.2f" % (s, teso))
        n0 = np.cross(A0[a] - A0[b], A0[m] - A0[a])
        n1 = np.cross(e - A[b], w - e)
        D[b] = base(A[b], e, n1) @ base(A0[b], A0[a], n0).T
        A[a], D[a] = e, base(e, w, n1) @ base(A0[a], A0[m], n0).T
        A[m], D[m] = w, Rg
        co, st, pi, pu = ("coscia_" + s, "stinco_" + s, "piede_" + s, "punta_" + s)
        A[co] = segue(co)
        p0, p1 = np.array(rif["piedi"][nome]["pedana"]), np.asarray(piedi[nome], float)
        G = math.radians(piede_giro * -l)
        Rp = np.array([[math.cos(G), 0, math.sin(G)], [0, 1, 0], [-math.sin(G), 0, math.cos(G)]]) @ rx(-piede)
        w = p1 + Rp @ (A0[pi] - p0)
        l1, l2 = np.linalg.norm(A0[st] - A0[co]), np.linalg.norm(A0[pi] - A0[st])
        e, w, teso = due(A[co], w, l1, l2, (l * ginocchia[0], ginocchia[1], ginocchia[2]))
        if teso > 0.985:
            avviso.append("gamba %s tesa %.2f" % (s, teso))
        n0 = np.cross(A0[st] - A0[co], A0[pi] - A0[st])
        n1 = np.cross(e - A[co], w - e)
        D[co] = base(A[co], e, n1) @ base(A0[co], A0[st], n0).T
        A[st], D[st] = e, base(e, w, n1) @ base(A0[st], A0[pi], n0).T
        A[pi], D[pi] = w, Rp
        A[pu] = segue(pu)
        D[pu] = Rp
    t = lambda v: [round(float(x), 4) for x in v]
    ossa = {}
    for n, o in rif["pilota"]["ossa"].items():
        ossa[n] = {"padre": o["padre"], "lunghezza": o["lunghezza"], "inizio": t(A[n]), "fine": t(A[n] + D[n] @ (B0[n] - A0[n])), "rotazione_mondo": [round(x, 5) for x in quaternione(D[n] @ R0[n])]}
    occhi = A["testa"] + D["testa"] @ (np.array(rif["occhi"]) - A0["testa"])
    return ossa, t(occhi), avviso


def riferimento(cartella):
    return json.load(open(Path(cartella) / "sm450.json"))
