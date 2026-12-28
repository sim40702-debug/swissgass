# Attrezzi per i modelli della vita (traffico, passanti, uccelli, barche): tanti esemplari, pochi triangoli, un materiale solo.
#
# Mentre si costruisce: X avanti, Y sinistra, Z su, origine a terra in mezzo agli assi. Ogni pezzo ha un colore (lineare), una
# PARTE (che cosa e' quella superficie: la legge shaders/vita.wesl) e un PERNO (la ruota o l'osso con cui si muove, 0 = fermo).
import sys
from pathlib import Path

import numpy as np

QUI = Path(__file__).resolve().parent
sys.path.insert(0, str(QUI.parent / "moto"))
sys.dont_write_bytecode = True

import finitura  # noqa: E402
from forme import Pezzo, officina, scatola, specchio, tornio, triangola, tubo, unita  # noqa: E402,F401
from glb import Glb  # noqa: E402

# gli stessi numeri di shaders/vita_posa.wesl
PARTE = dict(opaco=0, vernice=1, metallo=2, vetro=3, faro=4, stop=5, freccia_s=6, freccia_d=7, gomma=8, targa=9, cromo=10,
             tessuto=11, pelle=12, sopra=13, sotto=14, capelli=15, ombrello=16, penna=17, scritta=18, finestrino=19, scia=20, scritta_a=21, scritta_b=22)


def colore(esa):
    """sRGB 0xRRGGBB -> lineare."""
    c = np.array([(esa >> 16) & 255, (esa >> 8) & 255, esa & 255]) / 255
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


class Modello:
    def __init__(self):
        self.pezzi = []

    def metti(self, V, F, parte="opaco", col=0xffffff, perno=0, angolo=38.0, uv=None, due_facce=False):
        V, F = np.asarray(V, float).reshape(-1, 3), np.asarray(F, int).reshape(-1, 3)
        a, b, c = V[F[:, 0]], V[F[:, 1]], V[F[:, 2]]
        F = F[np.linalg.norm(np.cross(b - a, c - a), axis=1) > 1e-10]
        if due_facce:
            F = np.vstack([F, F[:, ::-1]])
        if not len(F):
            return
        p = Pezzo(V, F, "x", uv, None, angolo)
        p.parte, p.col, p.perno = PARTE[parte], colore(col) if isinstance(col, int) else np.asarray(col, float), perno
        self.pezzi.append(p)

    def pezzo(self, p, parte="opaco", col=0xffffff, perno=0):
        """Un pezzo fatto con gli attrezzi delle moto."""
        self.metti(p.V, p.F, parte, col, perno, p.angolo)

    def griglia(self, G, parte="opaco", col=0xffffff, perno=0, angolo=38.0, gira=False, uv=None):
        """Superficie da una griglia (n, m, 3) di punti; il davanti e' dalla parte di d(m) x d(n), `gira` lo rovescia."""
        G = np.asarray(G, float)
        n, m = G.shape[:2]
        i, j = np.meshgrid(np.arange(n - 1), np.arange(m - 1), indexing="ij")
        a, b, c, d = i * m + j, i * m + j + 1, (i + 1) * m + j + 1, (i + 1) * m + j
        F = np.concatenate([np.stack([a, b, c], -1).reshape(-1, 3), np.stack([a, c, d], -1).reshape(-1, 3)])
        self.metti(G.reshape(-1, 3), F[:, ::-1] if gira else F, parte, col, perno, angolo, uv)

    def specchia(self, da=0):
        """Copia a destra tutto cio' che e' stato messo dal pezzo `da` in poi."""
        for p in list(self.pezzi[da:]):
            q = specchio(p)
            q.parte = {6: 7, 7: 6}.get(p.parte, p.parte)
            q.col, q.perno = p.col, p.perno + 1 if p.perno else 0
            self.pezzi.append(q)

    def triangoli(self):
        return sum(len(p.F) for p in self.pezzi)

    def finito(self, raggi=20, lontano=0.5, terra=True):
        """Vertici unici con normale e ombra: dizionario pronto per il file (assi del gioco)."""
        P, N, U, C, B = [], [], [], [], []
        for p in self.pezzi:
            n = finitura.normali_angoli(p)
            P.append(p.V[p.F].reshape(-1, 3))
            N.append(finitura.accorpa_normali(P[-1], n.reshape(-1, 3)))
            k = len(P[-1])
            U.append(p.uv[p.F].reshape(-1, 2) if p.uv is not None else np.zeros((k, 2)))
            C.append(np.repeat(p.col[None], k, 0))
            B.append(np.tile([float(p.perno), float(p.parte)], (k, 1)))
        P, N, U, C, B = (np.concatenate(x) for x in (P, N, U, C, B))
        primo, inv = finitura.salda(P, N, U, C, B)
        P, N, U, C, B = P[primo], unita(N[primo]), U[primo], C[primo], B[primo]
        F = inv.reshape(-1, 3)
        F = F[(F[:, 0] != F[:, 1]) & (F[:, 1] != F[:, 2]) & (F[:, 0] != F[:, 2])]
        if raggi:
            ost = [(p.V, p.F) for p in self.pezzi if p.parte not in (3,)]
            if terra:
                ost.append((np.array([[-30, -30, 0], [30, -30, 0], [30, 30, 0], [-30, 30, 0.0]]), np.array([[0, 1, 2], [0, 2, 3]])))
            o = finitura.ombra(P, N, ost, raggi, lontano)
        else:
            o = np.ones(len(P))
        g = lambda A: np.stack([-A[:, 1], A[:, 2], -A[:, 0]], 1)
        return dict(P=g(P), N=g(N), uv=U, uv1=B, col=np.column_stack([np.clip(C, 0, 1), o]), F=F)


class File(Glb):
    """Un .glb con sole mesh: il gioco le prende per numero, nell'ordine in cui sono scritte."""

    def __init__(self):
        super().__init__()
        self.materiale("vita")

    def aggiungi(self, nome, p):
        a = {"POSITION": self.accessor(p["P"].astype(np.float32), "VEC3", 5126, 34962, limiti=True),
             "NORMAL": self.accessor(p["N"].astype(np.float32), "VEC3", 5126, 34962),
             "TEXCOORD_0": self.accessor(p["uv"].astype(np.float32), "VEC2", 5126, 34962),
             "TEXCOORD_1": self.accessor(p["uv1"].astype(np.float32), "VEC2", 5126, 34962),
             "COLOR_0": self.accessor(np.round(np.sqrt(np.clip(p["col"], 0, 1)) * 255).astype(np.uint8), "VEC4", 5121, 34962, norm=True)}
        I = p["F"].reshape(-1).astype(np.uint16 if len(p["P"]) < 65535 else np.uint32)
        i = self.accessor(I, "SCALAR", 5123 if I.dtype == np.uint16 else 5125, 34963)
        self.g["meshes"].append({"name": nome, "primitives": [{"attributes": a, "indices": i, "material": 0}]})
        self.nodo(nome, mesh=len(self.g["meshes"]) - 1)


def tra(xs, ys, x):
    """Interpolazione morbida (senza sbalzi) tra punti dati."""
    from scipy.interpolate import PchipInterpolator
    return PchipInterpolator(xs, ys)(np.clip(x, xs[0], xs[-1]))
