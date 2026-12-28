# Ruote in lega, forcelle stradali, piastre, manubri e specchi delle moto stradali.

import math

import numpy as np

import sdf
from ciclistica import (ASSI_RUOTA, RC, comandi, corona, disco, etichetta, gomma)
from forme import (O, TAU, Pezzo, cerchio2, cilindro, dado, giro, guscio, lastra, lofto, profilo_tondo, raccorda, scatola, spline,
                   superficie, terna, tornio, tubo, unita, v3, vite)
from misure import *

Y = v3(0, 1, 0)


# ------------------------------------------------------------------ ruote in lega

def piega_settore(P, n):
    """Riporta i punti nel primo settore di n (il piano della ruota e' x, z)."""
    a = np.arctan2(P[:, 2], P[:, 0])
    r = np.hypot(P[:, 0], P[:, 2])
    e = TAU / n
    a = (a + e / 2) % e - e / 2
    return np.column_stack([r * np.cos(a), P[:, 1], r * np.sin(a)])


def razze(P, n, stile, r1, mezzo):
    """Razze fuse nel settore (x = verso fuori)."""
    q = piega_settore(P, n)
    qs = q * [1, 1, 1]
    qs[:, 2] = np.abs(qs[:, 2])
    if stile == "y":                    # razza che si apre a Y
        a = sdf.capsula_s(qs, (0.040, 0, 0.000), (r1 * 0.50, 0, 0.004), 0.0110, 0.0100, (0, 1, 0), 1.75, 1.0)
        b = sdf.capsula_s(qs, (r1 * 0.46, 0, 0.005), (r1 * 1.00, 0, 0.044), 0.0085, 0.0075, (0, 1, 0), 2.0, 1.0)
        return sdf.unione(a, b, 0.016)
    if stile == "doppia":               # due razze sottili quasi parallele
        return sdf.capsula_s(qs, (0.036, 0, 0.0145), (r1, 0, 0.0230), 0.0080, 0.0068, (0, 1, 0), 2.1, 1.0)
    if stile == "raggiera":             # razza dritta e larga, svuotata al centro
        a = sdf.capsula_s(q, (0.035, 0, 0), (r1, 0, 0), 0.0185, 0.0150, (0, 1, 0), 1.05, 1.0)
        return sdf.togli(a, sdf.scatola(qs, (r1 * 0.62, 0.030, 0), (r1 * 0.62, 0.030, 0.013), 0.005), 0.004)
    a = sdf.capsula_s(q, (0.030, 0, 0.004), (r1, 0, -0.030), 0.0125, 0.0100, (0, 1, 0), 1.8, 1.0)       # "turbina"
    return a


def ruota_lega(centro, raggio, larghezza, cerchio_l, passi_n, anteriore, n=5, stile="y", mat="cerchio", rc=RC, dischi=2, y_corona=None, r_disco=0.160,
               filetto=None, scritta="MRW  RACING", rd=0.110, trasmissione="catena", y_av=None):
    c = v3(centro)
    for p in gomma(c, raggio, larghezza, cerchio_l, passi_n, rc, scritta):
        O.metti(p)
    w, dr = cerchio_l / 2, rc - RC
    prof = [(0.2255, -w), (0.2262, -w - 0.0028), (0.2215, -w - 0.0045), (0.2125, -w - 0.0015), (0.2085, -w + 0.008), (0.2065, -w * 0.55),
            (0.1985, -w * 0.30), (0.1975, 0), (0.1985, w * 0.30), (0.2065, w * 0.55), (0.2085, w - 0.008), (0.2125, w + 0.0015),
            (0.2215, w + 0.0045), (0.2262, w + 0.0028), (0.2255, w)]
    if O.lod == 2:
        prof = prof[::3] + [prof[-1]]
    O.metti(tornio([(a + dr, b) for a, b in prof][::-1], c, Y, mat, 84, angolo=45))
    if filetto:
        for l in (1, -1):
            O.metti(tornio([(0.2210 + dr, w + 0.0050), (0.2160 + dr, w + 0.0034)], c, Y * l, filetto, 84), lod=1)
    hw = (0.052 if anteriore else 0.060) if rc > 0.2 else 0.045
    r1 = 0.200 + dr

    def corpo(P):
        q = P - c
        m = sdf.disco(q, (0, -hw, 0), (0, hw, 0), 0.036, 0.003)
        m = sdf.unione(m, razze(q, n, stile, r1, hw), 0.014)
        an = np.maximum(np.abs(np.hypot(q[:, 0], q[:, 2]) - (r1 + 0.001)) - 0.0035, np.abs(q[:, 1]) - w * 0.42)
        m = sdf.unione(m, an, 0.016)
        return sdf.togli(m, sdf.disco(q, (0, -0.1, 0), (0, 0.1, 0), 0.016), 0.002)
    d = v3(r1 + 0.012, hw + 0.01, r1 + 0.012)
    O.metti(sdf.fondi(corpo, c - d, c + d, 0.0034, 9500, mat, angolo=42))
    # valvola
    O.metti(cilindro(c + v3(0.196 + dr, 0, 0.0), c + v3(0.168 + dr, 0.012, 0.0), 0.0032, "gomma", 8, 0.0006), lod=0)
    O.metti(cilindro(c + v3(0.172 + dr, 0.010, 0), c + v3(0.162 + dr, 0.0145, 0), 0.0045, "alluminio", 8, 0.0006), lod=0)
    if anteriore and y_av is not None:                # ruote piccole: un disco solo, a sinistra
        disco(c + Y * y_av, r_disco, 0.0, 1, 8, False)
        O.metti(cilindro(c + Y * hw * 0.8, c + Y * (y_av + 0.001), 0.042, mat, 28, 0.002), lod=1)
    elif anteriore:
        for l in ((1, -1) if dischi == 2 else (1,)):
            disco(c + Y * Y_DISCO * l, r_disco, r_disco - 0.032, l, 10, True)
            O.metti(cilindro(c + Y * l * hw * 0.8, c + Y * l * (Y_DISCO + 0.001), 0.046, mat, 28, 0.002), lod=1)
        O.metti(cilindro(c - Y * 0.082, c + Y * 0.082, 0.0175, "alluminio", 20), lod=1)
    else:
        disco(c - Y * 0.082, rd, 0.0, -1, 8, False)
        O.metti(cilindro(c - Y * hw * 0.8, c - Y * 0.083, 0.044, mat, 28, 0.002), lod=1)
        if trasmissione == "catena":
            corona(c + Y * Y_CATENA)
            O.metti(cilindro(c + Y * hw * 0.8, c + Y * (Y_CATENA - 0.002), 0.056, "alluminio_nero", 32, 0.004), lod=1)


Y_DISCO = 0.068


# ------------------------------------------------------------------ freni

def pinza_radiale(cc, R, mat="alluminio_nero", pastiglie=True, scala=1.0, scritta=None):
    """Pinza a quattro pistoncini. R: colonne = lungo la forcella, asse ruota, fuori dal disco."""
    def f(P):
        q = ((P - cc) @ R) / scala
        c = sdf.scatola(q, (0, 0, 0.0), (0.118, 0.066, 0.052), 0.012)
        c = sdf.interseca(c, sdf.disco(q, (0, -0.05, -0.085), (0, 0.05, -0.085), 0.116, 0.004), 0.008)
        for x in (-0.029, 0.029):
            for s in (1, -1):
                c = sdf.unione(c, sdf.disco(q, (x, 0.022 * s, -0.004), (x, 0.0375 * s, -0.004), 0.0175, 0.003), 0.005)
                c = sdf.togli(c, sdf.disco(q, (x, 0.0355 * s, -0.004), (x, 0.045 * s, -0.004), 0.0125, 0.001), 0.001)
        c = sdf.togli(c, sdf.scatola(q, (0, 0, -0.010), (0.20, 0.0115, 0.060), 0.001), 0.002)
        return sdf.togli(c, sdf.scatola(q, (0, 0, 0.022), (0.048, 0.030, 0.050), 0.006), 0.003) * scala
    O.metti(sdf.fondi(f, cc - 0.08, cc + 0.08, 0.0024, 2600, mat))
    for x in (-0.050, 0.050):
        O.metti(vite(cc + R @ v3(x * 0.92, 0.024, 0.017), R[:, 2], 0.0045), lod=0)
    if pastiglie:
        for s in (1, -1):
            O.metti(scatola(cc + R @ v3(0, s * 0.0062, -0.012), (0.078, 0.0055, 0.032), 0.002, "acciaio", R), lod=0)


def assi_pinza(cc):
    R = np.stack([ASSE, Y, np.cross(ASSE, Y)], 1)
    if R[:, 2] @ (cc - DAVANTI) < 0:
        R[:, 2] *= -1
        R[:, 0] *= -1
    return R


def freno_dietro(yd=-0.082, r=0.110, mat="alluminio_nero", a=155, y_braccio=-0.125, perno=None):
    """Pinza dietro, sul lato destro, sopra o davanti al perno (a = gradi nel piano x, z)."""
    a = math.radians(a)
    n = v3(math.cos(a), 0, math.sin(a))
    cc = DIETRO + n * (r - 0.012) + Y * yd
    R = np.stack([v3(-n[2], 0, n[0]), Y, n], 1)
    pinza_radiale(cc, R, mat, scala=0.80)
    # staffa verso il perno
    t = R[:, 0]
    O.metti(tubo([DIETRO + Y * (yd - 0.024), DIETRO + Y * (yd - 0.024) + n * 0.055, cc + Y * -0.022 - n * 0.010], 1.0, "alluminio", sezione=raccorda([(-0.004, -0.018), (0.004, -0.018), (0.004, 0.018), (-0.004, 0.018)], 0.002, 3), su=Y), lod=1)
    return cc + t * 0.03


# ------------------------------------------------------------------ forcelle

def forcella_usd(pinze=2, mat_pinza="oro_anodizzato", mat_piede="alluminio_nero", mat_stelo="cromo", s_alto=0.30, y_disco=Y_DISCO):
    """Parte che scorre: steli, piedini fusi con attacchi radiali, perno, pinze, tubi."""
    lati_p = (1, -1) if pinze == 2 else (1,)
    for l in (1, -1):
        y = Y_STELI * l
        O.metti(tornio([(0.0, 0.03), (0.0225, 0.03), (0.0225, s_alto), (0.0, s_alto)], forc(0, 0, y), ASSE, mat_stelo, 28, angolo=30))

        def piede(P, y=y, l=l):
            c = sdf.disco(P, forc(0.035, 0, y), forc(0.100, 0, y), 0.0280, 0.003)
            c = sdf.unione(c, sdf.capsula(P, forc(0.03, 0.004, y), forc(0.0, OFF_PERNO, y), 0.0225, 0.0235), 0.015)
            c = sdf.unione(c, sdf.disco(P, forc(0, OFF_PERNO, y - l * 0.026), forc(0, OFF_PERNO, y + l * 0.022), 0.0220, 0.002), 0.006)
            c = sdf.unione(c, sdf.scatola(P, forc(-0.022, OFF_PERNO - 0.002, y), (0.030, 0.036, 0.020), 0.004, terna(ASSE)), 0.006)
            if l in lati_p:
                for s in (0.062, 0.140):
                    c = sdf.unione(c, sdf.capsula(P, forc(s if s < 0.1 else 0.100, -0.012, y), forc(s, -0.052, y - 0.012 * l), 0.013, 0.0095), 0.012)
            c = sdf.unione(c, sdf.capsula(P, forc(0.098, 0.006, y), forc(0.150, 0.020, y - 0.012 * l), 0.0095, 0.0070), 0.010)       # attacco parafango
            return sdf.togli(c, sdf.disco(P, forc(0, OFF_PERNO, y - 0.1), forc(0, OFF_PERNO, y + 0.1), 0.0125), 0.0015)
        c0 = forc(0.06, -0.01, y)
        O.metti(sdf.fondi(piede, c0 - v3(0.12, 0.047, 0.11), c0 + v3(0.09, 0.047, 0.14), 0.0026, 1900, mat_piede))
        for s in (-0.016, -0.028):
            O.metti(vite(forc(s, OFF_PERNO - 0.018, y + l * 0.012), -AVANTI, 0.0038), lod=0)
    perno_avanti(0.124)
    for l in lati_p:
        yd = y_disco * l
        cc = forc(0.101, -0.093, yd)
        R = assi_pinza(cc)
        pinza_radiale(cc, R, mat_pinza)
        O.metti(tubo([cc + R @ v3(0.050, 0.0, 0.020), forc(0.20, -0.060, 0.092 * l), forc(0.28, -0.046, 0.090 * l), forc(s_alto + 0.03, -0.040, 0.060 * l)], 0.0034, "tubo_freno", 8), lod=1)
        O.metti(cilindro(cc + R @ v3(0.046, 0.0, 0.012), cc + R @ v3(0.050, 0.0, 0.027), 0.0062, "acciaio", 10), lod=0)


def perno_avanti(mezzo):
    cp = forc(0, OFF_PERNO, 0)
    O.metti(cilindro(cp - Y * mezzo, cp + Y * mezzo, 0.0120, "acciaio", 18))
    O.metti(dado(cp + Y * (mezzo - 0.002), Y, 0.0165, 0.007, "acciaio", 0.0075), lod=1)
    O.metti(tornio([(0.0125, 0), (0.0165, 0.001), (0.0165, 0.006), (0.0145, 0.0075), (0.008, 0.0075), (0.0075, 0.001), (0, 0.001)], cp - Y * (mezzo - 0.001), -Y, "acciaio", 20), lod=1)


def forcella_tradizionale(mat="alluminio", soffietti=True, s_alto=0.40, pinze=2, mat_pinza="alluminio_nero"):
    """Foderi in basso, steli cromati in alto (questi stanno nello sterzo)."""
    lati_p = (1, -1) if pinze == 2 else (1,)
    for l in (1, -1):
        y = Y_STELI * l

        def fodero(P, y=y, l=l):
            c = sdf.disco(P, forc(0.02, 0, y), forc(s_alto - 0.02, 0, y), 0.0275, 0.004)
            c = sdf.unione(c, sdf.disco(P, forc(s_alto - 0.045, 0, y), forc(s_alto, 0, y), 0.0310, 0.004), 0.006)
            c = sdf.unione(c, sdf.disco(P, forc(0, OFF_PERNO, y - l * 0.027), forc(0, OFF_PERNO, y + l * 0.024), 0.0235, 0.002), 0.008)
            c = sdf.unione(c, sdf.scatola(P, forc(0.10, 0.030, y), (0.020, 0.030, 0.060), 0.004, terna(ASSE)), 0.008)
            if l in lati_p:
                for s in (0.055, 0.145):
                    c = sdf.unione(c, sdf.capsula(P, forc(s, -0.012, y), forc(s, -0.050, y - 0.012 * l), 0.0130, 0.0100), 0.014)
            return sdf.togli(c, sdf.disco(P, forc(0, OFF_PERNO, y - 0.1), forc(0, OFF_PERNO, y + 0.1), 0.0125), 0.0015)
        a, b = forc(-0.03, 0.0, y), forc(s_alto + 0.01, 0, y)
        O.metti(sdf.fondi(fodero, np.minimum(a, b) - v3(0.075, 0.047, 0.03), np.maximum(a, b) + v3(0.075, 0.047, 0.03), 0.0030, 2600, mat))
        O.metti(vite(forc(-0.024, 0, y), -ASSE, 0.0070), lod=0)
    perno_avanti(0.120)
    for l in lati_p:
        cc = forc(0.101, -0.093, Y_DISCO * l)
        R = assi_pinza(cc)
        pinza_radiale(cc, R, mat_pinza)
        O.metti(tubo([cc + R @ v3(0.050, 0, 0.020), forc(0.22, -0.058, 0.090 * l), forc(0.32, -0.048, 0.080 * l), forc(s_alto + 0.05, -0.040, 0.055 * l)], 0.0034, "tubo_freno", 8), lod=1)


def soffietto(y, s0, s1, r0=0.034, r1=0.029, n=11):
    prof = []
    for i in range(n):
        t0, t1 = i / n, (i + 0.5) / n
        prof += [(r0 + (r1 - r0) * t0 - 0.0045, s0 + (s1 - s0) * t0), (r0 + (r1 - r0) * t1, s0 + (s1 - s0) * t1)]
    prof.append((r1 - 0.0045, s1))
    if O.lod:
        prof = [(r0 - 0.002, s0), (r1 - 0.002, s1)]
    O.metti(tornio(prof, forc(0, 0, y), ASSE, "gomma", 26, angolo=30), lod=2)
    for s, r in ((s0, r0), (s1, r1)):
        O.metti(tornio([(r - 0.003, s - 0.004), (r - 0.001, s - 0.003), (r - 0.001, s + 0.003), (r - 0.003, s + 0.004)], forc(0, 0, y), ASSE, "acciaio", 24), lod=0)


def piastre(mat="alluminio_nero", s=None, largo=None, scritta=None, testa_r=0.030):
    base = np.stack([Y, AVANTI, ASSE], 1)
    if np.linalg.det(base) < 0:
        base[:, 0] *= -1
    y0 = Y_STELI
    p_ = OFF_PIASTRE + 0.030
    for q, sp in zip(s or S_TESTA, (0.034, 0.022)):
        C = raccorda([(-y0 - 0.036, -0.012), (-y0 - 0.028, -0.034), (-y0 + 0.022, -0.036), (-0.036, -p_), (0.036, -p_), (y0 - 0.022, -0.036), (y0 + 0.028, -0.034), (y0 + 0.036, -0.012),
                      (y0 + 0.036, 0.020), (y0 + 0.022, 0.034), (y0 - 0.022, 0.032), (0.045, 0.002), (-0.045, 0.002), (-y0 + 0.022, 0.032), (-y0 - 0.022, 0.034), (-y0 - 0.036, 0.020)], 0.012, O.n(5, 2))
        su = q == S_TESTA[1]
        fori = [raccorda([(-0.060, -0.024), (-0.034, -0.034), (-0.034, -0.012), (-0.056, -0.002)], 0.005, 4), raccorda([(0.060, -0.024), (0.034, -0.034), (0.034, -0.012), (0.056, -0.002)], 0.005, 4)] if O.lod == 0 and su else []
        O.metti(lastra(C, fori, sp, mat, 0.0022, forc(q), base))
        for l in (1, -1):
            for k in ((-0.008, 0.008) if not su else (0.0,)):
                O.metti(vite(forc(q + k, -0.0345, (y0 + 0.020) * l), -AVANTI, 0.0045), lod=0)
    O.metti(tornio(profilo_tondo([(0.0190, 0), (0.0190, 0.006), (0.0165, 0.010), (0.0065, 0.010), (0.0065, 0.004), (0, 0.004)], 0.001, 2), asse_sterzo(S_TESTA[1] + 0.011), ASSE, "alluminio", 24), lod=1)
    O.metti(cilindro(asse_sterzo(S_TESTA[0] - 0.02), asse_sterzo(S_TESTA[1]), 0.0145, "acciaio", 16), lod=1)


def foderi_usd(mat="oro_anodizzato", s0=0.262, r=0.0278, tappo="alluminio_rosso", sporge=0.022):
    s1 = S_TESTA[1] + sporge
    for l in (1, -1):
        b = forc(0, 0, Y_STELI * l)
        O.metti(tornio(profilo_tondo([(0.0235, s0), (0.0292, s0), (0.0302, s0 + 0.007), (0.0302, s0 + 0.022), (0.0285, s0 + 0.028), (r, s0 + 0.05), (r, S_TESTA[0] - 0.03), (r + 0.001, S_TESTA[0] - 0.02),
                                      (r + 0.001, s1 - 0.006), (r - 0.001, s1), (0.0, s1)], 0.0012, 3), b, ASSE, mat, 32, angolo=35))
        O.metti(tornio([(0.0232, s0 - 0.010), (0.0250, s0 - 0.010), (0.0275, s0 - 0.0005), (0.0232, s0 - 0.0005)], b, ASSE, "gomma", 24), lod=0)
        O.metti(tornio(profilo_tondo([(0.0215, s1 - 0.001), (0.0215, s1 + 0.007), (0.0185, s1 + 0.010), (0.0080, s1 + 0.010), (0.0080, s1 + 0.0075), (0.0, s1 + 0.0075)], 0.001, 2), b, ASSE, tappo, 24), lod=1)
        O.metti(dado(forc(s1 + 0.0075, 0, Y_STELI * l), ASSE, 0.0062, 0.005, "alluminio"), lod=0)


def manubrio(mat="alluminio_nero", alzata=0.052, r=0.0143, cavallotti="alluminio", y_piega=0.225):
    """Manubrio alto su due cavallotti: arriva alle manopole di misure.py."""
    c = asse_sterzo(S_TESTA[1] + 0.012) + ASSE * alzata + AVANTI * 0.006
    g, d = MANOPOLA, unita(D_MANOPOLA)
    p = lambda y: g + d * (y - g[1]) / d[1]
    M = [(p(0.352 + 0.068), 0.0110), (p(0.30), 0.0110), (p(y_piega), 0.0112), ((p(y_piega) * 0.42 + (c + Y * 0.10) * 0.58) + v3(0, 0, 0.004), 0.0128), (c + Y * 0.085, r), (c + Y * 0.045, r)]
    M = M + [(c, r)] + [(q * v3(1, -1, 1), k) for q, k in reversed(M)]
    O.metti(tubo(np.array([q for q, _ in M]), [k for _, k in M], mat, 16, passo=0.012))
    for l in (1, -1):
        q = c + Y * 0.046 * l

        def f(P, q=q):
            a = sdf.unione(sdf.disco(P, q - Y * 0.015, q + Y * 0.015, 0.0225, 0.003), sdf.capsula_s(P, q - ASSE * 0.012, q - ASSE * (alzata + 0.004), 0.0135, 0.0165, (0, 1, 0), 1.0, 1.1), 0.012)
            return sdf.togli(a, sdf.scatola(P, q + AVANTI * 0.022, (0.030, 0.05, 0.0022), 0.0, terna(ASSE)), 0.001)
        O.metti(sdf.fondi(f, q - v3(0.055, 0.03, alzata + 0.025), q + v3(0.055, 0.03, 0.035), 0.0024, 800, cavallotti), lod=1)
        for k in (-0.0085, 0.0085):
            O.metti(vite(q + ASSE * 0.0185 + AVANTI * 0.015 + Y * k, ASSE, 0.0036), lod=0)
    return c


def semimanubri(mat="alluminio_nero", s=None):
    """Due mezzi manubri stretti sugli steli (sportive)."""
    d = unita(D_MANOPOLA)
    for l in (1, -1):
        L = v3(1, l, 1)
        g = MANOPOLA * L
        dl = d * L
        # punto della forcella alla stessa altezza
        q = s or S_TESTA[1] - 0.034
        a = forc(q, 0, Y_STELI * l)

        def f(P, a=a):
            c = sdf.disco(P, a - ASSE * 0.015, a + ASSE * 0.015, 0.0385, 0.003)
            c = sdf.unione(c, sdf.capsula(P, a - AVANTI * 0.030, g - dl * 0.17, 0.0150, 0.0150), 0.014)
            return sdf.togli(c, sdf.disco(P, a - ASSE * 0.05, a + ASSE * 0.05, 0.0285), 0.001)
        O.metti(sdf.fondi(f, a - 0.11, a + 0.11, 0.0026, 1100, mat), lod=1)
        O.metti(tubo([g - dl * 0.185, g + dl * 0.066], 0.0110, mat, 14))


def specchio_stradale(l, base, centro, mat="plastica_nera", tondo=False, misura=1.0, braccio=0.0050, piatto=False):
    """Specchietto: stelo e guscio con lo specchio che guarda indietro."""
    b, c = v3(base), v3(centro)
    m = (b + c) / 2 + v3(0.012, 0.01 * l, -0.012)
    O.metti(tubo([b, m, c + v3(0.020, 0, -0.006)], braccio, mat, 10), lod=1)
    O.metti(cilindro(b - v3(0, 0, 0.012), b + v3(0, 0, 0.004), braccio * 1.9, mat, 12, 0.002), lod=0)
    if tondo:
        C = cerchio2(0, 0, 0.047 * misura, 28)
    else:
        C = raccorda([(-0.058, -0.014), (-0.036, -0.031), (0.042, -0.029), (0.068, -0.002), (0.054, 0.029), (-0.036, 0.031), (-0.061, 0.012)], 0.024, O.n(7, 3)) * misura
    n = unita(v3(-1, -0.12 * l, 0.05))
    u = unita(np.cross(v3(0, 0, 1), n)) * (1 if np.cross(v3(0, 0, 1), n)[1] * l > 0 else -1)      # verso fuori
    v = np.cross(n, u)
    dir_ = 1
    if v[2] < 0:
        v, dir_ = -v, -1
    A = np.stack([u, v, n], 1)
    an = []
    for k, h in ((0.955, 0.0028), (0.985, 0.0018), (1.0, -0.001), (1.012, -0.006), (0.995, -0.012), (0.945, -0.018), (0.86, -0.0235), (0.72, -0.0285), (0.52, -0.032), (0.27, -0.034)):
        an.append(np.column_stack([C * k, np.full(len(C), h)]) @ A.T + c)
    an = np.array(an)
    v_ = np.cross(an[1][1] - an[1][0], an[2][0] - an[1][0]) @ (an[1][0] - an[1].mean(axis=0))
    O.metti(lofto(an, mat, tappi=True, inverti=v_ < 0, angolo=70), lod=1)
    q = C * 0.93
    P = np.column_stack([q, np.full(len(q), 0.0030)]) @ A.T + c
    P = np.vstack([P, P.mean(axis=0)])
    k = len(q)
    F = np.stack([np.arange(k), (np.arange(k) + 1) % k, np.full(k, k)], 1)
    if np.cross(P[F[0][1]] - P[F[0][0]], P[F[0][2]] - P[F[0][0]]) @ n < 0:
        F = F[:, ::-1]
    O.metti(Pezzo(P, F, "specchio", None, None, 60), lod=1)


def strumento_tft(c, n, largo=0.120, alto=0.072, cupola=True):
    """Cruscotto a schermo: c = centro del vetro, n = verso chi guida."""
    n = unita(v3(n))
    u = v3(0, -1, 0)
    v = unita(np.cross(n, u))
    A = np.stack([u, v, n], 1)
    O.metti(scatola(c - n * 0.011, (largo + 0.016, alto + 0.016, 0.022), 0.008, "plastica_nera", A, 3), lod=1)
    O.metti(etichetta(c + n * 0.0006, u, v, largo, alto, None, mat="display"), lod=1)
    for x in (-0.3, 0.0, 0.3):
        O.metti(scatola(c + u * x * largo - v * (alto / 2 + 0.0035) + n * 0.0002, (0.010, 0.003, 0.002), 0.0008, "gomma", A), lod=0)
    O.metti(cilindro(c - n * 0.05, c - n * 0.02, 0.012, "gomma", 12), lod=0)


def orologio(c, n, r=0.045, mat="cromo"):
    """Strumento rotondo classico con schermo."""
    n = unita(v3(n))
    O.metti(tornio(profilo_tondo([(0.0, -0.045), (r * 0.62, -0.045), (r * 0.95, -0.018), (r * 1.02, 0.002), (r * 1.10, 0.006), (r * 1.10, 0.012), (r * 0.98, 0.013), (r * 0.96, 0.004)], 0.002, 3), c, n, "plastica_nera", 40), lod=1)
    O.metti(tornio(profilo_tondo([(r * 1.105, 0.004), (r * 1.13, 0.006), (r * 1.13, 0.012), (r * 1.04, 0.0155), (r * 0.985, 0.0125)], 0.001, 3), c, n, mat, 40), lod=1)
    u = v3(0, -1, 0)
    v = unita(np.cross(n, u))
    k = O.n(40, 12)
    a = np.linspace(0, TAU, k, endpoint=False)
    P = np.vstack([[c + n * 0.0045], c + n * 0.0045 + np.outer(np.cos(a), u) * r * 0.97 + np.outer(np.sin(a), v) * r * 0.97])
    uv = np.vstack([[0.5, 0.5], np.column_stack([0.5 + 0.28 * np.cos(a), 0.5 - 0.5 * np.sin(a)])])
    F = np.stack([np.zeros(k, int), 1 + np.arange(k), 1 + (np.arange(k) + 1) % k], 1)
    p = Pezzo(P, F, "display", uv, None, 60)
    if np.cross(P[F[0][1]] - P[0], P[F[0][2]] - P[0]) @ n < 0:
        p.F = F[:, ::-1]
    O.metti(p, lod=1)
