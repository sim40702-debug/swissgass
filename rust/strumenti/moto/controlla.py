# Controlla i .glb e i .json dei veicoli (basta Python con numpy):  python3 strumenti/moto/controlla.py [id ...]
# - struttura glTF: accessor dentro i buffer, indici validi, numeri finiti, normali lunghe 1, allineamenti
# - verso dei triangoli concorde con le normali
# - triangoli per livello e peso del file
# - misure contro la scheda della fisica (crates/sg_fisica/src/scheda.rs): passo, raggi, carreggiata, gomme che toccano terra
# - nodi, materiali e voci del garage scritti nel json che esistono davvero nel file
import json
import re
import struct
import sys
from pathlib import Path

import numpy as np

RUST = Path(__file__).resolve().parents[2]
TIPI = {5120: "i1", 5121: "u1", 5122: "i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
QUANTI = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def leggi(f):
    b = f.read_bytes()
    magia, versione, lungo = struct.unpack_from("<4sII", b)
    assert magia == b"glTF" and versione == 2 and lungo == len(b), "testata"
    n, t = struct.unpack_from("<I4s", b, 12)
    g = json.loads(b[20:20 + n])
    m, t2 = struct.unpack_from("<I4s", b, 20 + n)
    assert t == b"JSON" and t2 == b"BIN\0" and n % 4 == 0 and m % 4 == 0, "blocchi"
    return g, b[28 + n:28 + n + m]


def scheda(nome):
    s = (RUST / "crates/sg_fisica/src/scheda.rs").read_text()
    m = re.search(r'static \w+: Scheda = Scheda \{[^}]*?sigla: "%s".*?\n\};' % nome, s, re.S)
    v = {k: float(x) for k, x in re.findall(r"\b(passo|raggio_davanti|raggio_dietro|carreggiata): ([0-9.]+)", m.group(0))}
    p = re.search(r"posto\(([0-9.]+), ([0-9.]+), \[([0-9.]+), ([0-9.]+)\]\)", m.group(0))
    v["posto"] = (0, float(p[2]) + float(p[4]), float(p[1]) / 2 - float(p[3])) if p else (-0.38, 0.50, 2.55 / 2 - 1.05)
    return v


def controlla(f):
    g, bin_ = leggi(f)
    guai, nome = [], f.stem

    def acc(i):
        a = g["accessors"][i]
        v = g["bufferViews"][a["bufferView"]]
        d, k = np.dtype(TIPI[a["componentType"]]), QUANTI[a["type"]]
        o = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        assert o % d.itemsize == 0 and o + a["count"] * k * d.itemsize <= len(bin_) and a["count"] * k * d.itemsize <= v["byteLength"], "accessor %d fuori" % i
        return np.frombuffer(bin_, d, a["count"] * k, o).reshape(a["count"], k)
    mesh, storti, tot_t = {}, 0, 0
    for m in g["meshes"]:
        n, P_ = 0, []
        for p in m["primitives"]:
            a = p["attributes"]
            P, N, I = acc(a["POSITION"]).astype(float), acc(a["NORMAL"]).astype(float), acc(p["indices"]).astype(int).reshape(-1, 3)
            for k, i in a.items():
                assert g["accessors"][i]["count"] == len(P), k
                assert np.isfinite(acc(i).astype(float)).all(), "numeri non finiti"
            assert I.max() < len(P) and p["material"] < len(g["materials"])
            q = g["accessors"][a["POSITION"]]
            assert np.allclose(q["min"], P.min(axis=0), atol=1e-5) and np.allclose(q["max"], P.max(axis=0), atol=1e-5), "limiti"
            l = np.linalg.norm(N, axis=1)
            if np.abs(l - 1).max() > 2e-3:
                guai.append("%s: normali non unitarie" % m["name"])
            fn = np.cross(P[I[:, 1]] - P[I[:, 0]], P[I[:, 2]] - P[I[:, 0]])
            area = np.linalg.norm(fn, axis=1)
            contro = (np.sum(fn * N[I].sum(axis=1), axis=1) < 0) & (area > 2e-7)
            if m["name"].endswith("lod0"):
                storti += int(contro.sum())
                tot_t += len(I)
            n += len(I)
            P_.append(P)
        mesh[m["name"]] = (n, np.concatenate(P_))
    if storti > tot_t * 0.002:
        guai.append("%d triangoli su %d con la normale contraria" % (storti, tot_t))
    nodi = {n["name"]: n for n in g["nodes"]}
    if len(nodi) != len(g["nodes"]):
        guai.append("nomi di nodi doppi")
    lod = [0, 0, 0]
    for n in g["nodes"]:
        if "mesh" in n:
            lod[int(n["name"][-1])] += mesh[g["meshes"][n["mesh"]]["name"]][0]
    d = json.load(open(f.with_suffix(".json")))
    s = scheda(nome)
    for k in ("passo", "raggio_davanti", "raggio_dietro") + (("carreggiata",) if "carreggiata" in d else ()):
        if abs(d[k] - s[k]) > 1e-6:
            guai.append("%s: json %s, fisica %s" % (k, d[k], s[k]))
    # posizione nel mondo dei nodi, seguendo i padri
    padre = {c: i for i, n in enumerate(g["nodes"]) for c in n.get("children", [])}

    def mondo(i):
        n = g["nodes"][i]
        x, y, z, w = n.get("rotation", [0, 0, 0, 1])
        R = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
        t = np.array(n.get("translation", [0, 0, 0]), float)
        if i in padre:
            Rp, tp = mondo(padre[i])
            return Rp @ R, Rp @ t + tp
        return R, t
    ruote = {"ruota_davanti": "raggio_davanti", "ruota_dietro": "raggio_dietro"} if "carreggiata" not in d else {"ruota_as": "raggio_davanti", "ruota_ad": "raggio_davanti", "ruota_ps": "raggio_dietro", "ruota_pd": "raggio_dietro"}
    ind = {n["name"]: i for i, n in enumerate(g["nodes"])}
    centri = {}
    for r, k in ruote.items():
        R, t = mondo(ind[r])
        centri[r] = t
        i = ind[r + "_lod0"]
        P = mesh[g["meshes"][g["nodes"][i]["mesh"]]["name"]][1]
        Rm, tm = mondo(i)
        Q = P @ Rm.T + tm
        rag = np.hypot(Q[:, 1] - t[1], Q[:, 2] - t[2]).max()
        if abs(rag - s[k]) > 0.004:
            guai.append("%s: raggio del modello %.4f, fisica %.4f" % (r, rag, s[k]))
        if abs(Q[:, 1].min()) > 0.004:
            guai.append("%s: la gomma sta a %.4f m da terra" % (r, Q[:, 1].min()))
    a, p = [c for r, c in centri.items() if ruote[r] == "raggio_davanti"], [c for r, c in centri.items() if ruote[r] == "raggio_dietro"]
    if abs(p[0][2] - a[0][2] - s["passo"]) > 1e-3:
        guai.append("passo del modello %.4f" % (p[0][2] - a[0][2]))
    if s["carreggiata"] and abs(abs(a[0][0] - a[1][0]) - s["carreggiata"]) > 1e-3:
        guai.append("carreggiata del modello %.4f" % abs(a[0][0] - a[1][0]))
    lontano = float(np.linalg.norm(np.array(d["bacino"]) - s["posto"]))
    if lontano > 0.065:                              # la SM 450 sta a 0.062: il perno del bacino e' piu' basso del "posto"
        guai.append("bacino a %.3f m dal posto_pilota della fisica" % lontano)
    mat = {m["name"] for m in g["materials"]}
    for n in d["nodi"]:
        if n not in nodi:
            guai.append("nodo mancante " + n)
    if "garage" in d:
        for k, v in d["garage"]["colori"].items():
            for m in v:
                if m not in mat:
                    guai.append("garage %s: materiale mancante %s" % (k, m))
        for n in d["garage"]["pezzi_staccabili"]:
            if n not in nodi:
                guai.append("garage: nodo mancante " + n)
    for l in range(3):
        for n in d["nodi"]:
            if l == 0 and n + "_lod0" not in nodi:
                guai.append("nodo senza mesh: " + n)
    print("%-11s %5.2f MB  triangoli %6d / %5d / %4d  materiali %2d  normali contrarie %d  bacino-fisica %.3f m  %s" % (nome, f.stat().st_size / 1e6, *lod, len(mat), storti, lontano, "TUTTO BENE" if not guai else "GUAI: " + "; ".join(guai)))
    return not guai


if __name__ == "__main__":
    files = sorted((RUST / "risorse/moto").glob("*.glb")) + sorted((RUST / "risorse/auto").glob("*.glb"))
    if "--cartella" in sys.argv:
        files = sorted(Path(sys.argv[sys.argv.index("--cartella") + 1]).glob("*.glb"))
    ids = [a for a in sys.argv[1:] if not a.startswith("--") and "/" not in a]
    ok = [controlla(f) for f in files if f.stem != "pilota" and (not ids or f.stem in ids)]
    sys.exit(0 if all(ok) else 1)
