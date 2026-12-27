#!/usr/bin/env python3
"""NATURA: scarica le foto CC0 di Poly Haven e ne compone gli strati di anteprima/grafica/natura (rametti, erba, felci, cortecce).

    python3 -I tools/grafica/scarica_natura.py [cartella_di_lavoro]

Servono Python 3, Pillow e numpy (solo per rifare le texture: il gioco usa i file gia' pronti). Seme fisso: stesso risultato.
Ogni strato e' un quadrato di 512 punti (disegnato a 1024 e rimpicciolito); gli strati stanno in colonna in due immagini:
  colore.webp   RGB = colore (steso anche fuori dalle foglie: niente bordi neri)
  forma.webp    R, G = normale (verde = su), B = trasparenza
L'ordine degli strati e' STRATI, uguale a quello di anteprima/src/grafica/natura_texture.js.
"""
import json, math, os, subprocess, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

QUI = os.path.dirname(os.path.abspath(__file__))
USCITA = os.path.join(QUI, "../../anteprima/grafica/natura")
LAVORO = sys.argv[1] if len(sys.argv) > 1 else "/tmp/natura_foto"
os.makedirs(LAVORO, exist_ok=True)
os.makedirs(USCITA, exist_ok=True)
L, FINALE = 1024, 512

STRATI = ["castagno", "faggio", "betulla", "tiglio", "platano", "abete", "larice", "cipresso", "palma", "nocciolo", "alloro",
          "felci", "erba", "prato", "c_castagno", "c_faggio", "c_betulla", "c_platano", "c_abete", "c_palma"]


def foto(ident, mappa, misura="1k"):
    """Una mappa di un modello o di una texture di Poly Haven (tutto CC0)"""
    nome = os.path.join(LAVORO, f"{ident}_{mappa}_{misura}")
    if not os.path.exists(nome):
        curl = ["curl", "-sSf", "-A", "Mozilla/5.0"]
        d = json.loads(subprocess.run(curl + [f"https://api.polyhaven.com/files/{ident}"], capture_output=True, check=True).stdout)
        v = d[mappa][misura]
        subprocess.run(curl + ["-o", nome, (v.get("jpg") or v["png"])["url"]], check=True)
    return Image.open(nome)


def rgb(im): return np.asarray(im.convert("RGB"), np.float32) / 255
def grigio(im): return np.asarray(im.convert("L"), np.float32) / 255


def campiona(im, x, y):
    """Lettura bilineare di im (h, w, c) nei punti x, y (in pixel)"""
    h, w = im.shape[:2]
    x, y = np.clip(x, 0, w - 1.001), np.clip(y, 0, h - 1.001)
    i, j = x.astype(int), y.astype(int)
    a, b = (x - i)[..., None], (y - j)[..., None]
    return (im[j, i] * (1 - a) + im[j, i + 1] * a) * (1 - b) + (im[j + 1, i] * (1 - a) + im[j + 1, i + 1] * a) * b


def sfoca(im, r, giri=1):
    """Media mobile di raggio r (Pillow non sfoca le immagini a virgola mobile); 3 giri = quasi gaussiana"""
    r = max(1, int(r))
    for _ in range(giri):
        for asse in (0, 1):
            p = np.pad(im, [(r + 1, r) if i == asse else (0, 0) for i in range(im.ndim)], mode="edge").astype(np.float64)
            s = np.cumsum(p, asse)
            n = im.shape[asse]
            im = ((np.take(s, np.arange(2 * r + 1, 2 * r + 1 + n), asse) - np.take(s, np.arange(0, n), asse)) / (2 * r + 1)).astype(np.float32)
    return im


# --- Foglie ---------------------------------------------------------------------------------------------------------
# Le foto danno la superficie vera (nervature, colore); la sagoma e' quella della specie. Una foto = base e punta della foglia
# (pixel a 1k); la larghezza si misura sulla trasparenza.
class FotoFoglia:
    def __init__(self, ident, base, punta, largo):
        self.c = rgb(foto(ident, "Diffuse"))
        self.base, self.asse = np.array(base, float), np.array(punta, float) - np.array(base, float)
        self.lung = np.hypot(*self.asse)
        self.asse /= self.lung
        self.lato = np.array([-self.asse[1], self.asse[0]])
        a = grigio(foto(ident, "Alpha"))[..., None]
        t = np.linspace(0, 1, 60)
        mezza = np.zeros(60)
        for k, v in enumerate(t):
            d = np.arange(0, largo, 1.0)
            quanto = []
            for s in (1, -1):
                p = self.base + self.asse * v * self.lung + (self.lato * s)[None] * d[:, None]
                fuori = np.where(campiona(a, p[:, 0], p[:, 1])[:, 0] < 0.5)[0]
                quanto.append(d[fuori[0]] if len(fuori) else largo)
            mezza[k] = min(quanto)
        mezza = np.array([np.median(mezza[max(0, k - 3):k + 4]) for k in range(60)])
        self.t, self.mezza = t, np.maximum(mezza * 0.9, 2)

    def colore(self, t, v):
        """t lungo la foglia 0-1, v = -1..1 attraverso"""
        m = np.interp(t, self.t, self.mezza)
        p = self.base + self.asse * (t * self.lung)[..., None] + self.lato * (v * m)[..., None]
        return campiona(self.c, p[..., 0], p[..., 1])


def sagoma(tipo, t):
    """Mezza larghezza (rispetto alla lunghezza) lungo la foglia; t = 0 al picciolo"""
    t = np.clip(t, 0, 1)
    dente = lambda n, q: 1 - q * ((t * n) % 1.0)
    if tipo == "castagno": return 0.155 * np.sin(np.pi * t ** 0.85) ** 0.75 * dente(17, 0.2)
    if tipo == "faggio": return 0.29 * np.sin(np.pi * t ** 0.9) ** 0.8 * dente(9, 0.05)
    if tipo == "betulla": return 0.36 * np.sin(np.pi * t ** 0.62) ** 1.0 * dente(12, 0.13)
    if tipo == "tiglio": return 0.45 * np.sin(np.pi * np.clip(t * 0.93 + 0.07, 0, 1) ** 0.6) ** 0.8 * dente(16, 0.07)
    if tipo == "nocciolo": return 0.41 * np.sin(np.pi * t ** 0.95) ** 0.6 * dente(13, 0.12)
    return 0.19 * np.sin(np.pi * t ** 0.92) ** 0.8     # alloro, lauroceraso: bordo liscio


def foglia(tipo, sorgente, lung, meta):
    """Disegna una foglia in piedi (picciolo in basso) -> colore, trasparenza, lato (-1..1: per la piega)"""
    n = int(lung)
    y, x = np.mgrid[0:n, 0:n].astype(np.float32)
    t, u = 1 - (y + 0.5) / n, (x + 0.5) / n - 0.5
    if tipo == "platano":        # palmata a cinque lobi
        r, ang = np.hypot(u, t - 0.3), np.arctan2(u, t - 0.3)
        orlo = np.zeros_like(r)
        for a, q in ((0, 0.68), (0.95, 0.56), (-0.95, 0.56), (1.95, 0.36), (-1.95, 0.36)):
            orlo = np.maximum(orlo, q * np.clip(1 - np.abs((ang - a) / 0.62) ** 1.35, 0, 1) ** 0.7)
        orlo = np.maximum(orlo, 0.27) * (1 - 0.1 * ((ang * 7) % 1.0))
        dist = (orlo - r) * n
        v = np.clip(np.sin(ang * 3.2) * r / np.maximum(orlo, 0.05), -1, 1)
        col = sorgente.colore(np.clip(0.25 + 0.6 * r / np.maximum(orlo, 0.05), 0, 1), v)
        nerv = np.min([np.abs(np.sin(ang - a)) * r + (np.cos(ang - a) < 0) for a in (0, 0.95, -0.95, 1.95, -1.95)], axis=0)
        col = col * (1 + 0.35 * np.exp(-(nerv * n / 1.6) ** 2))[..., None]
        lato = np.sign(u) * np.minimum(1, np.abs(u) * 6)
    else:
        m = sagoma(tipo, t)
        dist = (m - np.abs(u)) * n
        v = np.clip(u / np.maximum(m, 0.004), -1, 1)
        col = sorgente.colore(np.clip(t, 0.02, 0.98), v * 0.95)
        lato = np.sign(u) * np.minimum(1, np.abs(u) * n / 3)
    alfa = np.clip(dist + 0.5, 0, 1)
    alfa = np.maximum(alfa, np.clip(1.6 - np.abs(u) * n, 0, 1) * (t < 0.3))        # picciolo
    media = (col * alfa[..., None]).sum((0, 1)) / alfa.sum()
    col = np.clip(col / np.maximum(media, 0.02), 0.45, 1.9) * np.array(meta) / 255
    return col, alfa, lato


# --- Tela: colore, trasparenza e pendenza (per la normale) ------------------------------------------------------------
class Tela:
    def __init__(self, fondo):
        self.c = np.ones((L, L, 3), np.float32) * np.array(fondo, np.float32) / 255
        self.a = np.zeros((L, L), np.float32)
        self.n = np.zeros((L, L, 2), np.float32)

    def incolla(self, col, alfa, lato, x, y, ang, luce, tilt, ombra=0.62, piega=0.35):
        """Mette un pezzo (picciolo in basso al centro) con la base in x, y, girato di ang (0 = verso l'alto, + = a destra)"""
        h, w = alfa.shape
        r = int(math.hypot(h, w)) + 6
        x0, y0, x1, y1 = max(0, int(x) - r), max(0, int(y) - r), min(L, int(x) + r), min(L, int(y) + r)
        if x1 <= x0 or y1 <= y0: return
        gy, gx = np.mgrid[y0:y1, x0:x1].astype(np.float32)
        dx, dy = gx - x, gy - y
        co, si = math.cos(ang), math.sin(ang)
        lx, ly = dx * co + dy * si + w / 2, -dx * si + dy * co + h - 1        # nello spazio del pezzo
        dentro = (lx >= 0) & (lx < w - 1) & (ly >= 0) & (ly < h - 1)
        tutto = np.dstack([col, alfa, lato])
        q = campiona(tutto, lx, ly) * dentro[..., None]
        al = q[..., 3:4]
        # ombra del pezzo su quello che c'e' sotto
        if ombra < 1:
            om = Image.fromarray((al[..., 0] * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(7))
            om = np.roll(np.asarray(om, np.float32) / 255, (6, 3), (0, 1))[..., None]
            self.c[y0:y1, x0:x1] *= 1 - om * (1 - ombra)
        self.c[y0:y1, x0:x1] = self.c[y0:y1, x0:x1] * (1 - al) + q[..., :3] * luce * al
        lt = q[..., 4:5]
        nn = np.array(tilt)[None, None] + lt * piega * np.array([co, -si])[None, None]
        self.n[y0:y1, x0:x1] = self.n[y0:y1, x0:x1] * (1 - al) + nn * al
        self.a[y0:y1, x0:x1] = np.maximum(self.a[y0:y1, x0:x1], al[..., 0])

    def ramo(self, punti, r0, r1, colore):
        im, d = Image.new("L", (L * 2, L * 2), 0), None
        d = ImageDraw.Draw(im)
        n = len(punti)
        for i in range(n - 1):
            r = (r0 + (r1 - r0) * i / (n - 1)) * 2
            (ax, ay), (bx, by) = punti[i], punti[i + 1]
            d.line((ax * 2, ay * 2, bx * 2, by * 2), fill=255, width=max(2, int(r * 2)))
            d.ellipse((bx * 2 - r, by * 2 - r, bx * 2 + r, by * 2 + r), fill=255)
        m = np.asarray(im.resize((L, L), Image.LANCZOS), np.float32)[..., None] / 255
        rumore = 0.8 + RND.random((L, L, 1)).astype(np.float32) * 0.4
        self.c = self.c * (1 - m) + np.array(colore, np.float32) / 255 * rumore * m
        self.n *= 1 - m
        self.a = np.maximum(self.a, m[..., 0])

    def finita(self):
        # il colore si stende fuori dalle foglie (mipmap senza bordi)
        c, a = self.c * self.a[..., None], self.a.copy()
        out, peso = c.copy(), a.copy()
        for r in (4, 16, 60, 200):
            k, p = sfoca(c, r), sfoca(a, r)
            manca = np.clip(1 - peso, 0, 1)
            g = np.clip(p * 40, 0, 1) * manca
            out += k / np.maximum(p, 1e-4)[..., None] * g[..., None]
            peso += g
        out /= np.maximum(peso, 1e-3)[..., None]
        # rilievo delle nervature dalla luminosita'
        lum = sfoca(out.mean(2), 1, 2)
        gx, gy = np.gradient(lum)[1], np.gradient(lum)[0]
        n = self.n + np.dstack([-gx, gy]) * 2.5
        return out, n, self.a


RND = np.random.default_rng(2196)


def rnd(a=0.0, b=1.0): return a + (b - a) * float(RND.random())


def curva(x, y, ang, lung, piega, n=14):
    p = [(x, y)]
    for i in range(n):
        ang += piega / n + rnd(-0.05, 0.05)
        x += math.sin(ang) * lung / n
        y -= math.cos(ang) * lung / n
        p.append((x, y))
    return p, ang


def rametto(tipo, sorgenti, tinta, lung_foglia, laterali, apertura, passo, legno, chiari=0.22, cadente=0.0):
    """Un ramo intero: asse, rametti laterali alternati, foglie alternate lungo tutti"""
    tela = Tela(tinta)
    foglie = []
    pronte = [foglia(tipo, s, lung_foglia, [c * rnd(0.92, 1.08) for c in tinta]) for s in sorgenti for _ in range(2)]
    asse, fine = curva(512, 1020, rnd(-0.06, 0.06), 860 - lung_foglia * 0.6, rnd(-0.25, 0.25), 22)
    rami = [(asse, 5.0, 1.6)]
    for k in range(laterali):
        q = 0.14 + 0.78 * k / max(1, laterali - 1)
        i = int(q * 21)
        x, y = asse[i]
        verso = 1 if k % 2 else -1
        lun = (430 * (1 - q) ** 0.65 + 90) * rnd(0.85, 1.1)
        p, _ = curva(x, y, verso * (apertura * rnd(0.85, 1.15) - q * 0.25), lun, -verso * rnd(0.1, 0.4) * (1 - cadente) + verso * cadente * 0.9, 12)
        rami.append((p, 2.8, 1.1))
        if lun > 300 and laterali > 6:
            for m in (4, 7):
                p2, _ = curva(p[m][0], p[m][1], verso * apertura + (0.65 if m == 4 else -0.65), lun * 0.42, 0.1, 8)
                rami.append((p2, 1.8, 0.9))
    for p, r0, r1 in rami:
        tela.ramo(p, r0, r1, legno)
        totale = sum(math.dist(p[i], p[i + 1]) for i in range(len(p) - 1))
        n = max(2, int(totale / passo))
        for j in range(n + 1):
            q = (0.2 + 0.8 * j / n) * (len(p) - 1)
            i = min(int(q), len(p) - 2)
            x = p[i][0] + (p[i + 1][0] - p[i][0]) * (q - i)
            y = p[i][1] + (p[i + 1][1] - p[i][1]) * (q - i)
            dir_ = math.atan2(p[i + 1][0] - p[i][0], -(p[i + 1][1] - p[i][1]))
            lato = 1 if j % 2 else -1
            a = dir_ + (0 if j == n else lato * rnd(0.6, 1.15)) + rnd(-0.15, 0.15)
            foglie.append((x, y, a, rnd(0.72, 1.08)))
    RND.shuffle(foglie)
    for k, (x, y, a, s) in enumerate(foglie):
        col, al, lt = pronte[k % len(pronte)]
        if s < 0.97:
            m = max(8, int(al.shape[0] * s))
            q = np.dstack([np.asarray(Image.fromarray(v.astype(np.float32)).resize((m, m), Image.BILINEAR)) for v in (col[..., 0], col[..., 1], col[..., 2], al, lt)])
            col, al, lt = q[..., :3], q[..., 3], q[..., 4]
        # le foglie sotto (messe prima) sono in ombra, quelle sopra prendono luce
        luce = 0.72 + 0.36 * k / len(foglie) + rnd(-chiari, chiari) * 0.6
        tinge = np.array([1 + rnd(-0.07, 0.12), 1, 1 + rnd(-0.12, 0.04)], np.float32)
        tela.incolla(col * tinge, al, lt, x, y, a, luce, (rnd(-0.35, 0.35), rnd(-0.35, 0.35)))
    return tela.finita()


def ritaglio(ident, mc, ma, box, misura="1k"):
    k = {"1k": 1, "2k": 2, "4k": 4}[misura]
    b = [v * k for v in box]
    c, a = rgb(foto(ident, mc, misura).crop(b)), grigio(foto(ident, ma, misura).convert("L").crop(b))
    return c, a


def ridimensiona(c, a, s):
    w, h = max(4, int(a.shape[1] * s)), max(4, int(a.shape[0] * s))
    q = [np.asarray(Image.fromarray(v.astype(np.float32)).resize((w, h), Image.LANCZOS)) for v in (c[..., 0], c[..., 1], c[..., 2], a)]
    return np.clip(np.dstack(q[:3]), 0, 1), np.clip(q[3], 0, 1)


def abete():
    # rametti fotografati di abete rosso (fir_tree_01), montati lungo un ramo piatto
    tela = Tela((62, 78, 42))
    pezzi = [ritaglio("fir_tree_01", "twig_diff", "twig_alpha", b, "2k") for b in ((324, 416, 652, 796), (660, 476, 972, 848), (672, 52, 956, 376), (200, 56, 424, 320))]
    asse, _ = curva(512, 1020, 0.02, 720, 0.08, 20)
    tela.ramo(asse, 7, 3, (74, 58, 42))
    posti = []
    for k in range(26):
        q = 0.1 + 0.86 * k / 25
        i = int(q * 20)
        posti.append((asse[i], (1 if k % 2 else -1) * (0.95 - q * 0.45 + rnd(-0.1, 0.1)), (0.62 * (1 - q) ** 0.6 + 0.3) * rnd(0.85, 1.1) * min(1, 0.6 + q * 3)))
    posti.append((asse[-2], 0.0, 0.62))
    for k, (p, a, s) in enumerate(posti):
        c, al = pezzi[k % 4]
        c, al = ridimensiona(c, al, s * 0.72)
        al = al * (c[..., 1] > c[..., 0] * 0.98)      # via i pezzi di corteccia finiti nel ritaglio
        c = np.clip(c * np.array([1.25, 1.35, 1.2]), 0, 1)
        tela.incolla(c, np.clip(al * 1.3, 0, 1), np.zeros_like(al), p[0], p[1], a, 0.75 + 0.4 * k / 27, (rnd(-0.3, 0.3), rnd(-0.3, 0.3)), 0.8)
    return tela.finita()


def aghi(tela, segmenti, colore, spesso, sfuma=0.35):
    """Tanti trattini (x, y, ang, lung) disegnati a strati, dal piu' scuro al piu' chiaro"""
    gruppi = 5
    for g in range(gruppi):
        im = Image.new("L", (L * 2, L * 2), 0)
        d = ImageDraw.Draw(im)
        for x, y, a, l in segmenti[g::gruppi]:
            d.line((x * 2, y * 2, (x + math.sin(a) * l) * 2, (y - math.cos(a) * l) * 2), fill=255, width=spesso)
        m = np.asarray(im.resize((L, L), Image.LANCZOS), np.float32)[..., None] / 255
        t = (1 - sfuma) + sfuma * 1.7 * g / (gruppi - 1)
        rum = 0.88 + RND.random((L // 8, L // 8)).astype(np.float32) * 0.24
        rum = np.asarray(Image.fromarray(rum).resize((L, L), Image.BICUBIC))[..., None]
        tela.c = tela.c * (1 - m) + np.array(colore, np.float32) / 255 * t * rum * m
        tela.n = tela.n * (1 - m) + np.array([rnd(-0.4, 0.4), rnd(-0.4, 0.4)]) * m
        tela.a = np.maximum(tela.a, m[..., 0])


def larice():
    tela = Tela((104, 124, 62))
    rami = []
    asse, _ = curva(512, 1020, 0.0, 880, 0.12, 24)
    rami.append(asse)
    for k in range(15):
        q = 0.06 + 0.85 * k / 14
        x, y = asse[int(q * 24)]
        v = 1 if k % 2 else -1
        rami.append(curva(x, y, v * rnd(0.8, 1.1), 420 * (1 - q) ** 0.6 + 70, -v * 0.35, 12)[0])
    seg = []
    for i, p in enumerate(rami):
        tela.ramo(p, 4.5 if i == 0 else 2.6, 1.4, (112, 88, 62))
        for j in range(len(p) - 1):
            for q in (0, 0.33, 0.66):
                x, y = p[j][0] + (p[j + 1][0] - p[j][0]) * q, p[j][1] + (p[j + 1][1] - p[j][1]) * q
                for _ in range(26):
                    seg.append((x + rnd(-3, 3), y + rnd(-3, 3), rnd(0, 6.283), rnd(20, 42)))
    RND.shuffle(seg)
    aghi(tela, seg, (100, 122, 62), 4)
    return tela.finita()


def cipresso():
    # una fronda squamosa disegnata, poi montata in tante copie rivolte in su, dal fondo (scure) al davanti (chiare)
    pezzo, seg = Tela((48, 66, 38)), []

    def cresci(x, y, a, l, livello):
        n = max(4, int(l / 20))
        for i in range(n):
            x2, y2 = x + math.sin(a) * l / n, y - math.cos(a) * l / n
            for _ in range(3):
                seg.append((x + rnd(-4, 4), y + rnd(-4, 4), a + rnd(-0.5, 0.5), rnd(18, 32)))
            if livello < 2 and i > 0:
                cresci(x2, y2, a + (1 if i % 2 else -1) * rnd(0.45, 0.7), l * (0.5 if livello == 0 else 0.4) * (1 - 0.88 * i / n), livello + 1)
            a += rnd(-0.05, 0.05)
            x, y = x2, y2

    cresci(512, 1015, 0, 840, 0)
    RND.shuffle(seg)
    aghi(pezzo, seg, (62, 88, 48), 13, 0.45)
    y0, y1, x0, x1 = 60, 1020, 190, 834
    c, al = pezzo.c[y0:y1, x0:x1], pezzo.a[y0:y1, x0:x1]
    tela = Tela((40, 56, 32))
    copie = 46
    for k in range(copie):
        q = k / (copie - 1)
        alto = 1015 - (k * 0.618 % 1) * 640                       # base
        largo = 250 * (1 - (1015 - alto) / 900) + 30
        x = 512 + rnd(-1, 1) * largo
        ck, ak = ridimensiona(c, al, rnd(0.34, 0.46))
        tela.incolla(ck, ak, np.zeros_like(ak), x, alto, (x - 512) / 620 + rnd(-0.15, 0.15), 0.55 + 0.6 * q, (rnd(-0.4, 0.4), rnd(-0.3, 0.3)), 0.6)
    return tela.finita()


def palma():
    # foglia a ventaglio (Trachycarpus, la palma del lungolago): segmenti stretti attorno alla punta del gambo
    tela = Tela((66, 90, 44))
    tela.ramo([(512, 1022), (508, 820), (512, 600)], 9, 6, (96, 112, 60))
    n = 44
    ordine = list(range(n))
    RND.shuffle(ordine)
    for k in ordine:
        a = (k / (n - 1) - 0.5) * 2 * 2.35 + rnd(-0.03, 0.03)
        lung = int((500 - 90 * abs(a) / 2.35) * rnd(0.9, 1.04))
        w = 46
        y, x = np.mgrid[0:lung, 0:w].astype(np.float32)
        t, u = 1 - y / lung, (x - w / 2 + 0.5)
        m = 17 * np.minimum(1, t * 2.2 + 0.05) * np.clip((1 - t) * 2.4, 0, 1) ** 0.75
        al = np.clip(m - np.abs(u) + 0.5, 0, 1)
        righe = 0.88 + 0.16 * np.cos(u * 1.9) + 0.25 * np.exp(-(u / 1.5) ** 2)
        secco = np.clip((t - 0.9) * 7, 0, 1)[..., None]
        col = (np.array([70, 98, 44]) * (1 - secco) + np.array([150, 132, 84]) * secco) / 255 * (righe * rnd(0.8, 1.15))[..., None]
        tela.incolla(col, al, np.sign(u) * np.minimum(1, np.abs(u) / 4), 512, 604, a, 1.0, (math.sin(a) * 0.25, math.cos(a) * 0.25), 0.8, 0.5)
    return tela.finita()


def felci():
    tela = Tela((74, 100, 44))
    for i, b in enumerate(((88, 116, 240, 972), (320, 24, 468, 784), (732, 112, 856, 916), (524, 524, 692, 988))):
        c, a = ritaglio("fern_02", "Diffuse", "Alpha", b)
        c, a = ridimensiona(c, a, 1000 / a.shape[0])
        if a.shape[1] > 250: c, a = ridimensiona(c, a, 250 / a.shape[1])
        lt = np.sign(np.arange(a.shape[1]) - a.shape[1] / 2)[None].repeat(a.shape[0], 0).astype(np.float32)
        tela.incolla(np.clip(c * 1.15, 0, 1), a, lt, 128 + 256 * i, 1020, 0, 1.0, (0, 0), 1)
    return tela.finita()


def filo(x, alto, largo, piega, colore, luce):
    """Un filo d'erba: striscia curva che si stringe, con la nervatura piu' chiara -> poligono e colore"""
    return dict(x=x, alto=alto, largo=largo, piega=piega, colore=colore, luce=luce)


def disegna_fili(tela, fili):
    gy, gx = np.mgrid[0:L, 0:L].astype(np.float32)
    for f in fili:
        t = np.clip((L - 1 - gy) / f["alto"], 0, 1.2)
        cx = f["x"] + f["piega"] * t ** 2.1
        m = f["largo"] * np.clip(1 - t, 0, 1) ** 0.6 * (0.7 + 0.6 * np.minimum(t * 3, 1))
        u = gx - cx
        x0, x1 = int(max(0, min(f["x"], f["x"] + f["piega"]) - f["largo"] * 2)), int(min(L, max(f["x"], f["x"] + f["piega"]) + f["largo"] * 2 + 1))
        y0 = int(max(0, L - f["alto"] - 2))
        if x1 <= x0: continue
        s = (slice(y0, L), slice(x0, x1))
        al = (np.clip(m - np.abs(u) + 0.5, 0, 1) * (t < 1))[s][..., None]
        riga = (0.86 + 0.3 * np.exp(-(u / 1.6) ** 2) + 0.1 * np.cos(u * 1.6))[s]
        ombra = (0.42 + 0.68 * np.minimum(1, t * 1.5))[s]           # il piede sta in ombra
        col = np.array(f["colore"], np.float32) / 255 * (riga * ombra * f["luce"])[..., None]
        secca = np.clip((t[s] - 0.86) * 5, 0, 1)[..., None] * 0.6
        col = col * (1 - secca) + np.array([168, 152, 92]) / 255 * secca * f["luce"]
        tela.c[s] = tela.c[s] * (1 - al) + col * al
        nn = np.dstack([np.sign(u[s]) * 0.3 + f["piega"] / 500, np.full(u[s].shape, 0.15)])
        tela.n[s] = tela.n[s] * (1 - al) + nn * al
        tela.a[s] = np.maximum(tela.a[s], al[..., 0])


VERDI = [(98, 122, 50), (84, 110, 44), (112, 130, 58), (92, 112, 52), (128, 134, 70)]


def fili_a_caso(n, alto, largo, bordo=0.75):
    r = []
    for k in range(n):
        x = rnd(110, L - 110)
        d = abs(x - 512) / 512
        a = (alto[0] + (alto[1] - alto[0]) * rnd()) * (1 - bordo * d * d)
        r.append(filo(x, a, rnd(*largo), (x - 512) * 0.35 + rnd(-150, 150), VERDI[int(rnd(0, 4.99))], (0.68 + 0.42 * k / n) * rnd(0.88, 1.1)))
    return r


def erba():
    tela = Tela((92, 114, 50))
    disegna_fili(tela, fili_a_caso(120, (320, 960), (6, 13)))
    return tela.finita()


def prato():
    # erbe alte con spighe e fiori di campo: margherite, ranuncoli (foto), centonchi viola
    tela = Tela((98, 116, 54))
    disegna_fili(tela, fili_a_caso(62, (260, 700), (5, 10)))
    seg = []
    for _ in range(9):
        x, alto, piega = rnd(200, 824), rnd(700, 990), rnd(-120, 120)
        p = [(x + piega * (i / 20) ** 2, L - alto * i / 20) for i in range(21)]
        tela.ramo(p, 2.6, 1.6, (140, 136, 84))
        for i in range(14, 20):
            for _ in range(16):
                seg.append((p[i][0] + rnd(-3, 3), p[i][1] + rnd(-18, 18), rnd(-0.7, 0.7), rnd(12, 26)))
    aghi(tela, seg, (168, 150, 100), 4)
    ran = [ritaglio("celandine_01", "Diffuse", "Alpha", b, "2k") for b in ((288, 760, 420, 892), (68, 844, 192, 980))]
    for k in range(11):
        x, y = 160 + 700 * ((k * 0.618) % 1), rnd(150, 520)
        tela.ramo([(512 + (x - 512) * 0.6, L), (x - 8, (y + L) / 2), (x, y)], 2.4, 1.8, (96, 120, 56))
        if k % 3 == 0:
            c, a = ridimensiona(*ran[k % 2], 0.24)
            tela.incolla(c, a, np.zeros_like(a), x, y + a.shape[0] / 2, rnd(-0.3, 0.3), 1.05, (0, 0.3), 0.9)
        else:      # margherita o fiordaliso: petali attorno a un bottone
            m = 66
            gy, gx = np.mgrid[0:m, 0:m].astype(np.float32) - m / 2
            r, an = np.hypot(gx, gy * 1.35), np.arctan2(gy, gx)
            petali = np.clip((27 * (0.8 + 0.2 * np.cos(an * 13)) - r) + 0.5, 0, 1)
            cuore = np.clip(8.5 - r, 0, 1)[..., None]
            base = np.array([226, 224, 214]) if k % 3 == 1 else np.array([148, 104, 176])
            col = base / 255 * (0.78 + 0.22 * np.clip(r / 22, 0, 1))[..., None] * (1 - cuore) + np.array([222, 176, 52]) / 255 * cuore
            tela.incolla(col, petali, np.zeros_like(petali), x, y + m / 2, rnd(-0.4, 0.4), 1.0, (0, 0.3), 0.9)
    return tela.finita()


# --- Cortecce: quadrati che si ripetono, colore e normale -------------------------------------------------------------
def ripetibile(im, asse):
    n = im.shape[asse]
    f = np.clip(np.abs(np.linspace(-1, 1, n)) * 4 - 3, 0, 1)      # pesa solo il bordo
    f = f.reshape([-1 if i == asse else 1 for i in range(im.ndim)])
    return im * (1 - f) + np.roll(im, n // 2, asse) * f


def corteccia(ident, media, contrasto=1.0, grigia=0.0, box=None):
    im, nm = foto(ident, "Diffuse", "1k").convert("RGB"), foto(ident, "nor_gl", "1k").convert("RGB")
    if box: im, nm = im.crop(box), nm.crop(box)
    c, n = rgb(im.resize((L, L), Image.LANCZOS)), rgb(nm.resize((L, L), Image.LANCZOS))[..., :2] * 2 - 1
    c, n = [ripetibile(ripetibile(v, 0), 1) for v in (c, n)]
    # via le macchie grandi di colore (muschio, luce): resta la trama
    fondo = sfoca(np.tile(c, (3, 3, 1)), 130)[L:2 * L, L:2 * L]
    r = c / np.maximum(fondo, 0.03)
    g = r.mean(2, keepdims=True)
    r = r * (1 - grigia) + g * grigia
    c = np.clip(np.power(np.clip(r, 0.2, 2.4), contrasto) * np.array(media) / 255, 0, 1)
    return c, n, np.ones((L, L), np.float32)


def betulla_corteccia():
    base, n, a = corteccia("sakura_bark", (196, 190, 178), 0.45, 0.9)
    im = Image.new("L", (L, L), 0)
    d = ImageDraw.Draw(im)
    for _ in range(210):            # lenticelle: tratti orizzontali scuri
        x, y, w, h = rnd(0, L), rnd(0, L), rnd(14, 110) * rnd(0.3, 1), rnd(2, 7)
        for ox in (-L, 0, L):
            for oy in (-L, 0, L): d.ellipse((x + ox - w, y + oy - h, x + ox + w, y + oy + h), fill=int(rnd(120, 230)))
    for _ in range(5):              # cicatrici nere dei rami
        x, y, s = rnd(150, L - 150), rnd(120, L - 120), rnd(34, 62)
        d.polygon([(x - s * 1.6, y + s * 0.5), (x, y - s * 0.7), (x + s * 1.6, y + s * 0.5), (x, y + s * 0.15)], fill=235)
    m = np.asarray(im.filter(ImageFilter.GaussianBlur(1.6)), np.float32)[..., None] / 255
    m = np.clip(m * (0.75 + 0.5 * RND.random((L, L, 1))), 0, 1)
    return base * (1 - m) + np.array([44, 38, 34]) / 255 * m, n, a


def fai():
    A = FotoFoglia("shrub_01", (580, 356), (570, 24), 150)
    B = FotoFoglia("shrub_01", (361, 763), (336, 410), 160)
    C = FotoFoglia("shrub_01", (815, 700), (856, 400), 130)
    D = FotoFoglia("shrub_03", (180, 598), (166, 318), 170)
    E_ = FotoFoglia("shrub_03", (621, 868), (592, 612), 170)
    legno = (92, 74, 56)
    r = {
        "castagno": rametto("castagno", [A, B, C], (84, 108, 46), 200, 9, 0.85, 34, legno),
        "faggio": rametto("faggio", [A, C, B], (78, 106, 46), 118, 12, 0.8, 30, (98, 86, 74)),
        "betulla": rametto("betulla", [B, C], (98, 122, 54), 82, 13, 0.6, 27, (84, 60, 50), 0.25, 0.35),
        "tiglio": rametto("tiglio", [D, E_], (86, 114, 50), 140, 10, 0.85, 40, legno),
        "platano": rametto("platano", [B, D], (96, 118, 56), 180, 9, 0.85, 50, (110, 98, 78)),
        "abete": abete(), "larice": larice(), "cipresso": cipresso(), "palma": palma(),
        "nocciolo": rametto("nocciolo", [B, D, A], (90, 118, 50), 150, 9, 0.8, 42, (104, 84, 62)),
        "alloro": rametto("alloro", [A, C], (58, 86, 40), 150, 11, 0.7, 28, (84, 78, 50), 0.3),
        "felci": felci(), "erba": erba(), "prato": prato(),
        "c_castagno": corteccia("bark_brown_02", (104, 92, 78), 1.15, 0.6),
        "c_faggio": corteccia("palm_bark", (128, 124, 116), 0.8, 0.6),
        "c_betulla": betulla_corteccia(),
        "c_platano": corteccia("japanese_zelkova_bark", (146, 134, 112), 1.0, 0.25),
        "c_abete": corteccia("pine_bark", (104, 82, 66), 0.9, 0.4),
        "c_palma": corteccia("palm_tree_bark", (112, 94, 72), 1.2, 0.5),
    }
    col, forma = Image.new("RGB", (FINALE, FINALE * len(STRATI))), Image.new("RGB", (FINALE, FINALE * len(STRATI)))
    for k, nome in enumerate(STRATI):
        c, n, a = r[nome]
        q = np.clip(np.sqrt((n ** 2).sum(2, keepdims=True)), 1, None)
        n = n / q * 0.97 * 0.5 + 0.5
        # il bordo trasparente non tocca mai l'orlo dello strato (tranne il piede: li' ci sta il ramo)
        if not nome.startswith("c_"):
            a = a.copy(); a[:3] = 0; a[:, :3] = 0; a[:, -3:] = 0
        f = np.dstack([n, a])
        ic = Image.fromarray((np.clip(c, 0, 1) * 255).astype(np.uint8)).resize((FINALE, FINALE), Image.LANCZOS)
        iff = Image.fromarray((np.clip(f, 0, 1) * 255).astype(np.uint8)).resize((FINALE, FINALE), Image.LANCZOS)
        col.paste(ic, (0, FINALE * k))
        forma.paste(iff, (0, FINALE * k))
        print(nome, "copertura %.2f" % float((a > 0.5).mean()))
    col.save(os.path.join(USCITA, "colore.webp"), quality=90, method=6)
    forma.save(os.path.join(USCITA, "forma.webp"), quality=92, method=6)
    return col, forma


if __name__ == "__main__":
    col, forma = fai()
    if os.environ.get("ANTEPRIMA"):       # foglio di controllo: strati su fondo azzurro
        n = len(STRATI)
        foglio = Image.new("RGB", (5 * 400, ((n + 4) // 5) * 400), (150, 180, 210))
        for k in range(n):
            b = (0, FINALE * k, FINALE, FINALE * (k + 1))
            foglio.paste(col.crop(b).resize((396, 396)), ((k % 5) * 400, k // 5 * 400), forma.crop(b).split()[2].resize((396, 396)))
        foglio.save(os.environ["ANTEPRIMA"], quality=92)
