# Ultima mano ai pezzi: normali pulite (pesate sull'area, spigoli vivi dove servono) e ombra di contatto
# (occlusione ambientale) cotta nei vertici.

import math

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from forme import unita


def normali_angoli(p):
    """Normale di ogni angolo di ogni triangolo (F, 3, 3)."""
    if p.normali is not None:
        return p.normali[p.F]
    V, F = p.V, p.F
    _, uni = np.unique(np.round(V, 5), axis=0, return_inverse=True)
    G = uni.reshape(-1)[F]
    a, b, c = V[F[:, 0]], V[F[:, 1]], V[F[:, 2]]
    fn = np.cross(b - a, c - a)
    area = np.linalg.norm(fn, axis=1)
    fu = fn / np.maximum(area, 1e-15)[:, None]
    ang = []
    for i in range(3):
        e1, e2 = unita(V[F[:, (i + 1) % 3]] - V[F[:, i]]), unita(V[F[:, (i + 2) % 3]] - V[F[:, i]])
        ang.append(np.arccos(np.clip(np.sum(e1 * e2, axis=1), -1, 1)))
    ang = np.stack(ang, 1)
    nodi = G.ravel()
    faccia = np.repeat(np.arange(len(F)), 3)
    ordine = np.argsort(nodi, kind="stable")
    nodi_o, facce_o, peso_o = nodi[ordine], faccia[ordine], (ang.ravel() * np.repeat(area, 3))[ordine]
    inizio = np.searchsorted(nodi_o, nodi_o, "left")
    quanti = np.searchsorted(nodi_o, nodi_o, "right") - inizio
    i = np.repeat(np.arange(len(nodi_o)), quanti)
    j = np.repeat(inizio, quanti) + (np.arange(len(i)) - np.repeat(np.cumsum(quanti) - quanti, quanti))
    vicini = np.sum(fu[facce_o[i]] * fu[facce_o[j]], axis=1) > math.cos(math.radians(p.angolo))
    i, j = i[vicini], j[vicini]
    somma = np.zeros((len(nodi_o), 3))
    for k in range(3):
        somma[:, k] = np.bincount(i, fu[facce_o[j], k] * peso_o[j], len(nodi_o))
    N = np.empty((len(F) * 3, 3))
    N[ordine] = unita(somma)
    N = N.reshape(-1, 3, 3)
    male = np.linalg.norm(N, axis=2) < 0.5
    N[male] = np.repeat(fu[:, None], 3, 1)[male]
    return N


def accorpa_normali(P, N, cos=0.9945):
    """Nello stesso punto le normali quasi uguali (entro 6 gradi) diventano una sola: meno vertici, stesso aspetto."""
    _, g = np.unique(np.round(P, 5), axis=0, return_inverse=True)
    g = g.reshape(-1)
    fuori, libero = N.copy(), np.arange(len(N))
    for _ in range(10):
        if not len(libero):
            break
        _, primo, inv = np.unique(g[libero], return_index=True, return_inverse=True)
        capo = N[libero[primo]][inv.reshape(-1)]
        preso = np.sum(capo * N[libero], axis=1) > cos
        fuori[libero[preso]] = capo[preso]
        libero = libero[~preso]
    return fuori


def salda(P, *altri, decimali=5):
    """Unisce gli angoli uguali. P e altri: (n, k). Restituisce indici unici e mappa."""
    chiave = np.concatenate([np.round(P, 6)] + [np.round(a, decimali - 1) if a.shape[1] != 3 else np.round(a, min(2, decimali - 1)) for a in altri], axis=1)
    _, primo, inv = np.unique(chiave, axis=0, return_index=True, return_inverse=True)
    return primo, inv.reshape(-1)


def direzioni(n):
    """Direzioni sulla semisfera, piu' fitte verso l'alto (peso coseno)."""
    i = np.arange(n) + 0.5
    r = np.sqrt(i / n)
    a = math.pi * (1 + math.sqrt(5)) * i
    return np.stack([r * np.cos(a), r * np.sin(a), np.sqrt(1 - r * r)], 1)


def ombra(P, N, ostacoli, raggi=36, lontano=0.22):
    """Quanto cielo vede ogni punto (1 = libero, 0 = chiuso). ostacoli = lista di (V, F)."""
    V, F, base = [], [], 0
    for v, f in ostacoli:
        V.append(v)
        F.append(f + base)
        base += len(v)
    bvh = BVHTree.FromPolygons(np.concatenate(V).tolist(), np.concatenate(F).tolist(), all_triangles=True)
    D = direzioni(raggi)
    s = np.where(N[:, 2] >= 0, 1.0, -1.0)
    a = -1.0 / (s + N[:, 2])
    b = N[:, 0] * N[:, 1] * a
    T = np.stack([1 + s * N[:, 0] ** 2 * a, s * b, -s * N[:, 0]], 1)
    B = np.stack([b, s + N[:, 1] ** 2 * a, -N[:, 1]], 1)
    base_p = P + N * 0.0007
    r = np.zeros(len(P))
    lancia = bvh.ray_cast
    for i in range(len(P)):
        W = (D[:, 0:1] * T[i] + D[:, 1:2] * B[i] + D[:, 2:3] * N[i]).tolist()
        o = Vector(base_p[i])
        somma = 0.0
        for w in W:
            d = lancia(o, w, lontano)[3]
            if d is not None:
                somma += 1.0 - 0.75 * d / lontano
        r[i] = somma
    return np.clip(1.0 - r / raggi, 0, 1)
