# Crea uno degli altri veicoli:  blender -b -t 2 -P crea_veicolo.py -- --veicolo naked890 [--veloce] [--fuori cartella]
# --veloce: solo il livello 0 e senza ombre cotte (per provare le forme).
import json
import os
import sys
import time
from pathlib import Path

QUI = Path(__file__).resolve().parent
sys.path.insert(0, str(QUI))
sys.dont_write_bytecode = True
ARG = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
ID = ARG[ARG.index("--veicolo") + 1]
os.environ["SG_VEICOLO"] = ID
VELOCE = "--veloce" in ARG

import bpy  # noqa: E402
import numpy as np  # noqa: E402

import crea  # noqa: E402
import grafica  # noqa: E402
import posa  # noqa: E402
from forme import O, officina, unita  # noqa: E402
from glb import Glb, dir_gioco, nel_gioco, quaternione  # noqa: E402
from misure import *  # noqa: E402,F403

import importlib  # noqa: E402

MODULI = {"naked890": "naked", "strada700": "strada", "sport1000": "sport", "scooter125": "scooter", "sm690": "sm690", "enduro450": "enduro", "driftgt": "drift"}
V = importlib.import_module(MODULI[ID])
AUTO = getattr(V, "AUTO", False)
FUORI = Path(ARG[ARG.index("--fuori") + 1]) if "--fuori" in ARG else QUI.parents[1] / "risorse" / ("auto" if AUTO else "moto")
TMP = Path(bpy.app.tempdir)
M = crea.MATERIALI
M.update({
    "scritte": dict(colore=(0.9, 0.9, 0.9), ruvido=0.34, vernice=0.4),
    "scritte_nere": dict(colore=(0.012, 0.012, 0.013), ruvido=0.34, vernice=0.4),
    "plexiglass": dict(colore=(0.10, 0.12, 0.14), ruvido=0.03, alfa=0.35),
    "luce_targa": dict(colore=(0.9, 0.9, 0.86), ruvido=0.2, luce=(0.5, 0.5, 0.46)),
    "parabola": dict(colore=(0.88, 0.885, 0.89), metallo=1.0, ruvido=0.07),
})
M.update(getattr(V, "MATERIALI", {}))
if hasattr(V, "NODI_IN_PIU"):
    crea.NODI.update(V.NODI_IN_PIU)
if hasattr(V, "NODI"):
    crea.NODI.clear()
    crea.NODI.update(V.NODI)


def crea_file():
    grafica.atlante_piccolo(TMP / "atlante.jpg", V.GRAFICA)
    grafica.strumento(TMP / "strumento.jpg", V.NOME)
    grafica.grane(TMP)
    livelli, conteggi = {}, {}
    budget = getattr(V, "BUDGET", {0: 100000, 1: 24000, 2: 4200})
    for lod in (0,) if VELOCE else (0, 1, 2):
        t0 = time.time()
        officina({0: 1.0, 1: 0.5, 2: 0.28}[lod], lod)
        V.costruisci()
        pezzi = [p for p in O.pezzi if len(p.F)]
        n = sum(len(p.F) for p in pezzi)
        if lod == 0:
            conta = {}
            for p in pezzi:
                conta[p.nodo, p.mat] = conta.get((p.nodo, p.mat), 0) + len(p.F)
            print("piu' pesanti:", sorted(((v, *k) for k, v in conta.items()), reverse=True)[:14], flush=True)
        if n > budget[lod] and not VELOCE:
            pezzi = crea.riduci(pezzi, budget[lod], lod)
        if VELOCE:
            import finitura
            omb = {id(p): (finitura.normali_angoli(p), np.ones((len(p.F), 3))) for p in pezzi}
        else:
            omb = crea.ombre(pezzi, {0: 36, 1: 28, 2: 20}[lod])
        livelli[lod] = (pezzi, omb)
        print("LOD%d: %d -> %d triangoli (%.0f s)" % (lod, n, sum(len(p.F) for p in pezzi), time.time() - t0), flush=True)
    g = Glb()
    usati = sorted({p.mat for pz, _ in livelli.values() for p in pz})
    crea.aggiungi_materiali(g, usati, M)
    Rs = crea.assi_sterzo_gioco()
    nome0 = "auto" if AUTO else "moto"
    indici = {nome0: g.nodo(nome0, extra={"veicolo": ID, "nota": "origine a terra a meta' del passo, -Z avanti, +Y su"})}
    mondo = {nome0: (np.zeros(3), np.eye(3))}
    for nome, (padre, perno, storto) in crea.NODI.items():
        pos = np.zeros(3) if perno is None else nel_gioco(perno)
        R = storto if isinstance(storto, np.ndarray) else (Rs if storto else np.eye(3))
        pp, Rp = mondo[padre]
        indici[nome] = g.nodo(nome, indici[padre], Rp.T @ (pos - pp), quaternione(Rp.T @ R) if not np.allclose(Rp, R) else None)
        mondo[nome] = (pos, R)
        for lod, (pezzi, omb) in livelli.items():
            miei = [p for p in pezzi if p.nodo == nome]
            if not miei:
                continue
            parti, tot = crea.parti_mesh(miei, omb, pos, R)
            conteggi.setdefault("lod%d" % lod, {})[nome] = tot
            g.nodo("%s_lod%d" % (nome, lod), indici[nome], mesh=g.mesh("%s_lod%d" % (nome, lod), parti))
    byte = g.scrivi(FUORI / (ID + ".glb"))
    print("%s.glb %.2f MB, materiali %d" % (ID, byte / 1e6, len(usati)))
    for k, v in conteggi.items():
        print(k, sum(v.values()), v)
    return conteggi, usati


def t(v):
    return [round(float(x), 4) + 0.0 for x in v]


def scrivi_json(conteggi, usati):
    L = {"sinistra": np.array([1.0, 1, 1]), "destra": np.array([1.0, -1, 1])}
    rif = posa.riferimento(QUI.parents[1] / "risorse" / "moto")
    p = V.PUNTI
    if AUTO:
        dati = V.dati_json(rif, t)
    else:
        mani = {k: (nel_gioco(MANOPOLA * s), dir_gioco(unita(D_MANOPOLA * s))) for k, s in L.items()}
        piedi = {k: nel_gioco(PEDANA * s) for k, s in L.items()}
        ossa, occhi, avvisi = posa.posa(rif, nel_gioco(BACINO), mani, piedi, **V.POSA)
        if avvisi:
            print("ATTENZIONE posa:", avvisi)
        for k in ossa["mano_s"], ossa["mano_d"]:
            pass
        dati = {
            "nome": V.NOME, "assi": "metri; +X destra, +Y su, -Z avanti; origine a terra a meta' del passo",
            "passo": PASSO, "raggio_davanti": R_DAV + ALZA, "raggio_dietro": R_DIE + ALZA,
            "larghezza_gomma_davanti": V.GOMME[0], "larghezza_gomma_dietro": V.GOMME[1],
            "perno_ruota_davanti": t(nel_gioco(DAVANTI)), "perno_ruota_dietro": t(nel_gioco(DIETRO)),
            "perno_forcellone": t(nel_gioco(PERNO_FORCELLONE)), "perno_sterzo": t(nel_gioco(PERNO_STERZO)),
            "asse_sterzo": t(dir_gioco(ASSE)), "inclinazione_sterzo_gradi": round(float(np.degrees(INCL)), 2),
            "sterzo_massimo_gradi": p.get("sterzo", 34.0), "corsa_forcella": p.get("corsa", (0.12, 0.12))[0], "corsa_ruota_dietro": p.get("corsa", (0.12, 0.12))[1],
            "mani": {k: {"centro": t(mani[k][0]), "asse_verso_fuori": t(mani[k][1]), "polso": ossa["mano_" + k[0]]["inizio"]} for k in L},
            "piedi": {k: {"pedana": t(piedi[k]), "caviglia": ossa["piede_" + k[0]]["inizio"]} for k in L},
            "sella": t(nel_gioco(SELLA)), "bacino": t(nel_gioco(BACINO)), "occhi": occhi,
            "faro": {"centro": t(nel_gioco(p["faro"])), "direzione": t(dir_gioco(unita(np.array([1.0, 0, -0.03]))))},
            "luce_stop": t(nel_gioco(p["stop"])), "targa": t(nel_gioco(p["targa"])),
            "frecce": {k: [t(nel_gioco(np.array(p[c]) * s)) for s in L.values()] for k, c in (("davanti", "frecce_d"), ("dietro", "frecce_p"))},
            "scarichi": [{"uscita": t(nel_gioco(a)), "direzione": t(dir_gioco(unita(np.asarray(b, float))))} for a, b in p["scarichi"]()],
            "nodi": {n: {"padre": q, "perno": t(nel_gioco(c)) if c is not None else [0, 0, 0]} for n, (q, c, _) in crea.NODI.items()},
            "pilota": {"modello": "pilota.glb", "nota": "posa di riposo per questo veicolo: stesse ossa e lunghezze di sm450.json", "ossa": ossa},
            "distanze_lod": [12.0, 45.0],
        }
        if p.get("catena", True):
            dati["pignone"], dati["corona"] = {"centro": t(nel_gioco(PIGNONE)), "denti": 14}, {"denti": 42}
        else:
            dati["trasmissione"] = "cinghia nel carter (niente catena)"
    dati["garage"] = V.GARAGE
    dati["materiali"] = usati
    dati["triangoli"] = {"auto" if AUTO else "moto": conteggi}
    json.dump(dati, open(FUORI / (ID + ".json"), "w"), ensure_ascii=False, indent=1)


if __name__ == "__main__":
    FUORI.mkdir(parents=True, exist_ok=True)
    c, usati_ = crea_file()
    scrivi_json(c, usati_)
