#!/usr/bin/env python3
"""Scarica le texture fotografiche CC0 (Poly Haven), le riduce e le impacchetta per il gioco.

    python3 tools/grafica/scarica_texture.py [cartella_temporanea]      (servono Pillow e numpy)

Per ogni set scrive in anteprima/grafica/texture/<strato>/:
    colore.jpg   albedo sRGB (tinta corretta se la tabella lo dice: "media" = colore medio voluto)
    rilievo.jpg  R, G = normale OpenGL (+Y = su), B = ruvidita'       (lineare)
    altezza.jpg  altezza 0-1 moltiplicata per l'occlusione ambientale (lineare, grigio)
e poi texture.json (misure e medie) e LICENZE.md. I file di partenza (2K) restano nella cartella temporanea.
Per cambiare una texture basta cambiare l'ID nella tabella e rilanciare.
"""
import datetime, io, json, pathlib, subprocess, sys
import numpy as np
from PIL import Image, ImageFile

ImageFile.MAXBLOCK = 16 * 1048576      # JPEG "optimize" ha bisogno di tutto il file in memoria

RADICE = pathlib.Path(__file__).resolve().parents[2]
USCITA = RADICE / "anteprima/grafica/texture"
LATO = 1024

# strato del gioco: ID di Poly Haven, colore medio voluto (sRGB 0-255, None = quello della foto), quanta saturazione tenere
SET = {
    "asfalto": ("asphalt_04", (104, 104, 106), 0.5),
    "asfaltoRovinato": ("asphalt_02", (98, 98, 100), 0.6),
    "cemento": ("concrete_wall_008", (158, 156, 150), 0.6),
    "intonaco": ("painted_plaster_wall", (226, 224, 219), 0.4),
    "erba": ("forrest_ground_01", (96, 108, 62), 0.62),
    "terra": ("forest_leaves_03", (92, 80, 56), 0.9),
    "roccia": ("rock_face_03", (134, 130, 122), 0.45),
    "ghiaia": ("ganges_river_pebbles", (134, 131, 126), 0.8),
    "legno": ("weathered_planks", (118, 96, 74), 0.9),
    "corteccia": ("bark_willow_02", (100, 86, 72), 0.8),
    "cortecciaPino": ("pine_bark", (104, 82, 66), 0.9),
    "pietrisco": ("gray_rocks", (122, 118, 112), 0.8),
    "sasso": ("castle_wall_slates", (138, 132, 120), 0.75),
    "coppi": ("clay_roof_tiles_02", (158, 96, 72), 0.6),
    "piode": ("roof_slates_02", (104, 101, 97), 0.4),
    "cubetti": ("patterned_cobblestone", (118, 108, 104), 1.0),
    "selciato": ("cobblestone_floor_001", (134, 131, 125), 0.8),
}


def curl(url):
    return subprocess.run(["curl", "-sSfL", "-m", "180", "--retry", "3", "-A", "curl", url], check=True, capture_output=True).stdout


def lineare(v):
    return np.where(v <= 0.04045, v / 12.92, ((v + 0.055) / 1.055) ** 2.4)


def srgb(v):
    v = np.clip(v, 0, 1)
    return np.where(v <= 0.0031308, v * 12.92, 1.055 * v ** (1 / 2.4) - 0.055)


def immagine(temp, id_, file, nomi, canali):
    """La mappa piu' adatta a 2K in jpg, gia' ridotta a LATO. None se il set non ce l'ha."""
    for nome in nomi:
        voce = file.get(nome, {}).get("2k", {}).get("jpg")
        if not voce:
            continue
        locale = temp / f"{id_}_{nome}.jpg"
        if not locale.exists():
            locale.write_bytes(curl(voce["url"]))
        im = Image.open(locale).convert("RGB" if canali == 3 else "L")
        w, h = im.size
        q = min(w, h)                                  # i set rettangolari si tagliano al quadrato di sinistra in basso
        return np.asarray(im.crop((0, h - q, q, h)).resize((LATO, LATO), Image.LANCZOS), dtype=np.float32) / 255
    return None


def salva(a, percorso, qualita):
    im = Image.fromarray(np.clip(a * 255 + 0.5, 0, 255).astype(np.uint8))
    im.save(percorso, quality=qualita, subsampling=0, optimize=True)
    return percorso.stat().st_size


def senza_onde(h, raggio=70):
    """Toglie dall'altezza le gobbe larghe (piu' di 'raggio' punti): nel gioco l'altezza serve per fughe, crepe e sassi.
    Filtro gaussiano con la trasformata di Fourier: la texture resta senza giunture."""
    f = np.fft.fftfreq(LATO)
    g = np.exp(-2 * (np.pi * raggio) ** 2 * (f[:, None] ** 2 + f[None, :] ** 2))
    h = h - 0.9 * np.real(np.fft.ifft2(np.fft.fft2(h) * g))
    a, b = np.percentile(h, 0.5), np.percentile(h, 99.5)
    return np.clip((h - a) / max(b - a, 1e-4), 0, 1).astype(np.float32)


def main():
    temp = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/texture_polyhaven")
    temp.mkdir(parents=True, exist_ok=True)
    elenco = json.loads(curl("https://api.polyhaven.com/assets?t=textures"))
    oggi = datetime.date.today().isoformat()
    dati, righe, totale = {}, [], 0
    for strato, (id_, media, satura) in SET.items():
        file = json.loads(curl("https://api.polyhaven.com/files/" + id_))
        cartella = USCITA / strato
        cartella.mkdir(parents=True, exist_ok=True)
        colore = lineare(immagine(temp, id_, file, ["Diffuse", "diffuse", "Color"], 3))
        grigio = colore @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)
        colore = grigio[..., None] + (colore - grigio[..., None]) * satura
        if media:
            colore = colore * (lineare(np.array(media) / 255) / np.maximum(colore.mean((0, 1)), 1e-4))
        normale = immagine(temp, id_, file, ["nor_gl"], 3)
        if normale is None:
            raise SystemExit(f"{id_}: manca la normale OpenGL")
        n = normale * 2 - 1
        n /= np.maximum(np.linalg.norm(n, axis=2, keepdims=True), 1e-5)       # la riduzione accorcia i vettori
        ruvido = immagine(temp, id_, file, ["Rough", "rough"], 1)
        ao = immagine(temp, id_, file, ["AO", "ao"], 1)
        alto = immagine(temp, id_, file, ["Displacement", "displacement"], 1)
        if alto is None:
            alto = grigio
        a, b = np.percentile(alto, 1), np.percentile(alto, 99)
        alto = np.clip((alto - a) / max(b - a, 1e-4), 0, 1)
        if strato != "roccia":
            alto = senza_onde(alto)
        if ao is not None:
            alto = alto * (0.35 + 0.65 * ao)
        ruvido = ruvido if ruvido is not None else np.full((LATO, LATO), 0.85, np.float32)
        peso = salva(srgb(colore), cartella / "colore.jpg", 88)
        peso += salva(np.dstack([n[..., 0] * 0.5 + 0.5, n[..., 1] * 0.5 + 0.5, ruvido]), cartella / "rilievo.jpg", 90)
        peso += salva(alto, cartella / "altezza.jpg", 85)
        totale += peso
        info = elenco[id_]
        metri = round(info["dimensions"][0] / 1000, 2)
        dati[strato] = {"id": id_, "metri": metri, "ruvidita": round(float(ruvido.mean()), 3)}
        autori = ", ".join(info.get("authors", {}).keys())
        mod = "ridotta a 1024, normale/ruvidita' e altezza x AO impacchettate" + (", tinta e saturazione corrette" if media else "")
        righe.append(f"| `{strato}` | {info['name']} | `{id_}` | {autori} | https://polyhaven.com/a/{id_} | {metri} m | {mod} |")
        print(f"{strato:16} {id_:24} {metri} m  {peso / 1024:.0f} KB  ruvidita' {ruvido.mean():.2f}")
    (USCITA / "texture.json").write_text(json.dumps(dati, indent=1) + "\n")
    (USCITA / "LICENZE.md").write_text(
        "# Texture fotografiche: fonti e licenze\n\n"
        f"Tutte da **Poly Haven** (https://polyhaven.com), licenza **CC0 1.0** (https://creativecommons.org/publicdomain/zero/1.0/):\n"
        f"uso libero anche commerciale, attribuzione non obbligatoria. Scaricate il {oggi} con `tools/grafica/scarica_texture.py`.\n\n"
        "| Strato | Nome | ID | Autori | Pagina | Misura reale | Modifiche |\n|---|---|---|---|---|---|---|\n" + "\n".join(righe) + "\n\n"
        "Gli altri strati (`granito`, `metallo`, `fogliame`) sono generati dal codice del gioco (`src/grafica/pbr_generatori.js`).\n")
    print(f"totale {totale / 1048576:.1f} MB")


if __name__ == "__main__":
    main()
