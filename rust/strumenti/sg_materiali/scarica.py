# Scarica da Poly Haven (CC0) i materiali della libreria e li prepara per sg_materiali.
#   python3 scarica.py cartella_di_lavoro
# Per ogni strato scrive NOME_a.png (colore + altezza) e NOME_b.png (normale x, y; ruvidita'; occlusione), 1024 x 1024.
# Il colore medio di ogni immagine viene portato a quello dichiarato in sg_forme/src/strato.rs: cosi' le tinte del gioco
# sono prevedibili. Aggiorna anche la tabella in rust/ASSET_LICENZE.md.
import concurrent.futures as cf, json, os, re, sys, urllib.request
import numpy as np
from PIL import Image

QUI = os.path.dirname(os.path.abspath(__file__))
LATO = 1024
# strato: (id Poly Haven, quanta saturazione tenere, contrasto del colore, ruvidita' x, + )
SCELTA = {
    "asfalto": ("asphalt_04", 0.15, 1.35, 1.0, 0.0), "asfalto_vecchio": ("asphalt_02", 0.35, 1.0, 1.0, 0.0),
    "cemento": ("concrete_wall_008", 0.5, 1.0, 1.0, 0.0), "lastre": ("concrete_pavement_02", 0.35, 1.1, 1.0, 0.0),
    "porfido": ("patterned_cobblestone", 0.9, 1.25, 1.0, 0.0), "ciottoli": ("multicolored_pebble_floor", 0.6, 0.75, 1.0, 0.0),
    "granito": ("pebble_cemented_floor", 0.2, 0.9, 0.7, 0.1), "intonaco_liscio": ("painted_plaster_wall", 0.3, 1.0, 1.0, 0.0),
    "intonaco_ruvido": ("beige_wall_002", 0.2, 1.2, 1.0, 0.0), "intonaco_vecchio": ("plastered_stone_wall", 0.3, 0.8, 1.0, 0.0),
    "muro_sasso": ("japanese_stone_wall", 0.6, 1.0, 1.0, 0.0), "muro_rustico": ("broken_wall", 0.7, 1.0, 1.0, 0.0),
    "mattoni": ("brick_wall_10", 1.0, 1.0, 1.0, 0.0), "coppi": ("clay_roof_tiles_02", 0.62, 0.85, 1.0, 0.0),
    "tegole_piane": ("clay_roof_tiles_03", 0.7, 0.9, 1.0, 0.0), "piode": ("roof_slates_02", 0.6, 1.0, 1.0, 0.0),
    "tetto_piatto": ("gravel_floor_02", 0.5, 1.0, 1.0, 0.0), "lamiera": ("box_profile_metal_sheet", 0.05, 1.0, 1.0, 0.0),
    "legno": ("weathered_planks", 1.0, 1.0, 1.0, 0.0), "legno_verniciato": ("weathered_planks", 0.1, 0.55, 0.8, 0.0),
    "metallo": ("blue_metal_plate", 0.05, 0.6, 1.0, 0.0), "ghiaia": ("floor_pebbles_01", 0.7, 1.15, 1.0, 0.0),
    "massicciata": ("gray_rocks", 0.8, 1.0, 1.0, 0.0), "terra": ("brown_mud_dry", 0.8, 1.0, 1.0, 0.0),
    "prato": ("forrest_ground_01", 0.9, 1.0, 1.0, 0.0), "prato_alto": ("leafy_grass", 0.7, 1.0, 1.0, 0.0),
    "sottobosco": ("forest_leaves_03", 0.9, 1.0, 1.0, 0.0), "muschio": ("forest_leaves_02", 0.6, 0.9, 1.0, 0.0),
    "roccia": ("rock_face_03", 0.35, 1.0, 1.0, 0.0), "falesia": ("marble_cliff_01", 0.3, 0.9, 1.0, 0.0),
    "ghiaione": ("rocky_trail", 0.5, 1.0, 1.0, 0.0), "riva": ("ganges_river_pebbles", 0.7, 0.9, 1.0, 0.0),
    "neve": ("snow_02", 0.6, 1.0, 1.0, 0.0), "corteccia_scura": ("bark_brown_02", 0.8, 1.0, 1.0, 0.0),
    "corteccia_platano": ("japanese_zelkova_bark", 0.6, 1.0, 1.0, 0.0), "corteccia_betulla": ("sakura_bark", 0.15, 0.8, 1.0, 0.0),
    "corteccia_conifera": ("pine_bark", 0.8, 1.0, 1.0, 0.0), "tronco_palma": ("palm_tree_bark", 0.8, 1.0, 1.0, 0.0),
    "tessuto": ("rough_linen", 0.1, 0.8, 1.0, 0.0), "bianco": (None, 0, 0, 0.5, 0.0),
}

def apri(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "texture-fetch/1.0"}), timeout=120).read()

def scarica(ident, cache):
    d = os.path.join(cache, ident)
    os.makedirs(d, exist_ok=True)
    elenco = os.path.join(d, "file.json")
    if not os.path.exists(elenco):
        open(elenco, "wb").write(apri("https://api.polyhaven.com/files/" + ident))
        open(os.path.join(d, "info.json"), "wb").write(apri("https://api.polyhaven.com/info/" + ident))
    j = json.load(open(elenco))
    voluti = {"colore": ("diffuse", "col"), "normale": ("nor_dx",), "normale_gl": ("nor_gl",), "ruvido": ("rough",), "ao": ("ao",), "altezza": ("displacement", "disp")}
    for nome, prove in voluti.items():
        f = os.path.join(d, nome + ".jpg")
        if os.path.exists(f):
            continue
        k = next((x for p in prove for x in j if x.lower().startswith(p)), None)
        if k is None:
            continue
        mis = j[k].get("2k") or j[k]["1k"]
        tipo = mis.get("jpg") or mis.get("png")
        open(f, "wb").write(apri(tipo["url"]))
    return d

def lineare(x):
    return np.where(x <= 0.04045, x / 12.92, ((x + 0.055) / 1.055) ** 2.4)
def srgb(x):
    x = np.clip(x, 0, 1)
    return np.where(x <= 0.0031308, x * 12.92, 1.055 * x ** (1 / 2.4) - 0.055)

def leggi(d, nome, modo):
    f = os.path.join(d, nome + ".jpg")
    if not os.path.exists(f):
        return None
    im = Image.open(f)
    if im.mode in ("I;16", "I"):
        a = np.asarray(im).astype(np.float32); im = Image.fromarray((a / max(a.max(), 1) * 255).astype(np.uint8))
    return np.asarray(im.convert(modo).resize((LATO, LATO), Image.LANCZOS)).astype(np.float32) / 255

def prepara(nome, tinta, cache, uscita):
    ident, sat, con, rx, rp = SCELTA[nome]
    voluto = lineare(np.array(tinta) / 255.0)
    if ident is None:
        a = np.zeros((LATO, LATO, 4)); a[..., :3] = np.array(tinta) / 255; a[..., 3] = 0.5
        b = np.zeros_like(a); b[..., 0:2] = 0.5; b[..., 2] = 0.55; b[..., 3] = 1
    else:
        d = scarica(ident, cache)
        c = lineare(leggi(d, "colore", "RGB"))
        l = (c * [0.2126, 0.7152, 0.0722]).sum(-1, keepdims=True)
        c = l + (c - l) * sat                       # saturazione
        # via le macchie grandi che si ripeterebbero a vista: divide per la media locale larga
        pic = np.asarray(Image.fromarray((np.clip(srgb(np.repeat(l, 3, -1)), 0, 1) * 255).astype(np.uint8)).resize((8, 8), Image.BOX).resize((LATO, LATO), Image.BICUBIC)).astype(np.float32) / 255
        largo = lineare(pic)[..., :1]
        c = c * (l.mean() / np.maximum(largo, 1e-3)) ** 0.7
        m = c.reshape(-1, 3).mean(0)
        c = c * (voluto / np.maximum(m, 1e-4))      # colore medio dichiarato
        c = voluto * np.maximum(c / voluto, 1e-4) ** con
        c = c * (voluto / c.reshape(-1, 3).mean(0))
        h = leggi(d, "altezza", "L")
        h = np.full((LATO, LATO), 0.5, np.float32) if h is None else h
        lo, hi = np.percentile(h, [1, 99]); h = np.clip((h - lo) / max(hi - lo, 1e-3), 0, 1)
        n = leggi(d, "normale", "RGB")
        if n is None:                                # solo versione OpenGL: il verde va girato
            n = leggi(d, "normale_gl", "RGB"); n[..., 1] = 1 - n[..., 1]
        r = leggi(d, "ruvido", "L"); r = np.full((LATO, LATO), 0.8, np.float32) if r is None else r
        o = leggi(d, "ao", "L"); o = np.ones((LATO, LATO), np.float32) if o is None else o
        a = np.dstack([srgb(c), h]); b = np.dstack([n[..., 0], n[..., 1], np.clip(r * rx + rp, 0.04, 1), o])
    for q, s in ((a, "a"), (b, "b")):
        Image.fromarray((np.clip(q, 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA").save(os.path.join(uscita, f"{nome}_{s}.png"))
    return nome

def main():
    lavoro = sys.argv[1]
    cache, uscita = os.path.join(lavoro, "cache"), os.path.join(lavoro, "pronti")
    os.makedirs(uscita, exist_ok=True)
    testo = open(os.path.join(QUI, "../../crates/sg_forme/src/strato.rs"), encoding="utf8").read()
    strati = re.findall(r'(\w+) = "(\w+)", ([\d.]+), [\d.]+, \[(\d+), (\d+), (\d+)\]', testo)
    ids = sorted({v[0] for v in SCELTA.values() if v[0]})
    with cf.ThreadPoolExecutor(6) as ex:
        list(ex.map(lambda i: scarica(i, cache), ids))
    for s in strati:
        print(prepara(s[1], [int(x) for x in s[3:6]], cache, uscita), flush=True)
    righe = ["| Strato | Materiale | Autori | Pagina | Licenza |", "|---|---|---|---|---|"]
    for s in strati:
        i = SCELTA[s[1]][0]
        if i:
            info = json.load(open(os.path.join(cache, i, "info.json")))
            righe.append(f"| `{s[1]}` | {info['name']} (`{i}`) | {', '.join(info['authors'])} | https://polyhaven.com/a/{i} | CC0 |")
    f = os.path.join(QUI, "../../ASSET_LICENZE.md")
    t = open(f, encoding="utf8").read() if os.path.exists(f) else "# Risorse esterne\n\nTutte CC0.\n\n<!-- materiali -->\n<!-- fine materiali -->\n"
    t = re.sub(r"<!-- materiali -->.*?<!-- fine materiali -->", lambda _: "<!-- materiali -->\n## Materiali (Poly Haven)\n\nPreparati da `strumenti/sg_materiali`: ridotti a 1024 punti, colore medio e contrasto regolati, macchie grandi attenuate, compressi in BC7.\n\n" + "\n".join(righe) + "\n<!-- fine materiali -->", t, flags=re.S)
    open(f, "w", encoding="utf8").write(t)

main()
