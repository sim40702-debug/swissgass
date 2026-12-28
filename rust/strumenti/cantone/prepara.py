#!/usr/bin/env python3
"""Prepara `rust/risorse/cantone.json`: la mappa di tutto il cantone in forma compatta.

Legge i file della versione 0.18.0 (cartella `anteprima/cantone`, fatta da `tools/geo/cantone.py`):
  cantone.json   confine, distretti, strade principali, località, laghi, fiumi
  regioni.json   riquadri delle regioni

Le coordinate sono LV95 in metri interi. Ogni linea è [est, nord, poi differenze dal punto prima]: il file si dimezza.
Il rilievo non serve: c'è già in `orizzonte.sgo`.

Uso: python3 rust/strumenti/cantone/prepara.py [cartella dei dati] [file da scrivere]
"""

import json
import sys
from pathlib import Path

QUI = Path(__file__).resolve().parents[3]
FONTI = [
    "© OpenStreetMap contributors, dati con licenza ODbL 1.0 (openstreetmap.org/copyright)",
    "© swisstopo, Ufficio federale di topografia (confini e quote)",
]


def compatta(p):
    """[e0, n0, e1, n1, …] -> [e0, n0, e1 - e0, n1 - n0, …], senza punti ripetuti."""
    v = [round(x) for x in p]
    r = v[:2]
    e, n = v[0], v[1]
    for i in range(2, len(v) - 1, 2):
        if v[i] == e and v[i + 1] == n:
            continue
        r += [v[i] - e, v[i + 1] - n]
        e, n = v[i], v[i + 1]
    return r


def principale():
    da = Path(sys.argv[1]) if len(sys.argv) > 1 else QUI / "anteprima/cantone"
    a = Path(sys.argv[2]) if len(sys.argv) > 2 else QUI / "rust/risorse/cantone.json"
    c = json.loads((da / "cantone.json").read_text(encoding="utf-8"))
    r = json.loads((da / "regioni.json").read_text(encoding="utf-8"))
    fuori = {
        "fonti": FONTI,
        "confine": compatta(c["confine"]),
        "distretti": [
            {
                "n": z["nome"],
                "p": compatta(z["contorno"]),
                "e": [round(v) for v in z.get("etichetta") or z["contorno"][:2]],
            }
            for z in c["zone"]
        ],
        "strade": [{"c": s["c"], "n": s.get("n", ""), "p": compatta(s["p"])} for s in c["strade"]],
        "localita": [
            {"n": l["n"], "t": l["t"], "p": [round(l["e"]), round(l["o"])], "a": l.get("a") or 0}
            for l in c["localita"]
        ],
        "laghi": [{"n": l.get("n", ""), "p": compatta(l["p"])} for l in c["laghi"]],
        "fiumi": [compatta(f) for f in c["fiumi"]],
        "regioni": [{"id": x["id"], "cuore": x["cuore"], "zone": x["zone"]} for x in r["regioni"]],
    }
    a.write_text(json.dumps(fuori, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"{a}: {a.stat().st_size // 1024} KB, {len(fuori['strade'])} strade, {len(fuori['localita'])} località")


if __name__ == "__main__":
    principale()
