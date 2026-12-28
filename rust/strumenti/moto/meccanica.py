# Motori in linea (due o quattro cilindri), telai, forcelloni, radiatori, scarichi e pedane delle moto stradali.

import math

import numpy as np

import sdf
from ciclistica import etichetta
from forme import (O, TAU, Pezzo, asola, cerchio2, cilindro, dado, giro, guscio, lastra, lastra_lato, lofto, profilo_tondo, raccorda,
                   scatola, spline, strisce, superficie, terna, tinta_piena, tornio, tubo, unita, v3, vite)
from misure import *
from motore import tinta_scarico

Y = v3(0, 1, 0)
QUADRA = raccorda([(-1, -1), (1, -1), (1, 1), (-1, 1)], 0.45, 4)


def saldatura(punti, mat, r=0.0026):
    P = spline(np.asarray(punti, float), 22)
    O.metti(tubo(P, r * (1 + 0.20 * np.sin(np.arange(len(P)) * 2.4)), mat, 4, morbido=False, tappi=False), lod=0)


def nodo_saldato(c, n, r, mat):
    R = terna(n)
    saldatura([v3(c) + R @ v3(math.cos(a) * r, math.sin(a) * r, 0) for a in np.linspace(0, TAU, 9)], mat)


# ------------------------------------------------------------------ motore

class Motore:
    def __init__(self, n=2, passo_cil=0.094, mezzo=0.128, gradi=14.0, base=(0.850, 0, 0.475), albero=(0.845, 0, 0.395), frizione=(0.722, 0, 0.400),
                 mat="alluminio_fuso", mat_coperchi="motore_nero", mat_testa=None, mat_cil=None, mat_valvole="motore_nero", alette=False, scritta="motore", tappo="alluminio"):
        self.__dict__.update({k: v for k, v in locals().items() if k != "self"})
        self.base, self.albero, self.frizione = v3(base), v3(albero), v3(frizione)
        g = math.radians(gradi)
        self.su, self.av = v3(math.sin(g), 0, math.cos(g)), v3(math.cos(g), 0, -math.sin(g))
        self.R = np.stack([self.av, Y, self.su], 1)
        self.ys = [(i - (n - 1) / 2) * passo_cil for i in range(n)]
        self.wb = n * passo_cil / 2 + 0.010          # mezza larghezza del blocco

    def c(self, s, dx=0.0, y=0.0):
        """Punto a quota s lungo i cilindri, dx in avanti."""
        return self.base + self.su * s + self.av * dx + Y * y

    def costruisci(self):
        px, pz = PIGNONE[0], PIGNONE[2]
        h, F, m = self.mezzo, self.mat, self
        sago = raccorda([(px - 0.052, 0.520), (px - 0.075, 0.450), (px - 0.060, 0.375), (0.665, 0.310), (0.700, 0.235), (0.735, 0.205), (0.905, 0.205), (0.935, 0.240), (0.965, 0.320), (0.985, 0.400),
                         (0.955, 0.478), (0.880, 0.515), (0.760, 0.530)], 0.026, 5)
        bul = [(px - 0.045, 0.505), (px - 0.055, 0.395), (0.690, 0.300), (0.930, 0.300), (0.965, 0.400), (0.935, 0.478)]
        fr, al = self.frizione, self.albero
        y_sotto = min(h - 0.022, 0.125)

        def carter(P):
            q = P[:, [0, 2]]
            d = sdf.poligono(q, sago)
            stretto = 0.020 * np.clip((0.33 - P[:, 2]) / 0.08, 0, 1)                    # la coppa dell'olio e' piu' stretta
            c = sdf.estruso(d + 0.006, P[:, 1], h - stretto, 0.016)
            c = sdf.unione(c, sdf.scatola(P, (0.780, 0, 0.418), (0.430, 2 * h + 0.008, 0.007), 0.002), 0.005)       # piano dove si uniscono i carter
            for x in np.arange(0.735, 0.92, 0.028):
                c = sdf.unione(c, sdf.scatola(P, (x, 0, 0.206), (0.005, y_sotto * 1.7, 0.016), 0.002), 0.005)
            for x, z in bul:
                for s in (1, -1):
                    c = sdf.unione(c, sdf.disco(P, (x, s * (h - 0.030), z), (x, s * (h + 0.003), z), 0.0105, 0.002), 0.008)
            for s in (1, -1):                                                             # nervature sui fianchi
                for x0, z0, x1, z1 in ((0.700, 0.460, px - 0.050, 0.440), (0.780, 0.505, 0.770, 0.440), (0.930, 0.440, 0.900, 0.500), (0.760, 0.290, 0.700, 0.330), (0.880, 0.280, 0.950, 0.330)):
                    c = sdf.unione(c, sdf.capsula(P, (x0, s * h, z0), (x1, s * (h - 0.004), z1), 0.0065, 0.0055), 0.008)
            c = sdf.unione(c, sdf.scatola(P, m.c(0.012), (0.150, 2 * m.wb + 0.030, 0.060), 0.014, m.R), 0.020)
            c = sdf.unione(c, sdf.disco(P, (0.722, -h * 0.55, 0.555), (0.722, h * 0.50, 0.555), 0.031, 0.006), 0.016)                                     # avviamento
            c = sdf.togli(c, sdf.disco(P, (0.722, h * 0.30, 0.555), (0.722, h * 0.30 + 0.003, 0.555), 0.035), 0.001)
            c = sdf.unione(c, sdf.disco(P, (0.955, -0.030, 0.310), (1.000, -0.030, 0.300), 0.040, 0.004), 0.012)                                            # attacco filtro olio
            return c
        O.metti(sdf.fondi(carter, (px - 0.10, -h - 0.02, 0.185), (1.02, h + 0.02, 0.60), 0.0036, 7500, F))
        for x, z in bul:
            for s in (1, -1):
                O.metti(vite(v3(x, s * (h + 0.003), z), Y * s, 0.0050), lod=0)
        # filtro dell'olio con le sfaccettature per la chiave
        f0, d = v3(0.998, -0.030, 0.300), unita(v3(1, 0, -0.22))
        O.metti(tornio(profilo_tondo([(0.0, 0.0), (0.0330, 0.0), (0.0330, 0.040), (0.0310, 0.050), (0.0, 0.052)], 0.003, 3), f0, d, "motore_nero", 28), lod=1)
        O.metti(tornio([(0.0325, 0.036), (0.0300, 0.054), (0.0, 0.054)], f0, d, "motore_nero", 12, angolo=15), lod=0)
        O.metti(tornio(profilo_tondo([(0.011, 0), (0.011, 0.008), (0, 0.008)], 0.001, 2), (0.80, 0.02, 0.204), (0, 0, -1), "acciaio", 6, angolo=20), lod=0)

        # --- coperchio frizione (destra)
        pr, pa = al + v3(0.010, 0, -0.008), al + v3(0.062, 0, -0.080)
        ring = lambda P, dr: sdf.unione(sdf.unione(np.hypot(P[:, 0] - fr[0], P[:, 2] - fr[2]) - 0.0820 - dr, np.hypot(P[:, 0] - pr[0], P[:, 2] - pr[2]) - 0.0600 - dr, 0.05),
                                        np.hypot(P[:, 0] - pa[0], P[:, 2] - pa[2]) - 0.0280 - dr, 0.045)
        vit = [(fr[0] + math.cos(a) * 0.087, fr[2] + math.sin(a) * 0.087) for a in np.linspace(math.radians(75), math.radians(285), 7)]
        vit += [(pa[0] - 0.052, pa[2] - 0.010), (pa[0] + 0.026, pa[2] - 0.022), (pr[0] + 0.062, pr[2] - 0.012), (pr[0] + 0.040, pr[2] + 0.050), (pr[0] - 0.012, pr[2] + 0.064)]

        def cop_f(P):
            y = -P[:, 1] - h
            c = sdf.estruso(ring(P, 0.004), y - 0.003, 0.0085, 0.0015)
            c = sdf.unione(c, sdf.estruso(ring(P, -0.006), y - 0.013, 0.0175, 0.010), 0.007)
            c = sdf.unione(c, sdf.disco(P, fr - Y * (h + 0.02), fr - Y * (h + 0.043), 0.0710, 0.008), 0.007)
            c = sdf.togli(c, sdf.anello(P, fr - Y * (h + 0.0435), Y, 0.0580, 0.0022), 0.002)
            for x, z in vit:
                c = sdf.unione(c, sdf.disco(P, (x, -h, z), (x, -h - 0.014, z), 0.0088, 0.0015), 0.006)
            c = sdf.unione(c, sdf.disco(P, pa - Y * (h + 0.01), pa - Y * (h + 0.044), 0.0280, 0.006), 0.008)
            c = sdf.unione(c, sdf.capsula(P, pa - Y * (h + 0.034), pa + v3(0.030, -h - 0.034, 0.038), 0.0135, 0.0115), 0.010)
            for a in np.linspace(0.4, 0.4 + TAU, 3, endpoint=False):
                c = sdf.unione(c, sdf.capsula(P, pr - Y * (h + 0.0295) + v3(math.cos(a), 0, math.sin(a)) * 0.010, pr - Y * (h + 0.0285) + v3(math.cos(a), 0, math.sin(a)) * 0.038, 0.0042), 0.005)
            return c
        O.metti(sdf.fondi(cop_f, (fr[0] - 0.10, -h - 0.052, pa[2] - 0.045), (pr[0] + 0.085, -h + 0.012, fr[2] + 0.10), 0.0028, 5200, self.mat_coperchi))
        for x, z in vit:
            O.metti(vite(v3(x, -h - 0.0138, z), -Y, 0.0044), lod=0)
        O.metti(lastra_lato(cerchio2(fr[0], fr[2], 0.0480, 48), [], -h - 0.0440, 0.0040, self.tappo, smusso=0.0014), lod=1)
        for i in range(5):
            a = i / 5 * TAU + 0.3
            O.metti(vite(fr + v3(math.cos(a) * 0.041, -h - 0.0455, math.sin(a) * 0.041), -Y, 0.0036), lod=0)
        if self.scritta:
            O.metti(etichetta(fr - Y * (h + 0.0466), (1, 0, 0), (0, 0, 1), 0.058, 0.029, self.scritta), lod=0)
        O.metti(tornio(profilo_tondo([(0.0165, -0.01), (0.0165, 0.009), (0.013, 0.011), (0, 0.011)], 0.0015, 3), (pr[0] - 0.035, -h - 0.006, pr[2] + 0.075), (0, -1, 0.4), self.tappo, 16), lod=0)

        # --- coperchio alternatore (sinistra)
        vitA = [(al[0] + math.cos(a) * 0.072, al[2] + math.sin(a) * 0.072) for a in np.linspace(0.3, 0.3 + TAU, 8, endpoint=False)]

        def cop_a(P):
            r = np.hypot(P[:, 0] - al[0], P[:, 2] - al[2])
            s2 = sdf.unione(r - 0.068, np.hypot(P[:, 0] - al[0] + 0.082, P[:, 2] - al[2] - 0.055) - 0.026, 0.06)
            y = P[:, 1] - h
            c = sdf.estruso(s2 - 0.004, y - 0.003, 0.0080, 0.0015)
            c = sdf.unione(c, sdf.estruso(s2 + 0.006, y - 0.014, 0.0170, 0.010), 0.006)
            c = sdf.unione(c, sdf.disco(P, al + Y * (h + 0.02), al + Y * (h + 0.040), 0.0460, 0.006), 0.006)
            for x, z in vitA:
                c = sdf.unione(c, sdf.disco(P, (x, h, z), (x, h + 0.0145, z), 0.0086, 0.0015), 0.006)
            return sdf.togli(c, sdf.disco(P, al + Y * (h + 0.0385), al + Y * (h + 0.05), 0.0250, 0.001), 0.0015)
        O.metti(sdf.fondi(cop_a, (al[0] - 0.125, h - 0.012, al[2] - 0.09), (al[0] + 0.09, h + 0.05, al[2] + 0.10), 0.0028, 3000, self.mat_coperchi))
        for x, z in vitA:
            O.metti(vite(v3(x, h + 0.0143, z), Y, 0.0044), lod=0)
        # copri pignone: lascia vedere la catena
        y1 = max(Y_CATENA + 0.020, h + 0.004)
        C = raccorda([(px + 0.070, pz + 0.055), (px + 0.020, pz + 0.064), (px - 0.028, pz + 0.050), (px - 0.040, pz + 0.022), (px + 0.004, pz + 0.018), (px + 0.004, pz - 0.018), (px - 0.030, pz - 0.034), (px + 0.010, pz - 0.058), (px + 0.066, pz - 0.050)], 0.012, 5)
        O.metti(lastra_lato(C, [raccorda([(px + 0.030, pz + 0.036), (px + 0.055, pz + 0.034), (px + 0.055, pz + 0.020), (px + 0.034, pz + 0.018)], 0.004, 3), raccorda([(px + 0.034, pz - 0.018), (px + 0.054, pz - 0.018), (px + 0.050, pz - 0.034), (px + 0.032, pz - 0.034)], 0.004, 3)] if O.lod == 0 else [], y1, 0.008, "plastica_nera", smusso=0.003), lod=1)
        for x, z in ((px + 0.060, pz + 0.045), (px + 0.055, pz - 0.042), (px - 0.024, pz + 0.040)):
            O.metti(vite(v3(x, y1 + 0.004, z), Y, 0.0042), lod=0)
            O.metti(cilindro(v3(x, h - 0.02, z), v3(x, y1, z), 0.0060, "alluminio", 8), lod=0)
        from ciclistica import ASSI_RUOTA, DENTI_PIGNONE, PASSO_CATENA, ingranaggio
        Cg, _ = ingranaggio(DENTI_PIGNONE, PASSO_CATENA)
        p0 = v3(px, Y_CATENA, pz)
        O.metti(lastra(Cg, [cerchio2(0, 0, 0.012, 14)], 0.0065, "acciaio", 0.0008, p0, ASSI_RUOTA), lod=1)
        O.metti(cilindro(v3(px, h - 0.03, pz), p0 + Y * 0.008, 0.0125, "acciaio", 14), lod=1)
        O.metti(dado(p0 + Y * 0.004, Y, 0.0160, 0.007), lod=0)

        # --- cilindri, testa, coperchio valvole
        w, wb, R = self.wb, self.wb, self.R

        def blocco(P):
            q = (P - m.base) @ R
            c = sdf.scatola(q, (0, 0, 0.060), (0.112, 2 * w, 0.150), 0.016)
            if not m.alette:
                for y in m.ys:
                    c = sdf.unione(c, sdf.capsula(q, (0.018, y, 0.02), (0.018, y, 0.11), 0.0460), 0.016)
                c = sdf.unione(c, sdf.scatola(q, (0.045, 0, 0.055), (0.030, 2 * w * 0.8, 0.030), 0.012), 0.012)
            return c
        a, b = m.c(-0.03), m.c(0.15)
        O.metti(sdf.fondi(blocco, np.minimum(a, b) - v3(0.09, w + 0.012, 0.02), np.maximum(a, b) + v3(0.09, w + 0.012, 0.02), 0.0042, 2200, self.mat_cil or self.mat_testa or F))
        if self.alette:
            for i in range(8):
                C = raccorda([(-0.068, -w - 0.010), (0.070, -w - 0.010), (0.070, w + 0.010), (-0.068, w + 0.010)], 0.020, O.n(5, 2))
                O.metti(lastra(C, [], 0.0036, self.mat_cil or self.mat_testa or F, 0.0008, m.c(0.022 + i * 0.0125), R), lod=1)

        def testa(P):
            q = (P - m.base) @ R
            c = sdf.scatola(q, (0, 0, 0.162), (0.132, 2 * w + 0.010, 0.070), 0.012)
            for y in m.ys:
                c = sdf.unione(c, sdf.disco(q, (0.050, y, 0.155), (0.088, y, 0.140), 0.0270, 0.003), 0.012)
                c = sdf.unione(c, sdf.disco(q, (-0.050, y, 0.165), (-0.088, y, 0.180), 0.0285, 0.003), 0.012)
            for y in (-w + 0.008, w - 0.008):
                for x in (-0.052, 0.052):
                    c = sdf.unione(c, sdf.disco(q, (x, y, 0.13), (x, y, 0.200), 0.0125, 0.002), 0.006)
            c = sdf.unione(c, sdf.scatola(q, (0.0, -w - 0.006, 0.120), (0.080, 0.022, 0.170), 0.009), 0.012)            # galleria della catena di distribuzione
            for z in (0.142, 0.156, 0.170):
                c = sdf.togli(c, sdf.scatola(q, (0.0, w + 0.008, z), (0.085, 0.010, 0.0055), 0.001), 0.002)
            return c
        a, b = m.c(0.03), m.c(0.21)
        O.metti(sdf.fondi(testa, np.minimum(a, b) - v3(0.10, w + 0.025, 0.02), np.maximum(a, b) + v3(0.10, w + 0.025, 0.02), 0.0036, 4800, self.mat_testa or F))

        def valvole(P):
            q = (P - m.base) @ R
            c = sdf.estruso(sdf.poligono(q[:, [0, 2]], [(-0.066, 0.200), (0.066, 0.200), (0.064, 0.220), (0.040, 0.243), (-0.040, 0.243), (-0.064, 0.220)]) + 0.004, q[:, 1], w - 0.002, 0.010) - 0.004
            c = sdf.unione(c, sdf.scatola(q, (0, 0, 0.202), (0.140, 2 * w + 0.008, 0.008), 0.002), 0.004)
            for y in m.ys:
                c = sdf.togli(c, sdf.scatola(q, (0, y, 0.250), (0.046, 0.044, 0.014), 0.004), 0.003)
                c = sdf.unione(c, sdf.disco(q, (0, y, 0.225), (0, y, 0.252), 0.0150, 0.002), 0.004)
            return c
        a, b = m.c(0.19), m.c(0.26)
        O.metti(sdf.fondi(valvole, np.minimum(a, b) - v3(0.09, w + 0.02, 0.02), np.maximum(a, b) + v3(0.09, w + 0.02, 0.02), 0.0034, 2600, self.mat_valvole))
        for y in (-w + 0.012, 0.0, w - 0.012):
            for x in (-0.062, 0.062):
                O.metti(vite(m.c(0.2055, x, y), m.su, 0.0044, rondella=True), lod=0)
        for y in self.ys:                       # bobine sulle candele, con i cavi
            O.metti(tornio(profilo_tondo([(0.0125, 0), (0.0125, 0.012), (0.009, 0.016), (0, 0.016)], 0.002, 3), m.c(0.251, 0, y), m.su, "plastica_nera", 14), lod=1)
            O.metti(tubo([m.c(0.262, 0, y), m.c(0.268, -0.030, y), m.c(0.262, -0.070, y * 0.8), m.c(0.225, -0.115, y * 0.6)], 0.0034, "plastica_nera", 7), lod=0)
            # corpo farfallato e manicotto
            a, d = m.c(0.176, -0.084, y), unita(m.c(0.196, -0.18, y) - m.c(0.176, -0.084, y))
            O.metti(tubo([a, a + d * 0.030], [0.0290, 0.0280], "gomma", 18, passo=0.015), lod=1)
            O.metti(cilindro(a + d * 0.024, a + d * 0.074, 0.0300, "alluminio", 22, 0.003), lod=1)
            O.metti(cilindro(a + d * 0.045 + m.su * 0.026, a + d * 0.045 + m.su * 0.056 + d * 0.010, 0.0080, "plastica_nera", 10, 0.002), lod=0)
            for t in (0.006, 0.070):
                O.metti(tornio([(0.0305, -0.004), (0.0320, -0.004), (0.0320, 0.004), (0.0305, 0.004)], a + d * t, d, "acciaio", 22), lod=0)
        self.pompa = pa + v3(0.030, -h - 0.034, 0.038)

    def manicotti(self, sotto, alto):
        """Acqua: dalla pompa al radiatore (sotto) e dalla testa al radiatore (alto)."""
        def fascetta(p, d, r):
            O.metti(tornio([(r + 0.0004, -0.004), (r + 0.0018, -0.004), (r + 0.0018, 0.004), (r + 0.0004, 0.004)], p, d, "acciaio", 16), lod=0)
        for P in ([self.pompa, self.pompa + v3(0.030, 0.0, 0.040), (self.pompa + v3(sotto)) / 2 + v3(0.030, -0.006, 0.0), v3(sotto) + v3(-0.03, 0, -0.03), v3(sotto)],
                  [self.c(0.185, -0.03, self.wb - 0.005), self.c(0.200, -0.005, self.wb + 0.030), (self.c(0.2, 0.05, self.wb + 0.03) + v3(alto)) / 2, v3(alto) + v3(-0.04, 0, 0), v3(alto)]):
            O.metti(tubo(P, 0.0125, "gomma", 12), lod=1)
            P = np.asarray(P)
            for p, q in ((P[0], P[1]), (P[-1], P[-2])):
                d = unita(q - p)
                fascetta(p + d * 0.014, d, 0.0125)

    def bocca(self, i):
        """Uscita di scarico del cilindro i: punto e direzione."""
        return self.c(0.140, 0.088, self.ys[i]), unita(self.av * 0.93 - self.su * 0.37)


# ------------------------------------------------------------------ scarico

def flangia(p, d, r):
    O.metti(tornio(profilo_tondo([(r, 0), (r + 0.010, 0), (r + 0.010, 0.007), (r, 0.007)], 0.001, 2), p, d, "acciaio", 20), lod=1)
    for s in (1, -1):
        O.metti(cilindro(p + Y * 0.033 * s - d * 0.01, p + Y * 0.033 * s + d * 0.018, 0.0032, "acciaio", 8), lod=0)
        O.metti(dado(p + Y * 0.033 * s + d * 0.006, d, 0.0062, 0.006), lod=0)
    O.metti(scatola(p + d * 0.004, (0.006, 0.084, 0.022), 0.003, "acciaio", np.stack([d, Y, np.cross(d, Y)], 1)), lod=0)


def collettori(m, giu=1.030, z_sotto=0.250, x_racc=0.800, y_racc=0.0, z_racc=0.190, r=0.0185, mat="acciaio_scarico", tinta=True, stretta=0.035):
    """Un tubo per cilindro: esce, scende davanti al motore e si unisce agli altri sotto."""
    n = len(m.ys)
    for i, y in enumerate(m.ys):
        p, d = m.bocca(i)
        flangia(p, d, r + 0.0015)
        yf = y_racc + (i - (n - 1) / 2) * stretta
        P = [p, p + d * 0.030, v3(giu, y * 0.97, p[2] - 0.105), v3(giu - 0.006, y * 0.80 + yf * 0.20, (p[2] + z_sotto) / 2 - 0.03), v3(giu - 0.040, y * 0.45 + yf * 0.55, z_sotto), v3(giu - 0.105, y * 0.15 + yf * 0.85, z_racc + 0.006), v3(x_racc, yf, z_racc)]
        O.metti(tubo(P, r, mat, 18, passo=0.013, tinta=tinta_scarico if tinta else None), lod=2)
        Q = spline(np.array(P), 100)
        for k in (26, 52, 78):
            t = unita(Q[k + 1] - Q[k - 1])
            O.metti(tornio([(r - 0.001, -0.002), (r + 0.0011, -0.0009), (r + 0.0011, 0.0009), (r - 0.001, 0.002)], Q[k], t, mat, 20, angolo=70), lod=0)


def silenziatore(a, b, rx=0.046, ry=0.055, e=2.6, corpo="alluminio_spazzolato", fondo="carbonio", testa=None, r_in=0.022, uscita=0.021, su=(0, 0, 1), obliquo=0.0, scritta=True, rivetti=True, uscite=1, targhetta_l=-1):
    """Silenziatore da a (davanti) a b (fondello). Restituisce il punto d'uscita e la direzione."""
    a, b = v3(a), v3(b)
    d = unita(b - a)
    L = np.linalg.norm(b - a)
    x = unita(np.cross(d, v3(su)))
    x = x if x[1] > 0 else -x                             # x locale = sinistra
    y = np.cross(d, x)
    y = y if y[2] > 0 else -y                             # y locale = su
    R = np.stack([x, y, d], 1)
    n = O.n(44, 9)
    th = np.linspace(0, TAU, n, endpoint=False)

    def sez(k):
        return np.stack([np.sign(np.cos(th)) * np.abs(np.cos(th)) ** (2 / e) * rx, np.sign(np.sin(th)) * np.abs(np.sin(th)) ** (2 / e) * ry], 1) * k

    def pelle(quote, mat, ang=30, lod=2):
        A = np.array([np.column_stack([sez(k), s + sez(k)[:, 1] * obliquo * (s / L) ** 4]) @ R.T + a for s, k in quote])
        v = np.cross(A[0, 1] - A[0, 0], A[-1, 0] - A[0, 0]) @ (A[0, 0] - A[0].mean(axis=0))
        O.metti(lofto(A, mat, tappi=False, inverti=v < 0, angolo=ang), lod=lod)
    k0 = r_in / min(rx, ry)
    c = min(0.055, L * 0.18)
    pelle([(-0.018, k0), (0.0, k0 * 1.05), (c * 0.5, (k0 + 1) / 2 + 0.06), (c, 0.985)], testa or "acciaio_scarico", 50)
    pelle([(c - 0.002, 0.985), (c, 1.0)] + [(s, 1.0) for s in np.linspace(c + 0.02, L - 0.075, 4)], corpo)
    if rivetti:
        for s in (c, L - 0.092):
            pelle([(s, 1.0), (s + 0.0008, 1.020), (s + 0.0150, 1.020), (s + 0.0158, 1.0)], "acciaio", lod=1)
        for t in np.arange(8) / 8 * TAU + 0.2:
            for s in (c + 0.008, L - 0.084):
                p = v3(np.sign(math.cos(t)) * abs(math.cos(t)) ** (2 / e) * rx * 1.021, np.sign(math.sin(t)) * abs(math.sin(t)) ** (2 / e) * ry * 1.021, s)
                O.metti(tornio([(0.0030, -0.0005), (0.0026, 0.0010), (0.0012, 0.0018), (0, 0.0019)], a + R @ p, R @ unita(v3(p[0] / rx ** 2, p[1] / ry ** 2, 0)), "acciaio", 8), lod=0)
    pelle([(L - 0.077, 1.0), (L - 0.076, 1.016), (L - 0.050, 1.016), (L - 0.026, 0.985), (L - 0.010, 0.90), (L - 0.002, 0.78), (L + 0.001, 0.60), (L - 0.002, 0.30), (L - 0.002, 0.0)], fondo, 50)
    dy = [0.0] if uscite == 1 else [ry * 0.40, -ry * 0.40]
    for q in dy:
        t0 = a + d * (L - 0.012) + y * q
        ru = uscita
        O.metti(tornio(profilo_tondo([(ru + 0.007, 0.0), (ru + 0.007, 0.014), (ru + 0.0015, 0.018), (ru + 0.0015, 0.040), (ru, 0.040), (ru - 0.0010, 0.018), (ru - 0.0010, -0.008)], 0.001, 2), t0, d, "acciaio_scarico", 26), lod=1)
        O.metti(tinta_piena(tornio([(ru - 0.0008, 0.016), (0.0, 0.0145)], t0, d, "plastica_nera", 16), 0.12), lod=1)
    if scritta:
        l = targhetta_l
        c0 = a + d * (L * 0.48) + x * l * (rx + 0.0012)
        u = d * (1 if (d[0] < 0) == (l > 0) else -1)
        # a sinistra si legge verso dietro (-x), a destra verso davanti
        u = -d if (l < 0) else d
        O.metti(etichetta(c0, u, y, 0.130, 0.030, "silenziatore"), lod=1)
    return b + d * 0.028, d, R


# ------------------------------------------------------------------ forcellone

def forcellone(mat="alluminio", h0=0.040, h1=0.024, gobba=0.030, w=0.0150, y_fuori=0.128, y_perno=0.098, ponte_x=(0.36, 0.44), rinforzo=False):
    """Due bracci scatolati che si alzano al centro, ponte davanti alla ruota, tendicatena e paracatena."""
    px, pz = PERNO_FORCELLONE[0], PERNO_FORCELLONE[2]
    zr = R_DIE
    st = []
    for t, g, h, y in ((-0.075, 0.0, h1 * 0.90, y_fuori), (-0.035, 0.0, h1 * 1.05, y_fuori), (0.10, 0.12, h1 * 1.12, y_fuori), (0.35, 0.75, h0 * 0.86, y_fuori), (0.60, 1.0, h0, y_fuori - 0.004), (0.82, 0.55, h0 * 1.02, (y_fuori + y_perno) / 2), (1.0, 0.0, h0 * 0.84, y_perno), (1.05, 0.0, h0 * 0.55, y_perno)):
        st.append((px * t, y, zr + (pz - zr) * t + gobba * g, w * (0.80 if t < 0 else 1.0), h))
    q0 = spline(np.array(st), O.n(28, 8))
    for l in (1, -1):
        A = []
        for x, y, z, ww, h in q0:
            sez = raccorda([(-ww, -h), (ww, -h), (ww, h * 0.55), (ww * 0.45, h), (-ww, h)], min(ww, h) * 0.45, O.n(4, 2))
            A.append([(x, l * (y + a), z + b) for a, b in sez])
        O.metti(lofto(np.array(A), mat, inverti=(l > 0), angolo=40))
        y = (y_fuori) * l
        O.metti(lastra_lato(raccorda([(-0.040, zr - 0.020), (0.030, zr - 0.020), (0.030, zr + 0.020), (-0.040, zr + 0.020)], 0.006, O.n(4, 2)), [], y + l * (w + 0.0005), 0.004, "alluminio_nero", smusso=0.001), lod=1)
        O.metti(dado(v3(0, y + l * (w + 0.002), zr), Y * l, 0.0185, 0.012, "acciaio", 0.010), lod=1)
        O.metti(cilindro(v3(-0.034, y, zr), v3(-0.066, y, zr - 0.001), 0.0040, "acciaio", 8), lod=0)
        O.metti(dado(v3(-0.043, y, zr), (-1, 0, 0), 0.0070, 0.006), lod=0)
        O.metti(tornio(profilo_tondo([(0.006, -0.006), (0.011, 0.0), (0.0065, 0.006), (0.0065, 0.018), (0.011, 0.020), (0.011, 0.024), (0, 0.024)], 0.0008, 2), (0.075, y + l * w, zr - 0.010), Y * l, "alluminio_nero", 16), lod=0)       # nottolini
    O.metti(cilindro(v3(0, -y_fuori - w - 0.004, zr), v3(0, y_fuori + w + 0.004, zr), 0.0100, "acciaio", 14))

    def ponte(P):
        z = lambda x: np.interp(x, q0[:, 0], q0[:, 2])
        y = lambda x: np.interp(x, q0[:, 0], q0[:, 1])
        xa, xb = ponte_x
        a = sdf.scatola(P, ((xa + xb) / 2, 0, z((xa + xb) / 2)), (xb - xa, 2 * y(xb), 0.052), 0.016)
        b = sdf.disco(P, (px, -y_perno - 0.008, pz), (px, y_perno + 0.008, pz), 0.030, 0.004)
        c = sdf.unione(a, b, 0.02)
        for l in (1, -1):
            c = sdf.unione(c, sdf.capsula_s(P, (xa + 0.01, (y(xa) - 0.004) * l, z(xa)), (px, y_perno * 0.98 * l, pz), 0.0165, 0.0165, (0, 0, 1), 2.0, 1.0), 0.016)
        c = sdf.togli(c, sdf.scatola(P, ((xb + px) / 2 + 0.008, 0, pz), (px - xb - 0.052, 2 * y_perno - 0.036, 0.14), 0.015), 0.012)
        c = sdf.togli(c, sdf.scatola(P, ((xa + xb) / 2, 0, z((xa + xb) / 2) + 0.030), (0.040, 0.110, 0.030), 0.008), 0.004)
        return sdf.togli(c, sdf.disco(P, (px, -0.2, pz), (px, 0.2, pz), 0.012), 0.002)
    O.metti(sdf.fondi(ponte, (ponte_x[0] - 0.03, -y_fuori - 0.01, zr - 0.02), (px + 0.045, y_fuori + 0.01, pz + 0.085), 0.0034, 3000, "alluminio_fuso" if mat != "alluminio_nero" else mat))
    # pattino e paracatena
    P = [(x, Y_CATENA + 0.002, z + h + 0.004) for x, y, z, ww, h in q0 if 0.30 < x < px - 0.02]
    O.metti(tubo(P, 1.0, "plastica_nera", sezione=raccorda([(-0.004, -0.013), (0.003, -0.013), (0.003, 0.013), (-0.004, 0.013)], 0.002, 3), su=(0, 1, 0)), lod=1)
    zt = max(zr + 0.118, 0.0)
    par = [(-0.05, zt + 0.002), (0.08, zt + 0.012), (0.22, zt + 0.022), (0.33, zt + 0.024)]
    A = np.array([[(x, Y_CATENA + 0.002 + 0.016 * math.cos(a), z + 0.012 * math.sin(a)) for a in np.linspace(-0.5, math.pi + 0.3, 9)] for x, z in spline(par, O.n(12, 4))])
    O.metti(guscio(A, 0.002, "plastica_nera"), lod=1)
    for x in (0.10, 0.29):
        z = float(np.interp(x, q0[:, 0], q0[:, 2]))
        O.metti(tubo([(x, Y_CATENA + 0.018, zt + 0.010), (x, y_fuori - 0.002, z + 0.020)], 0.0040, "plastica_nera", 6), lod=0)


def parafango_dietro(mat="plastica_nera", r=None, da=35, a=155, w=0.105):
    """Parafanghino che segue la ruota dietro (sta sul forcellone)."""
    r = r or R_DIE + 0.018
    righe = []
    for g in np.linspace(da, a, 9):
        t = math.radians(g)
        k = 1 - 0.30 * abs((g - (da + a) / 2) / ((a - da) / 2)) ** 3
        righe.append([(math.cos(t) * (r - dr), y * k, R_DIE + math.sin(t) * (r - dr)) for y, dr in ((-w, 0.045), (-w * 0.94, 0.010), (-w * 0.5, 0.001), (0, 0.0), (w * 0.5, 0.001), (w * 0.94, 0.010), (w, 0.045))])
    G = superficie(np.array(righe), O.n(24, 7), O.n(18, 7))
    O.metti(guscio(G if np.cross(G[0, 1] - G[0, 0], G[1, 0] - G[0, 0]) @ (G[0, 0] - DIETRO) > 0 else G[::-1], 0.0025, mat), lod=1)


# ------------------------------------------------------------------ telai

def cannotto(mat, extra=(), r=0.034):
    """Tubo di sterzo con i raccordi: extra = lista di (a, b, ra, rb)."""
    s0, s1 = S_TESTA[0] + 0.030, S_TESTA[1] - 0.020
    a, b = asse_sterzo(s0), asse_sterzo(s1)

    def f(P):
        c = sdf.disco(P, a, b, r, 0.003)
        for p, q, ra, rb in extra:
            for l in (1, -1):
                c = sdf.unione(c, sdf.capsula(P, v3(p) * v3(1, l, 1), v3(q) * v3(1, l, 1), ra, rb), 0.020)
        return sdf.togli(c, sdf.disco(P, asse_sterzo(s0 - 0.1), asse_sterzo(s1 + 0.1), 0.0235), 0.001)
    pts = np.array([a, b] + [v3(q) for _, q, _, _ in extra])
    lo, hi = pts.min(axis=0) - 0.05, pts.max(axis=0) + 0.05
    lo[1], hi[1] = -hi[1], hi[1]
    O.metti(sdf.fondi(f, lo, hi, 0.0030, 3000, mat))
    for s in (s0 - 0.007, s1 - 0.001):
        O.metti(tornio(profilo_tondo([(0.016, 0), (r + 0.002, 0), (r + 0.002, 0.008), (0.016, 0.008)], 0.0015, 3), asse_sterzo(s), ASSE, "alluminio_nero", 28), lod=1)


def tubi_specchiati(P, r, mat, lod=2, **k):
    for l in (1, -1):
        O.metti(tubo([v3(p) * v3(1, l, 1) for p in P], r, mat, 14, **k), lod=lod)


def piastra_perno(mat, y=0.116, sp=0.020, su=0.13, giu=0.12, avanti=0.075, finestre=True):
    """Piastra fusa attorno al perno del forcellone (una per lato)."""
    x, z = PERNO_FORCELLONE[0], PERNO_FORCELLONE[2]
    C = raccorda([(x - 0.035, z + 0.030), (x + 0.010, z + su), (x + 0.060, z + su), (x + avanti, z + su * 0.55), (x + 0.040, z + 0.010), (x + 0.045, z - giu * 0.7), (x + 0.030, z - giu), (x - 0.012, z - giu * 0.92), (x - 0.040, z - 0.030)], 0.016, O.n(5, 2))
    fo = [cerchio2(x, z, 0.0155, 18)]
    if finestre and O.lod == 0:
        fo += [raccorda([(x + 0.005, z + 0.040), (x + 0.022, z + su - 0.020), (x + 0.045, z + su - 0.022), (x + 0.030, z + 0.036)], 0.008, 4), raccorda([(x - 0.008, z - 0.034), (x + 0.022, z - 0.034), (x + 0.020, z - giu + 0.024), (x + 0.002, z - giu + 0.024)], 0.007, 4)]
    for l in (1, -1):
        O.metti(lastra_lato(C, fo, y * l, sp, mat, smusso=0.004))
        O.metti(tornio(profilo_tondo([(0.0085, 0), (0.0235, 0), (0.0235, 0.006), (0.0135, 0.010), (0.0085, 0.010), (0.0080, 0.002), (0, 0.002)], 0.001, 2), (x, (y + sp / 2 - 0.001) * l, z), Y * l, "acciaio", 20), lod=1)
    for zz in (z + su * 0.80, z - giu * 0.85):
        O.metti(cilindro((x + 0.028, -y, zz), (x + 0.028, y, zz), 0.0130, mat, 12), lod=1)


# ------------------------------------------------------------------ radiatore

def radiatore(c, largo=0.34, alto=0.21, gradi=-14, curva=0.05, sp=0.028, griglia=True, vaschette="alluminio"):
    """Radiatore largo e un po' curvo, con tubi, alette, vaschette, ventola e griglia."""
    c = v3(c)
    R = giro((0, 1, 0), gradi)
    f = lambda y: curva * (2 * np.asarray(y) / largo) ** 2                      # i lati vengono avanti
    loc = lambda x, y, z: c + R @ v3(x + float(f(y)), y, z)
    ny = O.n(12, 4)
    ys = np.linspace(-largo / 2, largo / 2, ny)

    def fascia(z0, z1, x0, x1, mat, lod):
        A = np.array([[loc(x0, y, z0), loc(x1, y, z0), loc(x1, y, z1), loc(x0, y, z1)] for y in ys])
        v = np.cross(A[0, 1] - A[0, 0], A[-1, 0] - A[0, 0]) @ (A[0, 0] - A[0].mean(axis=0))
        O.metti(lofto(A, mat, inverti=v < 0, angolo=20), lod=lod)
    fascia(-alto / 2, alto / 2, -sp * 0.36, sp * 0.36, "plastica_nera", 1)
    nt = 19 if O.lod == 0 else 7
    if O.lod < 2:
        for k in range(nt):
            z = ((k + 0.5) / nt - 0.5) * alto
            fascia(z - 0.0021, z + 0.0021, -sp / 2, sp / 2, "alluminio_nero" if vaschette != "alluminio" else "alluminio", 1)
        for k in range(int(largo / 0.0052) if O.lod == 0 else 0):
            y = -largo / 2 + (k + 0.5) * 0.0052
            O.metti(scatola(loc(sp * 0.42, y, 0), (0.0025, 0.0007, alto), 0.0, "alluminio", R, 1), lod=0)
    for t in (1, -1):
        A = []
        for y in ys:
            A.append([loc(a, y, t * (alto / 2 + 0.012) + b) for a, b in raccorda([(-sp / 2 - 0.003, -0.013), (sp / 2 + 0.003, -0.013), (sp / 2 + 0.003, 0.013), (-sp / 2 - 0.003, 0.013)], 0.008, O.n(4, 2))])
        A = np.array(A)
        v = np.cross(A[0, 1] - A[0, 0], A[-1, 0] - A[0, 0]) @ (A[0, 0] - A[0].mean(axis=0))
        O.metti(lofto(A, vaschette, inverti=v < 0, angolo=40), lod=1)
        O.metti(scatola(loc(0, t * (largo / 2 + 0.002), 0), (sp + 0.002, 0.005, alto + 0.012), 0.0015, vaschette, R, 1), lod=1)
    O.metti(tornio(profilo_tondo([(0.012, 0), (0.012, 0.012), (0.0205, 0.012), (0.0205, 0.020), (0.016, 0.022), (0, 0.022)], 0.001, 2), loc(-0.004, -largo * 0.36, alto / 2 + 0.022), R @ v3(0, 0, 1), "alluminio_nero", 16), lod=1)
    # ventola dietro
    a, n = loc(-sp * 0.5 - 0.004, largo * 0.10, 0.0), R @ v3(-1, 0, 0)
    O.metti(tornio(profilo_tondo([(0.082, 0), (0.086, 0.0), (0.086, 0.018), (0.082, 0.018)], 0.001, 2), a, n, "plastica_nera", 32), lod=0)
    O.metti(cilindro(a, a + n * 0.022, 0.026, "plastica_nera", 18, 0.003), lod=0)
    for k in range(7):
        t = k / 7 * TAU
        O.metti(scatola(a + n * 0.009 + terna(n) @ v3(math.cos(t) * 0.052, math.sin(t) * 0.052, 0), (0.060, 0.026, 0.002), 0.0008, "plastica_nera", terna(n) @ giro((0, 0, 1), math.degrees(t)) @ giro((1, 0, 0), 24), 1), lod=0)
    if griglia:
        for k in range(9 if O.lod == 0 else 4):
            z = ((k + 0.5) / (9 if O.lod == 0 else 4) - 0.5) * (alto - 0.01)
            fascia(z - 0.0012, z + 0.0012, sp / 2 + 0.006, sp / 2 + 0.020, "plastica_nera", 1)
    O.metti(cilindro(loc(-0.004, -largo * 0.40, -alto / 2 - 0.012), loc(-0.034, -largo * 0.40, -alto / 2 - 0.018), 0.0125, vaschette, 12), lod=0)
    O.metti(cilindro(loc(-0.004, largo * 0.38, alto / 2 + 0.012), loc(-0.036, largo * 0.38, alto / 2 + 0.010), 0.0125, vaschette, 12), lod=0)
    return loc(-0.034, -largo * 0.40, -alto / 2 - 0.018), loc(-0.036, largo * 0.38, alto / 2 + 0.010)


# ------------------------------------------------------------------ pedane

def pedane(mat="alluminio_nero", attacco=(0.09, 0.05), y0=0.128, gomma=False, passeggero=None, leva_z=0.0):
    """Pedane su piastre fuse con paratacchi, leva del cambio e pedale del freno."""
    p = PEDANA
    ax, az = attacco
    for l in (1, -1):
        c = v3(p[0], p[1] * l, p[2])
        C = raccorda([(p[0] - 0.030, p[2] - 0.022), (p[0] + 0.028, p[2] - 0.024), (p[0] + ax, p[2] + az), (p[0] + ax * 0.55, p[2] + az + 0.045), (p[0] - 0.040, p[2] + 0.085), (p[0] - 0.072, p[2] + 0.072), (p[0] - 0.060, p[2] + 0.030)], 0.014, O.n(5, 2))
        fo = [raccorda([(p[0] - 0.040, p[2] + 0.030), (p[0] + 0.005, p[2] + 0.018), (p[0] + 0.030, p[2] + 0.050), (p[0] - 0.038, p[2] + 0.066)], 0.008, 4)] if O.lod == 0 else []
        O.metti(lastra_lato(C, fo, (y0 + 0.010) * l, 0.010, mat, smusso=0.002), lod=1)
        for x, z in ((p[0] + ax * 0.86, p[2] + az + 0.008), (p[0] + ax * 0.45, p[2] + az + 0.026)):
            O.metti(vite(v3(x, (y0 + 0.015) * l, z), Y * l, 0.0060), lod=0)
        O.metti(sdf.fondi(lambda P, l=l, c=c: sdf.unione(sdf.capsula(P, (c[0], (y0 + 0.006) * l, c[2] - 0.004), (c[0], (y0 + 0.030) * l, c[2] - 0.004), 0.0150, 0.0130), sdf.scatola(P, (c[0], (y0 + 0.034) * l, c[2] - 0.004), (0.026, 0.016, 0.022), 0.005), 0.006),
                          c * v3(1, 0, 1) + v3(-0.03, min(y0 * l, (y0 + 0.05) * l), -0.03), c * v3(1, 0, 1) + v3(0.03, max(y0 * l, (y0 + 0.05) * l), 0.025), 0.0028, 260, mat), lod=1)
        a, b = c + Y * l * (y0 + 0.036 - p[1]), c + Y * l * 0.050
        O.metti(tornio(profilo_tondo([(0, 0), (0.0100, 0), (0.0115, 0.02), (0.0115, np.linalg.norm(b - a) - 0.006), (0.0150, np.linalg.norm(b - a) - 0.004), (0.0150, np.linalg.norm(b - a)), (0, np.linalg.norm(b - a))], 0.002, 3), a - v3(0, 0, 0.0115), Y * l, "gomma" if gomma else "alluminio", 14))
        if not gomma:
            for k in range(8):                       # zigrinatura
                O.metti(tornio([(0.0112, -0.0015), (0.0126, 0), (0.0112, 0.0015)], a + Y * l * (0.020 + k * 0.0062) - v3(0, 0, 0.0115), Y * l, "alluminio", 10), lod=0)
        else:
            for k in range(6):
                O.metti(scatola(a + Y * l * (0.020 + k * 0.009) + v3(0, 0, 0.0005), (0.018, 0.0045, 0.003), 0.001, "gomma"), lod=0)
        # paratacchi
        O.metti(lastra_lato(raccorda([(p[0] - 0.020, p[2] + 0.050), (p[0] + 0.050, p[2] + 0.075), (p[0] + 0.040, p[2] + 0.125), (p[0] - 0.045, p[2] + 0.135), (p[0] - 0.060, p[2] + 0.090)], 0.016, O.n(5, 2)), [], (y0 + 0.018) * l, 0.0035, "carbonio", smusso=0.001), lod=1)
    # cambio (sinistra)
    s = v3(p[0] + 0.010, y0 + 0.024, p[2] - 0.004)
    g = v3(p[0] + 0.155, y0 + 0.042, p[2] + leva_z)
    O.metti(tubo([s, s + v3(0.06, 0.004, -0.006), g - v3(0.01, 0.006, 0.0)], [0.0095, 0.0070, 0.0068], "alluminio", sezione=QUADRA * [0.62, 1.1], su=(0, 1, 0)), lod=1)
    O.metti(cilindro(g - Y * 0.004, g + Y * 0.040, 0.0085, "gomma", 12, 0.002), lod=1)
    O.metti(tubo([s + v3(0.036, 0.006, -0.006), v3(PIGNONE[0] + 0.045, y0 + 0.010, PIGNONE[2] - 0.062)], 0.0038, "acciaio", 8), lod=0)
    O.metti(sdf.fondi(lambda P: sdf.sfera(P, s + v3(0.036, 0.006, -0.006), 0.0080), s + v3(0.02, -0.01, -0.02), s + v3(0.055, 0.02, 0.01), 0.0025, 60, "alluminio"), lod=0)
    # freno (destra)
    s = v3(p[0] + 0.010, -(y0 + 0.024), p[2] - 0.006)
    g = v3(p[0] + 0.150, -(y0 + 0.056), p[2] + 0.004 + leva_z)
    O.metti(tubo([s, s + v3(0.06, -0.008, -0.010), g], [0.0100, 0.0080, 0.0070], "alluminio", sezione=QUADRA * [0.62, 1.1], su=(0, 1, 0)), lod=1)
    O.metti(scatola(g + v3(0.010, -0.010, 0.003), (0.032, 0.030, 0.008), 0.003, "alluminio_nero", giro((0, 1, 0), -14)), lod=1)
    O.metti(cilindro((p[0] - 0.020, -y0 + 0.006, p[2] + 0.045), (p[0] - 0.005, -y0 + 0.006, p[2] + 0.120), 0.0095, "alluminio_nero", 14), lod=1)
    O.metti(tornio(profilo_tondo([(0, 0), (0.0125, 0), (0.0125, 0.030), (0, 0.030)], 0.002, 3), (p[0] + 0.030, -y0 - 0.002, p[2] + 0.150), (0, 0, 1), "plastica_fumo", 16), lod=1)
    O.metti(tornio(profilo_tondo([(0, 0.030), (0.0138, 0.030), (0.0138, 0.038), (0, 0.038)], 0.0015, 3), (p[0] + 0.030, -y0 - 0.002, p[2] + 0.150), (0, 0, 1), "plastica_nera", 16), lod=1)
    if passeggero is not None:
        q = v3(passeggero)
        for l in (1, -1):
            c = q * v3(1, l, 1)
            O.metti(tubo([c + v3(0.10, -0.035 * l, 0.085), c + v3(0.045, -0.018 * l, 0.030), c - Y * l * 0.012], 1.0, mat, sezione=raccorda([(-0.0045, -0.011), (0.0045, -0.011), (0.0045, 0.011), (-0.0045, 0.011)], 0.003, 3), su=(0, 1, 0)), lod=1)
            O.metti(cilindro(c - Y * l * 0.014, c + Y * l * 0.060, 0.0115, "gomma", 14, 0.003), lod=1)


def cavalletto(a=(0.60, 0.115, 0.255), b=(0.33, 0.150, 0.215)):
    a, b = v3(a), v3(b)
    O.metti(tubo([a, (a + b) / 2 + v3(0, 0.006, -0.010), b], [0.0120, 0.0100, 0.0085], "alluminio_nero", 12), lod=1)
    u = unita(v3(0.2, 0.3, 1))
    O.metti(lastra(asola((-0.018, 0), (0.018, 0), 0.016), [], 0.006, "alluminio_nero", 0.0015, b - v3(0.012, 0, 0), np.stack([u, unita(np.cross(v3(-1, 0, 0), u)), np.cross(u, unita(np.cross(v3(-1, 0, 0), u)))], 1)), lod=1)
    O.metti(cilindro(a - Y * 0.012, a + Y * 0.012, 0.0085, "acciaio", 12), lod=0)
    O.metti(tubo([a + v3(-0.01, 0.012, 0.02), (a * 0.35 + b * 0.65) + v3(0, 0.012, 0.004)], 0.0045, "acciaio", 8), lod=0)


# ------------------------------------------------------------------ coda: portatarga, frecce, stop

def portatarga(radice, c, inclina=20, y=0.026, luce=True, frecce_z=0.10, frecce_y=0.062, targa="targa"):
    """Braccio, targa vera, lucina, catarifrangente e frecce. radice = dove parte sotto il codino, c = centro targa."""
    from ciclistica import freccia
    from grafica import uv_zona
    r, c = v3(radice), v3(c)
    g = math.radians(inclina)
    n = v3(-math.cos(g), 0, math.sin(g))
    u, v = v3(0, -1, 0), v3(math.sin(g), 0, math.cos(g))
    A = np.stack([u, v, n], 1)
    top = c + v * 0.080 + n * -0.006
    for l in (1, -1):
        O.metti(tubo([r + Y * y * l, (r * 0.45 + top * 0.55) + Y * y * 1.1 * l + v3(-0.02, 0, 0.012), top + Y * y * 1.2 * l], 1.0, "plastica_nera", sezione=raccorda([(-0.0055, -0.0095), (0.0055, -0.0095), (0.0055, 0.0095), (-0.0055, 0.0095)], 0.003, 3), su=(0, 1, 0)), lod=1)
    O.metti(lastra(raccorda([(-0.094, -0.074), (0.094, -0.074), (0.094, 0.086), (0.060, 0.096), (-0.060, 0.096), (-0.094, 0.086)], 0.010, 4), [], 0.005, "plastica_nera", 0.0012, c - n * 0.0045, A), lod=2)
    t = lastra(raccorda([(-0.090, -0.070), (0.090, -0.070), (0.090, 0.070), (-0.090, 0.070)], 0.007, O.n(4, 2)), [], 0.0016, "targa", 0.0003, c, A)
    t.uv = uv_zona("targa", t.uv[:, 0] / 0.180 + 0.5, 0.5 - t.uv[:, 1] / 0.140)
    O.metti(t)
    for x in (-0.06, 0.06):
        O.metti(vite(c + u * x + v * 0.060 + n * 0.0008, n, 0.0042), lod=0)
    if luce:
        O.metti(scatola(c + v * 0.082 + n * 0.012, (0.044, 0.014, 0.026), 0.004, "plastica_nera", A), lod=1)
        O.metti(scatola(c + v * 0.0755 + n * 0.014, (0.032, 0.002, 0.014), 0.0008, "luce_targa", A), lod=0)
    O.metti(lastra(raccorda([(-0.030, -0.012), (0.030, -0.012), (0.030, 0.012), (-0.030, 0.012)], 0.005, 4), [], 0.005, "catarifrangente", 0.0012, c - v * 0.092 + n * 0.002, A), lod=1)
    O.metti(lastra(raccorda([(-0.034, -0.020), (0.034, -0.020), (0.034, 0.012), (-0.034, 0.012)], 0.005, 4), [], 0.004, "plastica_nera", 0.001, c - v * 0.088 - n * 0.003, A), lod=1)
    q = c + v * frecce_z - n * 0.010
    fr = []
    for l in (1, -1):
        O.metti(tubo([q, q + v3(-0.002, (frecce_y - 0.022) * l, 0.002)], 0.0052, "gomma", 8), lod=1)
        p = q + v3(-0.003, frecce_y * l, 0.003)
        freccia(p, l, -1)
        fr.append(p)
    return fr, c
