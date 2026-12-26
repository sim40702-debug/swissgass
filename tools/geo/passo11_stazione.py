# PASSO 11 - La stazione di Locarno (FFS, terminale dei bus, ingresso FART): piante e quote vere
#
#   OpenStreetMap        binari (con i respingenti e gli scambi), marciapiedi, pensiline, tettoie, posteggio
#   swissALTI3D 2 m      quote del piazzale e della piazza
#   swissSURFACE3D 0,5 m quote del piano del ferro, dei marciapiedi e dei tetti (lette a mano: tabelle qui sotto)
#   SWISSIMAGE 0,1 m     portali della linea aerea, alberi e palme del piazzale (letti a mano: tabelle qui sotto)
# Scrive anteprima/locarno/stazione.json (metri da ORIGINE: x = est, z = verso sud, y = quota). Lo leggono
# src/stazione.js (fisica) e src/stazione_disegno.js (il modello, fatto a mano guardando le fotografie).
#
# Uso:  python passo11_stazione.py     (non serve la regione, bastano le strade in anteprima/dati)

import json
import math
import sys
import xml.etree.ElementTree as ET

import numpy as np
import requests
import shapely
from shapely.geometry import LineString, Point, Polygon, box
from shapely.ops import unary_union

import passo10_locarno as p10
import utilita

USCITA = p10.USCITA.parent / "stazione.json"
RIQUADRO = (8.7985, 46.1705, 8.8060, 46.1745)      # gradi: la stazione e i suoi dintorni
OSM_API = "https://api.openstreetmap.org/api/0.6/map"

# Contorni presi interi da OpenStreetMap
BINARI = {"1": [1084267736, 238368718, 238368738], "2": [238368727, 238368744], "3": [238368735], "4": [238368751],
          "5": [238368753], "53": [238368756], "collegamento": [238368685]}
TETTI = {"binario1": 1076526700, "binario23": 1076526699, "galleria": 1076526701, "diagonale": 1076526702,
         "fart": 279457130, "volta": 1076526703, "magazzino": 1006805319, "chiosco": 238368666, "scalo": 238369472}
MARCIAPIEDE_23 = 238368698
POSTEGGIO = 313768795
# Edifici dei dati della regione che il modello sostituisce (stessi contorni di OpenStreetMap)
SOSTITUITI = [238369472, 238368654, 238368666, 238368668, 238368670, 1076782837, 1076128852, 1076128853]

# Quote (x, y) lette in swissSURFACE3D: sopra le traverse e sopra i marciapiedi
LETTO_SUD = [(1200, 204.42), (1243, 204.30), (1290, 204.33), (1330, 204.55), (1360, 204.70), (1410, 204.82), (1470, 204.84), (1600, 204.90), (1700, 205.03)]
LETTO_NORD = [(1230, 204.66), (1300, 204.62), (1390, 204.76), (1450, 204.83), (1600, 204.90), (1700, 205.03)]
LETTO_5 = [(1290, 204.90), (1390, 204.93), (1440, 204.86), (1600, 204.90), (1700, 205.03)]
MARCIAPIEDE_1_Y = [(1186, 204.72), (1243, 204.92), (1290, 205.02), (1340, 205.30), (1370, 205.50), (1440, 205.52)]
MARCIAPIEDE_23_Y = [(1186, 204.72), (1209, 204.85), (1243, 204.92), (1290, 205.02), (1340, 205.25), (1378, 205.46), (1425, 205.60), (1450, 205.60)]
# Portali della linea aerea (x del portale, z del montante sud e nord): si vedono nella foto a 10 cm
PORTALI = [(1218.7, -350.6, -363.4), (1281.8, -343.6, -376.0), (1333.4, -340.6, -371.2), (1393.8, -337.6, -371.5),
           (1430.0, -335.2, -366.5), (1462.5, -337.5, -360.2), (1504.5, -335.5, -354.5)]
# Alberi del piazzale (foto a 10 cm): [x, z, specie] 0 latifoglia, 1 palma (il cedro e la palma grande sono nel modello)
ALBERI = [(1180.0, -309.0, 0), (1189.0, -315.5, 0), (1203.0, -305.5, 0), (1215.0, -309.3, 0), (1225.4, -310.6, 0),
          (1177.6, -343.5, 1), (1174.5, -318.5, 1), (1256.5, -397.5, 0)]


def scarica():
    percorso = p10.CARTELLA / "osm_stazione.xml"
    if not percorso.exists():
        r = requests.get(OSM_API, params={"bbox": ",".join(map(str, RIQUADRO))}, timeout=120, headers={"User-Agent": p10.AGENTE})
        r.raise_for_status()
        percorso.parent.mkdir(parents=True, exist_ok=True)
        percorso.write_bytes(r.content)
    radice = ET.parse(percorso).getroot()
    nodi = {n.get("id"): p10.locale(float(n.get("lon")), float(n.get("lat"))) for n in radice.iter("node")}
    return {int(w.get("id")): [nodi[n.get("ref")] for n in w.iter("nd")] for w in radice.iter("way")}


def tabella(coppie, x):
    return float(np.interp(x, [c[0] for c in coppie], [c[1] for c in coppie]))


def letto(x, z):
    # piano della massicciata: i binari 1-2 stanno piu' bassi del 3-4, e il 5 (ex scalo) ancora un po' piu' alto
    asse2 = np.interp(x, [1214, 1417, 1477, 1605, 1700], [-357.6, -347, -344.1, -337.2, -331])
    d = asse2 - z            # metri a nord del binario 2
    sud, nord, cinque = tabella(LETTO_SUD, x), tabella(LETTO_NORD, x), tabella(LETTO_5, x)
    a = np.clip((d - 3) / 4, 0, 1)
    b = np.clip((d - 15.8) / 3, 0, 1)
    return float(sud + (nord - sud) * a + (cinque - nord) * b)


def liscia(punti, passo=1.5):
    # un binario non ha spigoli: si ricampiona ogni "passo" metri e si liscia (la punta e la coda restano ferme)
    linea = LineString(punti)
    n = max(2, round(linea.length / passo))
    q = np.array([linea.interpolate(k / n, normalized=True).coords[0] for k in range(n + 1)])
    for _ in range(40):
        q[1:-1] = q[1:-1] * 0.5 + (q[:-2] + q[2:]) * 0.25
    return q


def unisci(pezzi):
    catena = list(pezzi[0])
    for p in pezzi[1:]:
        p = list(p)
        capi = [(math.dist(catena[-1], p[0]), 0), (math.dist(catena[-1], p[-1]), 1), (math.dist(catena[0], p[0]), 2), (math.dist(catena[0], p[-1]), 3)]
        d, come = min(capi)
        if d > 0.5:
            raise SystemExit("binario non continuo")
        if come in (1, 2):
            p.reverse()
        catena = catena + p[1:] if come < 2 else p[:-1] + catena
    return catena


def maglia(poligono, quota, passo=4):
    # come in passo10, ma al centimetro (il bordo dei marciapiedi corre accanto alle rotaie)
    x0, z0, x1, z1 = poligono.bounds
    vertici, posti, triangoli = [], {}, []
    for gx in range(math.floor(x0 / passo), math.ceil(x1 / passo)):
        for gz in range(math.floor(z0 / passo), math.ceil(z1 / passo)):
            pezzo = poligono.intersection(box(gx * passo, gz * passo, (gx + 1) * passo, (gz + 1) * passo))
            for g in getattr(pezzo, "geoms", [pezzo]):
                if g.geom_type != "Polygon" or g.area < 0.02:
                    continue
                for tri in shapely.constrained_delaunay_triangles(g).geoms:
                    c = [(round(a, 2), round(b, 2)) for a, b in tri.exterior.coords[:3]]
                    verso = (c[1][0] - c[0][0]) * (c[2][1] - c[0][1]) - (c[1][1] - c[0][1]) * (c[2][0] - c[0][0])
                    if abs(verso) < 0.004:
                        continue
                    if verso > 0:
                        c.reverse()
                    for q in c:
                        if q not in posti:
                            posti[q] = len(vertici)
                            vertici.append(q)
                        triangoli.append(posti[q])
    return [w for a, b in vertici for w in (a, b, round(quota(a, b), 2))], triangoli


def intero(g):
    pezzi = [q for q in getattr(g, "geoms", [g]) if q.geom_type == "Polygon" and q.area > 6]
    return pezzi


def main():
    vie = scarica()
    suolo = p10.Raster(p10.tasselli("ch.swisstopo.swissalti3d", "2", "swissalti3d"))
    dati_strade = utilita.leggi_json(p10.DATI / "strade.json")["strade"]
    centro = utilita.leggi_json(p10.DATI / "terreno.json")["centro_lv95"]
    spost = np.array([centro[0] - p10.ORIGINE[0], p10.ORIGINE[1] - centro[1]])

    def terra(x, z):
        r = [(a, b) for a in (-2, 0, 2) for b in (-2, 0, 2)]
        return float(np.nanmedian([suolo.quota(x + a, z + b)[0] for a, b in r])) + 0.1

    # --- binari ---
    linee = {n: liscia(unisci([vie[i] for i in pezzi])) for n, pezzi in BINARI.items()}
    linee = {n: q if q[0][0] < q[-1][0] else q[::-1] for n, q in linee.items()}      # tutti da ovest a est
    binari = [{"n": n, "p": [round(v, 3) for x, z in q for v in (x, letto(x, z), z)]} for n, q in linee.items()]
    assi = unary_union([LineString(q) for q in linee.values()])

    # --- carreggiate accanto (restano strade) ---
    vicine = []
    for s in dati_strade:
        p = np.array(s["p"]).reshape(-1, 3)[:, [0, 2]] + spost
        if s["g"] or s["b"] or len(p) < 2 or p[:, 0].max() < 1130 or p[:, 0].min() > 1530 or p[:, 1].max() < -440 or p[:, 1].min() > -290:
            continue
        vicine.append((s, LineString(p)))
    asfalto = unary_union([l.buffer(s["w"] / 2, cap_style="flat") for s, l in vicine if s["n"] != "Piazza Stazione" and s["n"] != "Viale G. Cattori"
                           and not (s["n"] == "Via Scazziga Vittore" and l.bounds[2] < 1275)])

    # --- piante ---
    edificio = unary_union([Polygon(vie[238368670]), Polygon(vie[238368654]), Polygon([(1209.5, -345.2), (1209.0, -334.3), (1219.4, -333.8), (1220.1, -346.8), (1209.6, -347.2)])]).buffer(0.05)
    chiosco = Polygon(vie[TETTI["chiosco"]])
    sagoma = assi.buffer(1.7, cap_style="flat")          # bordo del marciapiede: 1,70 m dall'asse del binario
    diagonale = Polygon(vie[TETTI["diagonale"]])
    testa = unary_union([
        Polygon([(1175.6, -357.6), (1173.3, -312.6), (1184.4, -312.2), (1186.0, -345.4), (1208.5, -347.2), (1208.5, -353), (1212, -356), (1212, -361), (1233, -364.2), (1235, -373.9), (1226.7, -375.6), (1186.4, -357)]),
        diagonale.buffer(0.4), Polygon([(1252, -372.4), (1296.5, -370.4), (1303, -374.6), (1303, -376), (1252, -378)])])
    m1 = Polygon([(1186, -345.5), (1253.5, -346.4), (1263, -343.4), (1263, -340.0), (1339.6, -338.4), (1359.2, -337.6), (1369.3, -337.3), (1382.8, -335.5),
                  (1402.1, -332.4), (1430, -331.6), (1436.4, -333.3), (1436.4, -339.6), (1380, -342.9), (1300, -347.3), (1243, -350.4), (1207.5, -352.4), (1186, -353)])
    m23 = Polygon(vie[MARCIAPIEDE_23]).buffer(0.55, join_style="mitre")
    marciapiede1 = m1.difference(sagoma).difference(asfalto.buffer(0.3))
    marciapiede23 = m23.difference(sagoma)
    testa = testa.difference(sagoma).difference(asfalto).difference(marciapiede1).difference(marciapiede23)
    piazza = Polygon([(1172.5, -313), (1180, -302.5), (1192, -293.8), (1210, -302.9), (1219, -306.6), (1229, -306.5), (1233, -302.5), (1236, -296), (1252.5, -296),
                      (1252, -306.6), (1271.5, -309.4), (1277, -317.4), (1273.5, -318), (1274.7, -331.6), (1279.8, -333.8), (1281.3, -339.3), (1263, -340), (1184.9, -346)])
    # l'edificio e' girato di 2,7 gradi: u lungo la facciata, v verso i binari (la stessa terna di stazione_disegno.js)
    def telaio(u, v):
        return (1235.94 + 0.99886 * u + 0.0478 * v, -330.8 + 0.0478 * u - 0.99886 * v)
    ripiano = Polygon([telaio(*q) for q in [(-26.4, -3), (26.4, -3), (26.4, 3), (-26.4, 3)]])
    scala = Polygon([telaio(*q) for q in [(-17.6, -4.9), (17.6, -4.9), (17.6, -3), (-17.6, -3)]])
    piazza = piazza.difference(ripiano).difference(scala).difference(testa).difference(asfalto).difference(marciapiede1).buffer(-0.02)
    grande = Polygon([(1174, -356), (1186.4, -356), (1226.7, -375.6), (1237, -378.4), (1253.8, -377.4), (1264.4, -377.4), (1281, -376.4), (1304, -375.6), (1356, -372.4),
                      (1392, -369.9), (1404, -368.6), (1426.4, -364.6), (1458, -359.8), (1468.1, -358.3), (1470.8, -391.2), (1356.8, -398.1), (1350.3, -402.6),
                      (1311.5, -405.9), (1291.4, -406.7), (1275, -405.4), (1254, -405.6), (1240, -402.4), (1218, -396), (1174, -366)])
    magazzino = Polygon(vie[TETTI["magazzino"]])
    piazzale = grande.difference(testa).difference(asfalto).difference(sagoma).buffer(-0.02)
    pieni = unary_union([marciapiede1, marciapiede23, testa, piazza, piazzale, edificio, chiosco])
    ovest_del_ponte = box(1206, -400, 1522, -300)       # sotto il ponte stradale resta la striscia semplice
    massicciata = assi.buffer(3.4).buffer(4).buffer(-4).union(Polygon([(1208, -353), (1208, -359), (1300, -352), (1300, -346)])).intersection(ovest_del_ponte).difference(pieni).buffer(-0.01)
    massicciata = massicciata.difference(asfalto)

    y1, y23 = (lambda x, z: tabella(MARCIAPIEDE_1_Y, x)), (lambda x, z: tabella(MARCIAPIEDE_23_Y, x))

    def y_testa(x, z):       # dal livello della strada (ovest) a quello dei marciapiedi; a sud scende verso la piazza
        f = min(max((x - 1186) / 22, 0), 1) if z < -345 else 0
        return terra(x, z) * (1 - f) + y1(x, z) * f

    def y_piazza(x, z):      # davanti alla facciata la piazza e' piana (204,0), ai lati dell'edificio sale verso i binari
        if z > -318 or x < 1190 or x > 1290:
            return terra(x, z)
        f = min((-318 - z) / 8, 1)
        g = min(max((-326 - z) / 14, 0), 1)
        return terra(x, -318) * (1 - f) + 204.02 * f + 0.82 * g

    def y_piazzale(x, z):    # sotto la tettoia del magazzino c'e' un piano di carico (nel modello): attorno e' piano
        return 204.98 if magazzino.buffer(4).contains(Point(x, z)) else terra(x, z)

    def y_scala(x, z):
        v = ((x - 1235.94) * 0.0478 - (z + 330.8) * 0.99886) / 1.0
        return 204.02 + 0.80 * min(max((v + 4.9) / 1.9, 0), 1)

    aree = []
    for nome, fondo, forma, quota in [("Stazione FFS, binario 1", "lastre", marciapiede1, y1), ("Stazione FFS, binari 2-3", "asfalto", marciapiede23, y23),
                                      ("Stazione FFS", "lastre", testa, y_testa), ("Piazza Stazione", "porfido", piazza, y_piazza), ("Stazione di Locarno", "lastre", ripiano, lambda x, z: 204.82), ("Stazione di Locarno", "lastre", scala, y_scala),
                                      ("Piazzale della stazione", "asfalto", piazzale, y_piazzale), ("Binari", "massicciata", massicciata, letto)]:
        for pezzo in intero(forma.simplify(0.03)):
            v, i = maglia(pezzo, quota)
            aree.append({"n": nome, "s": fondo, "v": v, "i": i})
            print(f"   {nome}: {pezzo.area:.0f} m2, {len(v) // 3} vertici, quota {min(v[2::3]):.2f} - {max(v[2::3]):.2f}")

    def contorno(i):
        return [round(v, 2) for q in vie[i][:-1] for v in q]

    dati = {
        "fonte": "(c) OpenStreetMap contributors, ODbL; Fonte: Ufficio federale di topografia swisstopo",
        "nota": "Creato da tools/geo/passo11_stazione.py: non modificare a mano",
        "origine": list(p10.ORIGINE), "aree": aree, "binari": binari,
        "tetti": {n: contorno(i) for n, i in TETTI.items()},
        "sostituiti": [contorno(i) for i in SOSTITUITI],
        "portali": [list(q) for q in PORTALI], "alberi": [list(q) for q in ALBERI],
    }
    USCITA.write_text(json.dumps(dati, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    print(f"Fatto: {USCITA} ({USCITA.stat().st_size / 1024:.0f} KB)")
    if "--mappa" in sys.argv:      # controllo a occhio delle piante
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
        _, a = plt.subplots(figsize=(22, 9))
        for q, colore in zip(aree, ["#c9b", "#9bc", "#cc9", "#c96", "#999", "#875", "#fa5", "#5af", "#f5a", "#5fa"]):
            v = np.array(q["v"]).reshape(-1, 3)
            a.tripcolor(v[:, 0], -v[:, 1], np.array(q["i"]).reshape(-1, 3), facecolors=v[np.array(q["i"]).reshape(-1, 3), 2].mean(1), cmap="viridis", vmin=203, vmax=206.5, edgecolors="k", lw=0.1)
        for l in linee.values():
            a.plot(l[:, 0], -l[:, 1], "r", lw=0.7)
        for s, l in vicine:
            a.plot(*(np.array(l.coords).T * [[1], [-1]]), "w--", lw=0.8)
        a.set_aspect("equal"); a.set_facecolor("#444"); a.set_xlim(1140, 1540); a.set_ylim(285, 425)
        plt.tight_layout(); plt.savefig(sys.argv[sys.argv.index("--mappa") + 1], dpi=75)


if __name__ == "__main__":
    main()
