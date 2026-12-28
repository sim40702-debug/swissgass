# Forma della MRW Drift GT: una funzione continua (corpo basso + abitacolo) e le linee dove i pannelli si dividono.
# X = avanti (asse dietro a 0, asse davanti a 2.55), Y = sinistra, Z = su.

import math

import numpy as np

from forme import raccorda, v3
from misure import *
from pelle import Carta, Sagoma, angolo_tondo, curva, fronte, giro_x, giro_z, lato, liscio, morbida, proietta, sopra, sotto, tabella, tondo
import sdf

RUOTA_D, RUOTA_P = v3(2.55, 0, 0.32), v3(0, 0, 0.32)
R_ARCO = 0.372

_BASSO = Sagoma(tondo([(3.395, 0.150, 0.03), (3.452, 0.200, 0.04), (3.470, 0.400, 0.12), (3.440, 0.575, 0.08), (3.370, 0.668, 0.06), (3.240, 0.722, 0.15), (2.850, 0.822, 0.30), (2.450, 0.892, 0.30), (2.100, 0.935, 0.2),
                        (1.600, 0.962, 0.3), (0.300, 0.985, 0.3), (-0.450, 1.012, 0.2), (-0.740, 1.012, 0.10), (-0.892, 1.034, 0.010), (-0.905, 1.010, 0.012), (-0.880, 0.930, 0.05), (-0.905, 0.700, 0.10), (-0.925, 0.520, 0.06), (-0.900, 0.300, 0.08),
                        (-0.820, 0.180, 0.05), (-0.600, 0.150, 0.05), (3.200, 0.150, 0.05)], 0.05, 8), 0.010, 0.5)
_p = [(3.470, 0.0), (3.445, 0.330), (3.360, 0.590), (3.180, 0.775), (2.920, 0.858), (2.550, 0.876), (2.000, 0.866), (1.300, 0.860), (0.600, 0.866), (0.000, 0.880), (-0.420, 0.866), (-0.700, 0.812), (-0.855, 0.690), (-0.915, 0.450), (-0.925, 0.0)]
_PIANTA = Sagoma(np.vstack([morbida(_p, 90), morbida(_p, 90)[-2:0:-1] * [1, -1]]), 0.010, 0.5)
_VETRI = Sagoma(tondo([(2.200, 0.850, 0.02), (2.130, 0.930, 0.10), (1.330, 1.282, 0.22), (1.020, 1.326, 0.25), (0.620, 1.322, 0.25), (0.230, 1.262, 0.30), (-0.500, 0.985, 0.15), (-0.620, 0.850, 0.02)], 0.1, 10), 0.010, 0.5)

_DENTRO = curva([(0.12, 0.075), (0.20, 0.040), (0.30, 0.016), (0.45, 0.004), (0.60, 0.000), (0.72, 0.004), (0.82, 0.018), (0.92, 0.046), (1.05, 0.085)])


def linea_alta(x):
    """Spigolo che corre dal faro alla coda."""
    return 0.742 + 0.030 * liscio((3.1 - x) / 3.9) + 0.030 * liscio((0.5 - x) / 1.2)


def linea_bassa(x):
    """Spigolo basso sulla porta: sale verso il passaruota dietro."""
    return 0.360 + 0.150 * liscio((1.9 - x) / 1.6)


def corpo_basso(P):
    x, y, z = P[:, 0], np.abs(P[:, 1]), P[:, 2]
    rd, rp = np.hypot(x - 2.55, z - 0.32), np.hypot(x, z - 0.32)
    dietro = 1 - liscio((x + 0.84) / 0.40)                                    # la faccia dietro resta quasi verticale
    d = _PIANTA(x, P[:, 1]) + _DENTRO(z) * (1 - 0.92 * dietro * liscio((z - 0.62) / 0.10))
    d = d - 0.030 * liscio((0.520 - rd) / 0.110) - 0.036 * liscio((0.530 - rp) / 0.120)                        # passaruota larghi
    lungo = liscio((3.05 - x) / 0.25) * liscio((x + 0.78) / 0.12)
    d = d + 0.012 * (1 - liscio((z - linea_alta(x) + 0.030) / 0.050)) * lungo * liscio((z - 0.42) / 0.22)       # spigolo alto
    porta = liscio((2.10 - x) / 0.15) * liscio((x - 0.42) / 0.20)
    d = d + 0.018 * liscio((z - linea_bassa(x)) / 0.045) * liscio((linea_alta(x) - 0.04 - z) / 0.26) * porta       # incavo della porta
    # sopra: bombatura e parafanghi piu' alti del cofano
    zz = z + 0.085 * y * y
    zz = zz - 0.040 * np.exp(-((x - 2.50) / 0.42) ** 2) * liscio((y - 0.50) / 0.20) - 0.046 * np.exp(-((x + 0.02) / 0.50) ** 2) * liscio((y - 0.58) / 0.18)
    # cofano: gobba centrale con due spigoli
    zz = zz - 0.014 * liscio((0.330 + (x - 2.1) * -0.09 - y) / 0.030) * liscio((x - 2.02) / 0.10) * liscio((3.30 - x) / 0.35)
    r = 0.045 + 0.030 * liscio((2.9 - x) / 0.5)
    return angolo_tondo(d, _BASSO(x, zz), r)


def abitacolo(P):
    x, y, z = P[:, 0], np.abs(P[:, 1]), P[:, 2]
    xx = x + y * y * np.interp(x, [-0.1, 0.35, 1.0, 1.5], [-0.14, -0.05, 0.06, 0.17])
    zz = z + 0.080 * y * y
    lim = 0.752 - 0.43 * (z - 0.95) - 0.045 * np.clip((x - 1.0) / 1.1, 0, 2) ** 2 - 0.115 * np.clip((0.55 - x) / 1.0, 0, 2) ** 2
    return angolo_tondo((y - lim) * 0.918, _VETRI(xx, zz), 0.045)


def scocca(P):
    return sdf.unione(corpo_basso(P), abitacolo(P), 0.018)


F = scocca
LATO, SOPRA = lato(1, 1.3, 0.2), sopra(1.8, 0.2)
FIANCO = giro_x(0.20, 0.48, 0.66, 1, 1.5)          # gira attorno a un asse lungo la macchina: buona anche per spalle e montanti
MUSO, CODA = giro_z(2.25, 1.22, 1, 1.6), giro_z(0.45, 1.375, -1, 1.7)


def su_lato(q):
    return proietta(F, LATO, np.asarray(q, float), 90)


def su_sopra(q):
    return proietta(F, SOPRA, np.asarray(q, float), 90)


def in_fianco(q):
    """Punti (x, z) visti di lato -> coordinate della carta FIANCO."""
    return FIANCO.inv(su_lato(q))


def arco(c, a0, a1, n=30, r=R_ARCO):
    a = np.radians(np.linspace(a0, a1, n))
    return np.column_stack([c[0] + np.cos(a) * r, c[2] + np.sin(a) * r])
