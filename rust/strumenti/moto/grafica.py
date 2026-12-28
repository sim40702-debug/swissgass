# Disegna le grafiche (adesivi MRW / 450, targa, strumento) e le grane ripetibili (pelle, plastica, sella).
# Nomi e segni sono inventati: nessun marchio vero.

import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

LATO = 2048
# rettangoli dell'atlante in pixel: x0, y0, x1, y1
ZONE = {
    "fianco_s": (0, 0, 2048, 632), "fianco_d": (0, 640, 2048, 1272),
    "tabella": (0, 1280, 640, 1920), "parafango": (650, 1280, 1350, 1476), "parastelo": (1360, 1280, 1500, 1776),
    "paramano": (650, 1486, 1050, 1690), "paracolpi": (650, 1700, 1130, 1808), "forcella": (650, 1816, 1010, 1946),
    "targa": (1510, 1280, 2022, 1682), "silenziatore": (1510, 1692, 2022, 1812), "motore": (1510, 1822, 1766, 1950),
    "bianco": (1062, 1486, 1110, 1534), "rosso": (1062, 1544, 1110, 1592), "nero": (1062, 1602, 1110, 1650),
}
FX0, FX1, FZ0, FZ1 = -0.42, 1.20, 0.52, 1.02          # parte di fianco disegnata (metri)

ROSSO, BIANCO, NERO, GRIGIO = (196, 14, 18), (236, 236, 233), (16, 16, 18), (120, 122, 126)


def uv_zona(zona, u, v):
    """Da coordinate 0-1 dentro la zona (u destra, v giu') alle coordinate dell'atlante."""
    u, v = np.asarray(u, float), np.asarray(v, float)
    if zona is None:
        return np.stack([u, v], -1)
    x0, y0, x1, y1 = ZONE.get(zona) or ZONE["nero"]        # l'atlante piccolo ha solo targa e targhette
    m = 1.5
    return np.stack([(x0 + m + np.clip(u, 0, 1) * (x1 - x0 - 2 * m)) / LATO, (y0 + m + np.clip(v, 0, 1) * (y1 - y0 - 2 * m)) / LATO], -1)


def uv_fianco(V, lato):
    """Grafica proiettata di lato. A sinistra chi guarda vede il davanti a sinistra."""
    u = (V[:, 0] - FX0) / (FX1 - FX0)
    v = (FZ1 - V[:, 2]) / (FZ1 - FZ0)
    return uv_zona("fianco_s", 1 - u, v) if lato > 0 else uv_zona("fianco_d", u, v)


def _font(px, nome="InterDisplay-BlackItalic.otf"):
    for f in ("/usr/share/fonts/opentype/inter/" + nome, "/usr/share/fonts/truetype/dejavu/DejaVuSansCondensed-BoldOblique.ttf"):
        if Path(f).exists():
            return ImageFont.truetype(f, px)
    return ImageFont.load_default(px)


def _scritta(im, testo, centro, alto, colore, angolo=0.0, largo=1.0, bordo=None, font="InterDisplay-BlackItalic.otf"):
    """Scritta centrata, alta `alto` pixel (maiuscole), ruotata di `angolo` gradi."""
    f = _font(int(alto / 0.727), font)
    b = f.getbbox(testo)
    w, h = b[2] - b[0], b[3] - b[1]
    m = int(alto * 0.35) + 4
    t = Image.new("L", (w + 2 * m, h + 2 * m), 0)
    ImageDraw.Draw(t).text((m - b[0], m - b[1]), testo, 255, font=f)
    if bordo:
        t2 = Image.new("L", t.size, 0)
        ImageDraw.Draw(t2).text((m - b[0], m - b[1]), testo, 255, font=f, stroke_width=int(bordo[1]))
        strati = [(t2, bordo[0]), (t, colore)]
    else:
        strati = [(t, colore)]
    for s, c in strati:
        s = s.resize((int(s.width * largo), s.height), Image.LANCZOS).rotate(angolo, Image.BICUBIC, expand=True)
        im.paste(Image.new("RGB", s.size, c), (int(centro[0] - s.width / 2), int(centro[1] - s.height / 2)), s)


def _fianco(lato, S):
    x0, y0, x1, y1 = ZONE["fianco_s"]
    W, H = (x1 - x0) * S, (y1 - y0) * S
    im = Image.new("RGB", (W, H), ROSSO)
    d = ImageDraw.Draw(im)

    def p(x, z):
        u = (x - FX0) / (FX1 - FX0)
        return ((1 - u if lato > 0 else u) * W, (FZ1 - z) / (FZ1 - FZ0) * H)

    def poli(punti, c):
        d.polygon([p(*q) for q in punti], fill=c)

    ppm = W / (FX1 - FX0)
    segno = 1 if lato > 0 else -1
    # --- convogliatore: rosso con cuneo bianco e nero che segue la piega
    poli([(0.69, 0.80), (0.98, 0.52), (1.20, 0.52), (1.20, 0.74), (1.02, 0.742), (0.86, 0.795), (0.69, 0.86)], NERO)
    poli([(0.69, 0.868), (0.86, 0.803), (1.02, 0.750), (1.20, 0.748), (1.20, 0.775), (1.03, 0.778), (0.87, 0.828), (0.69, 0.889)], BIANCO)
    poli([(0.985, 0.52), (1.02, 0.52), (1.118, 0.735), (1.082, 0.735)], ROSSO)
    poli([(1.035, 0.52), (1.047, 0.52), (1.146, 0.735), (1.134, 0.735)], BIANCO)
    poli([(1.120, 1.02), (1.20, 0.90), (1.20, 1.02)], NERO)
    _scritta(im, "MRW", p(0.992, 0.876), 0.074 * ppm, BIANCO, angolo=-6.0 * segno, largo=1.12)
    _scritta(im, "SM RACING", p(0.982, 0.632), 0.0125 * ppm, BIANCO, largo=1.05)
    # --- fianchetto: tabella portanumero bianca con taglio rosso e nero
    poli([(0.68, 1.02), (0.68, 0.52), (0.05, 0.52), (0.05, 0.893), (0.30, 0.893), (0.68, 0.893)], BIANCO)
    poli([(0.68, 0.893), (0.68, 0.52), (0.612, 0.52), (0.560, 0.70), (0.575, 0.893)], NERO)
    poli([(0.573, 0.893), (0.558, 0.70), (0.610, 0.52), (0.596, 0.52), (0.543, 0.70), (0.557, 0.893)], ROSSO)
    _scritta(im, "450", p(0.402, 0.803), 0.086 * ppm, NERO, angolo=-3.0 * segno, largo=1.0)
    _scritta(im, "GASS FACTORY", p(0.335, 0.868), 0.0105 * ppm, ROSSO, angolo=0, largo=1.05)
    # --- codone bianco con freccia rossa e nera
    poli([(0.27, 1.02), (0.27, 0.885), (0.05, 0.845), (-0.42, 0.90), (-0.42, 1.02)], BIANCO)
    poli([(0.24, 0.84), (-0.42, 0.915), (-0.42, 0.980), (-0.05, 0.924), (0.16, 0.888)], ROSSO)
    poli([(-0.42, 0.984), (-0.42, 0.990), (-0.05, 0.934), (0.17, 0.895), (0.16, 0.890), (-0.05, 0.928)], NERO)
    _scritta(im, "SM 450", p(-0.120, 0.9165), 0.0165 * ppm, BIANCO, angolo=8.7 * segno, largo=1.1)
    # piccoli sponsor inventati
    _scritta(im, "AuraPostale", p(0.795, 0.893), 0.0125 * ppm, BIANCO, angolo=-14 * segno, largo=1.0, font="InterDisplay-BoldItalic.otf")
    _scritta(im, "GAS GAS GAS", p(0.905, 0.690), 0.0115 * ppm, BIANCO, angolo=-17 * segno, largo=1.0)
    return im


def _riquadro(zona, S, colore):
    x0, y0, x1, y1 = ZONE[zona]
    im = Image.new("RGB", ((x1 - x0) * S, (y1 - y0) * S), colore)
    return im, ImageDraw.Draw(im), im.width, im.height


def atlante(percorso, targa="0450", motore=("MRW", "450 4T"), silenz=("GASS", "TITANIO"), accento=(214, 24, 26)):
    S = 2
    tutto = Image.new("RGB", (LATO, LATO), BIANCO)

    def incolla(zona, im):
        x0, y0, x1, y1 = ZONE[zona]
        tutto.paste(im.resize((x1 - x0, y1 - y0), Image.LANCZOS), (x0, y0))

    incolla("fianco_s", _fianco(1, S))
    incolla("fianco_d", _fianco(-1, S))

    # tabella portafaro: bianca, bordo rosso, numero sopra il faro (0.30 x 0.30 m)
    im, d, W, H = _riquadro("tabella", S, BIANCO)
    q = lambda y, z: ((0.5 - y / 0.30) * W, (1 - (z - 0.78) / 0.30) * H)
    for l in (1, -1):
        d.polygon([q(l * 0.15, 1.08), q(l * 0.15, 0.78), q(l * 0.066, 0.78), q(l * 0.100, 0.875), q(l * 0.088, 0.945), q(l * 0.052, 1.08)], fill=ROSSO)
        d.polygon([q(l * 0.066, 0.78), q(l * 0.058, 0.78), q(l * 0.093, 0.875), q(l * 0.082, 0.945), q(l * 0.045, 1.08), q(l * 0.052, 1.08), q(l * 0.088, 0.945), q(l * 0.100, 0.875)], fill=NERO)
    _scritta(im, "450", q(0, 0.985), 0.046 / 0.30 * W, NERO, largo=1.0)
    _scritta(im, "MRW", q(0, 1.044), 0.016 / 0.30 * W, ROSSO, largo=1.15)
    incolla("tabella", im)

    # parafango: bianco con punta rossa (vista da sopra, davanti a destra)
    im, d, W, H = _riquadro("parafango", S, BIANCO)
    d.polygon([(W * 0.55, 0), (W, 0), (W, H), (W * 0.55, H), (W * 0.70, H * 0.5)], fill=ROSSO)
    d.polygon([(W * 0.525, 0), (W * 0.55, 0), (W * 0.70, H * 0.5), (W * 0.55, H), (W * 0.525, H), (W * 0.675, H * 0.5)], fill=NERO)
    _scritta(im, "MRW", (W * 0.40, H * 0.5), H * 0.24, NERO, angolo=-90, largo=1.0)
    incolla("parafango", im)

    im, d, W, H = _riquadro("parastelo", S, BIANCO)
    d.polygon([(0, H * 0.62), (W, H * 0.42), (W, H), (0, H)], fill=ROSSO)
    d.polygon([(0, H * 0.60), (W, H * 0.40), (W, H * 0.425), (0, H * 0.625)], fill=NERO)
    _scritta(im, "GASS", (W * 0.52, H * 0.76), W * 0.23, BIANCO, angolo=90, largo=1.1)
    incolla("parastelo", im)

    im, d, W, H = _riquadro("paramano", S, ROSSO)
    d.polygon([(0, H * 0.70), (W, H * 0.45), (W, H), (0, H)], fill=NERO)
    d.polygon([(0, H * 0.64), (W, H * 0.39), (W, H * 0.45), (0, H * 0.70)], fill=BIANCO)
    _scritta(im, "MRW", (W * 0.50, H * 0.30), H * 0.26, BIANCO, angolo=6, largo=1.15)
    incolla("paramano", im)

    im, d, W, H = _riquadro("paracolpi", S, NERO)
    _scritta(im, "MRW", (W * 0.27, H * 0.5), H * 0.46, BIANCO, largo=1.15)
    _scritta(im, "SM 450", (W * 0.74, H * 0.5), H * 0.30, (214, 24, 26), largo=1.1)
    incolla("paracolpi", im)

    im, d, W, H = _riquadro("forcella", S, (12, 12, 13))
    d.rectangle([0, 0, W * 0.05, H], fill=ROSSO)
    d.rectangle([W * 0.95, 0, W, H], fill=ROSSO)
    _scritta(im, "GASS 48", (W * 0.5, H * 0.5), H * 0.30, (230, 190, 110), largo=1.1)
    incolla("forcella", im)

    im, d, W, H = _riquadro("silenziatore", S, (14, 14, 15))
    d.polygon([(0, 0), (W * 0.10, 0), (W * 0.05, H), (0, H)], fill=ROSSO if accento == (214, 24, 26) else accento)
    _scritta(im, silenz[0], (W * 0.36, H * 0.5), H * 0.50, BIANCO, largo=1.2)
    _scritta(im, silenz[1], (W * 0.82, H * 0.62), H * 0.19, (200, 202, 206), largo=1.1)
    incolla("silenziatore", im)

    im, d, W, H = _riquadro("motore", S, (14, 14, 15))
    _scritta(im, motore[0], (W * 0.5, H * 0.38), H * 0.42, BIANCO, largo=1.15)
    _scritta(im, motore[1], (W * 0.5, H * 0.78), H * 0.20, accento, largo=1.1)
    incolla("motore", im)

    # targa svizzera di moto (numero con lo zero davanti: non puo' esistere davvero)
    im, d, W, H = _riquadro("targa", S, (238, 238, 235))
    d.rounded_rectangle([W * 0.012, H * 0.015, W * 0.988, H * 0.985], radius=int(H * 0.05), outline=(20, 20, 20), width=int(H * 0.012))
    f = "InterDisplay-SemiBold.otf"
    _scritta(im, "TI", (W * 0.5, H * 0.28), H * 0.27, (18, 18, 18), largo=1.0, font=f)
    _scritta(im, targa, (W * 0.5, H * 0.71), H * 0.31, (18, 18, 18), largo=1.05, font=f)

    def scudo(cx, cy, r):
        return [(cx - r, cy - r), (cx + r, cy - r), (cx + r, cy + r * 0.2), (cx + r * 0.55, cy + r * 0.85), (cx, cy + r * 1.2), (cx - r * 0.55, cy + r * 0.85), (cx - r, cy + r * 0.2)]
    cx, cy, r = W * 0.18, H * 0.27, H * 0.115
    d.polygon(scudo(cx, cy, r), fill=(206, 20, 24))
    d.rectangle([cx - r * 0.62, cy - r * 0.18, cx + r * 0.62, cy + r * 0.22], fill=(245, 245, 245))
    d.rectangle([cx - r * 0.20, cy - r * 0.60, cx + r * 0.20, cy + r * 0.64], fill=(245, 245, 245))
    cx = W * 0.82
    d.polygon(scudo(cx, cy, r), fill=(28, 70, 160))
    d.polygon([(cx - r, cy - r), (cx, cy - r), (cx, cy + r * 1.2), (cx - r * 0.55, cy + r * 0.85), (cx - r, cy + r * 0.2)], fill=(206, 20, 24))
    incolla("targa", im)

    for z, c in (("bianco", BIANCO), ("rosso", ROSSO), ("nero", NERO)):
        incolla(z, _riquadro(z, 1, c)[0])
    tutto.save(percorso, quality=90, subsampling=0)


def atlante_piccolo(percorso, d):
    """Atlante degli altri veicoli: solo targa e targhette (le scritte grandi sono lettere vere, vedi pelle.py).
    d: targa, motore (due righe), silenziatore (due scritte), accento (colore), auto (targa lunga)."""
    global LATO
    tmp = Path(percorso).with_name("grande.jpg")
    atlante(tmp, d["targa"], d["motore"], d["silenziatore"], d["accento"])
    im = Image.open(tmp)
    t, s, m = (im.crop(ZONE[z]) for z in ("targa", "silenziatore", "motore"))
    LATO = 1024
    ZONE.clear()
    ZONE.update({"targa": (0, 0, 512, 402), "silenziatore": (0, 410, 512, 530), "motore": (520, 410, 776, 538), "bianco": (520, 0, 560, 40), "nero": (520, 50, 560, 90)})
    fuori = Image.new("RGB", (LATO, LATO), (20, 20, 22))
    fuori.paste(t, (0, 0))
    fuori.paste(s, (0, 410))
    fuori.paste(m, (520, 410))
    fuori.paste(BIANCO, ZONE["bianco"])
    if d.get("auto"):
        ZONE["targa_lunga"], ZONE["sponsor"] = (0, 560, 1000, 780), (0, 790, 1000, 1010)
        im = Image.new("RGB", (2000, 440), (238, 238, 235))
        dr = ImageDraw.Draw(im)
        dr.rounded_rectangle([10, 10, 1990, 430], radius=30, outline=(20, 20, 20), width=9)
        f = "InterDisplay-SemiBold.otf"
        _scritta(im, "TI", (560, 220), 250, (18, 18, 18), font=f)
        _scritta(im, d["targa"], (1260, 220), 250, (18, 18, 18), font=f)
        for cx, c in ((200, None), (1830, (28, 70, 160))):
            r, cy = 78, 205
            q = [(cx - r, cy - r), (cx + r, cy - r), (cx + r, cy + r * 0.2), (cx + r * 0.55, cy + r * 0.85), (cx, cy + r * 1.2), (cx - r * 0.55, cy + r * 0.85), (cx - r, cy + r * 0.2)]
            dr.polygon(q, fill=c or (206, 20, 24))
            if c is None:
                dr.rectangle([cx - r * 0.62, cy - r * 0.18, cx + r * 0.62, cy + r * 0.22], fill=(245, 245, 245))
                dr.rectangle([cx - r * 0.20, cy - r * 0.60, cx + r * 0.20, cy + r * 0.64], fill=(245, 245, 245))
            else:
                dr.polygon([(cx - r, cy - r), (cx, cy - r), (cx, cy + r * 1.2), (cx - r * 0.55, cy + r * 0.85), (cx - r, cy + r * 0.2)], fill=(206, 20, 24))
        fuori.paste(im.resize((1000, 220), Image.LANCZOS), (0, 560))
    fuori.save(percorso, quality=88, subsampling=0)


def strumento(percorso, nome="MRW SM 450"):
    """Schermo di partenza dello strumento: il gioco puo' sostituirlo (coordinate 0-1 su tutto il vetro)."""
    im = Image.new("RGB", (512, 288), (6, 9, 12))
    d = ImageDraw.Draw(im)
    f1, f2, f3 = _font(120, "InterDisplay-SemiBold.otf"), _font(30, "InterDisplay-SemiBold.otf"), _font(84, "InterDisplay-Bold.otf")
    for i in range(24):
        x = 22 + i * 19.6
        h = 12 + i * 1.3
        d.rectangle([x, 58 - h, x + 14, 58], fill=(38, 60, 66) if i > 3 else (190, 235, 240))
    d.text((300, 82), "0", (225, 240, 242), font=f1, anchor="ra")
    d.text((312, 172), "km/h", (130, 160, 166), font=f2)
    d.text((440, 96), "N", (70, 220, 110), font=f3, anchor="ma")
    d.text((22, 236), nome, (130, 160, 166), font=f2)
    d.text((490, 236), "12:00", (130, 160, 166), font=f2, anchor="ra")
    im.save(percorso, quality=90)


# ------------------------------------------------------------------ grane ripetibili (mappe normali)

def _rumore(n, celle, seme):
    """Rumore morbido ripetibile n x n."""
    g = np.random.default_rng(seme).random((celle, celle))
    t = np.arange(n) / n * celle
    i = t.astype(int)
    f = t - i
    f = f * f * (3 - 2 * f)
    a, b = i % celle, (i + 1) % celle
    r0 = g[a][:, a] * (1 - f) + g[a][:, b] * f
    r1 = g[b][:, a] * (1 - f) + g[b][:, b] * f
    return r0 * (1 - f)[:, None] + r1 * f[:, None]


def da_altezza(h, forza):
    dx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) * forza
    dy = (np.roll(h, 1, 0) - np.roll(h, -1, 0)) * forza         # verde verso l'alto dell'immagine
    n = np.stack([-dx, -dy, np.ones_like(h)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return Image.fromarray(np.round((n * 0.5 + 0.5) * 255).astype(np.uint8))


def _celle(n, punti, seme):
    """Distanza dal primo e dal secondo punto piu' vicino (disegno a cellule), ripetibile."""
    from scipy.spatial import cKDTree
    p = np.random.default_rng(seme).random((punti, 2))
    q = np.concatenate([p + [i, j] for i in (-1, 0, 1) for j in (-1, 0, 1)])
    y, x = np.meshgrid(np.arange(n) / n, np.arange(n) / n, indexing="ij")
    d, _ = cKDTree(q).query(np.stack([x.ravel(), y.ravel()], 1), k=2)
    return d[:, 0].reshape(n, n), d[:, 1].reshape(n, n)


def altezza_pelle(n=512, punti=1500, seme=3):
    a, b = _celle(n, punti, seme)
    s = math.sqrt(1 / punti)
    h = np.clip((b - a) / (0.34 * s), 0, 1)
    return h * h * (3 - 2 * h) * (0.75 + 0.25 * _rumore(n, 16, 5))


def grane(cartella):
    # plastica stampata: puntini irregolari finissimi (tessera di 3 cm)
    a, b = _celle(256, 900, 11)
    da_altezza(np.clip((b - a) * 30, 0, 1) * 0.8 + _rumore(256, 32, 4) * 0.4, 0.85).save(cartella / "grana_plastica.jpg", quality=88, subsampling=0)
    # sella: righe di puntini antiscivolo in rilievo (tessera di 2 cm con 4 x 4 puntini)
    n = 256
    y, x = np.meshgrid(np.arange(n) / n * 4, np.arange(n) / n * 4, indexing="ij")
    x = x + 0.5 * (np.floor(y) % 2)
    r = np.hypot((x % 1) - 0.5, (y % 1) - 0.5)
    h = np.clip((0.34 - r) / 0.14, 0, 1)
    da_altezza(h * h * (3 - 2 * h) + 0.10 * _rumore(n, 64, 8), 3.0).save(cartella / "grana_sella.jpg", quality=88, subsampling=0)
    # carbonio: trama diagonale (colore), tessera di 1.6 cm
    n = 64
    y, x = np.meshgrid(np.arange(n), np.arange(n), indexing="ij")
    c = ((x // 8 + y // 8) % 4 < 2).astype(float)
    t = np.where(c > 0, np.abs((x % 8) - 3.5), np.abs((y % 8) - 3.5)) / 4
    v = (26 + 34 * c * (1 - t * 0.5) + 10 * (1 - t)).astype(np.uint8)
    Image.fromarray(np.stack([v, v, v + 2], -1)).resize((128, 128), Image.LANCZOS).save(cartella / "carbonio.jpg", quality=90, subsampling=0)
