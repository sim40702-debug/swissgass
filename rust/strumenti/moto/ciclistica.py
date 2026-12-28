# Ruote, dischi, forcella, sterzo, forcellone e catena.

import math

import numpy as np

import sdf
from forme import (O, TAU, Pezzo, asola, cerchio2, cilindro, dado, guscio, lastra, lastra_lato, lofto, pannello, profilo_tondo,
                   raccorda, scatola, sposta, specchio, spline, strisce, superficie, terna, tinta_piena, tornio, triangola, tubo,
                   unita, unisci, v3, vite, giro, rientra, uv_scatola)
from misure import *

Y = v3(0, 1, 0)


# ------------------------------------------------------------------ gomme

RC = 0.2262            # raggio del bordo del cerchio da 17 pollici


def _profilo_gomma(raggio, larghezza, cerchio_l, rc=RC):
    """Profilo della gomma: funzione t (metri lungo il battistrada, 0 = centro) -> (y, r, ny, nr)."""
    mezzo = larghezza / 2
    freccia = 0.031 if larghezza < 0.13 else (0.036 if larghezza < 0.155 else (0.047 if larghezza < 0.2 else 0.017))
    w = mezzo - 0.002
    Rc = (w * w + freccia * freccia) / (2 * freccia)
    a_max = math.asin(w / Rc)
    T = Rc * a_max

    def f(t):
        a = np.asarray(t) / Rc
        return Rc * np.sin(a), raggio - Rc + Rc * np.cos(a), np.sin(a), np.cos(a)

    y, r = w, raggio - freccia
    fianco = [(y, r), (y + 0.0018, r - 0.006), (mezzo + 0.0012, r - 0.016), (mezzo - 0.001, r - 0.026),
              (cerchio_l / 2 + 0.006, rc + 0.0073), (cerchio_l / 2 - 0.0005, rc), (cerchio_l / 2 - 0.003, rc - 0.0057)]
    return f, T, fianco


def gomma(centro, raggio, larghezza, cerchio_l, passi_n, rc=RC, scritta="MRW  RACING"):
    f, T, fianco = _profilo_gomma(raggio, larghezza, cerchio_l, rc)
    giro_p = TAU / passi_n
    passo = giro_p * raggio
    s = lambda t: 0.62 * np.abs(t) + 4.2 * t * t                    # il disegno "scappa" verso l'esterno a freccia
    if O.lod >= 1:
        n = 40 if O.lod == 1 else 18
        k = 9 if O.lod == 1 else 5
        t = np.linspace(-T, T, k)
        y, r, _, _ = f(t)
        sx = [(-a, b) for a, b in reversed(fianco[1:] if O.lod == 1 else fianco[3::3])]
        dx = [(a, b) for a, b in (fianco[1:] if O.lod == 1 else fianco[3::3])]
        prof = [(b, a) for a, b in sx] + list(zip(r, y)) + [(b, a) for a, b in dx]
        q, O.q = O.q, 1.0
        p = tornio(prof, centro, Y, "gomma", n, angolo=60, su=(0, 0, 1))
        O.q = q
        return [p]

    nt = 12 if LEGGERO else 18
    tg = np.linspace(-T, T, nt + 1)
    nu = 5 if LEGGERO else 7
    ug = np.linspace(0, passo, nu + 1)
    # intagli in coordinate "raddrizzate" (u, t): stanno tutti dentro un passo del disegno
    mm = 0.001
    lungo = lambda a, b, c, w: raccorda([(a[0] - w, a[1]), (a[0] + w * 0.6, a[1] - 1.2 * w), (c[0] + w, c[1]), (b[0] + w * 0.5, b[1]),
                                         (b[0] - w * 0.6, b[1]), (c[0] - w, c[1])], w * 0.8, 3)
    intagli = []
    for lato in (1, -1):
        g1 = lungo((0.018, 0.004), (0.030, T * 0.93), (0.014, T * 0.50), 3.4 * mm)
        g2 = lungo((passo * 0.5, T * 0.22), (passo * 0.5 + 0.016, T * 0.97), (passo * 0.5, T * 0.62), 3.0 * mm)
        g3 = lungo((passo * 0.76, T * 0.50), (passo * 0.76 + 0.012, T * 0.90), (passo * 0.765, T * 0.70), 2.2 * mm)
        g4 = lungo((passo * 0.27, T * 0.62), (passo * 0.27 + 0.012, T * 0.96), (passo * 0.275, T * 0.78), 2.0 * mm)
        for g in (g1, g2, g3, g4):
            c = g.copy()
            c[:, 1] *= lato
            c[:, 0] += 0.006 if lato > 0 else 0.006 + passo * 0.0
            from forme import area2
            intagli.append(c if area2(c) > 0 else c[::-1])
    bordo = np.vstack([np.column_stack([ug[:-1], np.full(nu, -T)]), np.column_stack([np.full(nt, passo), tg[:-1]]),
                       np.column_stack([ug[::-1][:-1], np.full(nu, T)]), np.column_stack([np.zeros(nt), tg[::-1][:-1]])])
    U, Tt = np.meshgrid(np.linspace(0, passo, nu * 1 + 1)[1:-1], tg[1:-1])
    interni = np.stack([U.ravel(), Tt.ravel()], 1)
    from forme import dentro, distanza_contorno
    for g in intagli:
        ok = ~dentro(interni, g)
        interni = interni[ok]
        interni = interni[distanza_contorno(interni, g) > 0.0022]
    P, F = triangola([bordo] + intagli, interni)
    V2, D, FF, TT = [P], [np.zeros(len(P))], [F], [np.ones(len(P))]
    base = len(P)
    prof_int = 0.0042
    for g in intagli:
        g2 = rientra(g, 0.0007)
        k = len(g)
        V2 += [g, g2]
        D += [np.zeros(k), np.full(k, prof_int)]
        TT += [np.full(k, 0.75), np.full(k, 0.42)]
        FF.append(strisce(2, k) + base)
        base += 2 * k
        p2, f2 = triangola([g2])
        V2.append(p2)
        D.append(np.full(len(p2), prof_int))
        TT.append(np.full(len(p2), 0.42))
        FF.append(f2 + base)
        base += len(p2)
    V2, D, FF, TT = np.concatenate(V2), np.concatenate(D), np.concatenate(FF), np.concatenate(TT)
    y, r, ny, nr = f(V2[:, 1])
    a0 = (V2[:, 0] + s(V2[:, 1])) / raggio
    r, y = r - D * nr, y - D * ny
    V, Ft, Ti, UV = [], [], [], []
    for i in range(passi_n):
        a = -(a0 + i * giro_p)                         # le frecce del disegno guardano nel verso di marcia
        V.append(np.column_stack([np.cos(a) * r, y, np.sin(a) * r]))
        Ft.append(FF + i * len(V2))
        Ti.append(np.repeat(TT[:, None], 3, 1))
        UV.append(np.column_stack([a0 * raggio, V2[:, 1]]))
    battistrada = Pezzo(np.concatenate(V) + centro, np.concatenate(Ft), "gomma", np.concatenate(UV), np.concatenate(Ti), 42)
    # verso dei triangoli: la normale deve guardare fuori
    v, t = battistrada.V - centro, battistrada.F[0]
    if np.dot(np.cross(v[t[1]] - v[t[0]], v[t[2]] - v[t[0]]), v[t[0]]) < 0:
        battistrada.F = battistrada.F[:, ::-1]
    pezzi = [battistrada]
    # fianchi: stessi punti del bordo del battistrada, cosi' non restano fessure
    ang = -np.concatenate([(ug[:-1] + s(T)) / raggio + i * giro_p for i in range(passi_n)])
    for lato in (1, -1):
        A = np.array([[(math.cos(a) * rr, lato * yy, math.sin(a) * rr) for a in ang] for yy, rr in fianco]) + centro
        pezzi.append(lofto(A, "gomma", tappi=False, inverti=(lato < 0), angolo=60))
        ff = fianco[::-1]
        y_f = lambda r_, ff=ff: np.interp(r_, [b for _, b in ff], [a for a, _ in ff])
        for q in scritta_gomma(scritta, centro, lato, rc + 0.0216, 0.0125, y_f, (math.pi / 2, -math.pi / 2)):
            pezzi.append(q)
        # cordolini in rilievo sul fianco
        for q_, sp in ((rc + 0.0183, 0.0007), (rc + 0.0103, 0.0006)):
            yy = np.interp(q_, [b for _, b in reversed(fianco)], [a for a, _ in reversed(fianco)])
            pezzi.append(tornio([(q_ + 0.0012, yy - 0.0008), (q_ + 0.0006, yy + sp), (q_ - 0.0006, yy + sp), (q_ - 0.0012, yy - 0.0008)],
                                centro, Y * lato, "gomma", 72))
    return pezzi


# ------------------------------------------------------------------ cerchi, mozzi, dischi

def margherita(r, onda, petali, n_per=8, fase=0.0):
    n = petali * O.n(n_per, 4)
    a = np.linspace(0, TAU, n, endpoint=False)
    rr = r - onda * (0.5 + 0.5 * np.cos(petali * a)) ** 2.2
    return np.stack([np.cos(a + fase) * rr, np.sin(a + fase) * rr], 1)


def ruota(centro, raggio, larghezza, cerchio_l, passi_n, anteriore, rc=RC, fa_gomma=None, filetto=True):
    c = v3(centro)
    for p in (fa_gomma or gomma)(c, raggio, larghezza, cerchio_l, passi_n, rc):
        O.metti(p)
    dr = rc - RC
    w = cerchio_l / 2
    # cerchio a canale
    prof = [(0.2255, -w), (0.2262, -w - 0.0028), (0.2215, -w - 0.0045), (0.2125, -w - 0.0015), (0.2085, -w + 0.008), (0.2065, -w * 0.55),
            (0.1965, -w * 0.30), (0.1945, 0), (0.1965, w * 0.30), (0.2065, w * 0.55), (0.2085, w - 0.008), (0.2125, w + 0.0015),
            (0.2215, w + 0.0045), (0.2262, w + 0.0028), (0.2255, w)]
    prof = [(a + dr, b) for a, b in prof][::-1]
    O.metti(tornio(prof, c, Y, "cerchio", 84, angolo=45))
    # filetto rosso sul bordo del cerchio
    for l in (1, -1) if filetto else ():
        O.metti(tornio([(0.2128, w + 0.0018), (0.2118, w + 0.0009), (0.2100, w - 0.0035), (0.2090, w - 0.0063)], c, Y * l, "vernice_rossa", 84), lod=0)
        P = O.pezzi[-1] if O.lod == 0 else None
        if P is not None:
            P.V += (P.V - c) * v3(-0.0022, 0, -0.0022) + Y * l * 0.0003
    # mozzo tornito
    hw = 0.040 if anteriore else 0.046
    fl = 0.036 if anteriore else 0.043
    prof = [(0.016, -hw - 0.018), (0.024, -hw - 0.018), (0.027, -hw - 0.006), (fl, -hw), (fl + 0.002, -hw + 0.004), (fl, -hw + 0.008), (0.026, -hw + 0.014),
            (0.021, -hw * 0.3), (0.021, hw * 0.3), (0.026, hw - 0.014), (fl, hw - 0.008), (fl + 0.002, hw - 0.004), (fl, hw), (0.027, hw + 0.006),
            (0.024, hw + 0.018), (0.016, hw + 0.018)]
    O.metti(tornio(profilo_tondo(prof, 0.002, 3), c, Y, "mozzo", 36))
    # 36 raggi incrociati con i loro nippli
    nr = 36
    if O.lod >= 2:
        nr = 18
    for i in range(nr):
        a = i / nr * TAU
        lato = 1 if i % 2 else -1
        verso = 1 if (i // 2) % 2 else -1
        ah = a + verso * math.radians(58)
        yy = lato * (hw - 0.004 - (0.0022 if verso > 0 else -0.0022))
        p0 = c + v3(math.cos(ah) * (fl - 0.004), yy, math.sin(ah) * (fl - 0.004))
        p1 = c + v3(math.cos(a) * (0.1975 + dr), lato * 0.010, math.sin(a) * (0.1975 + dr))
        d = unita(p1 - p0)
        O.metti(tubo([p0 - d * 0.004, p1], 0.0021 if O.lod < 2 else 0.003, "acciaio", 7 if O.lod == 0 else 3, tappi=False))
        O.metti(tornio([(0.0030, 0), (0.0038, 0.001), (0.0036, 0.013), (0.0024, 0.016)][::-1], p1 + d * 0.001, -d, "ottone", 7), lod=0)
        O.metti(cilindro(p0 + v3(0, lato * -0.0035, 0), p0 + v3(0, lato * 0.0035, 0), 0.0036, "acciaio", 8, 0.0008), lod=0)
    # valvola
    O.metti(cilindro(c + v3(0.196 + dr, 0, 0.0), c + v3(0.166 + dr, 0.0, 0.0), 0.0028, "gomma", 8, 0.0006), lod=0)
    O.metti(cilindro(c + v3(0.170 + dr, 0, 0.0), c + v3(0.160 + dr, 0.0, 0.0), 0.0042, "alluminio", 8, 0.0006), lod=0)
    if anteriore:
        disco(c + Y * 0.0665, 0.160, 0.1285, 1, 10, True)
        O.metti(cilindro(c - Y * (hw + 0.020), c + Y * (hw + 0.020), 0.0185, "alluminio", 20), lod=1)
    else:
        disco(c - Y * 0.0700, 0.112, 0.0, -1, 8, False)
        corona(c + Y * Y_CATENA)
        O.metti(cilindro(c + Y * hw, c + Y * (Y_CATENA - 0.002), 0.050, "mozzo", 28, 0.003), lod=1)


def disco(c, R, r_int, lato, petali, flottante):
    """Disco a margherita forato, con flangia e nottolini se flottante."""
    assi = ASSI_RUOTA
    fuori = margherita(R, 0.0055, petali, 8)
    fori = []
    if O.lod == 0:
        lati_f = 6 if LEGGERO else 7
        for k in range(petali * 2):
            a0 = (k + 0.5) / (petali * 2) * TAU
            schema = [(0.0, 0.92), (0.055, 0.865), (-0.055, 0.865), (0.115, 0.92), (0.0, 0.83)][:4 if LEGGERO else 5] if flottante else [(0.0, 0.90), (0.09, 0.83), (-0.09, 0.83), (0.0, 0.76)]
            for da, rr in schema:
                fori.append(cerchio2(math.cos(a0 + da) * R * rr, math.sin(a0 + da) * R * rr, 0.0033, lati_f, a0))
    if O.lod >= 2 and LEGGERO:
        O.metti(lastra(cerchio2(0, 0, R, 50), [cerchio2(0, 0, r_int or R * 0.55, 36)], 0.0048, "disco", 0, c, assi))
        return
    if flottante:
        dentro_c = margherita(r_int, -0.0035, petali, 6, TAU / petali / 2)
        fori.append(dentro_c)
        O.metti(lastra(fuori, fori, 0.0048, "disco", 0.0005, c, assi))
        # flangia a stella
        n = 5
        stella = []
        for i in range(n * 2):
            a = i / (n * 2) * TAU
            for da, rr in ((-0.16, 0.121), (0.16, 0.121), (0.26, 0.098)):
                stella.append((math.cos(a + da) * rr, math.sin(a + da) * rr, 0.004))
        finestre = [np.array([(math.cos(b) * q, math.sin(b) * q) for b, q in
                              [((i + 0.5) / (n * 2) * TAU - 0.13, 0.090), ((i + 0.5) / (n * 2) * TAU + 0.13, 0.090), ((i + 0.5) / (n * 2) * TAU + 0.16, 0.055), ((i + 0.5) / (n * 2) * TAU - 0.16, 0.055)]])
                    for i in range(n * 2)]
        finestre = [raccorda(f, 0.007, O.n(4, 2)) for f in finestre] if O.lod < 2 else []
        O.metti(lastra(raccorda(stella, 0.004, O.n(3, 2)), finestre + [cerchio2(0, 0, 0.030, 24)], 0.0060, "alluminio_nero", 0.0008, c - Y * lato * 0.0005, assi), lod=1)
        for i in range(n * 2):
            a = i / (n * 2) * TAU
            p = c + v3(math.cos(a), 0, math.sin(a)) * 0.1235
            O.metti(cilindro(p - Y * 0.0045, p + Y * 0.0045, 0.0068, "alluminio", 12, 0.0010), lod=0)
            O.metti(cilindro(p - Y * 0.0052, p + Y * 0.0052, 0.0034, "acciaio", 8, 0.0006), lod=0)
        for i in range(6):
            a = (i + 0.5) / 6 * TAU
            O.metti(vite(c + v3(math.cos(a), 0, math.sin(a)) * 0.041 + Y * lato * 0.0025, Y * lato, 0.0050), lod=0)
    else:
        n = 6
        fin = [raccorda([(math.cos(b) * q, math.sin(b) * q) for b, q in
                         [((i + 0.5) / n * TAU - 0.33, 0.066), ((i + 0.5) / n * TAU + 0.33, 0.066), ((i + 0.5) / n * TAU + 0.28, 0.046), ((i + 0.5) / n * TAU - 0.28, 0.046)]], 0.006, O.n(4, 2)) for i in range(n)]
        O.metti(lastra(fuori, (fori + fin if O.lod < 2 else []) + [cerchio2(0, 0, 0.026, 20)], 0.0042, "disco", 0.0005, c, assi))
        for i in range(6):
            a = i / 6 * TAU
            O.metti(vite(c + v3(math.cos(a), 0, math.sin(a)) * 0.036 + Y * lato * 0.002, Y * lato, 0.0050), lod=0)


ASSI_RUOTA = np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], dtype=float)
PASSO_CATENA = 0.015875
DENTI_CORONA, DENTI_PIGNONE = 42, 14


def ingranaggio(denti, passo):
    """Contorno dei denti di corona o pignone."""
    R = passo / (2 * math.sin(math.pi / denti))
    rr = 0.0052
    C = []
    for i in range(denti):
        a = i / denti * TAU
        e = TAU / denti
        # gola dove appoggia il rullo, poi la punta
        for t, r in ((-0.20, R - rr * 0.35), (0.0, R - rr), (0.20, R - rr * 0.35), (0.42, R + rr * 0.75), (0.58, R + rr * 0.75)):
            C.append((math.cos(a + e * t) * r, math.sin(a + e * t) * r))
    return np.array(C), R


def corona(c):
    C, R = ingranaggio(DENTI_CORONA, PASSO_CATENA)
    if O.lod >= 2:
        C = cerchio2(0, 0, R, 24)
    n = 6
    fin = [raccorda([(math.cos(b) * q, math.sin(b) * q) for b, q in
                     [((i + 0.5) / n * TAU - 0.40, 0.088), ((i + 0.5) / n * TAU + 0.40, 0.088), ((i + 0.5) / n * TAU + 0.26, 0.060), ((i + 0.5) / n * TAU - 0.26, 0.060)]], 0.008, O.n(4, 2)) for i in range(n)]
    piccoli = [cerchio2(math.cos(i / n * TAU) * 0.082, math.sin(i / n * TAU) * 0.082, 0.0045, 9) for i in range(n)] if O.lod == 0 else []
    O.metti(lastra(C, (fin + piccoli if O.lod < 2 else []) + [cerchio2(0, 0, 0.030, 24)], 0.0058, "alluminio_rosso", 0.0008, c, ASSI_RUOTA))
    for i in range(6):
        a = i / 6 * TAU
        p = c + v3(math.cos(a), 0, math.sin(a)) * 0.050
        O.metti(vite(p + Y * 0.0029, Y, 0.0050), lod=0)


def catena():
    """Catena vera: maglie interne ed esterne, rulli e perni, in tensione tra pignone e corona."""
    r1 = PASSO_CATENA / (2 * math.sin(math.pi / DENTI_PIGNONE))
    r2 = PASSO_CATENA / (2 * math.sin(math.pi / DENTI_CORONA))
    c1, c2 = PIGNONE[[0, 2]], DIETRO[[0, 2]]
    d = c1 - c2
    L = np.linalg.norm(d)
    base = math.atan2(d[1], d[0])
    inc = math.asin((r2 - r1) / L)
    # percorso: sopra dalla corona al pignone, giro sul pignone, sotto indietro, giro sulla corona
    asx, bsx = base + math.pi / 2 - inc, base - math.pi / 2 + inc
    pt = []
    for a in np.linspace(0, 1, 40)[:-1]:
        p = (1 - a) * (c2 + r2 * v3(math.cos(asx), math.sin(asx))) + a * (c1 + r1 * v3(math.cos(asx), math.sin(asx)))
        pt.append(p + v3(0, -0.004 * 4 * a * (1 - a)))
    for a in np.linspace(asx, bsx, 24)[:-1]:
        pt.append(c1 + r1 * v3(math.cos(a), math.sin(a)))
    for a in np.linspace(0, 1, 40)[:-1]:
        p = (1 - a) * (c1 + r1 * v3(math.cos(bsx), math.sin(bsx))) + a * (c2 + r2 * v3(math.cos(bsx), math.sin(bsx)))
        pt.append(p + v3(0, -0.012 * 4 * a * (1 - a)))          # il ramo di sotto pende un po'
    for a in np.linspace(bsx, asx - TAU, 80)[:-1]:
        pt.append(c2 + r2 * v3(math.cos(a), math.sin(a)))
    pt = np.array(pt)
    chiuso = np.vstack([pt, pt[:1]])
    s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(chiuso, axis=0), axis=1))])
    n = int(round(s[-1] / PASSO_CATENA / 2)) * 2
    dove = np.linspace(0, s[-1], n + 1)
    P = np.stack([np.interp(dove, s, chiuso[:, 0]), np.interp(dove, s, chiuso[:, 1])], 1)
    if O.lod >= 1:
        # da lontano basta un nastro
        k = 60 if O.lod == 1 else 26
        idx = np.linspace(0, n, k, endpoint=False).astype(int)
        A = []
        T = unita(np.roll(P[idx], -1, axis=0) - np.roll(P[idx], 1, axis=0))
        N = np.stack([-T[:, 1], T[:, 0]], 1)
        for i in list(range(k)) + [0]:
            q, m = P[idx[i]], N[i]
            A.append([(q[0] + m[0] * h, Y_CATENA + y, q[1] + m[1] * h) for h, y in ((0.0065, 0.0075), (0.0065, -0.0075), (-0.0065, -0.0075), (-0.0065, 0.0075))])
        O.metti(lofto(np.array(A), "catena", tappi=False, angolo=30))
        return n
    pezzi = []
    for i in range(n):
        a, b = P[i], P[i + 1]
        t = unita(b - a)
        nrm = v3(-t[1], t[0])
        esterna = i % 2 == 0
        yy = 0.0072 if esterna else 0.0056
        h = 0.0062 if esterna else 0.0068
        m = PASSO_CATENA
        sag = [(-0.0045, 0.0), (-0.0032, h * 0.78), (0.0012, h), (m / 2, h * 0.70), (m - 0.0012, h), (m + 0.0032, h * 0.78),
               (m + 0.0045, 0.0), (m + 0.0032, -h * 0.78), (m - 0.0012, -h), (m / 2, -h * 0.70), (0.0012, -h), (-0.0032, -h * 0.78)]
        C = np.array([a + t * u + nrm * w for u, w in sag])
        for l in (1, -1):
            f = lastra_lato(C, [], Y_CATENA + l * yy, 0.0014, "catena_oro" if esterna else "catena", smusso=0)
            pezzi.append(f)
        o = v3(a[0], Y_CATENA, a[1])
        if i % 2 == 0 or True:
            pezzi.append(cilindro(o - Y * 0.0085, o + Y * 0.0085, 0.0026, "catena", 6, 0.0004))
            r_ = tornio([(0.0050, -0.0050), (0.0050, 0.0050)], o, Y, "catena", 8)
            pezzi.append(r_)
    O.metti(unisci([p for p in pezzi if p.mat == "catena"]))
    O.metti(unisci([p for p in pezzi if p.mat == "catena_oro"]))
    return n


# ------------------------------------------------------------------ forcellone

def forcellone():
    # due bracci d'alluminio a sezione rettangolare che cambia lungo il braccio, uniti davanti da un ponte fuso
    def braccio(l):
        st = [(-0.045, 0.1135, 0.310, 0.0090, 0.020), (-0.030, 0.1135, 0.310, 0.0105, 0.025), (0.06, 0.1135, 0.318, 0.0110, 0.027),
              (0.20, 0.1130, 0.345, 0.0125, 0.032), (0.33, 0.1040, 0.374, 0.0150, 0.037), (0.44, 0.0900, 0.397, 0.0180, 0.041),
              (0.53, 0.0800, 0.411, 0.0190, 0.036), (0.60, 0.0780, 0.416, 0.0180, 0.026)]
        q = np.array(st)
        q = spline(q, O.n(26, 7))
        A = []
        for x, y, z, w, h in q:
            r = min(w, h) * 0.55
            sez = raccorda([(-w, -h), (w, -h), (w, h), (-w, h)], r, O.n(4, 2))
            A.append([(x, l * (y + a), z + b) for a, b in sez])
        p = lofto(np.array(A), "alluminio", inverti=(l > 0), angolo=40)
        return p
    for l in (1, -1):
        O.metti(braccio(l))
        # tendicatena: slitta, vite di registro e dado del perno
        y = 0.1135 * l
        O.metti(lastra_lato(raccorda([(-0.036, 0.288), (0.030, 0.290), (0.030, 0.332), (-0.036, 0.332)], 0.006, O.n(4, 2)), [], y + l * 0.0125, 0.004, "alluminio_nero", smusso=0.001), lod=1)
        O.metti(dado(v3(0, y + l * 0.0145, 0.310), Y * l, 0.0165, 0.012, "acciaio", 0.009), lod=1)
        O.metti(cilindro(v3(-0.040, y, 0.310), v3(-0.068, y, 0.308), 0.0038, "acciaio", 8), lod=0)
        O.metti(dado(v3(-0.046, y, 0.310), (-1, 0, 0), 0.0068, 0.006), lod=0)
        # cordoni di saldatura
        for x, w, h, yy, zz in ((0.40, 0.0172, 0.0400, 0.0965, 0.389),):
            sez = raccorda([(-w, -h), (w, -h), (w, h), (-w, h)], 0.009, 5)
            O.metti(tubo(np.array([(x + 0.004 * math.sin(k * 2.2), l * (yy + a), zz + b) for k, (a, b) in enumerate(np.vstack([sez, sez[:1]]))]), 0.0024, "alluminio", 6, passo=0.004), lod=0)
    O.metti(cilindro(v3(0, -0.122, 0.31), v3(0, 0.122, 0.31), 0.0095, "acciaio", 14))
    # ponte fuso
    def ponte(P):
        a = sdf.capsula_s(P, (0.425, -0.085, 0.402), (0.425, 0.085, 0.402), 0.020, 0.020, (0, 0, 1), 1.7, 1.0)
        b = sdf.disco(P, (0.575, -0.092, 0.415), (0.575, 0.092, 0.415), 0.029, 0.004)
        c = sdf.unione(a, b, 0.02)
        for l in (1, -1):
            c = sdf.unione(c, sdf.capsula_s(P, (0.40, 0.092 * l, 0.391), (0.58, 0.079 * l, 0.414), 0.0165, 0.0165, (0, 0, 1), 2.1, 1.0), 0.018)
        c = sdf.unione(c, sdf.scatola(P, (0.48, 0, 0.365), (0.05, 0.05, 0.05), 0.012), 0.03)
        c = sdf.togli(c, sdf.scatola(P, (0.505, 0, 0.415), (0.085, 0.088, 0.12), 0.015), 0.012)
        return sdf.togli(c, sdf.disco(P, (0.575, -0.2, 0.415), (0.575, 0.2, 0.415), 0.012), 0.002)
    O.metti(sdf.fondi(ponte, (0.36, -0.13, 0.30), (0.64, 0.13, 0.48), 0.003, 3200, "alluminio_fuso"))
    # pattino, guida e paracatena
    l = 1
    O.metti(tubo([(0.36, 0.092, 0.4245), (0.46, 0.086, 0.4450), (0.55, 0.080, 0.4480), (0.605, 0.079, 0.4300)], 1.0, "plastica_nera", sezione=raccorda([(-0.004, -0.013), (0.003, -0.013), (0.003, 0.013), (-0.004, 0.013)], 0.002, 3), su=(0, 1, 0)), lod=1)
    guida = raccorda([(0.085, 0.262), (0.150, 0.268), (0.165, 0.225), (0.150, 0.190), (0.095, 0.186), (0.080, 0.215)], 0.010, O.n(4, 2))
    for y in (Y_CATENA - 0.014, Y_CATENA + 0.014):
        O.metti(lastra_lato(guida, [raccorda([(0.10, 0.235), (0.14, 0.238), (0.146, 0.218), (0.106, 0.212)], 0.006, 4)] if O.lod == 0 else [], y, 0.004, "alluminio_nero", smusso=0.001), lod=1)
    O.metti(scatola((0.120, Y_CATENA, 0.196), (0.060, 0.024, 0.010), 0.003, "plastica_nera"), lod=0)
    O.metti(tubo([(0.115, Y_CATENA + 0.018, 0.262), (0.115, 0.112, 0.300)], 0.006, "alluminio", 8), lod=1)
    par = [(-0.02, 0.4320), (0.10, 0.4400), (0.22, 0.4460), (0.30, 0.4470)]
    A = np.array([[(x, Y_CATENA + 0.012 * math.cos(a), z + 0.010 * math.sin(a)) for a in np.linspace(-0.3, math.pi + 0.3, 9)] for x, z in spline(par, O.n(12, 4))])
    O.metti(guscio(A, 0.002, "plastica_nera"), lod=1)
    O.metti(tubo([(0.24, 0.098, 0.448), (0.24, 0.110, 0.380)], 0.0035, "plastica_nera", 6), lod=0)
    # freno dietro: pinza, supporto e tubo
    yd = -0.070
    def pinza(P):
        q = P - v3(0.088, yd, 0.372)
        R = giro((0, 1, 0), -40)
        q = q @ R
        c = sdf.scatola(q, (0, 0, 0), (0.078, 0.040, 0.036), 0.009)
        for x in (-0.018, 0.016):
            c = sdf.unione(c, sdf.disco(q, (x, -0.026, 0.0), (x, 0.018, 0.0), 0.0145, 0.003), 0.006)
        c = sdf.unione(c, sdf.capsula(q, (-0.045, -0.012, 0.0), (0.045, -0.012, 0.0), 0.0075), 0.008)
        return sdf.togli(c, sdf.scatola(q, (0, 0, -0.012), (0.12, 0.009, 0.042), 0.001), 0.002)
    O.metti(sdf.fondi(pinza, (0.02, yd - 0.04, 0.31), (0.16, yd + 0.04, 0.435), 0.0022, 1500, "alluminio_nero"), lod=1)
    O.metti(lastra_lato(raccorda([(-0.020, 0.300), (0.020, 0.290), (0.060, 0.335), (0.118, 0.372), (0.112, 0.395), (0.050, 0.372), (0.0, 0.332)], 0.008, 4), [], yd - 0.018, 0.007, "alluminio", smusso=0.001), lod=1)
    O.metti(tubo([(0.125, yd - 0.018, 0.398), (0.20, -0.118, 0.405), (0.36, -0.118, 0.425), (0.50, -0.112, 0.452), (0.60, -0.118, 0.440)], 0.0032, "tubo_freno", 7), lod=0)
    for x, z in ((0.22, 0.4015), (0.38, 0.4270)):
        O.metti(scatola((x, -0.116, z - 0.002), (0.012, 0.010, 0.010), 0.002, "plastica_nera"), lod=0)


# ------------------------------------------------------------------ forcella e sterzo

def forcella_bassa():
    """Parte che scorre con la sospensione: steli cromati, piedini, perno, pinza, parasteli, parafango no."""
    for l in (1, -1):
        y = Y_STELI * l
        O.metti(tornio([(0.0, 0.03), (0.0238, 0.03), (0.0238, 0.42), (0.0, 0.42)], forc_basso(0, 0, y), ASSE, "cromo", 28, angolo=30))
        def piede(P, y=y, l=l):
            c = sdf.disco(P, forc_basso(0.035, 0, y), forc_basso(0.105, 0, y), 0.0290, 0.003)
            c = sdf.unione(c, sdf.capsula(P, forc_basso(0.03, 0.004, y), forc_basso(0.0, OFF_BASSO, y), 0.0235, 0.0235), 0.015)
            c = sdf.interseca(c, sdf.scatola(P, forc_basso(0.0, 0.0, y), (0.4, 0.052, 0.4), 0.004), 0.004)
            c = sdf.unione(c, sdf.disco(P, forc_basso(0, OFF_BASSO, y - l * 0.027), forc_basso(0, OFF_BASSO, y + l * 0.024), 0.0225, 0.002), 0.006)
            c = sdf.unione(c, sdf.scatola(P, forc_basso(-0.024, OFF_BASSO - 0.002, y), (0.030, 0.040, 0.020), 0.004, terna(ASSE)), 0.006)
            if l > 0:       # attacchi radiali della pinza
                for s in (0.062, 0.140):
                    c = sdf.unione(c, sdf.capsula(P, forc_basso(s if s < 0.1 else 0.100, -0.012, y), forc_basso(s, -0.052, y - 0.010), 0.013, 0.0095), 0.012)
            return sdf.togli(c, sdf.disco(P, forc_basso(0, OFF_BASSO, y - 0.1), forc_basso(0, OFF_BASSO, y + 0.1), 0.0125), 0.0015)
        c0 = forc_basso(0.05, -0.01, y)
        O.metti(sdf.fondi(piede, c0 - v3(0.11, 0.045, 0.10), c0 + v3(0.08, 0.045, 0.13), 0.0024, 2200, "alluminio_nero"))
        for s in (-0.018, -0.030):
            O.metti(vite(forc_basso(s, OFF_BASSO - 0.018, y + l * 0.012), -AVANTI, 0.0038), lod=0)
        # parastelo di plastica
        k = O.n(16, 5)
        S = np.linspace(0.045, 0.335, k)
        A = []
        for s in S:
            t = (s - 0.045) / 0.29
            largo = math.radians(78 - 10 * t)
            r = 0.0345 - 0.001 * t + 0.010 * math.exp(-((t - 0.02) / 0.18) ** 2)
            A.append([forc_basso(s, math.cos(a) * r, y + math.sin(a) * r) for a in np.linspace(-largo, largo, O.n(13, 5))])
        g = guscio(np.array(A), 0.0025, "vernice_grafica", uv_fn=uv_parasteli(l), uv_sotto=tinta_unita("nero"))
        O.metti(g, lod=1)
        for s in (0.075, 0.125):
            O.metti(vite(forc_basso(s, 0.0, y + l * 0.0355), Y * l, 0.0036), lod=0)
    # perno ruota
    cp = forc_basso(0, OFF_BASSO, 0)
    O.metti(cilindro(cp - Y * 0.128, cp + Y * 0.126, 0.0120, "acciaio", 18))
    O.metti(dado(cp + Y * 0.124, Y, 0.0165, 0.007, "acciaio", 0.0075), lod=1)
    O.metti(tornio([(0.0125, 0), (0.0165, 0.001), (0.0165, 0.006), (0.0145, 0.0075), (0.008, 0.0075), (0.0075, 0.001), (0, 0.001)], cp - Y * 0.126, -Y, "acciaio", 20), lod=1)
    # pinza radiale a 4 pistoncini
    yd = 0.0665
    cc = forc_basso(0.101, -0.093, yd)
    R = np.stack([ASSE, Y, np.cross(ASSE, Y)], 1)       # x locale lungo la forcella, z locale = fuori dal disco
    if R[:, 2] @ (cc - DAVANTI) < 0:
        R[:, 2] *= -1
        R[:, 0] *= -1
    def pinza(P):
        q = (P - cc) @ R
        c = sdf.scatola(q, (0, 0, 0.0), (0.118, 0.066, 0.052), 0.012)
        c = sdf.interseca(c, sdf.disco(q, (0, -0.05, -0.085), (0, 0.05, -0.085), 0.116, 0.004), 0.008)
        for x in (-0.029, 0.029):
            for s in (1, -1):
                c = sdf.unione(c, sdf.disco(q, (x, 0.022 * s, -0.004), (x, 0.0375 * s, -0.004), 0.0175, 0.003), 0.005)
                c = sdf.togli(c, sdf.disco(q, (x, 0.0355 * s, -0.004), (x, 0.045 * s, -0.004), 0.0125, 0.001), 0.001)
        c = sdf.togli(c, sdf.scatola(q, (0, 0, -0.010), (0.20, 0.0115, 0.060), 0.001), 0.002)
        c = sdf.togli(c, sdf.scatola(q, (0, 0, 0.022), (0.048, 0.030, 0.050), 0.006), 0.003)
        return c
    O.metti(sdf.fondi(pinza, cc - 0.08, cc + 0.08, 0.0022, 3400, "oro_anodizzato"))
    for x in (-0.050, 0.050):
        p = cc + R @ v3(x * 0.92, 0.024, 0.017)
        O.metti(vite(p, R[:, 2], 0.0045), lod=0)
        O.metti(cilindro(cc + R @ v3(x * 0.55, -0.034, 0.015), cc + R @ v3(x * 0.55, 0.034, 0.015), 0.0035, "acciaio", 8), lod=0)
    # pastiglie
    for s in (1, -1):
        O.metti(scatola(cc + R @ v3(0, s * 0.0062, -0.012), (0.078, 0.0055, 0.032), 0.002, "acciaio", R), lod=0)
    # tubo freno: dalla pinza sale lungo lo stelo e segue la piastra
    O.metti(tubo([cc + R @ v3(0.050, 0.018, 0.020), forc_basso(0.20, -0.062, 0.100), forc_basso(0.30, -0.046, 0.118), forc_basso(0.36, -0.034, 0.134)], 0.0034, "tubo_freno", 8), lod=1)
    O.metti(cilindro(cc + R @ v3(0.046, 0.018, 0.012), cc + R @ v3(0.050, 0.018, 0.026), 0.0062, "acciaio", 10), lod=0)


def tinta_unita(nome):
    from grafica import uv_zona
    return uv_zona(nome, 0.5, 0.5)


def scritta_gomma(testo, c, lato, r_base, alto, y_fn, angoli):
    """Lettere in rilievo sul fianco della gomma, piegate lungo il cerchio."""
    import bpy
    cu = bpy.data.curves.new("t", "FONT")
    cu.body, cu.size, cu.resolution_u = testo, alto / 0.70, 2
    cu.align_x = "CENTER"
    ob = bpy.data.objects.new("t", cu)
    bpy.context.collection.objects.link(ob)
    me = ob.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    me.calc_loop_triangles()
    P = np.array([v.co[:] for v in me.vertices])
    F = np.array([t.vertices[:] for t in me.loop_triangles])
    bpy.data.objects.remove(ob)
    bpy.data.curves.remove(cu)
    pz = []
    for a0 in angoli:
        r = r_base + P[:, 1]
        # chi guarda la ruota da fuori legge in senso orario
        a = a0 - lato * P[:, 0] / r_base * -1.0
        V = np.column_stack([np.cos(a) * r, lato * (y_fn(r) + 0.0007), np.sin(a) * r]) + c
        q = Pezzo(V, F, "gomma_scritte", None, None, 60)
        n = np.cross(V[F[0][1]] - V[F[0][0]], V[F[0][2]] - V[F[0][0]])
        if n[1] * lato < 0:
            q.F = q.F[:, ::-1]
        pz.append(q)
    return pz


def uv_parasteli(l):
    from grafica import uv_zona
    def f(V):
        q = V - forc_basso(0, 0, 0)
        s = q @ ASSE
        a = q @ AVANTI
        yy = (V[:, 1] - Y_STELI * l) * l
        return uv_zona("parastelo", (yy + 0.045) / 0.09, 1 - (s - 0.03) / 0.32) + a[:, None] * 0
    return f


def sterzo(davanti=None, comandi_=None):
    """davanti: chi disegna mascherina e parafango; comandi_: chi disegna manopole e leve (altre moto)."""
    from grafica import uv_zona
    for l in (1, -1):
        y = Y_STELI * l
        b = forc(0, 0, y)
        # foderi anodizzati oro con anelli e tappo
        O.metti(tornio(profilo_tondo([(0.0245, 0.302), (0.0300, 0.302), (0.0312, 0.309), (0.0312, 0.324), (0.0295, 0.330), (0.0295, 0.345), (0.0282, 0.352), (0.0282, 0.560),
                                      (0.0292, 0.572), (0.0292, 0.805), (0.0280, 0.812), (0.0, 0.812)], 0.0012, 3), b, ASSE, "oro_anodizzato", 32, angolo=35))
        O.metti(tornio([(0.0246, 0.292), (0.0262, 0.292), (0.0285, 0.3015), (0.0246, 0.3015)], b, ASSE, "gomma", 24), lod=0)
        O.metti(tornio(profilo_tondo([(0.0225, 0.811), (0.0225, 0.820), (0.0190, 0.823), (0.0085, 0.823), (0.0085, 0.8205), (0.0, 0.8205)], 0.001, 2), b, ASSE, "alluminio_rosso", 24), lod=1)
        O.metti(dado(forc(0.8205, 0, y), ASSE, 0.0062, 0.005, "alluminio"), lod=0)
        # adesivo sul fodero
        O.metti(fascia_adesiva(b, ASSE, 0.0284, 0.40, 0.53, l, "forcella"), lod=0)
    # piastre: lastre fresate con morsetti spaccati
    base = np.stack([Y, AVANTI, ASSE], 1)
    if np.linalg.det(base) < 0:
        base[:, 0] *= -1
    for s, sp, prof in ((0.605, 0.034, 0.036), (0.790, 0.024, 0.034)):
        f = prof
        C = raccorda([(-0.137, -0.012), (-0.128, -0.034), (-0.078, -0.036), (-0.040, -0.052), (0.040, -0.052), (0.078, -0.036), (0.128, -0.034), (0.137, -0.012),
                      (0.137, 0.022), (0.122, 0.036), (0.076, 0.034), (0.045, 0.006), (-0.045, 0.006), (-0.076, 0.034), (-0.122, 0.036), (-0.137, 0.022)], 0.012, O.n(5, 2))
        fori = [raccorda([(-0.060, -0.022), (-0.030, -0.030), (-0.030, -0.006), (-0.056, 0.004)], 0.005, 4), raccorda([(0.060, -0.022), (0.030, -0.030), (0.030, -0.006), (0.056, 0.004)], 0.005, 4)] if O.lod == 0 and s > 0.7 else []
        O.metti(lastra(C, fori, sp, "alluminio_nero", 0.0022, forc(s), base))
        for l in (1, -1):
            for k in ((-0.008, 0.008) if s < 0.7 else (0.0,)):
                p = forc(s + k, -0.0345, 0.119 * l)
                O.metti(vite(p, -AVANTI, 0.0045), lod=0)
    # tubo di sterzo: dado e rondella
    O.metti(tornio(profilo_tondo([(0.0190, 0), (0.0190, 0.006), (0.0165, 0.010), (0.0065, 0.010), (0.0065, 0.004), (0, 0.004)], 0.001, 2), asse_sterzo(0.802), ASSE, "alluminio_rosso", 24), lod=1)
    O.metti(cilindro(asse_sterzo(0.585), asse_sterzo(0.79), 0.0145, "acciaio", 16), lod=1)
    # manubrio conico
    M = manubrio_punti()
    O.metti(tubo(np.array([p for p, _ in M]), [r for _, r in M], "alluminio_nero", 16, passo=0.012))
    piega = asse_sterzo(0.802)
    centro = M[len(M) // 2][0]
    for l in (1, -1):
        # riser e cavallotti
        for q in (0.048,):
            c = v3(centro[0], q * l, centro[2])
            O.metti(sdf.fondi(lambda P, c=c: sdf.togli(sdf.unione(sdf.disco(P, c - Y * 0.015, c + Y * 0.015, 0.0225, 0.003), sdf.capsula_s(P, c - ASSE * 0.012, c - ASSE * 0.058, 0.0135, 0.0160, (0, 1, 0), 1.0, 1.1), 0.012),
                                                          sdf.scatola(P, c + ASSE * 0.0 + AVANTI * 0.022, (0.030, 0.05, 0.0022), 0.0, terna(ASSE)), 0.001),
                              c - v3(0.05, 0.03, 0.075), c + v3(0.05, 0.03, 0.035), 0.0022, 900, "alluminio"), lod=1)
            for q2 in (-0.0085, 0.0085):
                O.metti(vite(c + ASSE * 0.0185 + AVANTI * 0.015 + Y * q2, ASSE, 0.0036), lod=0)
    # paracolpi
    O.metti(scatola(centro + ASSE * 0.030, (0.048, 0.150, 0.040), 0.014, "sella", assi_piastra(), 4), lod=1)
    O.metti(etichetta(centro + ASSE * 0.0502 + AVANTI * -0.004, (0, -1, 0), AVANTI, 0.115, 0.026, "paracolpi"), lod=0)
    (comandi_ or comandi)()
    (davanti or frontale)()
    # cavi e tubi curvi
    gx, _, gz = MANOPOLA
    O.metti(tubo([(1.045, -0.262, 1.120), (1.115, -0.185, 1.135), (1.175, -0.080, 1.060), (1.150, -0.040, 0.950), (1.090, -0.036, 0.890)], 0.0030, "plastica_nera", 7), lod=1)
    O.metti(tubo([(1.045, -0.262, 1.112), (1.122, -0.185, 1.122), (1.180, -0.070, 1.045), (1.155, -0.032, 0.940), (1.092, -0.030, 0.880)], 0.0030, "plastica_nera", 7), lod=0)
    O.metti(tubo([(1.075, 0.225, 1.135), (1.140, 0.160, 1.130), (1.180, 0.060, 1.040), (1.145, 0.046, 0.930), (1.080, 0.050, 0.860)], 0.0031, "plastica_nera", 7), lod=1)
    O.metti(tubo([(1.075, -0.235, 1.142), (1.150, -0.150, 1.120), (1.195, 0.000, 1.030), forc(0.66, 0.045, 0.060), forc(0.55, 0.030, 0.128), forc(0.45, -0.010, 0.138), forc(0.36, -0.034, 0.134)], 0.0034, "tubo_freno", 8), lod=1)
    O.metti(lastra(cerchio2(0, 0, 0.0075, 10), [], 0.010, "plastica_nera", 0.001, forc(0.45, -0.008, 0.134), terna(ASSE)), lod=0)


def assi_piastra():
    """Colonne: avanti, sinistra, su (nel riferimento dello sterzo)."""
    return np.stack([AVANTI, Y, ASSE], 1)


def fascia_adesiva(b, asse, r, s0, s1, l, zona):
    from grafica import uv_zona
    R = terna(asse, (0, 1, 0))
    a = np.linspace(-1.15, 1.15, O.n(14, 5))
    A = []
    fuori = Y * l
    ortog = np.cross(asse, fuori)
    for s in np.linspace(s0, s1, 2):
        A.append([b + asse * s + (fuori * math.cos(t) + ortog * math.sin(t)) * (r + 0.0001) for t in a])
    A = np.array(A)
    k = len(a)
    V = A.reshape(-1, 3)
    F = strisce(2, k, chiuso=False)
    n = np.cross(V[F[0][1]] - V[F[0][0]], V[F[0][2]] - V[F[0][0]])
    if n @ (V[F[0][0]] - (b + asse * s0)) < 0:
        F = F[:, ::-1]
    u = np.repeat(np.array([[0.0], [1.0]]), k, 1).reshape(-1)
    w = np.tile((a + 1.15) / 2.3, 2)
    return Pezzo(V, F, "vernice_grafica", uv_zona(zona, u, w), None, 60)


def etichetta(c, asse_u, asse_v, lu, lv, zona, nu=1, nv=1, mat="vernice_grafica"):
    """Adesivo piatto: asse_u = destra di chi legge, asse_v = alto di chi legge."""
    from grafica import uv_zona
    c, u, v = v3(c), unita(v3(asse_u)), unita(v3(asse_v))
    U, W = np.meshgrid(np.linspace(-0.5, 0.5, nu + 1), np.linspace(-0.5, 0.5, nv + 1))
    V = c + U.reshape(-1, 1) * lu * u + W.reshape(-1, 1) * lv * v
    F = strisce(nv + 1, nu + 1, chiuso=False)
    return Pezzo(V, F, mat, uv_zona(zona, U.ravel() + 0.5, 0.5 - W.ravel()))


def manubrio_punti():
    """Punti del manubrio (con raggio) da destra a sinistra."""
    c = asse_sterzo(0.802) + ASSE * 0.055 + AVANTI * 0.010
    g = MANOPOLA
    lato = [(0.420, g[0] - 0.004, g[2] + 0.002, 0.0110), (0.30, g[0] + 0.003, g[2] - 0.002, 0.0110), (0.225, g[0] + 0.012, g[2] - 0.006, 0.0112), (0.165, c[0] + 0.006, c[2] + 0.030, 0.0125),
            (0.095, c[0] + 0.002, c[2] + 0.004, 0.0143), (0.045, c[0], c[2], 0.0143)]
    d = [(v3(x, -y, z), r) for y, x, z, r in lato]
    s = [(v3(x, y, z), r) for y, x, z, r in reversed(lato)]
    return d + [(c, 0.0143)] + s


def comandi(paramani=True, specchi=True, gomma_manopola="gomma"):
    g = MANOPOLA
    for l in (1, -1):
        d = unita(D_MANOPOLA * v3(1, l, 1))
        gc = v3(g[0], g[1] * l, g[2])
        # manopola con zigrinatura ad anelli e flangia
        prof = [(0.0125, -0.066), (0.0205, -0.066), (0.0215, -0.063), (0.0205, -0.060), (0.0165, -0.057)]
        if O.lod == 0:
            q_ = 2 if LEGGERO else 1
            for i in range(17 // q_):
                t = -0.054 + i * 0.0066 * q_
                prof += [(0.0160, t), (0.0168, t + 0.0012 * q_), (0.0168, t + 0.0040 * q_), (0.0160, t + 0.0052 * q_)]
        else:
            prof += [(0.0166, 0.056)]
        prof += [(0.0172, 0.060), (0.0190, 0.063), (0.0175, 0.068), (0.0, 0.069)]
        O.metti(tornio(prof, gc, d, gomma_manopola, 18, angolo=30))
        O.metti(tornio(profilo_tondo([(0.0, 0.068), (0.0140, 0.068), (0.0140, 0.076), (0.0, 0.077)], 0.002, 3), gc, d, "alluminio_rosso", 16), lod=1)
        # supporto della leva
        mont = gc - d * 0.112
        ruota_giu = unita(v3(0.93, 0, -0.30))        # direzione delle leve: avanti e un po' in giu'
        su = unita(np.cross(ruota_giu, d) * -l)
        if su[2] < 0:
            su = -su
        def supporto(P, mont=mont, d=d, l=l, su=su):
            c = sdf.disco(P, mont - d * 0.012, mont + d * 0.012, 0.0185, 0.003)
            c = sdf.unione(c, sdf.capsula(P, mont + ruota_giu * 0.012, mont + ruota_giu * 0.036 + d * 0.012, 0.0105, 0.0095), 0.012)
            if l < 0:   # pompa radiale del freno
                c = sdf.unione(c, sdf.capsula(P, mont + ruota_giu * 0.030 - d * 0.030, mont + ruota_giu * 0.030 + d * 0.004, 0.0115, 0.0115), 0.008)
            return sdf.togli(c, sdf.disco(P, mont - d * 0.05, mont + d * 0.05, 0.0112), 0.001)
        O.metti(sdf.fondi(supporto, mont - 0.062, mont + 0.062, 0.0022, 1000, "alluminio_nero"), lod=1)
        perno = mont + ruota_giu * 0.038 + d * 0.012
        O.metti(cilindro(perno - su * 0.010, perno + su * 0.010, 0.0042, "acciaio", 10), lod=0)
        # leva sagomata con pallino finale
        L = [perno, perno + d * 0.030 + ruota_giu * 0.010, perno + d * 0.075 + ruota_giu * 0.006, perno + d * 0.120 + ruota_giu * 0.002, perno + d * 0.158 + ruota_giu * 0.010]
        sez = [(math.cos(a) * 0.62, math.sin(a) * 1.25) for a in np.linspace(0, TAU, O.n(10, 5), endpoint=False)]
        O.metti(tubo(np.array(L), [0.0070, 0.0066, 0.0058, 0.0052, 0.0050], "alluminio", sezione=sez, su=ruota_giu, passo=0.010))
        O.metti(sdf_palla(L[-1], 0.0078, "alluminio"), lod=1)
        # blocchetto elettrico
        blo = gc - d * 0.084
        O.metti(scatola(blo + ruota_giu * -0.004, (0.036, 0.024, 0.040), 0.008, "plastica_nera", np.stack([ruota_giu, d * l, su], 1) if l > 0 else np.stack([ruota_giu, -d, su], 1), 3), lod=1)
        O.metti(scatola(blo - ruota_giu * 0.021 + su * 0.009, (0.006, 0.010, 0.008), 0.002, "alluminio_rosso" if l < 0 else "plastica_nera", np.stack([ruota_giu, d * l, su], 1)), lod=0)
        O.metti(scatola(blo - ruota_giu * 0.021 - su * 0.007, (0.006, 0.012, 0.007), 0.002, "plastica_grigia", np.stack([ruota_giu, d * l, su], 1)), lod=0)
        # serbatoio olio (solo freno, a destra) e paramani
        if l < 0:
            s0 = mont + ruota_giu * 0.050 - d * 0.034 + v3(0, 0, 0.034)
            O.metti(tornio(profilo_tondo([(0, -0.022), (0.0135, -0.022), (0.0165, -0.018), (0.0165, 0.012), (0.0, 0.012)], 0.002, 3), s0, (0.10, 0, 1), "plastica_fumo", 20), lod=1)
            O.metti(tornio(profilo_tondo([(0, 0.012), (0.0182, 0.012), (0.0182, 0.021), (0.0150, 0.023), (0.0, 0.023)], 0.0012, 3), s0, (0.10, 0, 1), "plastica_nera", 20), lod=1)
            O.metti(tubo([s0 - v3(0.002, 0, 0.022), s0 - v3(0.006, 0.0, 0.034), mont + ruota_giu * 0.034 - d * 0.020 + v3(0, 0, 0.010)], 0.0042, "gomma", 8), lod=0)
        if paramani:
            paramano(l, gc, d, ruota_giu)
        if specchi:
            specchietto(l, mont, d)


def sdf_palla(c, r, mat):
    a = np.linspace(-math.pi / 2, math.pi / 2, O.n(7, 4))
    return tornio([(max(math.cos(x) * r, 0), math.sin(x) * r) for x in a], c, (0, 0, 1), mat, 12, angolo=80)


def paramano(l, gc, d, av):
    """Paramano aperto: guscio curvo davanti alla mano."""
    from grafica import uv_zona
    base = v3(gc[0], 0, gc[2])
    ctrl = []
    for i, (yy, avanti) in enumerate(((0.215, 0.105), (0.270, 0.128), (0.335, 0.134), (0.395, 0.118), (0.432, 0.078))):
        h = (0.030, 0.043, 0.048, 0.044, 0.030)[i]
        zc = (-0.018, -0.012, -0.006, -0.002, 0.000)[i]
        riga = []
        for t in (-1, -0.45, 0.1, 0.65, 1):
            riga.append((base[0] + avanti - 0.020 * t * t - 0.012 * t, yy * l, base[2] + zc + h * t))
        ctrl.append(riga)
    G = superficie(np.array(ctrl), O.n(22, 6), O.n(12, 4))
    if l < 0:
        G = G[::-1]
    def uv(V):
        return uv_zona("paramano", np.clip(((V[:, 1] * l) - 0.215) / 0.217, 0, 1) if l > 0 else 1 - np.clip(((V[:, 1] * l) - 0.215) / 0.217, 0, 1), 1 - np.clip((V[:, 2] - base[2] + 0.055) / 0.110, 0, 1))
    O.metti(guscio(G, 0.0028, "vernice_grafica", uv_fn=uv, uv_sotto=tinta_unita("nero")))
    m = gc - d * 0.140
    O.metti(tubo([m, m + av * 0.05 + v3(0, 0, 0.006), v3(base[0] + 0.106, 0.232 * l, base[2] - 0.010)], 0.0065, "plastica_nera", 8), lod=1)
    O.metti(vite(v3(base[0] + 0.119, 0.240 * l, base[2] - 0.012), (1, 0, 0), 0.0042), lod=0)


def specchietto(l, mont, d):
    b = mont - d * 0.022 + v3(0, 0, 0.016)
    c = v3(b[0] + 0.018, b[1] + l * 0.075, b[2] + 0.150)
    O.metti(tubo([b, b + v3(0.012, 0.006 * l, 0.050), c - v3(0.010, 0.028 * l, 0.045), c + v3(0.006, 0, -0.008)], 0.0044, "plastica_nera", 8), lod=1)
    C = raccorda([(-0.052, -0.020), (-0.030, -0.030), (0.040, -0.027), (0.055, 0.002), (0.040, 0.030), (-0.035, 0.030), (-0.054, 0.010)], 0.016, O.n(6, 3))
    n = unita(v3(-1, -0.10 * l, 0.05))
    assi = np.stack([Y * l, np.cross(n, Y * l) * 1.0, n], 1)
    assi[:, 1] = unita(np.cross(assi[:, 2], assi[:, 0]))
    if np.linalg.det(assi) < 0:
        assi[:, 1] *= -1
    if assi[2, 1] < 0:
        assi[:, 1] *= -1
        assi[:, 0] *= -1
    # guscio bombato: anelli che rimpiccioliscono verso davanti
    A = []
    for k, h in ((1.0, 0.0), (1.02, -0.004), (0.96, -0.012), (0.80, -0.020), (0.45, -0.026)):
        A.append((np.column_stack([C * k, np.full(len(C), h)])) @ assi.T + c)
    O.metti(lofto(np.array(A), "plastica_nera", tappi=True, inverti=True), lod=1)
    O.metti(lastra(rientra(C if __import__("forme").area2(C) > 0 else C[::-1], 0.003), [], 0.0012, "specchio", 0.0004, c + n * 0.0006, assi), lod=1)


def frontale():
    """Tabella portafaro con faro a LED, frecce, parafango e strumento."""
    from grafica import uv_zona
    base = asse_sterzo(0.70)
    # tabella: superficie curva davanti alla forcella; righe dall'alto in basso, colonne da sinistra a destra
    ctrl = []
    righe = [(1.072, 1.212, 0.066), (1.030, 1.262, 0.098), (0.965, 1.322, 0.116), (0.895, 1.366, 0.122), (0.830, 1.386, 0.108), (0.790, 1.384, 0.078)]
    for z, x, w in righe:
        riga = []
        for t in np.linspace(-1, 1, 9):
            at = abs(t)
            riga.append((x - 0.070 * at ** 2.2 - 0.012 * at, -w * t * (1 - 0.06 * at ** 4), z + 0.004 * at))
        ctrl.append(riga)
    G = superficie(np.array(ctrl), O.n(30, 8), O.n(34, 9))
    # finestra del faro: tolgo i triangoli dentro un esagono e ci metto la cornice
    faro = raccorda([(-0.078, 0.872), (-0.062, 0.838), (0.062, 0.838), (0.078, 0.872), (0.070, 0.918), (-0.070, 0.918)], 0.014, O.n(5, 2))
    from scipy.interpolate import RegularGridInterpolator
    sup_z = np.array([r[0] for r in righe])[::-1]
    sup_x = np.array([r[1] for r in righe])[::-1]
    from scipy.interpolate import CubicSpline
    cx = CubicSpline(sup_z, sup_x, bc_type="natural")
    cw = CubicSpline(sup_z, np.array([r[2] for r in righe])[::-1], bc_type="natural")
    def x_tab(y, z):
        t = np.clip(np.abs(y) / np.maximum(cw(z), 0.02), 0, 1.05)
        return cx(z) - 0.070 * t ** 2.2 - 0.012 * t
    contorno = []
    for z in np.linspace(1.072, 0.790, 16):
        contorno.append((-float(cw(z)), z))
    contorno = np.array(contorno + [(-y, z) for y, z in contorno[::-1]])
    contorno = raccorda([tuple(p) for p in contorno], 0.018, 3)
    O.metti(pannello_frontale(contorno, faro, x_tab, "vernice_grafica", lambda V: uv_zona("tabella", 0.5 + V[:, 1] / 0.30, 1 - (V[:, 2] - 0.78) / 0.30)))
    # cornice nera del faro, incassata
    k = len(faro)
    def anello_f(c, dx):
        return np.column_stack([x_tab(c[:, 0], c[:, 1]) + dx, c[:, 0], c[:, 1]])
    fc = faro.mean(axis=0)
    sc = lambda q: fc + (faro - fc) * q
    A = np.array([anello_f(sc(1.05), -0.004), anello_f(sc(1.045), 0.0035), anello_f(sc(1.0), 0.0045), anello_f(sc(0.965), 0.002), anello_f(sc(0.93), -0.016), anello_f(sc(0.86), -0.042)])
    O.metti(lofto(A, "plastica_nera", tappi=False, inverti=verso_anelli(A), angolo=35))
    fondo = anello_f(sc(0.88), -0.040)
    p2, f2 = triangola([np.asarray(sc(0.88)) if area_pos(faro) else sc(0.88)[::-1]])
    X = np.full(len(p2), float(fondo[:, 0].min()) + 0.004)
    O.metti(Pezzo(np.column_stack([X, p2[:, 0], p2[:, 1]]), f2, "plastica_nera"))
    # due moduli a LED con lente e una barra luminosa di posizione
    zc = 0.872
    for y in (-0.033, 0.033):
        b = v3(float(x_tab(np.array([0.0]), np.array([zc]))[0]) - 0.040, y, zc)
        O.metti(tornio(profilo_tondo([(0.0275, 0.0), (0.0275, 0.020), (0.0255, 0.022), (0.0225, 0.010)], 0.0015, 3), b, (1, 0, -0.03), "cromo", 28, angolo=40), lod=1)
        a = np.linspace(0, math.pi / 2, O.n(7, 3))
        O.metti(tornio([(math.cos(t) * 0.0225, 0.009 + math.sin(t) * 0.011) for t in a], b, (1, 0, -0.03), "luce_anteriore", 24, angolo=80), lod=2)
    bar = [(-0.060, 0.9085), (-0.030, 0.9045), (0.030, 0.9045), (0.060, 0.9085)]
    P = np.array([(float(x_tab(np.array([y]), np.array([z]))[0]) - 0.012, y, z) for y, z in bar])
    O.metti(tubo(P, 0.0036, "luce_anteriore", 8, passo=0.02), lod=1)
    # vetro
    pv, fv = triangola([sc(0.975) if area_pos(faro) else sc(0.975)[::-1]], griglia_dentro(sc(0.95), 0.016))
    O.metti(Pezzo(np.column_stack([x_tab(pv[:, 0], pv[:, 1]) + 0.0012, pv[:, 0], pv[:, 1]]), fv, "vetro_faro", None, None, 60), lod=1)
    # attacchi in gomma alla forcella
    for l in (1, -1):
        for s in (0.55, 0.735):
            O.metti(tornio([(0.0300, -0.008), (0.0335, -0.008), (0.0335, 0.008), (0.0300, 0.008)], forc(s, 0, Y_STELI * l), ASSE, "gomma", 20), lod=0)
            z = float(forc(s, 0.05)[2])
            O.metti(tubo([forc(s, 0.030, Y_STELI * l * 0.96), v3(float(x_tab(np.array([0.08]), np.array([max(z, 0.81)]))[0]) - 0.004, 0.082 * l, max(z, 0.81))], 0.0055, "plastica_nera", 7), lod=0)
        # freccia a LED
        p = v3(1.285, 0.112 * l, 0.955)
        O.metti(tubo([p + v3(0.0, -0.012 * l, 0), p + v3(-0.004, 0.032 * l, 0.002)], 0.0050, "gomma", 8), lod=1)
        freccia(p + v3(-0.004, 0.050 * l, 0.003), l, 1)
    # strumento digitale dietro la tabella
    n = unita(v3(-0.72, 0, 0.69))
    u = v3(0, -1, 0)
    v = unita(np.cross(n, u))
    c = v3(1.190, 0, 1.085)
    assi = np.stack([u, v, n], 1)
    O.metti(scatola(c - n * 0.010, (0.108, 0.066, 0.020), 0.007, "plastica_nera", assi, 3), lod=1)
    O.metti(etichetta(c + n * 0.0004, u, v, 0.090, 0.050, None, mat="display"), lod=1)
    for x in (-0.030, 0.0, 0.030):
        O.metti(scatola(c + u * x - v * 0.0288 + n * 0.0006, (0.012, 0.004, 0.003), 0.001, "gomma", assi), lod=0)
    O.metti(tubo([c - n * 0.020, asse_sterzo(0.80) + AVANTI * 0.030], 0.008, "plastica_nera", 8), lod=0)
    parafango_davanti()


def area_pos(C):
    from forme import area2
    return area2(C) > 0


def griglia_dentro(C, p):
    from forme import dentro, distanza_contorno
    a, b = C.min(axis=0), C.max(axis=0)
    g = np.stack(np.meshgrid(np.arange(a[0], b[0], p), np.arange(a[1], b[1], p)), -1).reshape(-1, 2)
    g = g[dentro(g, C)]
    return g[distanza_contorno(g, C) > p * 0.4]


def verso_anelli(A):
    """True se un lofto fatto con questi anelli (dal piu' largo e basso) guarderebbe dentro."""
    k = A.shape[1]
    a, b, c = A[0][0], A[0][1], A[1][1]
    return np.dot(np.cross(b - a, c - a), a - A[0].mean(axis=0)) < 0


def pannello_frontale(contorno, buco, x_fn, mat, uv_fn, spessore=0.003, bordo=0.004):
    """Come forme.pannello ma visto da davanti (y, z) e con una finestra."""
    from forme import infittisci, dentro, distanza_contorno, area2
    passo = 0.012 / max(O.q, 0.25)
    C = infittisci(contorno, passo)
    C = C if area2(C) > 0 else C[::-1]
    B = buco if area2(buco) < 0 else buco[::-1]
    alza = lambda P, g: np.column_stack([x_fn(P[:, 0], P[:, 1]) - g, P[:, 0], P[:, 1]])
    giri, aff = [], []
    for t in np.linspace(0, 1, O.n(3, 2) + 1):
        a = t * math.pi / 2
        giri.append(rientra(C, bordo * (1 - math.cos(a))))
        aff.append(bordo * (1 - math.sin(a)))
    g = griglia_dentro(giri[-1], passo)
    g = g[~dentro(g, B)]
    g = g[distanza_contorno(g, B) > passo * 0.5]
    P, F = triangola([giri[-1], B], g)
    V, T, base = [alza(P, 0)], [F], len(P)
    k = len(C)
    an = [alza(C, spessore + bordo)] + [alza(a, b) for a, b in zip(giri, aff)]
    V += an
    T.append(strisce(len(an), k) + base)
    base += k * len(an)
    P2, F2 = triangola([C, B], griglia_dentro(C, passo * 2)[~dentro(griglia_dentro(C, passo * 2), B)])
    V.append(alza(P2, spessore + bordo))
    T.append(F2[:, ::-1] + base)
    V, T = np.concatenate(V), np.concatenate(T)
    p = Pezzo(V, T, mat, uv_fn(V), None, 40)
    from forme import pulisci
    return pulisci(p)


def freccia(c, l, avanti):
    """Freccia a LED piccola: corpo nero e lente arancione."""
    A, B = [], []
    for t, w in ((-1, 0.35), (-0.8, 0.85), (0, 1.0), (0.8, 0.85), (1, 0.35)):
        an = np.linspace(0, TAU, O.n(12, 6), endpoint=False)
        A.append([c + v3(math.cos(a) * 0.011 * w, l * t * 0.026, math.sin(a) * 0.0095 * w) for a in an])
    A = np.array(A)
    O.metti(lofto(A, "plastica_nera", inverti=(l > 0)), lod=1)
    C = raccorda([(-0.020, -0.0055), (0.020, -0.0055), (0.020, 0.0055), (-0.020, 0.0055)], 0.004, 4)
    assi = np.stack([Y * avanti, v3(0, 0, 1), v3(avanti, 0, 0)], 1)
    O.metti(lastra(C, [], 0.004, "freccia", 0.0012, c + v3(avanti * 0.0100, 0, 0), assi), lod=1)


def parafango_davanti():
    from grafica import uv_zona
    # stazioni da dietro a davanti: x, z del colmo, mezza larghezza, quanto scendono i fianchi
    st = [(1.095, 0.700, 0.050, 0.020), (1.150, 0.738, 0.060, 0.030), (1.220, 0.768, 0.070, 0.036), (1.300, 0.783, 0.074, 0.034), (1.400, 0.783, 0.070, 0.028),
          (1.500, 0.770, 0.062, 0.022), (1.575, 0.754, 0.053, 0.016), (1.632, 0.738, 0.036, 0.009), (1.660, 0.730, 0.016, 0.004)]
    ctrl = []
    for x, z, w, h in st:
        riga = []
        for t in (-1, -0.93, -0.62, -0.25, 0, 0.25, 0.62, 0.93, 1):
            a = abs(t)
            giu = h * (0.0 if a < 0.01 else (0.10 if a < 0.3 else (0.30 if a < 0.7 else (0.66 if a < 0.95 else 1.0))))
            riga.append((x - 0.010 * a ** 2.4, -w * (t if a < 0.95 else (1.0 if t > 0 else -1.0)), z - giu + (0.004 if a < 0.01 else 0)))
        ctrl.append(riga)
    G = superficie(np.array(ctrl), O.n(40, 9), O.n(26, 7))
    def uv(V):
        return uv_zona("parafango", (V[:, 0] - 1.08) / 0.58, 0.5 - V[:, 1] / 0.16)
    O.metti(guscio(G[::-1], 0.003, "vernice_grafica", uv_fn=uv, uv_sotto=tinta_unita("bianco")))
    # rinforzo sotto e viti alla piastra
    pc = forc(0.575, 0.0, 0)
    O.metti(scatola(v3(1.245, 0, 0.782), (0.10, 0.075, 0.030), 0.010, "plastica_nera", giro((0, 1, 0), -8), 2), lod=1)
    for x in (1.215, 1.275):
        for l in (1, -1):
            O.metti(vite(v3(x, 0.028 * l, 0.777), (0, 0, 1), 0.0045, rondella=True), lod=0)
