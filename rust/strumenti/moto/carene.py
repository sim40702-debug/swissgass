# Plastiche, serbatoio, sella, coda, targa e luci dietro.

import math

import numpy as np
from scipy.interpolate import RBFInterpolator

from ciclistica import etichetta, freccia
from forme import (O, TAU, Pezzo, cilindro, giro, guscio, lastra, lofto, pannello, profilo_tondo, raccorda, scatola, specchio, spline,
                   strisce, superficie, terna, tornio, tubo, unita, v3, vite)
from grafica import uv_fianco, uv_zona
from misure import *

Y = v3(0, 1, 0)


def liscio(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def sopra_linea(x, z, a, b):
    """Distanza (con segno) dalla retta a-b nel piano (x, z); positiva sopra."""
    a, b = v3(*a), v3(*b)
    d = unita(b - a)
    return -(x - a[0]) * d[1] + (z - a[1]) * d[0]


# ------------------------------------------------------------------ convogliatore

_CONV = np.array([(0.69, 0.900, 0.112), (0.69, 0.845, 0.116), (0.76, 0.800, 0.128), (0.86, 0.960, 0.112), (0.86, 0.880, 0.134), (0.86, 0.790, 0.146), (0.93, 0.640, 0.150),
                  (1.02, 0.990, 0.122), (1.02, 0.900, 0.160), (1.02, 0.800, 0.180), (1.02, 0.690, 0.178), (1.00, 0.550, 0.152), (1.13, 0.970, 0.142), (1.165, 0.930, 0.150), (1.14, 0.840, 0.178), (1.09, 0.720, 0.184), (1.05, 0.600, 0.166)])
_f_conv = RBFInterpolator(_CONV[:, :2], _CONV[:, 2], kernel="thin_plate_spline", smoothing=1e-7)


def y_conv(x, z):
    x, z = np.asarray(x, float), np.asarray(z, float)
    y = _f_conv(np.stack([x, z], 1))
    # piega netta: sopra la linea la plastica rientra di mezzo centimetro
    d = sopra_linea(x, z, (0.86, 0.812), (1.03, 0.764))
    d2 = sopra_linea(x, z, (1.03, 0.764), (1.18, 0.762))
    dd = np.where(x < 1.03, d, d2)
    y = y + 0.0065 * (1 - liscio((dd + 0.004) / 0.010)) * liscio((x - 0.70) / 0.12)
    # seconda piega in basso, verso la punta
    e = sopra_linea(x, z, (0.93, 0.70), (1.10, 0.66))
    y = y - 0.0050 * (1 - liscio((e + 0.020) / 0.012)) * liscio((x - 0.90) / 0.06)
    return y


def convogliatori():
    C = raccorda([(0.690, 0.893, 0.012), (0.780, 0.930, 0.10), (0.900, 0.975, 0.10), (1.040, 0.998, 0.10), (1.135, 0.985, 0.03), (1.172, 0.935, 0.02), (1.150, 0.845, 0.06), (1.120, 0.740, 0.10), (1.060, 0.605, 0.05),
                  (1.010, 0.535, 0.014), (0.968, 0.580, 0.04), (0.925, 0.690, 0.08), (0.850, 0.765, 0.08), (0.745, 0.812, 0.05), (0.695, 0.850, 0.014)], 0.03, O.n(7, 3))
    p = pannello(C, y_conv, "vernice_grafica", 0.003, 0.0100, 0.0040, uv_fn=lambda V: uv_fianco(V, 1))
    O.metti(p)
    q = specchio(p)
    q.uv = uv_fianco(q.V, -1)
    O.metti(q)
    # sfogo d'aria: lamelle nere nella finestra dietro il radiatore
    for l in (1, -1):
        for x, z in ((0.735, 0.860), (1.060, 0.955), (1.020, 0.575)):
            y = float(y_conv([x], [z])[0])
            n = unita(v3(0, 1, 0.25 if z > 0.9 else 0)) * v3(1, l, 1)
            O.metti(vite(v3(x, y * l, z), n, 0.0048, rondella=True), lod=0)


def serbatoio():
    st = [(0.735, 0.800, 0.925, 0.085), (0.790, 0.790, 0.958, 0.100), (0.870, 0.785, 0.990, 0.110), (0.950, 0.800, 1.012, 0.112), (1.020, 0.850, 1.015, 0.100), (1.062, 0.900, 1.000, 0.078)]
    q = spline(np.array(st), O.n(14, 5))
    A = [[(x, y, z) for y, z in raccorda([(-w, z0, 0.02), (w, z0, 0.02), (w * 1.0, z0 + (z1 - z0) * 0.62, 0.05), (w * 0.62, z1 - 0.004, 0.05), (0, z1 + 0.003, 0.2), (-w * 0.62, z1 - 0.004, 0.05), (-w, z0 + (z1 - z0) * 0.62, 0.05)], 0.03, O.n(6, 2))] for x, z0, z1, w in q]
    O.metti(lofto(np.array(A), "vernice_rossa", angolo=50))
    c = v3(0.972, 0, 1.0135)
    prof = [(0.040, -0.004), (0.040, 0.002), (0.0345, 0.004), (0.0335, 0.019), (0.0310, 0.022), (0.012, 0.0235), (0.0, 0.0235)]
    O.metti(tornio(profilo_tondo(prof, 0.002, 3), c, (0.03, 0, 1), "alluminio_nero", 32), lod=1)
    for i in range(12):
        a = i / 12 * TAU
        O.metti(scatola(c + v3(math.cos(a) * 0.0335, math.sin(a) * 0.0335, 0.0115), (0.004, 0.008, 0.013), 0.0012, "alluminio_nero", giro((0, 0, 1), math.degrees(a)), 1), lod=0)
    O.metti(tubo([c + v3(0, 0, 0.022), c + v3(0.020, 0, 0.042), c + v3(0.085, 0.004, 0.036), asse_sterzo(0.815) + v3(0.004, 0, 0.0)], 0.0036, "gomma", 8), lod=0)


# ------------------------------------------------------------------ fianchetti, coda, sella

_FIAN = np.array([(0.670, 0.872, 0.110), (0.40, 0.890, 0.104), (0.12, 0.890, 0.094), (0.42, 0.760, 0.128), (0.590, 0.590, 0.136), (0.650, 0.700, 0.136), (0.30, 0.810, 0.116), (0.11, 0.852, 0.098), (0.45, 0.650, 0.134), (0.55, 0.780, 0.126)])
_f_fian = RBFInterpolator(_FIAN[:, :2], _FIAN[:, 2], kernel="thin_plate_spline", smoothing=1e-7)


def y_fian(x, z):
    x, z = np.asarray(x, float), np.asarray(z, float)
    y = _f_fian(np.stack([x, z], 1))
    d = sopra_linea(x, z, (0.10, 0.862), (0.62, 0.842))
    return y - 0.0045 * liscio((d + 0.003) / 0.008)


def fianchetti():
    C = raccorda([(0.664, 0.868, 0.012), (0.400, 0.884, 0.2), (0.120, 0.888, 0.010), (0.098, 0.862, 0.012), (0.300, 0.800, 0.06), (0.400, 0.735, 0.05), (0.452, 0.640, 0.05), (0.560, 0.580, 0.018), (0.600, 0.588, 0.018), (0.632, 0.690, 0.08)], 0.03, O.n(7, 3))
    p = pannello(C, y_fian, "vernice_grafica", 0.003, 0.0115, 0.0040, uv_fn=lambda V: uv_fianco(V, 1))
    O.metti(p)
    q = specchio(p)
    q.uv = uv_fianco(q.V, -1)
    O.metti(q)
    for l in (1, -1):
        for x, z in ((0.632, 0.850), (0.572, 0.612), (0.140, 0.874)):
            O.metti(vite(v3(x, float(y_fian([x], [z])[0]) * l, z), Y * l, 0.0048, rondella=True), lod=0)


def coda():
    # guscio chiuso: larga sotto la sella, sottile in punta
    st = [(0.230, 0.868, 0.905, 0.092), (0.120, 0.872, 0.922, 0.090), (0.000, 0.884, 0.938, 0.084), (-0.120, 0.902, 0.954, 0.074), (-0.230, 0.924, 0.970, 0.062), (-0.315, 0.945, 0.982, 0.050), (-0.365, 0.962, 0.984, 0.036)]
    q = spline(np.array(st), O.n(26, 6))
    A = []
    for x, z0, z1, w in q:
        h = z1 - z0
        A.append([(x, y, z) for y, z in raccorda([(-w * 0.93, z0, 0.004), (0, z0 + 0.004, 0.3), (w * 0.93, z0, 0.004), (w, z0 + h * 0.42, 0.012), (w * 0.86, z1 - h * 0.16, 0.012), (w * 0.45, z1, 0.05), (0, z1 + 0.002, 0.3), (-w * 0.45, z1, 0.05), (-w * 0.86, z1 - h * 0.16, 0.012), (-w, z0 + h * 0.42, 0.012)], 0.01, O.n(5, 2))])
    A = np.array(A)
    p = lofto(A, "vernice_grafica", angolo=42)
    ny = p.V[:, 1]
    p.uv = np.where((ny >= 0)[:, None], uv_fianco(p.V, 1), uv_fianco(p.V, -1))
    # i triangoli a cavallo della mezzeria prendono il bianco (niente strappi della grafica)
    misto = (ny[p.F].min(axis=1) < -1e-6) & (ny[p.F].max(axis=1) >= 0)
    b = uv_zona("bianco", 0.5, 0.5)
    base = len(p.V)
    fv = p.F[misto].reshape(-1)
    p.V = np.vstack([p.V, p.V[fv]])
    p.uv = np.vstack([p.uv, np.repeat(b[None], len(fv), 0)])
    p.F = np.vstack([p.F[~misto], np.arange(base, base + len(fv)).reshape(-1, 3)])
    O.metti(p)
    # sottocoda nero e passaruota
    G = superficie(np.array([[(x, y, z + (0.022 if abs(y) > 0.05 else 0)) for y in (-w, -w * 0.6, 0, w * 0.6, w)] for x, z, w in ((0.335, 0.640, 0.070), (0.300, 0.730, 0.074), (0.200, 0.810, 0.076), (0.050, 0.850, 0.076), (-0.120, 0.888, 0.066), (-0.250, 0.916, 0.054))]), O.n(20, 6), O.n(10, 4))
    O.metti(guscio(G[::-1], 0.003, "plastica_nera"), lod=1)
    # maniglia ricavata / vite della coda
    for l in (1, -1):
        O.metti(vite(v3(-0.105, 0.058 * l, 0.951), (0, 0.25 * l, 1), 0.0048, rondella=True), lod=0)
    # fanale posteriore a LED
    A = []
    for x, k in ((-0.352, 1.0), (-0.372, 1.0), (-0.381, 0.86), (-0.385, 0.55)):
        A.append([(x, y * k, 0.9735 + z * k) for y, z in raccorda([(-0.041, -0.0085), (0.041, -0.0085), (0.033, 0.0100), (-0.033, 0.0100)], 0.006, O.n(4, 2))])
    A = np.array(A)
    O.metti(lofto(A, "luce_stop", inverti=True, angolo=50))
    # portatarga: braccio a due steli, piastra, targa vera e lucina
    for l in (1, -1):
        O.metti(tubo([(-0.250, 0.030 * l, 0.922), (-0.320, 0.030 * l, 0.900), (-0.385, 0.034 * l, 0.850), (-0.415, 0.036 * l, 0.790)], 1.0, "plastica_nera", sezione=raccorda([(-0.0055, -0.0075), (0.0055, -0.0075), (0.0055, 0.0075), (-0.0055, 0.0075)], 0.003, 3), su=(0, 1, 0)), lod=1)
    n = unita(v3(-0.94, 0, 0.34))
    u, v = v3(0, -1, 0), None
    v = unita(np.cross(n, u))
    if v[2] < 0:
        v = -v
    c = v3(-0.432, 0, 0.770)
    assi = np.stack([u, v, np.cross(u, v)], 1)
    n = assi[:, 2]
    O.metti(lastra(raccorda([(-0.094, -0.074), (0.094, -0.074), (0.094, 0.074), (-0.094, 0.074)], 0.010, 4), [], 0.005, "plastica_nera", 0.0012, c - n * 0.0045, assi), lod=1)
    t = lastra(raccorda([(-0.090, -0.070), (0.090, -0.070), (0.090, 0.070), (-0.090, 0.070)], 0.007, O.n(4, 2)), [], 0.0016, "targa", 0.0003, c, assi)
    t.uv = uv_zona("targa", t.uv[:, 0] / 0.180 + 0.5, 0.5 - t.uv[:, 1] / 0.140)
    O.metti(t)
    for x in (-0.06, 0.06):
        O.metti(vite(c + u * x + v * 0.060 + n * 0.0008, n, 0.0042), lod=0)
    O.metti(scatola(c + v * 0.086 + n * 0.010, (0.040, 0.012, 0.024), 0.004, "plastica_nera", assi), lod=0)
    O.metti(lastra(raccorda([(-0.030, -0.012), (0.030, -0.012), (0.030, 0.012), (-0.030, 0.012)], 0.005, 4), [], 0.005, "catarifrangente", 0.0012, c - v * 0.092 + n * 0.002, assi), lod=1)
    for l in (1, -1):
        p = v3(-0.398, 0.036 * l, 0.862)
        O.metti(tubo([p, p + v3(-0.002, 0.032 * l, 0.002)], 0.0050, "gomma", 8), lod=1)
        freccia(p + v3(-0.003, 0.054 * l, 0.003), l, -1)


def sella():
    #       x      base   alto   mezza larghezza sopra / sotto
    st = [(-0.140, 0.950, 0.962, 0.050, 0.062), (-0.110, 0.940, 0.968, 0.060, 0.074), (0.000, 0.918, 0.962, 0.070, 0.090), (0.150, 0.898, 0.952, 0.080, 0.100), (0.320, 0.886, 0.940, 0.090, 0.108),
          (0.500, 0.880, 0.932, 0.088, 0.110), (0.650, 0.882, 0.938, 0.072, 0.106), (0.760, 0.915, 0.958, 0.058, 0.092), (0.850, 0.955, 0.985, 0.048, 0.076), (0.915, 0.990, 1.006, 0.036, 0.052)]
    q = spline(np.array(st), O.n(44, 9))
    A = []
    for x, z0, z1, ws, wb in q:
        h = z1 - z0
        A.append([(x, y, z) for y, z in raccorda([(-wb, z0, 0.004), (0, z0 - 0.002, 0.2), (wb, z0, 0.004), (wb * 1.01, z0 + h * 0.25, 0.02), (ws, z1 - h * 0.10, 0.022), (0, z1 + 0.003, 0.35), (-ws, z1 - h * 0.10, 0.022), (-wb * 1.01, z0 + h * 0.25, 0.02)], 0.02, O.n(7, 2))])
    A = np.array(A)
    O.metti(lofto(A, "sella", angolo=60))
    # cuciture: filetto rosso a vista lungo gli spigoli e due cuciture di traverso
    from scipy.interpolate import interp1d
    fn = interp1d(q[:, 0], q[:, 1:], axis=0)
    def bordo(x, l, alza=0.0008):
        z0, z1, ws, wb = fn(x)
        return (x, l * (ws + 0.0015), z1 - (z1 - z0) * 0.17 + alza)
    for l in (1, -1):
        P = [bordo(x, l) for x in np.linspace(-0.100, 0.840, 26)]
        O.metti(tubo(P, 0.0021, "filo_rosso", 6), lod=0)
    for x in (0.255, 0.300, 0.700):
        z0, z1, ws, wb = fn(x)
        h = z1 - z0
        sez = raccorda([(wb * 1.01, z0 + h * 0.10, 0.02), (wb * 1.01, z0 + h * 0.25, 0.02), (ws, z1 - h * 0.10, 0.022), (0, z1 + 0.003, 0.35), (-ws, z1 - h * 0.10, 0.022), (-wb * 1.01, z0 + h * 0.25, 0.02), (-wb * 1.01, z0 + h * 0.10, 0.02)], 0.02, 7, chiusa=False)
        O.metti(tubo([(x, y, z + 0.0002) for y, z in sez], 0.0016, "filo_rosso", 5, morbido=False), lod=0)
    # bordo in plastica sotto la sella
    for l in (1, -1):
        O.metti(tubo([(x, l * (float(fn(x)[3]) + 0.0005), float(fn(x)[0]) + 0.001) for x in np.linspace(-0.12, 0.86, 18)], 0.0032, "plastica_nera", 6), lod=1)
