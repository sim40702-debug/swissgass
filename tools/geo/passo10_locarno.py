# PASSO 10 - Dettaglio reale di Locarno (solo la citta': il resto del Ticino resta com'e')
#
# Legge i dati della regione gia' pronti (anteprima/dati, dal passo 7 o dal pacchetto regione_R_2696_1106.tar.gz) e
# aggiunge quello che li' manca, confrontandolo con i dati veri:
#   swissALTI3D 2 m         quota vera delle strade, delle piazze e delle vie pedonali
#   swissSURFACE3D 0,5 m    altezza vera di gronde, colmi e torri; alberi del lungolago
#   SWISSIMAGE (WMS)        colore vero dei tetti
#   OpenStreetMap           piazze, vie pedonali, moli, panchine, fontane, dissuasori, siepi, edifici a relazione
# Scrive UN file: anteprima/locarno/locarno.json (sta nella repository: e' piccolo e il gioco lo legge solo quando la
# regione caricata contiene Locarno). Coordinate: decimetri rispetto a ORIGINE (x = est, z = verso sud); quote in cm.
#
# Uso:  python passo10_locarno.py            (dopo aver messo i dati della regione in anteprima/dati)
#       python passo10_locarno.py --di-nuovo (riscarica anche OpenStreetMap)

import json
import math
import sys

import numpy as np
import rasterio
import requests
import shapely
from rasterio.features import shapes
from rasterio.merge import merge
from rasterio.transform import Affine
from scipy import ndimage
from shapely import STRtree
from shapely.geometry import LineString, Point, Polygon, box, shape
from shapely.ops import nearest_points, unary_union

import config
import utilita
from passo7_esporta_anteprima import TIPI_CHIESA, altezza_edificio, poligono_osm

DATI = config.CARTELLA_SCRIPT.parent.parent / "anteprima" / "dati"
USCITA = config.CARTELLA_SCRIPT.parent.parent / "anteprima" / "locarno" / "locarno.json"
CARTELLA = config.CARTELLA_DOWNLOAD / "locarno"

ORIGINE = (2_704_000, 1_114_000)
# Perimetro del dettaglio (metri da ORIGINE): centro, lungolago fino a Muralto/Rivapiana, prime salite verso Orselina.
PERIMETRO = [(300, -900), (420, -1000), (1700, -1000), (2050, -760), (2050, -300), (1800, 100), (1700, 800), (420, 800), (300, 680)]
SFUMA_M = 120             # verso il bordo le correzioni sfumano a zero: nessun gradino con i dati della regione
SOPRA_TERRENO_M = 0.2     # come il passo 7: l'asfalto sta 20 cm sopra il modello del terreno
STAC = "https://data.geo.admin.ch/api/stac/v0.9/collections/"
WMS = "https://wms.geo.admin.ch/"
AGENTE = "python-requests"      # nome generico: ai servizi non serve sapere chi chiede

FONDI = {"unhewn_cobblestone": "ciottoli", "cobblestone": "ciottoli", "sett": "porfido", "paving_stones": "lastre",
         "fine_gravel": "ghiaia", "gravel": "ghiaia", "compacted": "ghiaia"}


# --- Scaricamento ---------------------------------------------------------------------------------------------

def tasselli(raccolta, passo, sigla):
    # tasselli STAC che coprono il perimetro, solo l'anno piu' recente
    e0, n0 = ORIGINE
    x0, z0, x1, z1 = Polygon(PERIMETRO).bounds
    lon0, lat0, lon1, lat1 = utilita.area_in_wgs84((e0 + x0, e0 + x1, n0 - z1, n0 - z0))
    url = STAC + raccolta + "/items"
    parametri = {"bbox": f"{lon0},{lat0},{lon1},{lat1}", "limit": 100}
    migliori = {}
    while url:
        r = requests.get(url, params=parametri, timeout=120, headers={"User-Agent": AGENTE})
        r.raise_for_status()
        dati = r.json()
        for elemento in dati["features"]:
            chiave = elemento["id"].split("_")[-1]
            anno = int(elemento["id"].split("_")[-2])
            for nome, risorsa in elemento["assets"].items():
                if nome.endswith(".tif") and ("_" + passo + "_2056_") in nome:
                    if chiave not in migliori or migliori[chiave][0] < anno:
                        migliori[chiave] = (anno, nome, risorsa["href"])
        url = next((v["href"] for v in dati.get("links", []) if v.get("rel") == "next"), None)
        parametri = None
    percorsi = [CARTELLA / sigla / v[1] for v in migliori.values()]
    utilita.scarica_tanti([(v[2], p) for v, p in zip(migliori.values(), percorsi)], 6)
    print("   " + sigla + ": " + str(len(percorsi)) + " tasselli, anni " + str(sorted({v[0] for v in migliori.values()})))
    return percorsi


class Raster:
    # quote in coordinate locali, con interpolazione tra i punti
    def __init__(self, percorsi):
        aperti = [rasterio.open(p) for p in percorsi]
        mosaico, self.t = merge(aperti)
        self.a = mosaico[0].astype(np.float32)
        self.a[(self.a < -100) | (self.a > 5000)] = np.nan
        for d in aperti:
            d.close()

    def quota(self, x, z):
        c, r = ~self.t * (ORIGINE[0] + np.asarray(x, float), ORIGINE[1] - np.asarray(z, float))
        return ndimage.map_coordinates(self.a, [np.atleast_1d(r) - 0.5, np.atleast_1d(c) - 0.5], order=1, mode="nearest")


def foto(x0, z0, x1, z1):
    # SWISSIMAGE a 0,5 m dal servizio WMS (serve solo per il colore dei tetti: non finisce nel gioco)
    percorso = CARTELLA / f"foto_{x0}_{z0}_{x1}_{z1}.png"
    if not percorso.exists():
        e0, n0 = ORIGINE
        r = requests.get(WMS, timeout=180, headers={"User-Agent": AGENTE}, params={
            "SERVICE": "WMS", "REQUEST": "GetMap", "VERSION": "1.3.0", "LAYERS": "ch.swisstopo.swissimage", "CRS": "EPSG:2056",
            "STYLES": "", "FORMAT": "image/png", "BBOX": f"{e0 + x0},{n0 - z1},{e0 + x1},{n0 - z0}",
            "WIDTH": (x1 - x0) * 2, "HEIGHT": (z1 - z0) * 2})
        r.raise_for_status()
        if not r.headers.get("content-type", "").startswith("image/"):
            raise RuntimeError("WMS swisstopo: " + r.text[:200])
        percorso.parent.mkdir(parents=True, exist_ok=True)
        percorso.write_bytes(r.content)
    with rasterio.open(percorso) as f:
        return f.read()[:3]


def scarica_osm(di_nuovo):
    e0, n0 = ORIGINE
    x0, z0, x1, z1 = Polygon(PERIMETRO).bounds
    lon0, lat0, lon1, lat1 = utilita.area_in_wgs84((e0 + x0, e0 + x1, n0 - z1, n0 - z0))
    percorso = CARTELLA / "osm_locarno.json"
    if di_nuovo and percorso.exists():
        percorso.unlink()
    percorso.parent.mkdir(parents=True, exist_ok=True)
    query = f"""[out:json][timeout:180][bbox:{lat0},{lon0},{lat1},{lon1}];
(
  way["highway"~"^(pedestrian|footway)$"]; relation["highway"="pedestrian"];
  way["man_made"="pier"]; way["natural"="tree_row"]; node["natural"="tree"];
  way["barrier"~"^(hedge|fence|wall|handrail|guard_rail)$"]; node["barrier"="bollard"];
  node["amenity"~"^(bench|waste_basket|fountain|drinking_water)$"];
  relation["building"]; way["building"];
);
out geom;"""
    return utilita.chiedi_overpass(query, percorso)["elements"]


# --- Aiuti ------------------------------------------------------------------------------------------------------

def locale(lon, lat):
    e, n = utilita.DA_WGS84_A_LV95.transform(lon, lat)
    return e - ORIGINE[0], ORIGINE[1] - n


def punti_di(elemento):
    return [locale(p["lon"], p["lat"]) for p in elemento.get("geometry", [])]


def in_locale(forma_lv95):
    return shapely.transform(forma_lv95, lambda c: np.column_stack([c[:, 0] - ORIGINE[0], ORIGINE[1] - c[:, 1]]))


def dm(v):
    return int(round(v * 10))


def cm(v):
    return int(round(v * 100))


def liscia_lungo(valori, distanze, sigma):
    # media pesata (gaussiana) lungo la linea: toglie il rumore del modello senza spianare la pendenza
    v, d = np.asarray(valori, float), np.asarray(distanze, float)
    pesi = np.exp(-0.5 * ((d[:, None] - d[None, :]) / sigma) ** 2)
    # retta locale invece della media: ai capi di una strada in salita la media sposterebbe la quota
    s0 = pesi.sum(1)
    m = pesi @ d / s0
    q = pesi @ v / s0
    dd = d[None, :] - m[:, None]
    var = (pesi * dd * dd).sum(1)
    cov = (pesi * dd * (v[None, :] - q[:, None])).sum(1)
    k = np.where(var > 1e-6, cov / np.maximum(var, 1e-6), 0)
    return q + k * (d - m)


def profilo_vero(p, suolo, mezza):
    # quota del suolo lungo una linea [(x, z)]: mediana su cinque punti di traverso, poi lisciata su circa 6 m
    p = np.asarray(p, float)
    d = np.r_[0, np.cumsum(np.hypot(*np.diff(p, axis=0).T))]
    t = np.gradient(p, axis=0)
    t /= np.maximum(np.hypot(t[:, 0], t[:, 1]), 1e-9)[:, None]
    righe = [suolo.quota(p[:, 0] - t[:, 1] * o, p[:, 1] + t[:, 0] * o) for o in np.linspace(-mezza, mezza, 5)]
    return liscia_lungo(np.nanmedian(righe, axis=0), d, 4.0)


# --- Le parti del file ------------------------------------------------------------------------------------------

def centra_strade(strade, spost, zona, edifici):
    # Tracciato: nei vicoli del centro la linea di OpenStreetMap passa a volte a meno di un metro da una facciata (o la
    # taglia) mentre dall'altra parte c'e' spazio, e il gioco toglieva la casa. Qui l'asse si sposta verso il centro
    # del vicolo (al massimo 2 m). I nodi in comune tra piu' strade si muovono insieme: la rete resta collegata.
    # Le strade dei dati si cambiano sul posto; ritorna gli indici di quelle cambiate.
    SERVE, MASSIMO = 1.9, 2.0
    interno = zona.buffer(-SFUMA_M / 2)
    bordi = [e.boundary for e in edifici]
    albero = STRtree(bordi)
    posti, dense = {}, {}

    def nodo(x, z):
        k = (round(x * 2), round(z * 2))
        return posti.setdefault(k, {"p0": np.array([x, z]), "p": np.array([x, z]), "vicini": []})

    for i, s in enumerate(strade):
        if s["g"] or s["b"]:
            continue
        p = np.array(s["p"], float).reshape(-1, 3)
        linea = LineString(p[:, [0, 2]] + spost)
        if not linea.intersects(interno):
            continue
        vicino = [k for k in albero.query(linea.buffer(SERVE)) if bordi[k].distance(linea) < SERVE]
        larghezze = s.get("ww") or [s["w"]] * len(p)
        nuova, fila = [], []
        for a in range(len(p)):
            pezzi = 1
            if a > 0 and vicino:
                pezzi = max(1, math.ceil(np.hypot(p[a, 0] - p[a - 1, 0], p[a, 2] - p[a - 1, 2]) / 4))
            for q in range(1, pezzi + 1) if a > 0 else [1]:
                t = q / pezzi
                da = p[a - 1] if a > 0 else p[0]
                punto = da + (p[a] - da) * t if a > 0 else p[0]
                w = larghezze[a - 1] + (larghezze[a] - larghezze[a - 1]) * t if a > 0 else larghezze[0]
                nuova.append([punto, w])
                fila.append(nodo(punto[0] + spost[0], punto[2] + spost[1]))
        for a, b in zip(fila, fila[1:]):
            a["vicini"].append(b)
            b["vicini"].append(a)
        dense[i] = (nuova, fila)
    fissi = [linea for s in strade if (s["g"] or s["b"])
             for linea in [LineString(np.array(s["p"]).reshape(-1, 3)[:, [0, 2]] + spost)] if linea.intersects(zona)]
    ponti = unary_union(fissi).buffer(0.5) if fissi else Point(0, 1e6)
    for n in posti.values():
        n["libero"] = interno.contains(Point(n["p0"])) and not ponti.contains(Point(n["p0"]))
    for _ in range(40):
        for n in posti.values():
            n["f"] = np.zeros(2)
        for n in posti.values():
            for v in n["vicini"]:      # ogni pezzo e' spinto via dalle facciate troppo vicine (nel punto piu' vicino)
                if id(v) < id(n):
                    continue
                pezzo = LineString([n["p"], v["p"]])
                for k in albero.query(pezzo.buffer(SERVE)):
                    a, b = nearest_points(pezzo, bordi[k])
                    d = a.distance(b)
                    if d >= SERVE or d < 0.05:      # sulla linea = la strada attraversa la casa (androne): non si tocca
                        continue
                    spinta = np.array([a.x - b.x, a.y - b.y]) / d * (SERVE - d) * 0.35
                    t = pezzo.project(a) / max(pezzo.length, 0.01)
                    n["f"] += spinta * (1 - t)
                    v["f"] += spinta * t
        for n in posti.values():
            if not n["libero"] or not n["vicini"]:
                continue
            media = sum((v["p"] - v["p0"] for v in n["vicini"]), np.zeros(2)) / len(n["vicini"])
            sposta = n["p"] - n["p0"]
            sposta = sposta + n["f"] + (media - sposta) * 0.12      # anche i punti vicini accompagnano: niente zigzag
            lungo = np.hypot(*sposta)
            n["dopo"] = n["p0"] + sposta * min(1, MASSIMO / max(lungo, 0.01))
        for n in posti.values():
            n["p"] = n.pop("dopo", n["p"])
    cambiate = []
    for i, (nuova, fila) in dense.items():
        if max(np.hypot(*(n["p"] - n["p0"])) for n in fila) < 0.1:
            continue
        s = strade[i]
        s["p"] = [v for (q, _), n in zip(nuova, fila) for v in (round(n["p"][0] - spost[0], 1), float(q[1]), round(n["p"][1] - spost[1], 1))]
        if s.get("ww"):
            s["ww"] = [round(w, 1) for _, w in nuova]
        cambiate.append(i)
    scarti = [np.hypot(*(n["p"] - n["p0"])) for n in posti.values()]
    print(f"   {len(cambiate)} strade ricentrate tra le facciate, spostamento massimo {max(scarti):.1f} m")
    return cambiate


def quote_strade(strade, spost, zona, suolo):
    # per ogni punto dei dati della regione dentro il perimetro: la quota vera dell'asfalto.
    # Ponti e gallerie no (il modello del terreno sotto un ponte e' la riva, sopra una galleria la montagna).
    voci = {}
    for s in strade:
        if s["b"] or s["g"]:
            continue
        p = np.array(s["p"]).reshape(-1, 3)
        x, z = p[:, 0] + spost[0], p[:, 2] + spost[1]
        dentro = shapely.contains_xy(zona, x, z)
        if not dentro.any() or len(p) < 2:
            continue
        vera = profilo_vero(np.column_stack([x, z]), suolo, min(1.5, s["w"] * 0.3)) + SOPRA_TERRENO_M
        for i in np.nonzero(dentro & np.isfinite(vera))[0]:
            voci.setdefault((dm(x[i]), dm(z[i])), []).append(float(vera[i]))
    piatte, px, pz, py = [], 0, 0, 0
    for (x, z), v in voci.items():      # differenze dal punto prima: numeri piccoli, file piccolo
        y = cm(sum(v) / len(v))
        piatte += [x - px, z - pz, y - py]
        px, pz, py = x, z, y
    return piatte


def maglia(poligono, suolo, passo, sigma, quota_fissa=None, vera=None):
    # Superficie di una piazza: celle da "passo" metri ritagliate sul contorno, quota vera lisciata nei vertici.
    x0, z0, x1, z1 = poligono.bounds
    vertici, posti, triangoli = [], {}, []
    for gx in range(math.floor(x0 / passo), math.ceil(x1 / passo)):
        for gz in range(math.floor(z0 / passo), math.ceil(z1 / passo)):
            pezzo = poligono.intersection(box(gx * passo, gz * passo, (gx + 1) * passo, (gz + 1) * passo))
            for g in getattr(pezzo, "geoms", [pezzo]):
                if g.geom_type != "Polygon" or g.area < 0.02:
                    continue
                for tri in shapely.constrained_delaunay_triangles(g).geoms:
                    c = [(dm(a), dm(b)) for a, b in tri.exterior.coords[:3]]
                    if len(set(c)) < 3:
                        continue
                    # verso l'alto nel gioco (x est, y su, z sud)
                    if (c[1][0] - c[0][0]) * (c[2][1] - c[0][1]) - (c[1][1] - c[0][1]) * (c[2][0] - c[0][0]) > 0:
                        c.reverse()
                    for q in c:
                        if q not in posti:
                            posti[q] = len(vertici)
                            vertici.append(q)
                        triangoli.append(posti[q])
    v = np.array(vertici, float) / 10
    if quota_fissa is None:
        # media su un disco: le piazze sono superfici dolci, le bancarelle e i gradini del modello no
        # (nella fascia aggiunta fino alle facciate: la quota del bordo vero, non quella di un muro o di una scarpata)
        if vera is not None:
            v = np.array([[q.x, q.y] for q in (nearest_points(vera, Point(a, b))[0] for a, b in v)])
        r = np.arange(-2, 3) * sigma / 2
        quote = [suolo.quota(v[:, 0] + a, v[:, 1] + b) for a in r for b in r if math.hypot(a, b) <= sigma * 1.05]
        y = np.nanmedian(quote, axis=0) + SOPRA_TERRENO_M
    else:
        y = np.full(len(v), quota_fissa)
    return [w for (a, b), q in zip(vertici, y) for w in (a, b, cm(q))], triangoli


def aree_pavimentate(elementi, zona, suolo, superficie, strade, spost, sotto_portici):
    ris = []
    for e in elementi:
        t = e.get("tags", {})
        if t.get("highway") != "pedestrian":
            continue
        chiusa = e["type"] == "relation" or (t.get("area") == "yes") or t.get("name") == "molo"
        if not chiusa:
            continue
        g = poligono_osm(e)
        if g is None or g.is_empty:
            continue
        g = in_locale(g)
        if not zona.contains(g) or g.area < 40:
            continue
        molo = t.get("name") == "molo"
        nome = t.get("name", "")
        # fino alle facciate: il contorno di OpenStreetMap si ferma spesso un paio di metri prima
        if not molo:
            vera = g
            if FONDI.get(t.get("surface", "")) in ("ciottoli", "porfido", "lastre"):      # non verso prati e scarpate
                g = g.buffer(2.5, join_style="mitre")
            if nome == "Piazza Grande":      # il pavimento continua sotto i portici
                g = unary_union([g] + sotto_portici).buffer(0.4, join_style="mitre").buffer(-0.4, join_style="mitre")
            # le strade asfaltate che passano accanto restano di asfalto
            for s in strade:
                linea = LineString(np.array(s["p"]).reshape(-1, 3)[:, [0, 2]] + spost)
                if not s.get("sf") and not s["g"] and linea.distance(g) < s["w"] and linea.intersection(vera).length < 12:
                    g = g.difference(linea.buffer(s["w"] / 2, cap_style="flat").difference(vera))
            pezzi = [q for q in getattr(g, "geoms", [g]) if q.geom_type == "Polygon"]
            g = max(pezzi, key=lambda q: q.area).simplify(0.2)
        quota = None
        if molo:      # sull'acqua il modello del terreno e' il lago: si usa la superficie
            x, z = g.representative_point().coords[0]
            quota = float(np.nanmedian(superficie.quota([x - 1, x, x + 1], [z, z, z])))
        v, tri = maglia(g, suolo, 4, 3, quota, None if molo else vera.buffer(-0.5))
        ris.append({"n": nome.capitalize() if molo else nome, "s": FONDI.get(t.get("surface", ""), "asfalto"), "v": v, "i": tri})
        print(f"   {nome or '(senza nome)'}: {g.area:.0f} m2, {ris[-1]['s']}, {len(v) // 3} vertici, "
              f"quota {min(v[2::3]) / 100:.2f} - {max(v[2::3]) / 100:.2f}")
    return ris


def vie_pedonali(elementi, zona, lago, edifici, aree, suolo):
    # vie pedonali del centro e passeggiata del lungolago: nel gioco diventano strade strette percorribili
    albero = STRtree(edifici)
    ris = []
    for e in elementi:
        t = e.get("tags", {})
        tipo = t.get("highway")
        if e["type"] != "way" or t.get("area") == "yes" or t.get("name") == "molo" or len(e.get("geometry", [])) < 2:
            continue
        if t.get("tunnel") or t.get("bridge") or t.get("covered") not in (None, "no") or t.get("indoor") == "yes":
            continue
        if (utilita_numero(t.get("layer")) or 0) != 0:
            continue
        linea = LineString(punti_di(e))
        lungolago = lago.distance(linea.interpolate(0.5, normalized=True)) < 45
        if tipo == "footway" and not (lungolago and linea.length > 25 and t.get("footway") not in ("sidewalk", "crossing")):
            continue
        if not zona.contains(linea) or linea.length < 6:
            continue
        # dentro le piazze c'e' gia' la pavimentazione
        fuori = linea.difference(aree) if aree is not None else linea
        for pezzo in getattr(fuori, "geoms", [fuori]):
            if pezzo.geom_type != "LineString" or pezzo.length < 5:
                continue
            pezzo = pezzo.segmentize(4)
            c = list(pezzo.coords)
            piena = 4.2 if (lungolago and tipo == "pedestrian") else (3.4 if tipo == "pedestrian" else 2.2)
            larghezze = []
            for q in c:
                vicini = albero.query(Point(q).buffer(4))
                libero = min((edifici[k].distance(Point(q)) for k in vicini), default=9)
                larghezze.append(max(0.0, min(piena, 2 * libero - 0.5)))
            if min(larghezze) < 1.4:      # non ci si passa (androne, scala stretta): fuori dal gioco
                continue
            y = profilo_vero(c, suolo, 0.8) + SOPRA_TERRENO_M
            d = np.hypot(*np.diff(np.array(c), axis=0).T)
            if np.any(np.abs(np.diff(y)) > 0.28 * np.maximum(d, 1)):      # scalinata
                continue
            ris.append({"n": t.get("name", "Lungolago" if lungolago else ""), "s": FONDI.get(t.get("surface", ""), "asfalto"),
                        "w": [round(w, 1) for w in larghezze],
                        "p": [v for (x, z), q in zip(c, y) for v in (dm(x), dm(z), cm(q))]})
    km = sum(LineString(np.array(v["p"]).reshape(-1, 3)[:, :2] / 10).length for v in ris) / 1000
    print(f"   {len(ris)} tratti, {km:.1f} km")
    return ris


def utilita_numero(testo):
    try:
        return float(str(testo).replace("m", "").strip())
    except ValueError:
        return None


def misura_tetto(poligono, superficie, immagine, angolo):
    # Gronda, colmo e tipo di tetto dalla superficie vera; colore dal SWISSIMAGE.
    dentro = poligono.buffer(-0.7)
    if dentro.is_empty or dentro.area < 8:
        return None
    x0, z0, x1, z1 = dentro.bounds
    X, Z = np.meshgrid(np.arange(x0, x1, 0.5), np.arange(z0, z1, 0.5))
    X, Z = X.ravel(), Z.ravel()
    ok = shapely.contains_xy(dentro, X, Z)
    X, Z = X[ok], Z[ok]
    if len(X) < 20:
        return None
    h = superficie.quota(X, Z)
    # cavedi, terrazze basse e torri non contano: si guarda la parte centrale delle altezze
    mediana = float(np.median(h))
    corpo = np.abs(h - mediana) < 5
    bordo = shapely.distance(shapely.points(X, Z), poligono.boundary) < 1.9
    gronda = float(np.percentile(h[corpo & bordo], 40)) if (corpo & bordo).sum() > 8 else float(np.percentile(h[corpo], 15))
    colmo = float(np.percentile(h[corpo], 95))
    piatto = np.mean(np.abs(h - mediana) < 0.35) > 0.5 or colmo - gronda < 1.0
    colore = None
    c = ((X - angolo[0]) * 2).astype(int)
    r = ((Z - angolo[1]) * 2).astype(int)
    buoni = (c >= 0) & (r >= 0) & (c < immagine.shape[2]) & (r < immagine.shape[1])
    if buoni.sum() > 20:
        rgb = immagine[:, r[buoni], c[buoni]].astype(float)
        luce = rgb.sum(0)
        sole = luce >= np.percentile(luce, 40)       # la falda al sole: l'altra e' in ombra e piu' blu
        colore = np.median(rgb[:, sole], axis=1)
    if piatto:
        return mediana, 0.0, False, colore
    return gronda, min(colmo - gronda, 6.0), True, colore


def edifici_veri(edifici, elementi, spost, zona, superficie, suolo, immagine, angolo):
    veri, poligoni = [], []
    cambi = []
    for e in edifici:
        p = np.array(e["p"]).reshape(-1, 2) + spost
        poligono = Polygon(p).buffer(0)
        if poligono.is_empty or not zona.contains(poligono.centroid):
            continue
        poligoni.append(poligono)
        m = misura_tetto(poligono, superficie, immagine, angolo)
        if m is None:
            continue
        gronda, alzata, falde, colore = m
        piede = float(np.min(suolo.quota(p[:, 0], p[:, 1])))
        if gronda - piede < 2.2:       # demolito, tettoia, garage interrato: resta il valore di prima
            continue
        cambi.append((e["h"] - gronda, e["h"]))
        c = p.mean(0)
        voce = [dm(c[0]), dm(c[1]), dm(gronda), dm(alzata) if falde else 0]
        voce.append(-1 if colore is None else (int(colore[0]) << 16) | (int(colore[1]) << 8) | int(colore[2]))
        veri.append(voce)
    # edifici che in OpenStreetMap sono relazioni (con cortile): il passo 7 non li legge. Qui: contorno esterno.
    nuovi = []
    esistenti = unary_union(poligoni)
    for el in elementi:
        t = el.get("tags", {})
        if el["type"] != "relation" or "building" not in t:
            continue
        g = poligono_osm(el)
        if g is None or g.is_empty:
            continue
        for parte in getattr(g, "geoms", [g]):
            f = in_locale(Polygon(parte.exterior)).simplify(0.3)
            if not zona.contains(f) or f.area < 30 or f.intersection(esistenti).area > 0.3 * f.area:
                continue
            m = misura_tetto(in_locale(parte), superficie, immagine, angolo)
            c = list(f.exterior.coords)[:-1]
            sotto = suolo.quota([q[0] for q in c], [q[1] for q in c])
            gronda, alzata, falde, colore = m if m else (float(sotto.max()) + altezza_edificio(t, f.area), 0, False, None)
            nuovi.append({"p": [dm(v) for q in c for v in q], "b": dm(sotto.min() - 0.5), "h": dm(gronda), "a": dm(alzata) if falde else 0,
                          "k": 1 if t.get("building") in TIPI_CHIESA else 0,
                          "c": -1 if colore is None else (int(colore[0]) << 16) | (int(colore[1]) << 8) | int(colore[2])})
            poligoni.append(f)
            print("   aggiunto: " + t.get("name", "senza nome") + f" ({f.area:.0f} m2)")
    c = np.array(cambi)
    print(f"   {len(veri)} edifici misurati; prima entro 2 m dal vero: {np.mean(np.abs(c[:, 0]) < 2) * 100:.0f} %")
    return veri, nuovi, poligoni


def torri(poligoni, superficie):
    # Torri e campanili dentro la pianta di un edificio (nei dati della regione mancano): un gruppo di punti piccolo
    # e compatto almeno 7 m sopra il tetto, con i lati quasi verticali. Gli alberi non sono piatti ne' compatti.
    ris = []
    for g in poligoni:
        if g.area < 60:
            continue
        x0, z0, x1, z1 = g.bounds
        xs, zs = np.arange(x0, x1, 0.5), np.arange(z0, z1, 0.5)
        X, Z = np.meshgrid(xs, zs)
        h = superficie.quota(X.ravel(), Z.ravel()).reshape(X.shape)
        dentro = shapely.contains_xy(g, X, Z)
        if dentro.sum() < 100:
            continue
        soglia = np.percentile(h[dentro], 75) + 7
        gruppi, n = ndimage.label(dentro & (h > soglia))
        for k in range(1, n + 1):
            m = gruppi == k
            area = m.sum() / 4
            if not 9 <= area <= 70:
                continue
            px, pz = X[m], Z[m]
            lx, lz = np.ptp(px) + 0.5, np.ptp(pz) + 0.5
            if max(lx, lz) / min(lx, lz) > 1.6 or area < 0.45 * lx * lz:
                continue
            bordo = m & ~ndimage.binary_erosion(m)
            vicino = ndimage.binary_dilation(m, iterations=3) & ~ndimage.binary_dilation(m, iterations=1)
            if np.median(h[bordo]) - np.median(h[vicino]) < 5:
                continue
            lato = math.sqrt(area)
            ris.append([dm(px.mean()), dm(pz.mean()), dm(lato), dm(np.percentile(h[m], 25)), dm(np.max(h[m]))])
    return ris


def portici_piazza(edifici, piazza, elementi):
    # Portici di Piazza Grande: corrono sui lati nord e ovest, il fronte concavo (in OpenStreetMap solo un tratto e' disegnato
    # come "covered=colonnade"). Per ogni edificio con una facciata rivolta a sud o a est sul bordo della piazza: quei lati del contorno.
    bordo = piazza.exterior
    ris = []
    for e, spostato in edifici:
        p = spostato
        n = len(p)
        area = sum(p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1] for i in range(n))
        verso = 1 if area > 0 else -1
        for k in range(n):
            a, b = np.array(p[k]), np.array(p[(k + 1) % n])
            lungo = float(np.hypot(*(b - a)))
            if lungo < 4.5:
                continue
            nx, nz = verso * (b[1] - a[1]) / lungo, -verso * (b[0] - a[0]) / lungo
            m = (a + b) / 2
            if (nx + nz) * 0.707 < 0.6 or bordo.distance(Point(m)) > 4.5 or not piazza.contains(Point(m + np.array([nx, nz]) * 5)):
                continue
            ris.append([dm(a[0]), dm(a[1]), dm(b[0]), dm(b[1])])
    return ris


def alberi_veri(elementi, zona, lago, poligoni, superficie, suolo, strade_linee):
    # [x, z, specie] specie: 0 latifoglia, 1 palma, 2 conifera
    ris = []
    def aggiungi(x, z, specie):
        if zona.contains(Point(x, z)):
            ris.append([dm(x), dm(z), specie])
    for e in elementi:
        t = e.get("tags", {})
        if e["type"] == "node" and t.get("natural") == "tree":
            tipo = t.get("leaf_type", "")
            palma = tipo == "palm" or t.get("genus") in ("Jubaea", "Trachycarpus", "Phoenix", "Washingtonia") or "alm" in t.get("species:it", "")
            aggiungi(*locale(e["lon"], e["lat"]), 1 if palma else (2 if tipo == "needleleaved" else 0))
        elif e["type"] == "way" and t.get("natural") == "tree_row":
            linea = LineString(punti_di(e))
            for k in range(int(linea.length // 8) + 1):
                q = linea.interpolate(k * 8)
                aggiungi(q.x, q.y, 0)
    osm = len(ris)
    # filari e parchi della riva: le chiome si vedono nella superficie vera (massimi locali tra 4 e 25 m di altezza)
    fascia = lago.buffer(55).difference(lago).intersection(zona).difference(unary_union(poligoni).buffer(1.5)).difference(strade_linee)
    x0, z0, x1, z1 = fascia.bounds
    X, Z = np.meshgrid(np.arange(x0, x1, 1.0), np.arange(z0, z1, 1.0))
    alto = (superficie.quota(X.ravel(), Z.ravel()) - suolo.quota(X.ravel(), Z.ravel())).reshape(X.shape)
    alto = ndimage.gaussian_filter(np.nan_to_num(alto), 1.0)
    cima = (alto == ndimage.maximum_filter(alto, 7)) & (alto > 4) & (alto < 25) & shapely.contains_xy(fascia, X, Z)
    presi = [(a / 10, b / 10) for a, b, _ in ris]
    for x, z in zip(X[cima], Z[cima]):
        if min((math.hypot(x - a, z - b) for a, b in presi), default=99) > 5:
            presi.append((x, z))
            ris.append([dm(x), dm(z), 0])
    print(f"   alberi: {osm} da OpenStreetMap, {len(ris) - osm} dalle chiome del lungolago")
    return ris


def arredo(elementi, zona, lago, linee):
    ris = {"panchine": [], "cestini": [], "fontane": [], "dissuasori": []}
    nomi = {"bench": "panchine", "waste_basket": "cestini", "fountain": "fontane", "drinking_water": "fontane"}
    for e in elementi:
        t = e.get("tags", {})
        if e["type"] != "node":
            continue
        chiave = "dissuasori" if t.get("barrier") == "bollard" else nomi.get(t.get("amenity"))
        x, z = locale(e["lon"], e["lat"])
        q = Point(x, z)
        if chiave is None or not zona.contains(q):
            continue
        if chiave == "panchine":
            # chi si siede guarda: la direzione scritta in OpenStreetMap, altrimenti il lago se e' vicino, altrimenti la via
            verso = utilita_numero(t.get("direction"))
            if verso is not None:
                a = math.radians(verso)
                gx, gz = math.sin(a), -math.cos(a)
            else:
                v = nearest_points(q, lago if lago.distance(q) < 40 else linee)[1]
                gx, gz = v.x - x, v.y - z
            ris[chiave].append([dm(x), dm(z), int(round(math.degrees(math.atan2(gx, gz))))])
        elif chiave == "fontane":
            ris[chiave].append([dm(x), dm(z), 1 if t.get("amenity") == "fountain" else 0])
        else:
            ris[chiave].append([dm(x), dm(z)])
    linee_alte = []
    tipi = {"hedge": 0, "fence": 1, "handrail": 1, "guard_rail": 2, "wall": 3}
    for e in elementi:
        t = e.get("tags", {})
        if e["type"] != "way" or t.get("barrier") not in tipi or len(e.get("geometry", [])) < 2:
            continue
        linea = LineString(punti_di(e))
        if zona.contains(linea):
            alto = utilita_numero(t.get("height")) or {0: 1.3, 1: 1.1, 2: 0.75, 3: 1.2}[tipi[t["barrier"]]]
            linee_alte.append({"t": tipi[t["barrier"]], "h": dm(min(alto, 3)), "p": [dm(v) for c in linea.simplify(0.1).coords for v in c]})
    ris["barriere"] = linee_alte
    print("   " + ", ".join(k + " " + str(len(v)) for k, v in ris.items()))
    return ris


def moli(elementi, zona, superficie, pedonali, aree):
    ris = []
    # dove il molo di OpenStreetMap corre sopra la passeggiata o il molo pavimentato c'e' gia' quella superficie
    vie = [(LineString([(q["p"][i] / 10, q["p"][i + 1] / 10) for i in range(0, len(q["p"]), 3)]), q) for q in pedonali]
    coperto = unary_union([linea.buffer(max(q["w"]) / 2 + 0.6) for linea, q in vie] + [aree])
    for e in elementi:
        t = e.get("tags", {})
        if t.get("man_made") != "pier" or e["type"] != "way":
            continue
        p = punti_di(e)
        linea = LineString(p)
        if not zona.contains(linea.centroid):
            continue
        if p[0] == p[-1]:
            continue
        largo = utilita_numero(t.get("width")) or 2.2
        # piano di camminamento: la superficie vera lungo il molo (la mediana: le barche ormeggiate non contano)
        c = np.array(linea.segmentize(2).coords)
        y = float(np.clip(np.nanmedian(superficie.quota(c[:, 0], c[:, 1])), 193.9, 196.6))
        fuori = linea.difference(coperto.buffer(largo / 2))
        for pezzo in getattr(fuori, "geoms", [fuori]):
            if pezzo.geom_type != "LineString" or pezzo.length < 4:
                continue
            c = np.array(pezzo.segmentize(3).coords)
            d = np.r_[0, np.cumsum(np.hypot(*np.diff(c, axis=0).T))]
            quote = np.full(len(c), y)
            # passerella: dal capo che tocca la passeggiata si sale o si scende in 8 m
            for capo in (0, len(c) - 1):
                for via, q in vie:
                    if via.distance(Point(c[capo])) < max(q["w"]) / 2 + 0.6 + largo / 2 + 0.3:
                        qui = np.array(q["p"]).reshape(-1, 3)
                        k = np.argmin(np.hypot(qui[:, 0] / 10 - c[capo][0], qui[:, 1] / 10 - c[capo][1]))
                        f = np.clip(1 - np.abs(d - d[capo]) / 8, 0, 1)
                        quote = quote + (qui[k, 2] / 100 - y) * f
                        # la passerella arriva fin dentro la passeggiata: nessun buco
                        verso = c[capo] - c[1 if capo == 0 else -2]
                        c[capo] = c[capo] + verso / max(np.hypot(*verso), 0.01) * (largo / 2 + 0.6)
                        break
            ris.append({"p": [v for (x, z), q in zip(c, quote) for v in (dm(x), dm(z), cm(q))], "w": dm(largo)})
    print("   moli e pontili: " + str(len(ris)))
    return ris


def main():
    config.NOME_PROGRAMMA = AGENTE
    di_nuovo = "--di-nuovo" in sys.argv
    if not (DATI / "strade.json").exists():
        print("Mancano i dati della regione in anteprima/dati (pacchetto regione_R_2696_1106.tar.gz o passo 7).")
        raise SystemExit(1)
    terreno = utilita.leggi_json(DATI / "terreno.json")
    centro = terreno["centro_lv95"]
    spost = np.array([centro[0] - ORIGINE[0], ORIGINE[1] - centro[1]])      # dati della regione -> coordinate di questo file
    zona = Polygon(PERIMETRO)

    print("1) Dati swisstopo e OpenStreetMap...")
    suolo = Raster(tasselli("ch.swisstopo.swissalti3d", "2", "swissalti3d"))
    superficie = Raster(tasselli("ch.swisstopo.swisssurface3d-raster", "0.5", "swisssurface3d"))
    elementi = scarica_osm(di_nuovo)
    x0, z0, x1, z1 = [int(v) for v in zona.bounds]
    immagine = foto(x0, z0, x1, z1)

    strade = utilita.leggi_json(DATI / "strade.json")["strade"]
    edifici = utilita.leggi_json(DATI / "edifici.json")["edifici"]
    lago = lago_locale(suolo, terreno["livello_lago"], zona)

    print("2) Tracciato e quote vere delle strade...")
    piante = [Polygon(np.array(e["p"]).reshape(-1, 2) + spost).buffer(0) for e in edifici]
    prime = [s["p"][:3:2] + [len(s["p"]) // 3] for s in strade]
    cambiate = centra_strade(strade, spost, zona, [g for g in piante if zona.contains(g.centroid)])
    # [numero della strada nei dati, primo punto e numero di punti di prima (per riconoscerla), punti nuovi, larghezze]
    tracciati = [{"i": i, "x": dm(prime[i][0] + spost[0]), "z": dm(prime[i][1] + spost[1]), "n": prime[i][2],
                  "p": [v for k in range(0, len(strade[i]["p"]), 3)
                        for v in (dm(strade[i]["p"][k] + spost[0]), dm(strade[i]["p"][k + 1]), dm(strade[i]["p"][k + 2] + spost[1]))],
                  "w": strade[i].get("ww", 0)} for i in cambiate]
    quote = quote_strade(strade, spost, zona, suolo)
    print("   " + str(len(quote) // 3) + " punti")

    print("3) Altezze, tetti e colori veri degli edifici...")
    veri, nuovi, poligoni = edifici_veri(edifici, elementi, spost, zona, superficie, suolo, immagine, (x0, z0))
    alte = torri(poligoni, superficie)
    print("   torri e campanili: " + str(len(alte)))

    print("4) Portici, piazze e vie pedonali...")
    grande = next(e for e in elementi if e.get("tags", {}).get("name") == "Piazza Grande" and e["tags"].get("area") == "yes")
    piazza = in_locale(poligono_osm(grande))
    contorni = [(e, (np.array(e["p"]).reshape(-1, 2) + spost).tolist()) for e in edifici]
    contorni = [(e, p) for e, p in contorni if piazza.distance(Point(p[0])) < 60]
    portici = portici_piazza(contorni, piazza, elementi)
    print("   lati con portico: " + str(len(portici)))
    sotto_portici = []
    for a0, a1, b0, b1 in [[v / 10 for v in q] for q in portici]:
        a, b = np.array([a0, a1]), np.array([b0, b1])
        u = (b - a) / np.hypot(*(b - a))
        n = np.array([u[1], -u[0]])
        n = n if n[0] + n[1] > 0 else -n      # verso la piazza (sud-est)
        sotto_portici.append(Polygon([a - u * 0.4 + n * 5, b + u * 0.4 + n * 5, b + u * 0.4 - n * 3.3, a - u * 0.4 - n * 3.3]))
    aree = aree_pavimentate(elementi, zona, suolo, superficie, strade, spost, sotto_portici)
    forme = unary_union([Polygon([(a["v"][i * 3] / 10, a["v"][i * 3 + 1] / 10) for i in a["i"][k:k + 3]])
                         for a in aree for k in range(0, len(a["i"]), 3)])
    pedonali = vie_pedonali(elementi, zona, lago, poligoni, forme, suolo)

    print("5) Arredo, alberi, moli...")
    linee = []
    for s in strade:
        p = np.array(s["p"]).reshape(-1, 3)[:, [0, 2]] + spost
        if zona.intersects(LineString(p)) and not s["g"]:
            linee.append(LineString(p).buffer(s["w"] / 2 + 0.8))
    asfalto = unary_union(linee)
    alberi = alberi_veri(elementi, zona, lago, poligoni, superficie, suolo, asfalto)
    mobili = arredo(elementi, zona, lago, asfalto)
    pontili = moli(elementi, zona, superficie, pedonali, forme)

    dati = {
        "fonte": "(c) OpenStreetMap contributors, ODbL; Fonte: Ufficio federale di topografia swisstopo",
        "nota": "Creato da tools/geo/passo10_locarno.py: non modificare a mano",
        "origine": list(ORIGINE), "perimetro": [v for q in PERIMETRO for v in q], "sfuma": SFUMA_M,
        "tracciati": tracciati, "quote": quote, "aree": aree, "pedonali": pedonali, "edifici": veri, "nuovi": nuovi, "torri": alte,
        "portici": portici, "alberi": alberi, "moli": pontili,
    }
    dati.update(mobili)
    USCITA.parent.mkdir(parents=True, exist_ok=True)
    with open(USCITA, "w", encoding="utf-8") as file:
        json.dump(dati, file, ensure_ascii=False, separators=(",", ":"))
    print(f"Fatto: {USCITA} ({USCITA.stat().st_size / 1024:.0f} KB)")


def lago_locale(suolo, livello, zona):
    # Il Lago Maggiore: nel modello del terreno e' una superficie piatta alla quota del lago
    x0, z0, x1, z1 = zona.buffer(200).bounds
    X, Z = np.meshgrid(np.arange(x0, x1, 2.0) + 1, np.arange(z0, z1, 2.0) + 1)
    acqua = (suolo.quota(X.ravel(), Z.ravel()) < livello + 0.35).reshape(X.shape).astype(np.uint8)
    forme = [shape(g) for g, v in shapes(acqua, mask=acqua == 1, transform=Affine(2, 0, x0, 0, 2, z0)) if v == 1]
    forme = [g for g in forme if g.area > 20_000]
    if not forme:
        raise SystemExit("Nel modello del terreno non trovo il Lago Maggiore")
    return unary_union(forme).simplify(1)


if __name__ == "__main__":
    main()
