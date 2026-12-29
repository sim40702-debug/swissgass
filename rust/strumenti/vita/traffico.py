# I veicoli del traffico:  blender -b -t 2 -P strumenti/vita/traffico.py -- [--solo berlina] [--fuori cartella]
# Otto mezzi inventati, tre livelli ciascuno, piu' i vetri veri del livello vicino. Misure uguali a sg_vita/src/mezzi.rs.
import json
import struct
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from base import *  # noqa: E402,F403
import numpy as np  # noqa: E402
from lamiera import Lamiera, allarga, striscia, tondo  # noqa: E402

ARG = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
FUORI = Path(ARG[ARG.index("--fuori") + 1]) if "--fuori" in ARG else QUI.parents[1] / "risorse" / "vita"
NERO, SCURO, GRIGIO = 0x0c0c0d, 0x1b1c1e, 0x8f9296

# lungo, largo, alto, sbalzo davanti, passo, raggio ruota
MISURE = dict(utilitaria=(3.85, 1.70, 1.50, 0.78, 2.48, 0.30), berlina=(4.65, 1.82, 1.44, 0.88, 2.80, 0.33),
              familiare=(4.70, 1.83, 1.49, 0.90, 2.80, 0.33), suv=(4.50, 1.88, 1.66, 0.88, 2.68, 0.36),
              furgone=(5.60, 2.02, 2.50, 0.95, 3.45, 0.34), camion=(8.20, 2.45, 3.40, 1.35, 4.60, 0.48),
              bus=(11.90, 2.54, 3.20, 2.70, 5.90, 0.48), scooter=(1.95, 0.72, 1.72, 0.32, 1.33, 0.25),
              coda=(5.90, 2.54, 3.20, 3.00, 0.0, 0.48))                  # la seconda cassa dello snodato: un asse solo, che non gira
ORDINE = list(MISURE)
LINEE = ("1 ASCONA", "315 VALLEMAGGIA")


def ruota(m, x, y, r, larga, perno, lod, col=0xa4a7ab, pesante=False):
    """Ruota sinistra col centro in (x, y, r); quella destra la fa lo specchio. Cinque razze: lo shader gira di un quinto alla volta."""
    lati = {0: 30, 1: 15, 2: 10}[lod]
    a = np.linspace(0, 2 * np.pi, lati + 1)
    c = np.stack([np.cos(a), np.sin(a)], 1)
    rc = r * (0.60 if pesante else 0.70)
    prof = {0: [(rc, 0.42), (r * 0.93, 0.5), (r, 0.40), (r, -0.40), (r * 0.93, -0.5), (rc, -0.5)],
            1: [(rc, 0.42), (r, 0.44), (r, -0.5)], 2: [(rc, 0.40), (r, 0.42), (r, -0.4)]}[lod]
    G = np.array([[(x + p[0] * u, y + p[1] * larga, r + p[0] * v) for u, v in c] for p in prof])
    m.griglia(G, "gomma", 0x141414, perno, 40, gira=True)
    if lod == 2:
        V = [(x, y + larga * 0.36, r)] + [(x + rc * u, y + larga * 0.40, r + rc * v) for u, v in c[:-1]]
        m.metti(V, [(0, k + 1, (k + 1) % lati + 1)[::-1] for k in range(lati)], "metallo", 0x6f7276, perno)
        return
    # canale scuro, poi cinque razze e mozzo
    fondo = y - larga * 0.05
    G = np.array([[(x + q * u, yy, r + q * v) for u, v in c] for q, yy in ((rc, y + larga * 0.42), (rc * 0.93, y + larga * 0.36), (rc * 0.90, fondo), (0.0, fondo))])
    m.griglia(G[:2], "metallo", col, perno, 40, gira=True)
    m.griglia(G[1:], "opaco", 0x202124, perno, 40, gira=True)
    if pesante:
        prof = [(rc * 0.93, 0.30), (rc * 0.55, 0.16), (rc * 0.42, 0.44), (0, 0.46)]
        G = np.array([[(x + q * u, y + larga * yy, r + q * v) for u, v in c] for q, yy in prof])
        m.griglia(G, "metallo", 0x9b9ea2, perno, 30, gira=True)
        return
    for k in range(5):
        b = k * 2 * np.pi / 5 + np.pi / 2
        e, t = np.array([np.cos(b), np.sin(b)]), np.array([-np.sin(b), np.cos(b)])
        sez = [(0.0, 0.085, 0.30), (0.55, 0.052, 0.36), (0.93, 0.075, 0.40)]
        G = []
        for q, mezza, yy in sez:
            o = e * rc * q
            riga = [(-mezza, yy - 0.16), (-mezza, yy), (mezza, yy), (mezza, yy - 0.16)] if lod == 0 else [(-mezza, yy), (mezza, yy)]
            G.append([(x + (o + t * s * r * 1.15)[0], y + larga * h, r + (o + t * s * r * 1.15)[1]) for s, h in riga])
        m.griglia(G, "metallo", col, perno, 30, gira=True)
    if lod == 0:
        m.griglia(np.array([[(x + q * u, y + larga * yy, r + q * v) for u, v in c[::3]] for q, yy in ((0.036, 0.36), (0.034, 0.42), (0, 0.42))]), "cromo", 0xb8babd, perno, 30, gira=True)


class Scocca:
    """Una carrozzeria: sezioni lungo x, il frontale e la coda bombati, l'abitacolo sopra la linea di cintura."""

    def __init__(self, nome, lod, **q):
        self.nome, self.lod = nome, lod
        self.L, self.W, self.H, self.sb, self.passo, self.r = MISURE[nome]
        self.xa, self.xp = self.passo / 2, -self.passo / 2
        self.x1, self.x0 = self.passo / 2 + self.sb, self.passo / 2 + self.sb - self.L
        self.q = q
        self.zs = q.get("sotto", 0.21)
        self.bomba = q.get("bomba", (0.15, 0.11))
        self.f, self.d = self.x1 - self.bomba[0], self.x0 + self.bomba[1]      # dove cominciano frontale e coda
        self.m = Modello()
        self.vetri = Modello()
        self.disegni = dict(lato=[], fronte=[], coda=[], cofano=[], baule=[])     # che cosa si taglia nella lamiera (livello 0)
        self.liscia = lod == 0 and nome not in ("bus", "coda")

    # --- forma di base
    def sopra(self, x):
        P = self.q["alto"]
        return tra([p[0] for p in P], [p[1] for p in P], x)

    def largo(self, x):
        """Mezza larghezza in pianta: si stringe verso i capi."""
        a, b = self.q.get("punta", (0.75, 0.82))
        lf, ld = self.q.get("raccordo", (0.75, 0.55))
        k = np.ones_like(np.asarray(x, float))
        k = np.where(x > self.f - lf, 1 - (1 - a) * (np.clip((x - self.f + lf) / lf, 0, 1)) ** 2.6, k)
        k = np.where(x < self.d + ld, 1 - (1 - b) * (np.clip((self.d + ld - x) / ld, 0, 1)) ** 2.6, k)
        return self.W / 2 * k

    def sezione(self, x, n, arco=True):
        """n punti della fiancata a x, dal sottoporta alla spalla: (y, z)."""
        w, zt = float(self.largo(x)), float(self.sopra(x))
        zb = zt - self.q.get("spalla", 0.05)
        zs = self.zs
        fianco = self.q.get("fianco", [(0.0, -0.055), (0.10, -0.018), (0.30, -0.002), (0.52, 0.0), (0.70, -0.012), (0.80, -0.006), (0.93, -0.022), (1.0, -0.055)])
        t = np.linspace(0, 1, n) if n > 5 else np.array([0, 0.12, 0.5, 1.0])[:n] if n == 4 else np.array([0, 0.12, 0.5, 0.82, 1.0])
        y = w + tra([p[0] for p in fianco], [p[1] for p in fianco], t)
        z = zs + (zb - zs) * t
        if arco:
            for xr in (self.xa, self.xp):
                R = self.r + self.q.get("aria", 0.055)
                if abs(x - xr) < R:
                    zarco = self.r + np.sqrt(R * R - (x - xr) ** 2)
                    if zarco > zs:
                        z = zarco + (zb - zarco) * t
                        y = np.maximum(y, w - 0.02 + 0.012 * (1 - t))
        return np.stack([y, z], 1)

    def stazioni(self):
        lod, R = self.lod, self.r + self.q.get("aria", 0.055)
        na = {0: 13, 1: 7, 2: 5}[lod]
        z0 = max(self.zs - self.r, -R * 0.999)
        amp = np.sqrt(max(R * R - max(z0, 0) ** 2, 0)) if z0 > 0 else R
        xs = []
        for xr in (self.xa, self.xp):
            a = np.linspace(-1, 1, na)
            xs += list(xr + amp * np.sin(a * np.pi / 2) * 0.9995) + [xr - amp * 1.002, xr + amp * 1.002]
        passo = {0: 0.13, 1: 0.32, 2: 0.9}[lod]
        for a, b in ((self.d, self.xp - amp), (self.xp + amp, self.xa - amp), (self.xa + amp, self.f)):
            n = max(int(np.ceil((b - a) / passo)), 1 if lod else 2)
            xs += list(np.linspace(a, b, n + 1))
        xs += [x for x in self.q.get("tagli", []) if lod < 2]
        xs = np.unique(np.round(xs, 4))
        return xs[np.concatenate([[True], np.diff(xs) > 0.0015])]

    def lato(self, x, z, fuori=0.0):
        """Punto della fiancata sinistra a (x, z)."""
        s = self.sezione(x, 24, arco=False)
        y = np.interp(z, s[:, 1], s[:, 0])
        return np.array([x, y + fuori, z])

    def fronte(self, k, z, davanti=True, fuori=0.0):
        """Punto del frontale (o della coda): k = -1..1 da destra a sinistra."""
        x = self.f if davanti else self.d
        s = self.sezione(x, 24, arco=False)
        w = np.interp(z, s[:, 1], s[:, 0])
        t = np.clip((z - s[0, 1]) / (s[-1, 1] - s[0, 1]), 0, 1)
        g = tra(*self.q.get("muso" if davanti else "coda", ([0, 0.15, 0.4, 0.7, 0.88, 1.0], [0.55, 0.95, 1.0, 0.82, 0.48, 0.0])), t)
        b = self.bomba[0 if davanti else 1] * g * max(1 - abs(k) ** 3, 0.0) ** 0.7
        return np.array([x + (b + fuori) * (1 if davanti else -1), w * k, z])

    # --- lamiere del livello vicino: superfici lisce, tagliate sul disegno
    def pelle_lato(self):
        """Fiancata: (x, z) -> punto, senza sapere dei passaruota."""
        xx = np.linspace(self.d - 0.02, self.f + 0.02, 160)
        F = self.q.get("fianco") or [(0.0, -0.055), (0.10, -0.018), (0.30, -0.002), (0.52, 0.0), (0.70, -0.012), (0.80, -0.006), (0.93, -0.022), (1.0, -0.055)]
        from scipy.interpolate import PchipInterpolator, CubicSpline
        alto = CubicSpline(xx, self.sopra(xx) - self.q.get("spalla", 0.05))
        fi = PchipInterpolator([p[0] for p in F], [p[1] for p in F], extrapolate=True)
        def S(x, z):
            t = (z - self.zs) / (alto(x) - self.zs)
            return np.stack([x, self.largo(x) + fi(np.clip(t, -0.02, 1.02)), z], -1)
        return S, alto

    def pelle_capo(self, davanti):
        """Frontale o coda: (y in piano, z) -> punto."""
        x = self.f if davanti else self.d
        s = self.sezione(x, 60, arco=False)
        w0 = s[:, 0].max()
        P = self.q.get("muso" if davanti else "coda", ([0, 0.15, 0.4, 0.7, 0.88, 1.0], [0.55, 0.95, 1.0, 0.82, 0.48, 0.0]))
        verso, b = (1 if davanti else -1), self.bomba[0 if davanti else 1]
        gobba = self.q.get("gobba", 0.035)
        def S(y, z):
            k = np.abs(np.clip(y / w0, -1, 1))
            t = np.clip((z - s[0, 1]) / (s[-1, 1] - s[0, 1]), 0, 1)
            w = np.interp(z, s[:, 1], s[:, 0])
            g = tra(P[0], P[1], t)
            # in alto il bordo segue il cofano
            zt = float(self.sopra(x))
            su = s[-1, 1] + (zt - s[-1, 1]) * self.spalla_tonda(k) + gobba * (1 - k * k)
            zz = z + (su - s[-1, 1]) * np.clip((t - 0.6) / 0.4, 0, 1) ** 2
            return np.stack([x + verso * b * g * np.maximum(1 - k ** 3, 0) ** 0.7, w * y / w0, zz], -1)
        return S, w0, s[0, 1], s[-1, 1]

    @staticmethod
    def spalla_tonda(k):
        """0 sul bordo del parafango, 1 verso il mezzo: un quarto d'ellisse."""
        t = np.clip((1 - np.abs(k)) * 4, 0, 1)
        return np.sqrt(np.maximum(1 - (1 - t) ** 2, 0))

    def pelle_sopra(self):
        """Cofano e baule: (x, y in piano) -> punto."""
        S, alto = self.pelle_lato()
        gobba = self.q.get("gobba", 0.035)
        W = self.W / 2
        def T(x, y):
            k = np.clip(y / W, -1, 1)
            z1 = alto(x)
            y1 = S(x, z1)[..., 1]
            return np.stack([x, y1 * k, z1 + (self.sopra(x) - z1) * self.spalla_tonda(k) + gobba * (1 - k * k)], -1)
        return T

    def lamiere(self):
        """Mette fiancata, frontale, coda, cofano e baule tagliati sui disegni raccolti; poi lo specchio."""
        m = self.m
        i0, j0 = len(m.pezzi), len(self.vetri.pezzi)
        # fiancata
        S, alto = self.pelle_lato()
        R = self.r + self.q.get("aria", 0.055)
        giu = [(self.d, self.zs)]
        ruote = sorted({self.xp, self.xa})
        archi = []
        for xr in ruote:
            h = self.zs - self.r
            a0 = np.arcsin(np.clip(h / R, -1, 1))
            A = [(xr - R * np.cos(a), self.r + R * np.sin(a)) for a in np.linspace(a0, np.pi - a0, 25)]
            archi.append(np.array(A))
            giu += A
        giu.append((self.f, self.zs))
        giu = np.array(giu)
        su = np.array([(x, float(alto(x))) for x in np.linspace(self.f, self.d, 34)])
        lati = lambda x, a, b: np.array([(x, z) for z in np.linspace(a, b, 14)[1:-1]])
        base = [giu[0]]
        for a, b in zip(giu[:-1], giu[1:]):
            n = max(1, int(np.ceil(np.hypot(*(b - a)) / 0.12)))
            base += [a + (b - a) * k / n for k in range(1, n + 1)]
        bordo = np.vstack([base, lati(self.f, self.zs, su[0, 1]), su, lati(self.d, su[-1, 1], self.zs)])
        P = np.array([(x, self.zs + (float(alto(x)) - self.zs) * t) for x in np.arange(self.d + 0.05, self.f, 0.105) for t in (0.07, 0.16, 0.28, 0.42, 0.56, 0.68, 0.78, 0.87, 0.95)])
        self.stendi(Lamiera(S, bordo, P, (0, 1, 0)), "lato")
        # labbro del passaruota e sottoporta verso dentro
        L = Lamiera(S, bordo, P, (0, 1, 0))
        C = np.array(base)
        Q, N = L.S(C[:, 0], C[:, 1]), L.normale(C)
        m.griglia(np.stack([Q - N * 0.018, Q], 1), "vernice", 0xffffff, 0, 30, gira=True)
        m.griglia(np.stack([Q - np.array([0, 0.30, 0]), Q - N * 0.018], 1), "opaco", NERO, 0, 30, gira=True)
        # frontale e coda, mezzi
        for davanti in (True, False):
            S, w0, z0, z1 = self.pelle_capo(davanti)
            K = np.sin(np.linspace(0, np.pi / 2, 17))
            Z = np.linspace(z0, z1, 14)
            bordo = np.array([(w0 * k, z0) for k in K] + [(w0, z) for z in Z[1:-1]] + [(w0 * k, z1) for k in K[::-1]] + [(0, z) for z in Z[::-1][1:-1]])
            P = np.array([(w0 * k, z) for k in K[1:-1] for z in np.linspace(z0, z1, 17)[1:-1]])
            self.stendi(Lamiera(S, bordo, P, (1 if davanti else -1, 0, 0)), "fronte" if davanti else "coda")
        # cofano e baule
        T, W = self.pelle_sopra(), self.W / 2
        K = np.concatenate([np.linspace(0, 0.7, 6), 1 - 0.25 * (1 - np.sin(np.linspace(0.1, np.pi / 2, 7)))])
        K = np.unique(np.round(np.append(K, 1.0), 4))
        for a, b, nome in ((self.q["cruscotto"] - 0.06, self.f, "cofano"), (self.d, self.q["lunotto"] + 0.06, "baule")):
            if b - a < 0.02:
                continue
            X = np.linspace(a, b, max(3, int((b - a) / 0.085)))
            bordo = np.array([(x, 0) for x in X] + [(b, W * k) for k in K[1:-1]] + [(x, W) for x in X[::-1]] + [(a, W * k) for k in K[::-1][1:-1]])
            P = np.array([(x, W * k) for x in X[1:-1] for k in K[1:-1]]).reshape(-1, 2)
            self.stendi(Lamiera(T, bordo, P, (0, 0, 1)), nome)
        # dietro i fanali un pannello: dai finestrini non si vede il rovescio della lamiera
        xd, wd, zd = self.d + 0.035, self.W / 2 * 0.80, float(self.sopra(self.d)) - 0.045
        m.metti([(xd, 0, self.zs), (xd, wd, self.zs), (xd, wd, zd), (xd, 0, zd)], [(0, 1, 2), (0, 2, 3)], "tessuto", 0x17181a, due_facce=True)
        m.specchia(i0)
        self.vetri.specchia(j0)

    def stendi(self, L, dove):
        """Taglia una lamiera: fughe nere, incassi con fondo, fari con riflettore e vetro."""
        m = self.m
        for d in self.disegni[dove]:
            if d["che"] in ("faro", "fanale", "griglia"):
                L.zona(allarga(d["bordo"], 0.007), "guarnizione")
            L.zona(d["bordo"], id(d))
            for k, z in enumerate(d.get("zone", [])):
                L.zona(z[0], (id(d), k))
        pezzi = L.taglia()
        if None in pezzi:
            L.pezzo(m, *pezzi[None], "vernice", 0xffffff)
        if "guarnizione" in pezzi:
            L.pezzo(m, *pezzi["guarnizione"], "opaco", 0x08080a)
        for d in self.disegni[dove]:
            if id(d) not in pezzi:
                continue
            Q, F = pezzi[id(d)]
            if d["che"] == "fuga":
                L.pezzo(m, Q, F, "opaco", 0x030304, 0.002)
            elif d["che"] == "tinta":
                L.pezzo(m, Q, F, d["parte"], d["col"])
            elif d["che"] == "griglia":
                L.parete(m, d["bordo"], 0.035, "opaco", 0x0a0a0b)
                L.pezzo(m, Q, F, "opaco", 0x050506, 0.035)
                self.stecche(L, d)
            elif d["che"] == "fanale":
                L.parete(m, d["bordo"], 0.006, "opaco", 0x08080a)
                L.pezzo(m, Q, F, "stop", 0xffffff, 0.006)
                for k, (_, parte, col) in enumerate(d["zone"]):
                    if (id(d), k) in pezzi:
                        L.pezzo(m, *pezzi[id(d), k], parte, col, 0.006)
            elif d["che"] == "faro":
                L.parete(m, d["bordo"], 0.055, "metallo", 0x55585c)
                L.pezzo(m, Q, F, "metallo", 0x2a2c30, 0.055)
                if self.q.get("aperto", True):
                    L.pezzo(self.vetri, Q, F, "vetro", 0xffffff, 0.001)
                self.ottiche(L, d)

    def stecche(self, L, d):
        """Stecche orizzontali della griglia, a mezza profondita'."""
        B = d["bordo"]
        z0, z1 = B[:, 1].min(), B[:, 1].max()
        n = max(1, int(round((z1 - z0) / 0.034)) - 1)
        for z in np.linspace(z0, z1, n + 2)[1:-1]:
            a, b = B, np.roll(B, -1, 0)
            t = (a[:, 1] > z) != (b[:, 1] > z)
            y1 = max(a[t, 0] + (z - a[t, 1]) / (b[t, 1] - a[t, 1]) * (b[t, 0] - a[t, 0]))
            Y = np.linspace(0, y1, 7)
            P = L.S(Y, np.full(7, z)) - np.array([0.010, 0, 0])
            h = 0.0045
            sez = [(-0.012, h), (0, h), (0, -h), (-0.012, -h)]
            self.m.griglia([[p + np.array([x, 0, k]) for x, k in sez] for p in P], "opaco", 0x1c1d20, 0, 30, gira=True)

    def ottiche(self, L, d):
        """Due proiettori con la loro parabola e una lama di luce sotto; la freccia in alto verso l'esterno."""
        m = self.m
        for y, z, r in d["lampade"]:
            q = np.array([[y, z]])
            c = L.S(q[:, 0], q[:, 1])[0] - np.array([0.012, 0, 0])
            m.pezzo(tornio([(r, 0.0), (r * 0.92, -0.006), (r * 0.70, -0.024), (r * 0.52, -0.032)], c, (1, 0, 0), "x", 20), "cromo", 0xd8dadd)
            m.pezzo(tornio([(r * 0.54, -0.030), (r * 0.50, -0.020), (r * 0.30, -0.013), (0.0, -0.010)], c, (1, 0, 0), "x", 16), "faro", 0xffffff)
            m.pezzo(tornio([(r * 1.10, -0.010), (r * 1.08, 0.002), (r, 0.0)], c, (1, 0, 0), "x", 20), "metallo", 0x3a3d42)
        for nome, col, a, b in (("faro", 0xffffff, d["lama"], 0.006), ("freccia_s", 0xffffff, d["freccia"], 0.005)):
            P = np.array([a[0] + (a[1] - a[0]) * t for t in np.linspace(0, 1, 8)])
            c = L.S(P[:, 0], P[:, 1]) - L.normale(P) * 0.014
            sez = [(-0.010, b), (0, b), (0, -b), (-0.010, -b)]
            m.griglia([[p + np.array([x, 0, k]) for x, k in sez] for p in c], nome, col, 0, 30, gira=a[1][0] > a[0][0])

    def disegna(self, dove, che, bordo, **k):
        self.disegni[dove].append(dict(che=che, bordo=np.asarray(bordo, float), **k))

    def faro(self, k0, k1, z, basso, alto, tondo_=0.022):
        """Faro sul frontale tra k0 (dentro) e k1 (fuori), attorno a z: sale verso l'esterno."""
        w = self.pelle_capo(True)[1]
        a, b = w * k0, w * k1
        B = tondo([(a, z - basso * 0.72), (b, z - basso * 0.35), (b, z + alto), (a + (b - a) * 0.30, z + alto * 0.72), (a, z + alto * 0.10)], tondo_)
        h = basso * 0.5 + alto * 0.55
        r = min(h * 0.62, (b - a) * 0.17)
        zc = z + (alto - basso) * 0.12
        self.disegna("fronte", "faro", B, lampade=[(a + (b - a) * 0.38, zc - r * 0.12, r), (a + (b - a) * 0.72, zc + r * 0.10, r)],
                     lama=np.array([(a + 0.025, z - basso * 0.72 + 0.016), (b - 0.02, z - basso * 0.35 + 0.012)]),
                     freccia=np.array([(a + (b - a) * 0.42, z + alto * 0.76 - 0.012), (b - 0.02, z + alto - 0.014)]))

    def fanale(self, k0, k1, z, h, freccia=0.32):
        """Fanale dietro: lente rossa con dentro la freccia e la retromarcia."""
        w = self.pelle_capo(False)[1]
        a, b = w * k0, w * k1
        B = tondo([(a, z - h * 0.75), (b, z - h), (b, z + h), (a, z + h * 0.75)], 0.018)
        A = allarga(B, -0.009)
        zf = z - h * (1 - 2 * freccia)
        def fetta(y0, y1, z0, z1):
            q = np.column_stack([np.clip(A[:, 0], y0, y1), np.clip(A[:, 1], z0, z1)])
            return q[np.concatenate([[True], np.linalg.norm(np.diff(q, axis=0), axis=1) > 1e-4])]
        c = a + (b - a) * 0.42
        self.disegna("coda", "fanale", B, zone=[(fetta(c + 0.003, b, z - h, zf), "freccia_s", 0xffffff), (fetta(a, c - 0.003, z - h, zf), "opaco", 0xd4d6d8)])

    def fuga(self, dove, punti, larga=0.007):
        self.disegna(dove, "fuga", striscia(punti, larga))

    # --- carrozzeria
    def corpo(self):
        lod, m, q = self.lod, self.m, self.q
        n = {0: 11, 1: 5, 2: 4}[lod]
        xs = self.stazioni()
        nc = {0: 5, 1: 3, 2: 2}[lod]
        gobba = q.get("gobba", 0.035)
        fianco, sopra = [], []
        xc, xb = q["cruscotto"], q["lunotto"]
        for x in xs:
            s = self.sezione(x, n)
            fianco.append([(x, y, z) for y, z in s])
            y1, z1 = s[-1]
            zt = float(self.sopra(x))
            k = np.linspace(1, 0, nc)
            sopra.append([(x, y1 * a, z1 + (zt - z1) * min((1 - a) * 5, 1) + gobba * (1 - a * a)) if a < 1 else (x, y1, z1) for a in k])
        fianco, sopra = np.array(fianco), np.array(sopra)
        if self.liscia:
            self.fondo()
            return
        i0 = len(m.pezzi)
        col = 0xffffff
        m.griglia(fianco, "vernice", col, 0, 50, gira=True)
        # cofano e baule: sotto l'abitacolo non serve niente
        for a, b in ((xc - 0.06, 99), (-99, xb + 0.06)):
            ok = (xs >= a) & (xs <= b)
            if ok.sum() > 1:
                m.griglia(sopra[ok], "vernice", col, 0, 40, gira=True)
        if lod == 2 or not q.get("aperto", True):
            ok = (xs >= xb - 0.1) & (xs <= xc + 0.1)
            m.griglia(sopra[ok], "opaco", NERO, 0, 40, gira=True)
        # bordo del passaruota e del sottoporta verso dentro
        if lod < 2:
            dentro = fianco[:, 0].copy()
            giu = dentro.copy()
            giu[:, 1] -= 0.30 if lod == 0 else 0.2
            m.griglia(np.stack([giu, dentro], 1), "opaco", NERO, 0, 30, gira=True)
        # frontale e coda
        nk = {0: 9, 1: 5, 2: 3}[lod]
        for davanti in (True, False):
            s = self.sezione(self.f if davanti else self.d, n, arco=False)
            K = np.linspace(1, 0, nk)
            G = [[self.fronte(a, z, davanti) for a in K] for z in s[:, 1]]
            # il bordo alto segue il cofano
            alto = [(p[0], p[1], np.interp(p[1], sopra[-1 if davanti else 0][::-1, 1], sopra[-1 if davanti else 0][::-1, 2])) for p in G[-1]]
            G[-1] = alto
            m.griglia(G, "vernice", col, 0, 50, gira=davanti is False)
        m.specchia(i0)
        self.fondo()

    def fondo(self):
        m = self.m
        w = self.W / 2 - 0.2
        zf = self.zs + 0.02
        F = [(self.d, w, zf), (self.f, w, zf), (self.f, -w, zf), (self.d, -w, zf)]
        m.metti(F, [(0, 2, 1), (0, 3, 2)], "opaco", NERO)

    def toppa(self, punti, parte, col, nu=5, nv=4, fuori=0.006, dove="lato", angolo=40, due=True):
        """Quadrilatero appoggiato sulla carrozzeria: quattro angoli in giro (x, z) sul fianco oppure (k, z) su fronte/coda."""
        if self.liscia and parte in ("opaco", "freccia_s"):                   # dentro la lamiera; `due` = False: attraversa il mezzo
            w = 1.0 if dove == "lato" else self.pelle_capo(dove == "fronte")[1]
            P = [(max(p[0], 0.0) * w if dove != "lato" else p[0], p[1]) for p in punti]
            self.disegna(dove, "tinta", tondo(P, 0.006 if parte == "opaco" else 0.010), parte=parte, col=col)
            return
        if dove != "lato" and abs(punti[0][0] - punti[1][0]) > 0.8:
            nu = 17                                                           # come la griglia che c'e' sotto
        if self.lod:
            nu, nv, fuori = max(2, (nu + 1) // 2), 3, max(fuori * 2, 0.012)
        if self.lod == 2:
            nu = 2
        a, b, c, d = (np.array(p, float) for p in punti)
        G = []
        for v in np.linspace(0, 1, nv):
            riga = []
            for u in np.linspace(0, 1, nu):
                p = (a * (1 - u) + b * u) * (1 - v) + (d * (1 - u) + c * u) * v
                riga.append(self.lato(p[0], p[1], fuori) if dove == "lato" else self.fronte(p[0], p[1], dove == "fronte", fuori))
            G.append(riga)
        G = np.array(G)
        # verso fuori
        e = np.cross(G[0, 1] - G[0, 0], G[1, 0] - G[0, 0])
        voluto = {"lato": (0, 1, 0), "fronte": (1, 0, 0), "coda": (-1, 0, 0)}[dove]
        i = len(self.m.pezzi)
        self.m.griglia(G, parte, col, 0, angolo, gira=np.dot(e, voluto) < 0)
        if due:
            self.m.specchia(i)

    def riga(self, punti, larga=0.007, fuori=0.0015, col=0x050506, dove="lato"):
        """Fuga tra due pannelli: una striscia scura sottile lungo una spezzata."""
        if self.lod:
            return
        if self.liscia:
            w = 1.0 if dove == "lato" else self.pelle_capo(dove == "fronte")[1]
            self.fuga(dove, [(p[0] * w, p[1]) for p in punti], larga)
            return
        P = [np.array(p, float) for p in punti]
        for a, b in zip(P[:-1], P[1:]):
            t = (b - a) / max(np.linalg.norm(b - a), 1e-6)
            o = np.array([-t[1], t[0]]) * larga / 2
            n = max(2, int(np.linalg.norm(b - a) / 0.12) + 1)
            self.toppa([a - o, b - o, b + o, a + o], "opaco", col, n, 2, fuori, dove)

    # --- abitacolo
    def abitacolo(self):
        q, m, lod = self.q, self.m, self.lod
        H = self.H
        xc, xw, xr, xb = q["cruscotto"], q["parabrezza"], q["tetto"], q["lunotto"]
        wr = q.get("largo_tetto", self.W / 2 - 0.22)
        zr = H - q.get("tondo", 0.10)
        nl = {0: 9, 1: 5, 2: 3}[lod]
        na = {0: 7, 1: 4, 2: 2}[lod]
        arco = q.get("arco", 0.045)                                           # il tetto non e' una retta
        def base(s):
            x = xc + (xb - xc) * s
            y = float(self.largo(x)) - q.get("rientro", 0.075)
            return np.array([x, y, float(self.sopra(x)) - 0.015])
        def cima(s):
            x = xw + (xr - xw) * s
            return np.array([x, wr - 0.05 * (abs(2 * s - 1) ** 3), zr + arco * (1 - (2 * s - 1) ** 2) - q.get("scende", 0.0) * s * s])
        def lato(s, v, fuori=0.0):
            p = base(s) * (1 - v) + cima(s) * v
            p[1] += 0.030 * 4 * v * (1 - v) * 0.8 + fuori
            return p
        # tetto: K = da destra a mezzo, A = quanto e' gia' salito
        K = [1.0, 0.985, 0.93, 0.6, 0.0] if lod == 0 else [1.0, 0.95, 0.0] if lod == 1 else [1.0, 0.0]
        A = [0.0, 0.35, 0.72, 0.93, 1.0] if lod == 0 else [0.0, 0.7, 1.0] if lod == 1 else [0.0, 1.0]
        orlo = q.get("curva_vetro", (0.16, 0.10))[1]
        def tetto(s, k):
            c = cima(s)
            capo = (orlo if s == 0 else -0.05 if s == 1 else 0.0)
            z1 = c[2] + (H - zr - arco) * (1 - 0.35 * abs(2 * s - 1) ** 4)
            return np.array([c[0] + capo * (1 - k * k), c[1] * k, c[2] + (z1 - c[2]) * np.interp(k, K[::-1], A[::-1])])
        i0 = len(m.pezzi)
        tagli = q["finestre"]                                                 # [(s0, s1, "vetro" o "vernice" o "nero")]
        for s0, s1, che in tagli:
            k = max(2, int(round((nl - 1) * (s1 - s0) * 2.2)) + 1) if lod < 2 else 2
            S = np.linspace(s0, s1, k)
            v0, v1 = (0.05, 0.90) if che == "vetro" and lod < 2 else (0.0, 1.0)
            if che == "vetro":
                G = [[lato(s, v, -0.006) for v in np.linspace(v0, v1, max(na - 2, 2))] for s in S]
                self.metti_vetro(G)
                if lod < 2:                                                   # cornice sotto e sopra
                    for a, b, c in ((0.0, v0, NERO), (v1, 1.0, None)):
                        m.griglia([[lato(s, v) for v in (a, b)] for s in S], "vernice" if c is None else "opaco", 0xffffff if c is None else c, 0, 40)
            else:
                G = [[lato(s, v) for v in np.linspace(0, 1, na)] for s in S]
                m.griglia(G, "opaco" if che == "nero" else "vernice", NERO if che == "nero" else 0xffffff, 0, 40)
        # parabrezza e lunotto: mezzo, poi lo specchio
        for s, davanti in ((0.0, True), (1.0, False)):
            b = base(s)
            verso = 1 if davanti else -1
            arcob = q.get("curva_vetro", (0.16, 0.10))[0] if davanti else 0.07
            cieco = q.get("coda_cieca") and not davanti
            def pun(k, v):
                giu = np.array([b[0] + verso * arcob * (1 - k * k), b[1] * k, b[2]])
                p = giu * (1 - v) + tetto(s, k) * v
                g = 4 * v * (1 - v)
                return p + np.array([verso * 0.025 * g * (1 - k ** 4), 0.024 * g * k ** 6, 0])
            Kk = np.linspace(1, 0, {0: 6, 1: 4, 2: 2}[lod])
            if lod < 2:
                bordo = 0.93
                Kv = np.linspace(bordo, 0, len(Kk))
                self.metti_vetro([[pun(k, v) for v in np.linspace(0.06, 0.94, na)] for k in Kv], gira=davanti, cieco=cieco)
                m.griglia([[pun(k, v) for v in np.linspace(0, 1, na)] for k in (1, bordo)], "vernice", 0xffffff, 0, 40, gira=davanti)
                for a, e, col in ((0.0, 0.06, NERO), (0.94, 1.0, 0xffffff)):
                    m.griglia([[pun(k, v) for v in (a, e)] for k in Kv], "opaco" if col == NERO else "vernice", col, 0, 40, gira=davanti)
            else:
                self.metti_vetro([[pun(k, v) for v in (0, 1)] for k in Kk], gira=davanti, cieco=cieco)
        # tetto
        S = np.linspace(0, 1, nl)
        G = [[tetto(s, k) for k in K] for s in S]
        m.griglia(G, "vernice", 0xffffff, 0, 50)
        if q.get("barre") and lod < 2:                                        # barre portatutto
            for s0, s1 in ((0.12, 0.93),):
                P = [cima(s) + np.array([0, -0.07, 0.075]) for s in np.linspace(s0, s1, 6)]
                self.m.pezzo(tubo(P[::1 if lod == 0 else 2], 0.014, "x", 5, morbido=False), "metallo", 0x9a9da0)
        m.specchia(i0)

    def metti_vetro(self, G, gira=False, cieco=False):
        """Da vicino i vetri sono una mesh a parte e si vede dentro; da lontano sono scuri e basta."""
        G = np.array(G)
        i = len(self.m.pezzi)
        if cieco:
            self.m.griglia(G, "vernice", 0xffffff, 0, 60, gira=gira)
        elif self.lod == 0 and self.q.get("aperto", True):
            j = len(self.vetri.pezzi)
            self.vetri.griglia(G, "vetro", 0xffffff, 0, 60, gira=gira)
            self.vetri.specchia(j)
        else:
            self.m.griglia(G, "vetro", 0x101418, 0, 60, gira=gira)
        del i

    def interni(self):
        """Solo da vicino: cruscotto, sedili, volante, chi guida."""
        q, m = self.q, self.m
        zb = float(self.sopra(q["cruscotto"]))
        zp, w = self.zs + 0.16, self.W / 2 - 0.15
        xc, xb = q["cruscotto"], q.get("fine_interni", q["lunotto"])
        col = 0x25262a
        i = len(m.pezzi)
        V = lambda x, y, z: (x, y, z)
        # vasca: pavimento, fianchi, fondo, plancia
        m.metti([V(xb, w, zp), V(xc, w, zp), V(xc, -w, zp), V(xb, -w, zp)], [(0, 2, 1), (0, 3, 2)], "tessuto", 0x17181a)
        m.metti([V(xb, w, zp), V(xc, w, zp), V(xc, w + 0.05, zb), V(xb, w + 0.05, zb)], [(0, 1, 2), (0, 2, 3)], "tessuto", col, due_facce=True)
        m.metti([V(xb, w, zp), V(xb, -w, zp), V(xb - 0.02, -w, zb), V(xb - 0.02, w, zb)], [(0, 1, 2), (0, 2, 3)], "tessuto", col, due_facce=True)
        m.specchia(i + 1)
        pl = xc - 0.42
        m.pezzo(scatola((xc - 0.16, 0, zb - 0.13), (0.62, 2 * w, 0.24), 0.07, "x", seg=1), "opaco", 0x141517)
        m.pezzo(scatola((pl + 0.02, 0, zb - 0.24), (0.16, 0.34, 0.22), 0.03, "x", seg=1), "opaco", 0x1d1e21)
        file = q.get("file", (pl - 0.62, pl - 1.42))
        i = len(m.pezzi)
        for n, x in enumerate(file):
            dentro = 0.40 * self.W / 1.8
            b = 0.09 if n else 0.05
            m.pezzo(scatola((x, dentro, zp + 0.18 - b), (0.50, 0.50, 0.20), 0.07, "x", seg=1), "tessuto", 0x2c2d32)
            m.pezzo(scatola((x - 0.30, dentro, zp + 0.46 - b), (0.16, 0.48, 0.60), 0.07, "x", np.array([[0.97, 0, -0.24], [0, 1, 0], [0.24, 0, 0.97]]).T @ np.eye(3), seg=1), "tessuto", 0x2c2d32)
            m.pezzo(scatola((x - 0.39, dentro, zp + 0.83 - b), (0.09, 0.26, 0.17), 0.045, "x", seg=1), "tessuto", 0x2c2d32)
        m.specchia(i)
        # volante e chi guida (a sinistra)
        x, y = file[0], 0.40 * self.W / 1.8
        c = np.array([pl - 0.13, y, zb - 0.10])
        asse = unita(np.array([-0.86, 0, 0.5]))
        u = np.array([0, 1.0, 0])
        w_ = np.cross(asse, u)
        P = [c + 0.185 * (np.cos(a) * u + np.sin(a) * w_) for a in np.linspace(0, 2 * np.pi, 13)]
        m.pezzo(tubo(P, 0.014, "x", 5, morbido=False, tappi=False), "opaco", 0x101012)
        self.persona(x, y, zp + 0.17, c, asse)

    def persona(self, x, y, z, volante, asse):
        m = self.m
        S = lambda p, r, parte, col: m.pezzo(tubo(np.array(p), r, "x", 8, morbido=False), parte, col)
        spalle = z + 0.47
        S([(x - 0.14, y, z + 0.02), (x - 0.20, y, z + 0.25), (x - 0.25, y, spalle - 0.06), (x - 0.25, y, spalle + 0.02)], [0.15, 0.155, 0.165, 0.08], "sopra", 0xffffff)
        S([(x - 0.24, y, spalle), (x - 0.22, y, spalle + 0.10)], 0.055, "pelle", 0xffffff)
        m.pezzo(tornio([(0.0, -0.125), (0.055, -0.115), (0.085, -0.05), (0.092, 0.03), (0.075, 0.09), (0.0, 0.122)], (x - 0.20, y, spalle + 0.20), (0, 0, 1), "x", 10), "pelle", 0xffffff)
        m.pezzo(tornio([(0.099, -0.03), (0.103, 0.04), (0.085, 0.10), (0.0, 0.135)], (x - 0.215, y, spalle + 0.205), (0, 0, 1), "x", 10), "capelli", 0xffffff)
        for l in (1, -1):
            mano = volante + np.array([0, 0.18 * l, 0.02])
            gomito = np.array([x + 0.02, y + 0.27 * l, z + 0.18])
            S([(x - 0.24, y + 0.19 * l, spalle - 0.05), gomito, mano], [0.055, 0.045, 0.035], "sopra", 0xffffff)
            S([(x - 0.12, y + 0.10 * l, z + 0.04), (x + 0.32, y + 0.13 * l, z + 0.12)], [0.08, 0.065], "sotto", 0xffffff)
        del asse

    # --- particolari
    def ruote(self, larga=0.215, dentro=0.012, **k):
        i = len(self.m.pezzi)
        perno = ORDINE.index(self.nome) * 4 + 1
        y = self.W / 2 - dentro - larga / 2
        ruota(self.m, self.xa, y, self.r, larga, perno, self.lod, **k)
        ruota(self.m, self.xp, y, self.r, larga, perno + 2, self.lod, **k)
        self.m.specchia(i)
        if self.lod < 2:                                                      # fondo nero dietro le ruote
            w = self.W / 2 - larga - 0.06
            for x in (self.xa, self.xp):
                R = self.r + 0.05
                self.m.metti([(x - R, w, self.zs), (x + R, w, self.zs), (x + R, w, 2 * self.r + 0.04), (x - R, w, 2 * self.r + 0.04)], [(0, 1, 2), (0, 2, 3)], "opaco", NERO)
                self.m.metti([(x - R, -w, self.zs), (x + R, -w, self.zs), (x + R, -w, 2 * self.r + 0.04), (x - R, -w, 2 * self.r + 0.04)], [(0, 2, 1), (0, 3, 2)], "opaco", NERO)

    def targhe(self, zf=0.44, zd=0.62):
        if self.lod > 1:
            return
        for davanti, z, k, h in ((True, zf, 0.31, 0.04), (False, zd, 0.31, 0.055)):
            x = self.f if davanti else self.d
            w = self.fronte(1, z, davanti)[1]
            k = 0.15 / w if davanti else 0.25 / w
            self.toppa([(k, z - h), (-k, z - h), (-k, z + h), (k, z + h)], "targa", 0xe8e8e4, 3, 2, 0.012, "fronte" if davanti else "coda", due=False)
            self.m.pezzi[-1].uv = None
            del x

    def specchietti(self, x, z, grande=1.0):
        if self.lod > 1:
            return
        i = len(self.m.pezzi)
        y = float(self.largo(x)) + 0.02
        g = grande
        self.m.pezzo(scatola((x, y + 0.10 * g, z + 0.07 * g), (0.10 * g, 0.20 * g, 0.14 * g), 0.04 * g, "x", seg=2 if self.lod == 0 else 1), "vernice" if g < 1.3 else "opaco", 0xffffff if g < 1.3 else 0x111113)
        self.m.metti([(x - 0.051 * g, y + 0.02 * g, z + 0.015 * g), (x - 0.051 * g, y + 0.185 * g, z + 0.015 * g), (x - 0.051 * g, y + 0.185 * g, z + 0.125 * g), (x - 0.051 * g, y + 0.02 * g, z + 0.125 * g)], [(0, 2, 1), (0, 3, 2)], "cromo", 0xd0d4d8)
        self.m.pezzo(scatola((x + 0.01, y - 0.01, z + 0.03), (0.05, 0.09, 0.03), 0.01, "x", seg=1), "opaco", 0x111113)
        self.m.specchia(i)

    def maniglie(self, posti):
        if self.lod:
            return
        i = len(self.m.pezzi)
        for x, z in posti:
            p = self.lato(x, z)
            self.m.pezzo(scatola(p + np.array([0, 0.012, 0]), (0.17, 0.024, 0.026), 0.010, "x", seg=1), "vernice", 0xffffff)
        self.m.specchia(i)


def auto(nome, lod, spalla_z, **q):
    s = Scocca(nome, lod, **q)
    s.corpo()
    s.abitacolo()
    s.ruote()
    zf, zd = q["fari"], q["fanali"]
    kf = q.get("k_fari", (0.42, 0.99))
    a = 0.055 if nome != "suv" else 0.045
    b = q.get("alti_fanali", 0.07)
    if s.liscia:
        zf = min(zf, s.pelle_capo(True)[3] - 0.014 - a * 1.25)                # tutto sotto il bordo del cofano
        zd = min(zd, s.pelle_capo(False)[3] - 0.012 - b)
        s.faro(kf[0] + 0.02, 0.965, zf, a * 1.25, a * 1.25)
        s.fanale(q.get("k_fanali", 0.62), 0.965, zd, b)
        x = s.xa + s.r + 0.16                                                 # ripetitore sul parafango
        s.disegna("lato", "tinta", tondo([(x, zf + 0.085), (x + 0.07, zf + 0.085), (x + 0.07, zf + 0.108), (x, zf + 0.108)], 0.010), parte="freccia_s", col=0xffffff)
    else:
        s.toppa([(kf[1], zf - a * 0.7), (kf[0], zf - a), (kf[0], zf + a * 0.5), (kf[1], zf + a * 1.2)], "faro", 0xffffff, 6, 3, 0.008, "fronte")
        s.toppa([(s.f, zf - a * 0.7), (s.f - 0.24, zf + a * 0.35), (s.f - 0.28, zf + a * 1.5), (s.f, zf + a * 1.2)], "freccia_s", 0xffffff, 4, 3, 0.004)
        s.toppa([(0.99, zd - b), (q.get("k_fanali", 0.62), zd - b * 0.7), (q.get("k_fanali", 0.62), zd + b * 0.7), (0.99, zd + b)], "stop", 0xffffff, 5, 3, 0.008, "coda")
        s.toppa([(s.d, zd - b), (s.d + 0.20, zd - b * 0.3), (s.d + 0.24, zd + b * 0.9), (s.d, zd + b)], "stop", 0xffffff, 4, 3, 0.004)
    if lod < 2:
        if not s.liscia:
            s.toppa([(0.985, zd - b - 0.05), (0.72, zd - b - 0.045), (0.72, zd - b - 0.008), (0.985, zd - b - 0.008)], "freccia_s", 0xffffff, 3, 2, 0.008, "coda")
        # presa d'aria, griglia, paraurti dietro
        s.toppa([(0.72, s.zs + 0.045), (-0.72, s.zs + 0.045), (-0.62, s.zs + 0.17), (0.62, s.zs + 0.17)], "opaco", NERO, 9, 5, 0.007, "fronte", due=False)
        g = q.get("griglia", (0.40, zf - 0.05, zf + 0.03))
        if s.liscia:                                                          # griglia vera, che arriva a un dito dal faro
            w = s.pelle_capo(True)[1]
            k = min(g[0], kf[0] - 0.02)
            s.disegna("fronte", "griglia", tondo([(0, g[1]), (w * k * 0.94, g[1]), (w * k, g[2]), (0, g[2])], [0, 0.015, 0.015, 0]))
        else:
            s.toppa([(g[0] * 0.9, g[1]), (-g[0] * 0.9, g[1]), (-g[0], g[2]), (g[0], g[2])], "opaco", NERO, 9, 5, 0.007, "fronte", due=False)
        s.toppa([(0.85, s.zs + 0.01), (-0.85, s.zs + 0.01), (-0.80, s.zs + 0.13), (0.80, s.zs + 0.13)], "opaco", SCURO, 9, 5, 0.007, "coda", due=False)
        s.targhe(q.get("targa_f", s.zs + 0.22), q.get("targa_d", zd - 0.06))
    if q.get("plastica"):                                                     # fascia grezza in basso (SUV)
        for a, b in ((s.xp + s.r + 0.07, s.xa - s.r - 0.07),):
            s.toppa([(a, s.zs + 0.005), (b, s.zs + 0.005), (b, s.zs + 0.15), (a, s.zs + 0.15)], "opaco", 0x18191a, 7, 2, 0.004)
    # porte
    xs = q["porte"]
    z0 = s.zs + 0.09
    alto = lambda x: float(s.sopra(x)) - 0.055
    for x in xs:
        x_giu = x
        if abs(x - s.xp) < s.r + 0.12:                                        # la porta dietro gira attorno alla ruota
            R = s.r + 0.10
            g = [(s.xp + R * np.cos(a), s.r + R * np.sin(a)) for a in np.linspace(0.35, 1.25, 6)]
            s.riga([(s.xp + R * np.cos(0.35), z0)] + g + [(x, alto(x))])
            x_giu = s.xp + R * np.cos(0.35)
        else:
            s.riga([(x, z0), (x, alto(x))])
        xs = [x_giu if v == x else v for v in xs]
    s.riga([(min(xs), z0), (max(xs), z0)])
    s.maniglie(q["maniglie"])
    if s.liscia:                                                              # il cofano: davanti e su per i parafanghi
        _, w, _, z1 = s.pelle_capo(True)
        zc = z1 - 0.007                                                       # tra il faro e il bordo
        s.fuga("fronte", [(0, zc), (w * 0.86, zc)], 0.004)
        s.fuga("cofano", [(s.f, s.W / 2 * 0.88), (q["cruscotto"] - 0.06, s.W / 2 * 0.88)])
    s.riga([(0.97, q["baule"]), (0, q["baule"])], dove="coda")
    if s.liscia:
        s.lamiere()
    s.specchietti(q["cruscotto"] - 0.30, spalla_z)
    if lod == 0:
        s.interni()
        for l in (1, -1):                                                     # tergicristalli
            c = q["cruscotto"]
            y = 0.42 * l + 0.1
            s.m.pezzo(tubo([(c + 0.10, y, spalla_z + 0.035), (c - 0.02, y - 0.52, spalla_z + 0.075)], 0.008, "x", 4, morbido=False), "opaco", NERO)
    return s


def utilitaria(lod):
    return auto("utilitaria", lod, 0.93,
                alto=[(-1.83, 0.93), (-1.0, 0.955), (0.4, 0.93), (0.95, 0.91), (1.45, 0.83), (1.80, 0.74), (2.02, 0.66)],
                cruscotto=0.98, parabrezza=0.28, tetto=-1.42, lunotto=-1.72, largo_tetto=0.60, tondo=0.10, scende=0.05, coda=([0, 0.2, 0.5, 0.8, 1], [0.6, 1, 0.9, 0.5, 0]),
                bomba=(0.15, 0.13), punta=(0.75, 0.84), finestre=[(0, 0.045, "vernice"), (0.045, 0.47, "vetro"), (0.47, 0.515, "nero"), (0.515, 0.80, "vetro"), (0.80, 1, "vernice")],
                porte=[0.78, -0.30, -1.02], maniglie=[(-0.18, 0.80), (-0.90, 0.81)], fari=0.63, fanali=0.80, alti_fanali=0.10, k_fanali=0.74, baule=0.60, targa_d=0.68, griglia=(0.45, 0.53, 0.58), fine_interni=-1.55)


def berlina(lod):
    return auto("berlina", lod, 0.92,
                alto=[(-2.37, 0.93), (-1.9, 0.99), (-1.35, 0.975), (0.3, 0.93), (0.95, 0.915), (1.6, 0.84), (2.05, 0.75), (2.28, 0.66)],
                cruscotto=1.06, parabrezza=0.30, tetto=-0.98, lunotto=-1.70, largo_tetto=0.60, tondo=0.09, scende=0.05,
                finestre=[(0, 0.04, "vernice"), (0.04, 0.44, "vetro"), (0.44, 0.475, "nero"), (0.475, 0.83, "vetro"), (0.83, 1, "vernice")],
                porte=[0.86, -0.22, -1.12], maniglie=[(-0.10, 0.79), (-1.00, 0.80)], fari=0.645, fanali=0.80, alti_fanali=0.065, baule=0.70, targa_d=0.55, griglia=(0.46, 0.50, 0.63), cofano_riga=False, fine_interni=-1.45)


def familiare(lod):
    return auto("familiare", lod, 0.93,
                alto=[(-2.40, 0.96), (-1.6, 0.98), (0.3, 0.935), (0.95, 0.92), (1.6, 0.85), (2.05, 0.76), (2.30, 0.67)],
                cruscotto=1.06, parabrezza=0.30, tetto=-1.92, lunotto=-2.24, largo_tetto=0.61, tondo=0.09, scende=0.05, barre=True,
                finestre=[(0, 0.035, "vernice"), (0.035, 0.345, "vetro"), (0.345, 0.375, "nero"), (0.375, 0.655, "vetro"), (0.655, 0.69, "nero"), (0.69, 0.90, "vetro"), (0.90, 1, "vernice")],
                porte=[0.86, -0.22, -1.12], maniglie=[(-0.10, 0.80), (-1.00, 0.81)], fari=0.66, fanali=0.86, alti_fanali=0.085, k_fanali=0.70, baule=0.52, targa_d=0.68, griglia=(0.42, 0.52, 0.64), cofano_riga=False, fine_interni=-2.0)


def suv(lod):
    return auto("suv", lod, 1.07, sotto=0.26, aria=0.07, plastica=True,
                alto=[(-2.28, 1.06), (-1.4, 1.10), (0.3, 1.07), (0.95, 1.06), (1.6, 1.00), (1.95, 0.93), (2.20, 0.82)],
                cruscotto=1.02, parabrezza=0.36, tetto=-1.72, lunotto=-2.06, largo_tetto=0.64, tondo=0.10, scende=0.06, barre=True, punta=(0.79, 0.84),
                finestre=[(0, 0.04, "vernice"), (0.04, 0.38, "vetro"), (0.38, 0.415, "nero"), (0.415, 0.72, "vetro"), (0.72, 0.77, "vernice"), (0.77, 0.90, "vetro"), (0.90, 1, "vernice")],
                porte=[0.82, -0.20, -1.06], maniglie=[(-0.08, 0.93), (-0.94, 0.94)], fari=0.80, fanali=0.95, alti_fanali=0.075, k_fanali=0.60, baule=0.66, targa_d=0.80, griglia=(0.46, 0.60, 0.78), cofano_riga=False, fine_interni=-1.85)


def furgone(lod):
    fianco = [(0.0, -0.05), (0.08, -0.012), (0.35, 0.0), (0.7, -0.004), (0.93, -0.018), (1.0, -0.035)]
    s = Scocca("furgone", lod, sotto=0.30, aria=0.06, fianco=fianco, punta=(0.84, 0.97), raccordo=(0.55, 0.2), bomba=(0.10, 0.03),
               alto=[(-2.93, 1.24), (0.9, 1.24), (1.62, 1.20), (2.05, 1.08), (2.45, 0.92), (2.68, 0.84)], cruscotto=1.78, parabrezza=0.98, tetto=-2.86, lunotto=-2.90, largo_tetto=0.86, tondo=0.09, arco=0.0, rientro=0.02,
               finestre=[(0, 0.03, "vernice"), (0.03, 0.235, "vetro"), (0.235, 1, "vernice")], coda_cieca=True, coda=([0, 0.2, 0.5, 0.8, 1], [1, 1, 1, 1, 1]), curva_vetro=(0.22, 0.12))
    s.corpo()
    s.abitacolo()
    s.ruote(0.225, 0.02, col=0x7f8286)
    if s.liscia:
        s.faro(0.60, 0.965, 0.745, 0.075, 0.085)
        s.fanale(0.885, 0.985, 0.90, 0.20, 0.22)
        s.fuga("fronte", [(0, 0.86), (s.pelle_capo(True)[1] * 0.98, 0.86)])
    else:
        s.toppa([(0.99, 0.70), (0.60, 0.66), (0.60, 0.77), (0.99, 0.82)], "faro", 0xffffff, 5, 3, 0.008, "fronte")
        s.toppa([(s.f, 0.70), (s.f - 0.20, 0.76), (s.f - 0.24, 0.86), (s.f, 0.82)], "freccia_s", 0xffffff, 3, 3)
        s.toppa([(0.995, 0.78), (0.90, 0.78), (0.90, 1.12), (0.995, 1.12)], "stop", 0xffffff, 2, 3, 0.012, "coda")
        if lod < 2:
            s.toppa([(0.995, 0.68), (0.90, 0.68), (0.90, 0.77), (0.995, 0.77)], "freccia_s", 0xffffff, 2, 2, 0.012, "coda")
    if lod < 2:
        s.toppa([(0.52, 0.66), (-0.52, 0.66), (-0.55, 0.75), (0.55, 0.75)], "opaco", NERO, 9, 5, 0.007, "fronte", due=False)
        s.toppa([(0.98, s.zs + 0.01), (-0.98, s.zs + 0.01), (-0.98, 0.62), (0.98, 0.62)], "opaco", 0x1c1d1f, 11, 3, 0.008, "fronte", due=False)
        s.toppa([(0.98, s.zs), (-0.98, s.zs), (-0.98, 0.52), (0.98, 0.52)], "opaco", 0x1c1d1f, 5, 2, 0.05, "coda", due=False)
        s.toppa([(s.xp + s.r + 0.08, 0.62), (s.xa - s.r - 0.08, 0.62), (s.xa - s.r - 0.08, 0.70), (s.xp + s.r + 0.08, 0.70)], "opaco", 0x1c1d1f, 5, 2, 0.012)
        s.targhe(0.48, 0.74)
    for x in (1.42, 0.42, -0.72):
        s.riga([(x, 0.36), (x, 1.17)])
    s.riga([(-0.72, 0.36), (1.42, 0.36)])
    if not s.liscia:
        s.riga([(0, 0.56), (0, 1.15)], dove="coda", larga=0.02)
    else:
        s.fuga("coda", [(0.004, 0.56), (0.004, 1.15)])
        s.lamiere()
    if lod == 0:                                                              # guida della porta scorrevole e porte dietro
        m = s.m
        i = len(m.pezzi)
        m.pezzo(scatola((-1.55, s.W / 2 - 0.028, 1.32), (1.70, 0.02, 0.035), 0.006, "x", seg=1), "opaco", 0x111113)
        m.specchia(i)
        m.metti([(s.d - 0.045, 0.006, 1.24), (s.d - 0.045, -0.006, 1.24), (s.d - 0.03, -0.006, 2.36), (s.d - 0.03, 0.006, 2.36)], [(0, 2, 1), (0, 3, 2)], "opaco", 0x050506, due_facce=True)
        s.maniglie([(0.55, 1.02), (-0.60, 1.02)])
        s.q["file"] = (0.62,)
        s.q["fine_interni"] = 0.18
        s.interni()
        m.metti([(0.16, 0.95, 0.5), (0.16, -0.95, 0.5), (0.16, -0.86, 2.36), (0.16, 0.86, 2.36)], [(0, 1, 2), (0, 2, 3)], "opaco", 0x1a1b1d, due_facce=True)
    s.specchietti(1.42, 1.24, 1.5)
    return s


def scatolone(m, x0, x1, w, z0, z1, r, parte, col, lod, angolo=45):
    """Cassone con gli spigoli lunghi arrotondati."""
    n = {0: 5, 1: 3, 2: 1}[lod]
    a = np.linspace(0, np.pi / 2, n + 1) if n > 1 else np.array([0, np.pi / 2])
    q = r if lod < 2 else 0.0
    S = [(w, z0)] + [(w - q + q * np.cos(t), z1 - q + q * np.sin(t)) for t in a] + [(0, z1)]
    i = len(m.pezzi)
    G = np.array([[(x, y, z) for y, z in S] for x in np.linspace(x0, x1, 2)])
    m.griglia(G, parte, col, 0, angolo, gira=True)
    for x, gira in ((x0, True), (x1, False)):
        V = [(x, 0, z0)] + [(x, y, z) for y, z in S]
        F = [(0, k, k + 1) for k in range(1, len(V) - 1)]
        m.metti(V, [f[::-1] for f in F] if gira else F, parte, col)
    m.specchia(i)


def camion(lod):
    fianco = [(0.0, -0.06), (0.10, -0.01), (0.5, 0.0), (0.9, -0.004), (1.0, -0.02)]
    s = Scocca("camion", lod, sotto=0.42, aria=0.08, fianco=fianco, punta=(0.94, 1.0), raccordo=(0.30, 0.1), bomba=(0.07, 0.01), spalla=0.02,
               alto=[(1.55, 1.62), (3.3, 1.62), (3.60, 1.60)], cruscotto=3.50, parabrezza=3.30, tetto=1.72, lunotto=1.62, largo_tetto=1.08, tondo=0.10, arco=0.0,
               finestre=[(0, 0.06, "vernice"), (0.06, 0.56, "vetro"), (0.56, 1, "vernice")], coda_cieca=True, curva_vetro=(0.10, 0.08), aperto=False)
    m = s.m
    # la cabina e' una scocca corta: ha solo le ruote davanti
    s.xp = s.xa
    s.d, s.x0 = 1.58, 1.57
    s.H = 2.62
    s.corpo()
    s.abitacolo()
    s.xp = -s.passo / 2
    x0 = s.passo / 2 + s.sb - s.L
    s.ruote(0.30, 0.02, pesante=True)
    # telaio, cassone, paraincastro
    m.pezzo(scatola(((x0 + 1.6) / 2, 0, 0.80), (1.6 - x0 - 0.1, 0.86, 0.26), 0.02, "x", seg=1), "opaco", 0x1a1b1d)
    scatolone(m, x0 + 0.02, 1.38, 1.225, 1.02, 3.40, 0.03, "opaco", 0xd9dbdc, lod, 30)
    if s.liscia:
        s.faro(0.62, 0.955, 0.76, 0.095, 0.095, 0.03)
    else:
        s.toppa([(0.97, 0.66), (0.60, 0.66), (0.60, 0.84), (0.97, 0.88)], "faro", 0xffffff, 3, 2, 0.006, "fronte")
        s.toppa([(s.f, 0.68), (s.f - 0.10, 0.70), (s.f - 0.10, 0.86), (s.f, 0.88)], "freccia_s", 0xffffff, 2, 2, 0.006)
    i = len(m.pezzi)
    X = x0 - 0.005
    m.metti([(X, 1.16, 0.74), (X, 0.72, 0.74), (X, 0.72, 0.90), (X, 1.16, 0.90)], [(0, 1, 2), (0, 2, 3)], "stop", 0xffffff)
    m.metti([(X, 0.70, 0.74), (X, 0.56, 0.74), (X, 0.56, 0.90), (X, 0.70, 0.90)], [(0, 1, 2), (0, 2, 3)], "freccia_s", 0xffffff)
    m.specchia(i)
    if lod < 2:
        m.pezzo(scatola((x0 + 0.06, 0, 0.60), (0.10, 2.36, 0.14), 0.02, "x", seg=1), "opaco", 0x8c1a1a)
        m.metti([(X, 0.26, 0.76), (X, -0.26, 0.76), (X, -0.26, 0.87), (X, 0.26, 0.87)], [(0, 1, 2), (0, 2, 3)], "targa", 0xe8e8e4)
        s.toppa([(0.80, 0.98), (-0.80, 0.98), (-0.80, 1.40), (0.80, 1.40)], "opaco", NERO, 7, 2, 0.008, "fronte", due=False)
        s.toppa([(0.98, 0.43), (-0.98, 0.43), (-0.98, 0.62), (0.98, 0.62)], "opaco", 0x1c1d1f, 7, 2, 0.006, "fronte", due=False)
        s.targhe(0.53)
        m.pezzi.pop()                                                         # la targa dietro della cabina non si vede
        i = len(m.pezzi)
        # parafanghi, protezioni laterali, serbatoio
        m.pezzo(scatola((-0.35, 0.98, 0.72), (1.30, 0.40, 0.46), 0.08, "x", seg=1), "metallo", 0x8d9094)
        for z in (0.55, 0.82):
            m.pezzo(scatola((-0.55, 1.18, z), (2.3, 0.03, 0.10), 0.01, "x", seg=1), "metallo", 0x9a9da0)
        m.specchia(i)
        i = len(m.pezzi)                                                      # montanti del cassone e porte dietro
        for x in np.linspace(x0 + 0.05, 1.35, 7 if lod == 0 else 2):
            m.metti([(x - 0.025, 1.232, 1.02), (x + 0.025, 1.232, 1.02), (x + 0.025, 1.232, 3.37), (x - 0.025, 1.232, 3.37)], [(0, 2, 1), (0, 3, 2)], "metallo", 0xb5b8ba, due_facce=True)
        m.metti([(X, 0.03, 1.1), (X, 0.05, 1.1), (X, 0.05, 3.3), (X, 0.03, 3.3)], [(0, 1, 2), (0, 2, 3)], "metallo", 0x707376, due_facce=True)
        m.specchia(i)
    s.riga([(2.42, 0.95), (2.42, 1.58)])
    s.riga([(3.18, 1.20), (3.18, 1.58)])
    if s.liscia:
        xp, s.xp, d, s.d = s.xp, s.xa, s.d, 1.58
        s.lamiere()
        s.xp, s.d = xp, d
    s.maniglie([(2.56, 1.30)])
    s.specchietti(3.30, 1.75, 2.2)
    return s


def cartello(m, testi, alto, largo, posto):
    """Indicatore di linea: pannello nero e scritta a punti gialli. Due scritte, ogni copia ne mostra una (il suo `caso`)."""
    from pelle import lettere
    q = np.array([(-1, -1), (1, -1), (1, 1), (-1, 1)]) * [largo / 2, alto / 2]
    m.metti(posto(q, 0.0), [(0, 1, 2), (0, 2, 3)], "opaco", NERO)
    for parte, t in zip(("scritta_a", "scritta_b"), testi):
        P, F = lettere(t, alto * 0.62, "Inter-Bold.otf")
        P = P * [min(1.0, largo * 0.93 / np.ptp(P[:, 0])), 1]
        m.metti(posto(P, 0.004), F, parte, 0xffa020)


def coda(lod):
    """Seconda cassa dell'autobus snodato: davanti ha il soffietto, che copre la coda della prima."""
    return bus(lod, True)


def bus(lod, coda=False):
    """Autobus di linea giallo, AuraPostale (nome inventato)."""
    s = Scocca("coda" if coda else "bus", lod, fianco=[(0, -0.04), (0.05, 0.0), (1.0, 0.0)], alto=[(-9, 1.15), (9, 1.15)], cruscotto=0, lunotto=0)
    m, W, H = s.m, s.W / 2, s.H
    x1, x0 = s.x1, s.x0
    R = s.r + 0.07
    xm = x1 - 1.0 if coda else x1 - 0.14                                      # dove finisce la fiancata davanti
    assi = (0.0,) if coda else (s.xa, s.xp)
    n = {0: 13, 1: 7, 2: 5}[lod]
    zs, r = 0.30, 0.16 if lod < 2 else 0.12
    GIALLO = 0xffffff
    # fiancata con i passaruota: sotto la linea dei vetri
    zf, zt = 1.08, 2.62
    xs = [x0 + 0.12, xm]
    for xr in assi:
        amp = np.sqrt(R * R - max(zs - s.r, 0) ** 2)
        xs += list(xr + amp * np.sin(np.linspace(-1, 1, n) * np.pi / 2)) + [xr - amp * 1.002, xr + amp * 1.002]
    xs = np.unique(np.round(xs, 4))
    def giu(x):
        for xr in assi:
            if abs(x - xr) < R:
                return max(zs, s.r + np.sqrt(max(R * R - (x - xr) ** 2, 0)))
        return zs
    i = len(m.pezzi)
    m.griglia([[(x, W - 0.02, giu(x)), (x, W, min(giu(x) + 0.12, zf - 0.02)), (x, W, zf)] for x in xs], "vernice", GIALLO, 0, 40, gira=True)
    if lod < 2:
        m.griglia([[(x, W - 0.30, giu(x)), (x, W - 0.02, giu(x))] for x in xs], "opaco", NERO, 0, 30, gira=True)
    a = np.linspace(0, np.pi / 2, {0: 6, 1: 3, 2: 2}[lod])
    X = np.array([x0 + 0.12, xm])
    # sopra i vetri: fascia, spigolo tondo, tetto
    S = [(W, zt)] + [(W - r + r * np.cos(t), H - r + r * np.sin(t)) for t in a] + [(0, H + 0.02)]
    m.griglia([[(x, y, z) for y, z in S] for x in X], "vernice", GIALLO, 0, 45, gira=True)
    # vetri: fascia nera continua e finestrini
    m.griglia([[(x, W - 0.004, zf), (x, W - 0.004, zt)] for x in X], "opaco", NERO, 0, 40, gira=True)
    if lod < 2:
        for a_, b_ in ((0.55, 1.88), (-1.00, 0.47), (-2.65, -1.08)) if coda else ((x1 - 1.50, x1 - 0.22), (x1 - 3.02, x1 - 1.58), (x1 - 4.52, x1 - 3.10), (x1 - 6.02, x1 - 4.60), (x1 - 7.52, x1 - 6.10), (x1 - 9.02, x1 - 7.60), (x1 - 10.52, x1 - 9.10), (x0 + 0.25, x1 - 10.60)):
            V = [(a_, W + 0.002, zf + 0.07), (b_, W + 0.002, zf + 0.07), (b_, W + 0.002, zt - 0.05), (a_, W + 0.002, zt - 0.05)]
            uv = [(-v[0], v[2]) for v in V]
            m.metti(V, [(0, 2, 1), (0, 3, 2)], "finestrino", 0x101418, uv=uv)
            m.pezzi[-1].F = m.pezzi[-1].F[:, ::-1]
    m.specchia(i)
    # muso e coda
    nk = {0: 15, 1: 4, 2: 2}[lod]
    if coda:                                                                  # soffietto
        pieghe = {0: 23, 1: 11, 2: 2}[lod]
        G = []
        for k, x in enumerate(np.linspace(xm - 0.02, x1 + 0.14, pieghe)):
            w, h = (W - 0.03, 3.10) if k % 2 == 0 or lod == 2 else (W - 0.10, 3.03)
            G.append([(x, w, 0.42), (x, w, h - 0.15), (x, w - 0.05, h - 0.05), (x, w - 0.15, h), (x, 0, h)])
        i = len(m.pezzi)
        m.griglia(G, "tessuto", 0x1a1b1d, 0, 20, gira=False)
        m.specchia(i)
    for verso, xb, b in ((1, x1 - 0.14, 0.14), (-1, x0 + 0.12, 0.12)):
        if coda and verso > 0:
            continue
        K = np.linspace(1, 0, nk)
        def riga(z, w, g=1.0):
            return [(xb + verso * b * g * (1 - k ** 4), w * k, z) for k in K]
        i = len(m.pezzi)
        m.griglia([riga(zs, W - 0.04, 0.8), riga(zs + 0.12, W), riga(zf, W)], "vernice", GIALLO, 0, 50, gira=verso < 0)
        vetro_su = 2.66 if verso > 0 else 2.40
        m.griglia([riga(zf, W), riga(vetro_su, W, 0.9)], "opaco", NERO, 0, 50, gira=verso < 0)
        m.griglia([riga(vetro_su, W, 0.9), riga(H - r, W, 0.7), riga(H - r * 0.3, W - r * 0.3, 0.45), riga(H + 0.01, W - r, 0.0)], "vernice" if verso < 0 else "opaco", GIALLO if verso < 0 else NERO, 0, 50, gira=verso < 0)
        # vetro
        z0, z1 = (0.98, 2.40) if verso > 0 else (1.35, 2.25)
        g = [[(p[0] + verso * 0.006, p[1] * 0.93, p[2]) for p in riga(z, W, q)] for z, q in ((z0, 1.0), (z1, 0.93))]
        if verso > 0:                                                         # dal parabrezza si vede il corridoio
            m.griglia(g, "finestrino", 0x101418, 0, 50, uv=[(100 + p[1], p[2]) for h in g for p in h])
        else:
            m.griglia(g, "vetro", 0x101418, 0, 50, gira=True)
        # luci
        zl = 0.62 if verso > 0 else 0.85
        def quadro(k0, k1, z0, z1, parte, fuori=0.008, col=0xffffff):
            n = 9 if lod == 0 else 3                                          # segue la curva del muso
            G = [[(xb + verso * (b * (1 - k ** 4) + fuori), W * k, z) for z in (z0, z1)] for k in np.linspace(k0, k1, n)]
            m.griglia(G, parte, col, 0, 60, gira=(verso > 0) == (k0 < k1))
        if verso > 0:
            if lod == 0:                                                      # mascherina nera con due proiettori
                quadro(0.965, 0.50, zl - 0.115, zl + 0.125, "opaco", 0.010, 0x0a0a0b)
                for k in (0.87, 0.69):
                    c = np.array([xb + b * (1 - k ** 4) + 0.034, W * k, zl + 0.005])
                    m.pezzo(tornio([(0.092, -0.06), (0.092, 0.0), (0.084, 0.004), (0.078, -0.004), (0.058, -0.022), (0.044, -0.028)], c, (1, 0, 0), "x", 22), "cromo", 0xd8dadd)
                    m.pezzo(tornio([(0.046, -0.026), (0.040, -0.016), (0.022, -0.009), (0.0, -0.007)], c, (1, 0, 0), "x", 16), "faro", 0xffffff)
                quadro(0.59, 0.52, zl - 0.085, zl + 0.095, "freccia_s", 0.016)
            else:
                quadro(0.95, 0.62, zl - 0.08, zl + 0.09, "faro")
                quadro(0.60, 0.50, zl - 0.07, zl + 0.08, "freccia_s")
        else:
            quadro(0.97, 0.80, zl - 0.12, zl + 0.16, "stop")
            quadro(0.97, 0.80, zl + 0.18, zl + 0.30, "freccia_s")
        m.specchia(i)
        if lod < 2:
            P = lambda k, z, f=0.012: (xb + verso * (b * (1 - abs(k) ** 4) + f), W * k, z)
            k = 0.26 / W
            z = 0.45 if verso > 0 else 0.62
            V = [P(-k, z), P(k, z), P(k, z + 0.11), P(-k, z + 0.11)]
            m.metti(V, [(0, 1, 2), (0, 2, 3)] if verso > 0 else [(0, 2, 1), (0, 3, 2)], "targa", 0xe8e8e4)
            if verso > 0:
                cartello(m, LINEE, 0.27, 1.75, lambda q, f: np.stack([np.full(len(q), xb + b + 0.004 + f), q[:, 0], 2.81 + q[:, 1]], 1))
            else:
                cartello(m, [t.split()[0] for t in LINEE], 0.27, 0.55, lambda q, f: np.stack([np.full(len(q), xb - b - 0.004 - f), -q[:, 0], 2.62 + q[:, 1]], 1))
    if coda:
        i = len(m.pezzi)
        ruota(m, 0.0, W - 0.17, s.r, 0.28, 0, lod, pesante=True)
        m.specchia(i)
    else:
        s.ruote(0.28, 0.03, pesante=True)
    if lod < 2:                                                               # porte a destra, fascia rossa, aria sul tetto
        for a_, b_ in ((-2.05, -0.75),) if coda else ((x1 - 1.62, x1 - 0.36), (-0.62, 0.72)):
            y = -W - 0.004
            m.metti([(a_, y, 0.36), (b_, y, 0.36), (b_, y, 2.58), (a_, y, 2.58)], [(0, 1, 2), (0, 2, 3)], "opaco", NERO)
            c = (a_ + b_) / 2
            for p, q in ((a_ + 0.05, c - 0.03), (c + 0.03, b_ - 0.05)):
                V = [(p, y - 0.003, 0.46), (q, y - 0.003, 0.46), (q, y - 0.003, 2.52), (p, y - 0.003, 2.52)]
                m.metti(V, [(0, 1, 2), (0, 2, 3)], "finestrino", 0x101418, uv=[(-v[0], v[2]) for v in V])
        if not coda:
            m.pezzo(scatola((-1.5, 0, H + 0.08), (2.4, 1.6, 0.22), 0.06, "x", seg=1), "opaco", 0xd8d9d6)
        i = len(m.pezzi)
        m.metti([(xs[0], W + 0.003, 0.98), (xs[-1], W + 0.003, 0.98), (xs[-1], W + 0.003, 1.04), (xs[0], W + 0.003, 1.04)], [(0, 2, 1), (0, 3, 2)], "opaco", 0xb01820)
        m.pezzi[-1].F = m.pezzi[-1].F[:, ::-1]
        m.specchia(i)
        from pelle import lettere
        officina(1.0, 0 if lod == 0 else 1)
        P, F = lettere("AuraPostale", 0.27, "Inter-Bold.otf")
        for l in () if coda else (1, -1):
            cartello(m, LINEE, 0.24, 1.5, lambda q, f: np.stack([x1 - 2.3 - l * q[:, 0], np.full(len(q), l * (W + 0.003 + f)), 2.83 + q[:, 1]], 1))
            c = -1.55 if l > 0 else -1.70
            V = np.stack([c - l * P[:, 0], np.full(len(P), l * (W + 0.004)), 0.74 + P[:, 1]], 1)
            m.metti(V, F, "opaco", 0x141416, due_facce=False)
    # specchi grandi
    if lod < 2 and not coda:
        i = len(m.pezzi)
        m.pezzo(scatola((x1 + 0.10, W + 0.10, 2.12), (0.12, 0.24, 0.42), 0.05, "x", seg=1), "opaco", 0x111113)
        m.pezzo(tubo([(x1 - 0.12, W - 0.06, 2.62), (x1 + 0.10, W + 0.08, 2.60), (x1 + 0.10, W + 0.10, 2.32)], 0.022, "x", 6), "opaco", 0x111113)
        m.specchia(i)
    return s


# ------------------------------------------------------------------ scooter: quello del garage, sfoltito, con il pilota

def leggi_glb(f):
    d = Path(f).read_bytes()
    n = struct.unpack("<I", d[12:16])[0]
    j = json.loads(d[20:20 + n])
    b = d[20 + n + 8:]
    def acc(i):
        a = j["accessors"][i]
        v = j["bufferViews"][a["bufferView"]]
        t = {5126: "f4", 5123: "u2", 5125: "u4", 5121: "u1"}[a["componentType"]]
        c = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[a["type"]]
        A = np.frombuffer(b, "<" + t, a["count"] * c, v.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(-1, c)
        return A.astype(float) / ({"u1": 255.0, "u2": 65535.0}.get(t, 1.0) if a.get("normalized") else 1.0)
    return j, acc


def matrice(q, t):
    x, y, z, w = np.asarray(q) / np.linalg.norm(q)
    R = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
    M = np.eye(4)
    M[:3, :3], M[:3, 3] = R, t
    return M


def scooter_lontano():
    """Sagoma dello scooter con chi guida: poche forme messe negli stessi posti."""
    s = Scocca("scooter", 2, alto=[(-1, 1), (1, 1)], cruscotto=0, lunotto=0)
    m = s.m
    T = lambda p, r, parte, col, n=5: m.pezzo(tubo(np.array(p, float), r, "x", n, morbido=False), parte, col)
    base = ORDINE.index("scooter") * 4 + 1
    officina(1.0, 0)
    for x, k in ((s.xa, base), (s.xp, base + 2)):
        m.pezzo(tornio([(0, -0.05), (0.24, -0.05), (0.25, 0), (0.24, 0.05), (0, 0.05)], (x, 0, 0.25), (0, 1, 0), "x", 9), "gomma", 0x18181a, k)
    verde = np.array([0.31, 0.66, 0.60])
    T([(-0.88, 0, 0.66), (-0.55, 0, 0.60), (-0.12, 0, 0.42), (0.02, 0, 0.30)], [0.07, 0.17, 0.15, 0.08], "vernice", verde, 6)
    T([(-0.02, 0, 0.27), (0.32, 0, 0.27)], [0.15, 0.13], "opaco", 0x2a2b2d, 4)
    T([(0.34, 0, 0.30), (0.38, 0, 0.62), (0.44, 0, 0.92), (0.50, 0, 1.02)], [0.15, 0.17, 0.11, 0.09], "vernice", verde, 6)
    T([(0.42, 0, 0.55), (0.62, 0, 0.44), (0.80, 0, 0.36)], [0.05, 0.09, 0.05], "vernice", verde, 5)
    T([(-0.72, 0, 0.78), (-0.15, 0, 0.77)], [0.12, 0.13], "opaco", 0x6a4530, 5)
    m.metti([(0.60, 0.06, 0.95), (0.60, -0.06, 0.95), (0.59, -0.06, 1.05), (0.59, 0.06, 1.05)], [(0, 2, 1), (0, 3, 2)], "faro", 0xffffff)
    m.pezzi[-1].F = m.pezzi[-1].F[:, ::-1]
    m.metti([(-0.96, 0.06, 0.60), (-0.96, -0.06, 0.60), (-0.96, -0.06, 0.70), (-0.96, 0.06, 0.70)], [(0, 1, 2), (0, 2, 3)], "stop", 0xffffff)
    m.pezzi[-1].F = m.pezzi[-1].F[:, ::-1]
    T([(-0.38, 0, 0.86), (-0.36, 0, 1.10), (-0.30, 0, 1.34), (-0.27, 0, 1.44)], [0.16, 0.16, 0.19, 0.07], "sopra", 0xffffff, 7)
    m.pezzo(tornio([(0, -0.15), (0.12, -0.10), (0.14, 0.02), (0.10, 0.12), (0, 0.15)], (-0.22, 0, 1.56), (0, 0, 1), "x", 8), "vernice", 0xffffff)
    for l in (1, -1):
        T([(-0.30, 0.20 * l, 1.34), (-0.08, 0.28 * l, 1.12), (0.36, 0.27 * l, 1.02)], [0.065, 0.05, 0.04], "sopra", 0xffffff)
        T([(-0.36, 0.10 * l, 0.86), (0.06, 0.17 * l, 0.80), (0.10, 0.15 * l, 0.34)], [0.095, 0.08, 0.055], "sotto", 0xffffff)
    return s


def scooter(lod):
    if lod == 2:
        return scooter_lontano()
    import bpy
    RIS = QUI.parents[1] / "risorse" / "moto"
    j, acc = leggi_glb(RIS / "scooter125.glb")
    padre = {c: i for i, n in enumerate(j["nodes"]) for c in n.get("children", [])}
    def mondo(i):
        n = j["nodes"][i]
        M = matrice(n.get("rotation", [0, 0, 0, 1]), n.get("translation", [0, 0, 0]))
        return mondo(padre[i]) @ M if i in padre else M
    s = Scocca("scooter", lod, alto=[(-1, 1), (1, 1)], cruscotto=0, lunotto=0)
    m = s.m
    per = {}
    def posto(V):                                                             # dal gioco agli assi di lavoro
        return np.stack([-V[:, 2], -V[:, 0], V[:, 1]], 1)
    def metti(V, F, chiave):
        a = per.setdefault(chiave, [[], [], 0])
        a[0].append(V)
        a[1].append(F + a[2])
        a[2] += len(V)
    PARTI = {"luce_anteriore": ("faro", 0xffffff), "luce_stop": ("stop", 0xffffff), "vetro_faro": None, "plexiglass": None, "gomma": ("gomma", 0x141414), "targa": ("targa", 0xe8e8e4)}
    base = ORDINE.index("scooter") * 4 + 1
    for i, n in enumerate(j["nodes"]):
        if "mesh" not in n or not n["name"].endswith("_lod2"):
            continue
        M = mondo(i)
        for p in j["meshes"][n["mesh"]]["primitives"]:
            mat = j["materials"][p["material"]]
            nome = mat["name"]
            che = PARTI.get(nome, "")
            if che is None:
                continue
            c = mat["pbrMetallicRoughness"].get("baseColorFactor", [1, 1, 1, 1])[:3]
            met = mat["pbrMetallicRoughness"].get("metallicFactor", 0)
            if nome == "freccia":
                che = ("freccia_s", 0xffffff)
            if not che:
                che = ("metallo" if met > 0.5 else "vernice" if "vernice" in nome or "carena" in nome else "opaco", tuple(c))
            V = acc(p["attributes"]["POSITION"]) @ M[:3, :3].T + M[:3, 3]
            F = acc(p["indices"]).astype(int).reshape(-1, 3)
            perno = base if n["name"].startswith("ruota_davanti") else base + 2 if n["name"].startswith("ruota_dietro") else 0
            metti(posto(V), F, (che, perno))
    if lod == 0:                                                              # nel cerchio cromato: parabola e lampada
        c = (0.374, 0, 0.952)
        m.pezzo(tornio([(0.064, 0.0), (0.050, -0.014), (0.028, -0.024)], c, (1, 0, 0), "x", 20), "cromo", 0xd8dadd)
        m.pezzo(tornio([(0.031, -0.024), (0.026, -0.008), (0.0, 0.0)], c, (1, 0, 0), "x", 14), "faro", 0xffffff)
    # il pilota nella posa dello scooter
    j, acc = leggi_glb(RIS / "pilota.glb")
    posa = json.loads((RIS / "scooter125.json").read_text())["pilota"]["ossa"]
    sk = j["skins"][0]
    inv = acc(sk["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
    ossa = []
    for k, i in enumerate(sk["joints"]):
        o = posa.get(j["nodes"][i]["name"])
        ossa.append(matrice(o["rotazione_mondo"], o["inizio"]) if o else np.linalg.inv(inv[k]))
    T = np.stack(ossa) @ inv
    for n in j["nodes"]:
        if "mesh" in n and n["name"].endswith("_lod2"):
            for p in j["meshes"][n["mesh"]]["primitives"]:
                a = p["attributes"]
                V, J, w = acc(a["POSITION"]), acc(a["JOINTS_0"]), acc(a["WEIGHTS_0"])
                J = np.round(J * (255 if J.max() <= 1.0 and len(ossa) > 2 and J.max() > 0 and J.max() < 1 else 1)).astype(int)
                V4 = np.column_stack([V, np.ones(len(V))])
                Q = sum(w[:, k:k + 1] * np.einsum("nij,nj->ni", T[J[:, k]], V4) for k in range(4))[:, :3]
                nome = j["materials"][p["material"]]["name"]
                che = {"pelle_tuta": ("sopra", 0xffffff), "casco": ("vernice", 0xffffff), "visiera": ("vetro", 0x101214)}.get(nome, ("opaco", 0x18181a))
                metti(posto(Q), acc(p["indices"]).astype(int).reshape(-1, 3), (che, 0))
    tutti = sum(sum(len(f) for f in a[1]) for a in per.values())
    voluti = {0: 9000, 1: 2400}[lod]
    for (che, perno), (V, F, _) in per.items():
        V, F = np.concatenate(V), np.concatenate(F)
        n = max(int(len(F) * voluti / tutti), 6)
        if n < len(F):
            U, k = np.unique(np.round(V, 4), axis=0, return_inverse=True)
            F = k.reshape(-1)[F]
            F = F[(F[:, 0] != F[:, 1]) & (F[:, 1] != F[:, 2]) & (F[:, 0] != F[:, 2])]
            me = bpy.data.meshes.new("t")
            me.from_pydata(U.tolist(), [], F.tolist())
            ob = bpy.data.objects.new("t", me)
            bpy.context.collection.objects.link(ob)
            mod = ob.modifiers.new("d", "DECIMATE")
            mod.ratio = n / max(len(F), 1)
            e = ob.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
            e.calc_loop_triangles()
            V = np.array([v.co[:] for v in e.vertices])
            F = np.array([t.vertices[:] for t in e.loop_triangles])
            bpy.data.objects.remove(ob)
        if len(F):
            m.metti(V, F, che[0], che[1] if isinstance(che[1], int) else np.array(che[1]), perno, 50)
    return s


def principale():
    FUORI.mkdir(parents=True, exist_ok=True)
    solo = ARG[ARG.index("--solo") + 1].split(",") if "--solo" in ARG else ORDINE
    veloce = "--veloce" in ARG
    f, conti = File(), {}
    for nome in ORDINE:
        for lod in (0, 1, 2):
            t = time.time()
            officina({0: 1.0, 1: 0.7, 2: 0.5}[lod], lod)
            if nome in solo:
                s = globals()[nome](lod)
                p = s.m.finito(0 if veloce else {0: 24, 1: 20, 2: 14}[lod], 0.55)
                print("%s %d: %d triangoli, %d vertici, %.0f s; da %s a %s" % (nome, lod, len(p["F"]), len(p["P"]), time.time() - t, np.round(p["P"].min(0), 2), np.round(p["P"].max(0), 2)), flush=True)
                f.aggiungi("%s_%d" % (nome, lod), p)
                conti[nome, lod] = len(p["F"])
                if lod == 0 and s.vetri.pezzi:
                    vetri = s.vetri.finito(0)
            if lod == 0:
                vuoto = not (nome in solo and s.vetri.pezzi)
                tri = dict(P=np.zeros((3, 3)), N=np.tile([0, 1.0, 0], (3, 1)), uv=np.zeros((3, 2)), uv1=np.zeros((3, 2)), col=np.ones((3, 4)), F=np.array([[0, 1, 2]]))
                if nome not in solo:
                    f.aggiungi(nome + "_0", tri)
                ultimo = tri if vuoto else vetri
            elif nome not in solo:
                f.aggiungi("%s_%d" % (nome, lod), tri)
        f.aggiungi(nome + "_vetri", ultimo)
    n = f.scrivi(FUORI / "traffico.glb")
    print("traffico.glb %.2f MB" % (n / 1e6))


principale()
