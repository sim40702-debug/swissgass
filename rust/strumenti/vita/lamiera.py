# Lamiere del livello vicino: una superficie liscia tagliata sul disegno di fari, griglie e fughe.
#
# La superficie e' una funzione S(u, v) -> punto; il disegno sta nel piano (u, v), in metri. Le linee del disegno diventano
# spigoli veri della maglia (triangolazione di Delaunay vincolata), quindi i contorni sono puliti; le normali vengono dalla
# superficie e non dai triangoli, quindi la vernice e' liscia comunque siano tagliati.
import numpy as np
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt


def unita(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def tondo(P, r, passo=0.012):
    """Contorno chiuso con gli angoli raccordati (raggio r, o uno per angolo) e punti fitti quanto basta."""
    P = [np.array(p, float) for p in P]
    r = np.broadcast_to(r, len(P))
    V = []
    for i, p in enumerate(P):
        a, b = P[i - 1] - p, P[(i + 1) % len(P)] - p
        la, lb = np.linalg.norm(a), np.linalg.norm(b)
        a, b = a / la, b / lb
        q = np.arccos(np.clip(a @ b, -1, 1))
        t = min(r[i] / np.tan(q / 2), la * 0.48, lb * 0.48)
        if t < 1e-4:
            V.append(p)
            continue
        n = max(3, int(np.ceil((np.pi - q) / 0.28)) + 1)
        for s in np.linspace(0, 1, n):                                       # curva quadratica: basta per un raccordo
            V.append(p + a * t * (1 - s) ** 2 + b * t * s ** 2)
    return infittisci(np.array(V), max(passo * 5, 0.05), True)


def infittisci(P, passo, chiuso=False):
    P = np.asarray(P, float)
    fuori = []
    for i in range(len(P) - (0 if chiuso else 1)):
        a, b = P[i], P[(i + 1) % len(P)]
        n = max(1, int(np.ceil(np.linalg.norm(b - a) / passo)))
        fuori += [a + (b - a) * k / n for k in range(n)]
    if not chiuso:
        fuori.append(P[-1])
    return np.array(fuori)


def allarga(P, d):
    """Contorno spostato in fuori di d (negativo = in dentro)."""
    P = np.asarray(P, float)
    a, b = unita(P - np.roll(P, 1, 0)), unita(np.roll(P, -1, 0) - P)
    area = np.sum(P[:, 0] * np.roll(P[:, 1], -1) - np.roll(P[:, 0], -1) * P[:, 1])
    s = 1 if area > 0 else -1
    na, nb = np.stack([a[:, 1], -a[:, 0]], 1) * s, np.stack([b[:, 1], -b[:, 0]], 1) * s
    m = unita(na + nb)
    return P + m * (d / np.maximum(np.sum(m * na, 1), 0.5))[:, None]


def striscia(P, larga, passo=0.09):
    """Contorno di una linea spezzata larga `larga`."""
    P = infittisci(P, passo)
    t = unita(np.gradient(P, axis=0))
    o = np.stack([-t[:, 1], t[:, 0]], 1) * larga / 2
    return np.concatenate([P + o, (P - o)[::-1]])


def dentro(Q, P):
    """Quali punti Q stanno nel contorno P."""
    x, y = Q[:, 0:1], Q[:, 1:2]
    a, b = P, np.roll(P, -1, 0)
    taglia = (a[:, 1] > y) != (b[:, 1] > y)
    dy = np.where(np.abs(b[:, 1] - a[:, 1]) < 1e-15, 1e-15, b[:, 1] - a[:, 1])
    return (np.sum(taglia & (x < a[:, 0] + (y - a[:, 1]) / dy * (b[:, 0] - a[:, 0])), 1) % 2) == 1


class Lamiera:
    def __init__(self, S, bordo, punti, verso):
        """S(u, v) su vettori; `bordo` = contorno chiuso; `punti` = griglia interna; `verso` = da che parte e' fuori."""
        self.S, self.bordo, self.punti, self.verso = S, np.asarray(bordo, float), np.asarray(punti, float), np.array(verso, float)
        self.zone = []                                                       # (contorno, nome): conta l'ultima che copre

    def zona(self, contorno, nome):
        self.zone.append((np.asarray(contorno, float), nome))

    def normale(self, Q):
        e = 1e-3
        du = self.S(Q[:, 0] + e, Q[:, 1]) - self.S(Q[:, 0] - e, Q[:, 1])
        dv = self.S(Q[:, 0], Q[:, 1] + e) - self.S(Q[:, 0], Q[:, 1] - e)
        n = unita(np.cross(du, dv))
        return n * np.where(n @ self.verso < 0, -1, 1)[:, None]

    def taglia(self):
        """{nome: (Q, F)}: i triangoli di ogni zona nel piano; `None` = la vernice che resta."""
        contorni = [self.bordo] + [c for c, _ in self.zone]
        # i punti della griglia troppo vicini a una linea farebbero triangoli a scheggia
        tieni = dentro(self.punti, self.bordo)
        for c in contorni:
            a, b = c, np.roll(c, -1, 0)
            ab = b - a
            t = np.clip(np.einsum("ijk,jk->ij", self.punti[:, None] - a[None], ab) / np.maximum(np.sum(ab * ab, 1), 1e-12), 0, 1)
            d = np.linalg.norm(self.punti[:, None] - (a[None] + ab[None] * t[..., None]), axis=2).min(1)
            tieni &= d > 0.016
        V = [Vector(p) for p in self.punti[tieni]]
        facce = []
        for c in contorni:
            facce.append(list(range(len(V), len(V) + len(c))))
            V += [Vector(p) for p in c]
        P, _, F, _, _, _ = delaunay_2d_cdt(V, [], facce, 0, 1e-5, False)
        P, F = np.array([p[:] for p in P]), np.array([f[:] for f in F])
        m = P[F].mean(1)
        chi = np.full(len(F), -1)
        for i, c in enumerate(contorni):
            chi[dentro(m, c)] = np.where(chi[dentro(m, c)] < 0, -1 if i else 0, i) if i else 0
        a, b, c = P[F[:, 0]], P[F[:, 1]], P[F[:, 2]]
        area = np.abs((b - a)[:, 0] * (c - a)[:, 1] - (b - a)[:, 1] * (c - a)[:, 0])
        out = {}
        for i in range(len(contorni)):
            G = F[(chi == i) & (area > 1e-9)]
            if len(G):
                nome = self.zone[i - 1][1] if i else None
                if nome in out:
                    out[nome] = (P, np.vstack([out[nome][1], G]))
                else:
                    out[nome] = (P, G)
        return out

    def pezzo(self, modello, Q, F, parte, col, dentro_=0.0, perno=0):
        """Triangoli del piano portati sulla superficie, `dentro_` metri sotto la pelle."""
        usati, F = np.unique(F, return_inverse=True)
        F = F.reshape(-1, 3)
        Q = Q[usati]
        N = self.normale(Q)
        V = self.S(Q[:, 0], Q[:, 1]) - N * dentro_
        e = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]])
        storti = np.sum(e * N[F].sum(1), 1) < 0
        F[storti] = F[storti][:, ::-1]
        modello.metti(V, F, parte, col, perno, 60)
        if modello.pezzi:
            modello.pezzi[-1].normali = N

    def parete(self, modello, contorno, fondo, parte, col, da=0.0):
        """Fianchi di un incasso: dal bordo sulla pelle fino a `fondo` metri dentro."""
        C = np.vstack([contorno, contorno[:1]])
        P, N = self.S(C[:, 0], C[:, 1]), self.normale(C)
        G = np.stack([P - N * da, P - N * fondo], 1)
        c = G.mean((0, 1))
        e = np.cross(G[1, 0] - G[0, 0], G[0, 1] - G[0, 0])
        modello.griglia(G, parte, col, 0, 50, gira=e @ (c - G[0, 0]) < 0)
