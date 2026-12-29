# Crea la SM 450 e il pilota da zero:  blender -b -P crea.py -- [--solo moto|pilota] [--fuori cartella]
import json
import sys
import time
from pathlib import Path

QUI = Path(__file__).resolve().parent
sys.path.insert(0, str(QUI))
sys.dont_write_bytecode = True

import bpy  # noqa: E402
import numpy as np  # noqa: E402

import finitura  # noqa: E402
import grafica  # noqa: E402
import sdf  # noqa: E402
from forme import unita, unisci  # noqa: E402
from glb import Glb, dir_gioco, nel_gioco, quaternione  # noqa: E402
from misure import *  # noqa: E402,F403

ARG = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
FUORI = Path(ARG[ARG.index("--fuori") + 1]) if "--fuori" in ARG else QUI.parents[1] / "risorse" / "moto"
TMP = Path(bpy.app.tempdir)
SOLO = ARG[ARG.index("--solo") + 1] if "--solo" in ARG else "tutto"

# nome del materiale: valori fisici (vedi LEGGIMI.md)
MATERIALI = {
    "vernice_grafica": dict(ruvido=0.34, vernice=0.6, vernice_ruvida=0.12, tex="atlante"),
    "vernice_rossa": dict(colore=(0.548, 0.0044, 0.0060), ruvido=0.32, vernice=0.8, vernice_ruvida=0.06),
    "vernice_telaio": dict(colore=(0.030, 0.031, 0.034), metallo=0.35, ruvido=0.38, vernice=0.5, vernice_ruvida=0.10),
    "plastica_nera": dict(colore=(0.018, 0.018, 0.019), ruvido=0.58, normale="grana_plastica", forza_normale=0.5),
    "plastica_grigia": dict(colore=(0.20, 0.20, 0.21), ruvido=0.55),
    "plastica_fumo": dict(colore=(0.36, 0.26, 0.10), ruvido=0.18),
    "alluminio": dict(colore=(0.80, 0.805, 0.815), metallo=1.0, ruvido=0.34),
    "alluminio_spazzolato": dict(colore=(0.62, 0.615, 0.61), metallo=1.0, ruvido=0.30),
    "alluminio_fuso": dict(colore=(0.46, 0.465, 0.475), metallo=0.9, ruvido=0.50, normale="grana_plastica", forza_normale=0.35),
    "alluminio_nero": dict(colore=(0.028, 0.028, 0.031), metallo=0.6, ruvido=0.36),
    "alluminio_rosso": dict(colore=(0.52, 0.012, 0.016), metallo=0.9, ruvido=0.28),
    "motore_nero": dict(colore=(0.060, 0.056, 0.052), metallo=0.7, ruvido=0.42),
    "oro_anodizzato": dict(colore=(0.83, 0.50, 0.14), metallo=1.0, ruvido=0.27),
    "ottone": dict(colore=(0.72, 0.52, 0.22), metallo=1.0, ruvido=0.32),
    "cromo": dict(colore=(0.78, 0.79, 0.80), metallo=1.0, ruvido=0.08),
    "acciaio": dict(colore=(0.56, 0.555, 0.55), metallo=1.0, ruvido=0.32),
    "acciaio_scarico": dict(colore=(0.66, 0.62, 0.57), metallo=1.0, ruvido=0.26),
    "disco": dict(colore=(0.52, 0.515, 0.51), metallo=1.0, ruvido=0.30),
    "catena": dict(colore=(0.22, 0.215, 0.21), metallo=1.0, ruvido=0.38),
    "catena_oro": dict(colore=(0.66, 0.46, 0.17), metallo=1.0, ruvido=0.34),
    "cerchio": dict(colore=(0.022, 0.022, 0.025), metallo=0.5, ruvido=0.25, vernice=0.4),
    "mozzo": dict(colore=(0.52, 0.012, 0.016), metallo=0.9, ruvido=0.30),
    "gomma": dict(colore=(0.017, 0.017, 0.018), ruvido=0.82),
    "gomma_scritte": dict(colore=(0.16, 0.16, 0.165), ruvido=0.75),
    "tubo_freno": dict(colore=(0.05, 0.05, 0.055), metallo=0.4, ruvido=0.35),
    "carbonio": dict(ruvido=0.30, tex="carbonio", vernice=1.0, vernice_ruvida=0.04),
    "sella": dict(colore=(0.020, 0.020, 0.022), ruvido=0.72, normale="grana_sella", forza_normale=0.9),
    "filo_rosso": dict(colore=(0.45, 0.010, 0.012), ruvido=0.7),
    "specchio": dict(colore=(0.86, 0.87, 0.88), metallo=1.0, ruvido=0.03),
    "vetro_faro": dict(colore=(0.75, 0.80, 0.84), ruvido=0.03, alfa=0.16),
    "luce_anteriore": dict(colore=(0.92, 0.94, 0.96), ruvido=0.12, luce=(1.0, 0.97, 0.92)),
    "luce_stop": dict(colore=(0.42, 0.004, 0.006), ruvido=0.12, luce=(0.45, 0.01, 0.01), vernice=1.0),
    "freccia": dict(colore=(0.85, 0.28, 0.02), ruvido=0.15, vernice=1.0),
    "catarifrangente": dict(colore=(0.45, 0.01, 0.01), ruvido=0.2, vernice=1.0),
    "display": dict(colore=(0.02, 0.02, 0.02), ruvido=0.10, luce=(1.0, 1.0, 1.0), tex_luce="strumento"),
    "targa": dict(ruvido=0.40, tex="atlante"),
}
# quante volte la grana si ripete per metro (coordinate dei pezzi in metri)
SCALA_UV = {"plastica_nera": 1 / 0.030, "alluminio_fuso": 1 / 0.024, "sella": 1 / 0.022, "carbonio": 1 / 0.016}
# livelli: triangoli massimi per la moto
BUDGET = {0: 128000, 1: 25000, 2: 4200}

NODI = {   # nome: (padre, perno, ruotato come lo sterzo)
    "telaio": ("moto", None, False),
    "forcellone": ("moto", PERNO_FORCELLONE, False),
    "catena": ("forcellone", PERNO_FORCELLONE, False),
    "ruota_dietro": ("forcellone", DIETRO, False),
    "sterzo": ("moto", PERNO_STERZO, True),
    "forcella_bassa": ("sterzo", PERNO_STERZO, True),
    "ruota_davanti": ("forcella_bassa", DAVANTI, True),
}


def assi_sterzo_gioco():
    y = dir_gioco(ASSE)
    x = np.array([1.0, 0, 0])
    return np.stack([x, y, np.cross(x, y)], 1)


def ombre(pezzi, raggi):
    """Occlusione per ogni angolo di triangolo. Le ruote girano: vedono solo se stesse."""
    gruppi = {}
    for p in pezzi:
        g = p.nodo if p.nodo.startswith("ruota") else "resto"
        gruppi.setdefault(g, []).append(p)
    fuori = {}
    for g, lista in gruppi.items():
        ost = [(p.V, p.F) for p in lista if p.mat != "vetro_faro"]
        for p in lista:
            N = finitura.normali_angoli(p)
            P = p.V[p.F].reshape(-1, 3)
            if LEGGERO:                                # niente normali nulle o contrarie alla faccia (schegge molto sottili)
                fu = unita(np.cross(P[1::3] - P[0::3], P[2::3] - P[0::3]))[:, None]
                male = (np.linalg.norm(N, axis=2) < 0.9) | (np.sum(N * fu, axis=2) < 0.02)
                N = np.where(male[..., None], np.repeat(fu, 3, 1), N)
                N = finitura.accorpa_normali(P, N.reshape(-1, 3)).reshape(-1, 3, 3)
            n = N.reshape(-1, 3)
            primo, inv = finitura.salda(P, n, decimali=3)
            a = finitura.ombra(P[primo], n[primo], ost, raggi)
            fuori[id(p)] = (N, a[inv].reshape(-1, 3))
    return fuori


def parti_mesh(pezzi, omb, perno, R):
    """Unisce i pezzi di un nodo per materiale e li porta nel riferimento del nodo."""
    per_mat = {}
    for p in pezzi:
        per_mat.setdefault(p.mat, []).append(p)
    parti, tot = [], 0
    for mat in sorted(per_mat):
        P, N, U, C = [], [], [], []
        for p in per_mat[mat]:
            n, a = omb[id(p)]
            P.append(p.V[p.F].reshape(-1, 3))
            N.append(n.reshape(-1, 3))
            u = p.uv if p.uv is not None else np.zeros((len(p.V), 2))
            U.append((u * SCALA_UV.get(mat, 1.0))[p.F].reshape(-1, 2))
            t = p.tinta if p.tinta is not None else np.ones((len(p.V), 3))
            a = a.reshape(-1, 1)
            # colore = tinta x ombra (attenuata); alfa = ombra piena per chi la vuole usare a parte
            k = 0.30 + 0.70 * a ** 1.15
            alfa = np.ones_like(a) if mat == "vetro_faro" else a
            C.append(np.concatenate([t[p.F].reshape(-1, 3) * k, alfa], 1))
        P, N, U, C = map(np.concatenate, (P, N, U, C))
        if mat in ("vernice_grafica", "carbonio", "display", "targa") or "normale" in MATERIALI[mat]:
            primo, inv = finitura.salda(P, N, U, C, decimali=4)
        else:
            U = None
            primo, inv = finitura.salda(P, N, C, decimali=4)
        G = (nel_gioco(P[primo]) - perno) @ R
        F = inv.reshape(-1, 3)
        F = F[(F[:, 0] != F[:, 1]) & (F[:, 1] != F[:, 2]) & (F[:, 0] != F[:, 2])]
        parti.append(dict(mat=mat, P=G, N=unita(dir_gioco(N[primo]) @ R), uv=None if U is None else U[primo], col=C[primo], F=F))
        tot += len(F)
    return parti, tot


def aggiungi_materiali(g, nomi, tabella):
    tex = {}
    def t(nome):
        if nome is None:
            return None
        if nome not in tex:
            tex[nome] = g.immagine(TMP / (nome + ".jpg"), ripeti=nome not in ("atlante", "strumento", "pilota_colore", "pilota_normale", "pilota_orm"))
        return tex[nome]
    for n in nomi:
        d = dict(tabella[n])
        for k in ("tex", "normale", "tex_luce", "orm"):
            if k in d:
                d[k] = t(d[k])
        g.materiale(n, **d)


def crea_moto():
    import moto
    grafica.atlante(TMP / "atlante.jpg")
    grafica.strumento(TMP / "strumento.jpg")
    grafica.grane(TMP)
    livelli, conteggi = {}, {}
    for lod in (0, 1, 2):
        t0 = time.time()
        pezzi, maglie = moto.costruisci(lod)
        n = sum(len(p.F) for p in pezzi)
        if n > BUDGET[lod]:
            pezzi = riduci(pezzi, BUDGET[lod], lod)
        livelli[lod] = (pezzi, ombre(pezzi, {0: 40, 1: 32, 2: 24}[lod]))
        print("LOD%d: %d -> %d triangoli (%.0f s)" % (lod, n, sum(len(p.F) for p in pezzi), time.time() - t0), flush=True)
    g = Glb()
    usati = sorted({p.mat for pz, _ in livelli.values() for p in pz})
    aggiungi_materiali(g, usati, MATERIALI)
    Rs = assi_sterzo_gioco()
    indici, mondo = {"moto": g.nodo("moto", extra={"nota": "origine a terra a meta' del passo, -Z avanti, +Y su"})}, {"moto": (np.zeros(3), np.eye(3))}
    for nome, (padre, perno, storto) in NODI.items():
        pos = np.zeros(3) if perno is None else nel_gioco(perno)
        R = Rs if storto else np.eye(3)
        pp, Rp = mondo[padre]
        indici[nome] = g.nodo(nome, indici[padre], Rp.T @ (pos - pp), quaternione(Rp.T @ R) if not np.allclose(Rp, R) else None)
        mondo[nome] = (pos, R)
        for lod, (pezzi, omb) in livelli.items():
            miei = [p for p in pezzi if p.nodo == nome]
            parti, tot = parti_mesh(miei, omb, pos, R)
            conteggi.setdefault("lod%d" % lod, {})[nome] = tot
            g.nodo("%s_lod%d" % (nome, lod), indici[nome], mesh=g.mesh("%s_lod%d" % (nome, lod), parti))
    byte = g.scrivi(FUORI / "sm450.glb")
    print("sm450.glb %.2f MB, materiali %d" % (byte / 1e6, len(usati)))
    for k, v in conteggi.items():
        print(k, sum(v.values()), v)
    return conteggi, maglie, usati


def riduci(pezzi, massimo, lod):
    """Toglie triangoli dove si vede meno: tutti i pezzi insieme, cosi' le zone piatte cedono per prime.
    Da vicino viti e minuterie non si toccano."""
    from scipy.spatial import cKDTree
    piccolo = {0: 170 if VEICOLO == "driftgt" else 260, 1: 0, 2: 0}[lod]
    # a livello 0 le carrozzerie disegnate con normali esatte restano come sono (riflessi puliti)
    tieni = lambda p: len(p.F) <= piccolo or (lod == 0 and (p.normali is not None and p.mat in ("vernice_carena", "vernice_fascia", "vetro", "vernice_grafica", "sella")
                                                         or p.mat == "bordo_cerchio"
                                                         or p.nodo in ("volante", "cupolino") or p.nodo == "sterzo" and p.mat in ("gomma", "manopole", "display") and LEGGERO))
    if lod == 2 and LEGGERO:                           # da lontano contano le sagome: gomme rotonde e carrozzeria intera
        tieni = lambda p: p.nodo.startswith("ruota") and p.mat == "gomma" or p.mat in ("vernice_carena", "vernice_fascia", "sella", "targa", "luce_stop", "vetro") or len(p.F) < (100 if p.nodo.startswith("ruota") else 24)
    fermi = [p for p in pezzi if tieni(p)]
    altri = [p for p in pezzi if not tieni(p)]
    print("  livello %d: protetti %d, da ridurre %d (massimo %d)" % (lod, sum(len(p.F) for p in fermi), sum(len(p.F) for p in altri), massimo), flush=True)
    if "--conta" in ARG:
        for nome_, lista in (("protetti", fermi), ("da ridurre", altri)):
            conta = {}
            for p in lista:
                conta[p.nodo, p.mat] = conta.get((p.nodo, p.mat), 0) + len(p.F)
            print(nome_, sorted(((v, *k) for k, v in conta.items()), reverse=True)[:26], flush=True)
    if lod == 2 and LEGGERO:                           # ognuno per conto suo: nessun pezzo sparisce
        k = max(0.10, (massimo - sum(len(p.F) for p in fermi)) / max(1, sum(len(p.F) for p in altri)))
        for p in altri:
            V, inv = np.unique(np.round(p.V, 5), axis=0, return_inverse=True)
            f = inv.reshape(-1)[p.F]
            f = f[(f[:, 0] != f[:, 1]) & (f[:, 1] != f[:, 2]) & (f[:, 0] != f[:, 2])]
            V, f, _ = sdf.alleggerisci(V, f, max(20, int(len(f) * k)))
            if not len(f):
                continue
            q = p.copia()
            q.V, q.F, q.normali, q.tinta, q.angolo = V[f].reshape(-1, 3), np.arange(len(f) * 3).reshape(-1, 3), None, None, 50
            q.uv = None if p.uv is None else uv_scatola_pezzo(q)
            fermi.append(q)
        return fermi
    V, F, U, G, base = [], [], [], [], 0
    for i, p in enumerate(altri):
        u = p.uv if p.uv is not None else np.zeros((len(p.V), 2))
        # salda i punti uguali (stessa grafica) cosi' la riduzione non apre fessure
        _, primo, inv = np.unique(np.concatenate([np.round(p.V, 6), np.round(u, 5) if p.mat in CON_GRAFICA else u * 0], 1), axis=0, return_index=True, return_inverse=True)
        f = inv.reshape(-1)[p.F]
        f = f[(f[:, 0] != f[:, 1]) & (f[:, 1] != f[:, 2]) & (f[:, 0] != f[:, 2])]
        V.append(p.V[primo])
        U.append(u[primo])
        F.append(f + base)
        G.append(np.full(len(f), i))
        base += len(primo)
    V, F, U, G = map(np.concatenate, (V, F, U, G))
    V2, F2, U2, G2 = sdf.alleggerisci(V, F, massimo - sum(len(p.F) for p in fermi), U, gruppi=G)
    fuori = list(fermi)
    for i, p in enumerate(altri):
        m = G2 == i
        if not m.any():
            continue
        q = p.copia()
        f = F2[m]
        q.V, q.F, q.normali, q.tinta = V2[f].reshape(-1, 3), np.arange(len(f) * 3).reshape(-1, 3), None, None
        if p.mat == "gomma" and p.nodo.startswith("ruota"):       # la riduzione non deve allargare la gomma (tocca terra!)
            c = (p.V.min(axis=0) + p.V.max(axis=0)) / 2
            d = (q.V - c) * [1, 0, 1]
            r, rm = np.linalg.norm(d, axis=1), np.linalg.norm((p.V - c) * [1, 0, 1], axis=1).max()
            q.V = q.V - d * np.maximum(1 - rm / np.maximum(r, 1e-6), 0)[:, None]
        q.uv = U2[m].reshape(-1, 2) if p.mat in CON_GRAFICA else (None if p.uv is None else uv_scatola_pezzo(q))
        if p.tinta is not None:
            q.tinta = p.tinta[cKDTree(p.V).query(q.V)[1]]
        fuori.append(q)
    return fuori


def uv_scatola_pezzo(q):
    """Coordinate per le grane ripetibili: un verso solo per triangolo, cosi' non si stirano."""
    f = q.V.reshape(-1, 3, 3)
    n = np.abs(np.cross(f[:, 1] - f[:, 0], f[:, 2] - f[:, 0]))
    a = np.repeat(np.argmax(n, axis=1), 3)
    V = q.V
    return np.where((a == 0)[:, None], V[:, [1, 2]], np.where((a == 1)[:, None], V[:, [0, 2]], V[:, [0, 1]]))


CON_GRAFICA = ("vernice_grafica", "targa", "display")

def scrivi_json(conteggi):
    """Misure e punti utili al gioco, gia' nei suoi assi (metri; origine a terra a meta' del passo; -Z avanti)."""
    import motore
    import pilota
    t = lambda v: [round(float(x), 4) for x in v]
    q = lambda v: [round(float(x), 5) for x in v]
    lati = {"sinistra": 1, "destra": -1}
    sp = pilota.sp
    d_sc = unita(motore.SIL_B - motore.SIL_A)
    Rs = assi_sterzo_gioco()
    ossa = {}
    for n, (pa, a, b) in pilota.ossa().items():
        R = dir_gioco(pilota.assi_osso(n).T).T
        ossa[n] = {"padre": pa, "lunghezza": round(float(np.linalg.norm(b - a)), 4), "inizio": t(nel_gioco(a)), "fine": t(nel_gioco(b)), "rotazione_mondo": q(quaternione(R))}
    dati = {
        "nome": "MRW SM 450",
        "assi": "metri; +X destra, +Y su, -Z avanti; origine a terra a meta' del passo",
        "passo": PASSO, "raggio_davanti": R_DAV, "raggio_dietro": R_DIE, "larghezza_gomma_davanti": 0.122, "larghezza_gomma_dietro": 0.150,
        "perno_ruota_davanti": t(nel_gioco(DAVANTI)), "perno_ruota_dietro": t(nel_gioco(DIETRO)),
        "perno_forcellone": t(nel_gioco(PERNO_FORCELLONE)), "perno_sterzo": t(nel_gioco(PERNO_STERZO)),
        "asse_sterzo": t(dir_gioco(ASSE)), "inclinazione_sterzo_gradi": 26.0, "sterzo_massimo_gradi": 40.0,
        "corsa_forcella": 0.20, "corsa_ruota_dietro": 0.20,
        "pignone": {"centro": t(nel_gioco(PIGNONE)), "denti": 14}, "corona": {"denti": 42},
        "mani": {k: {"centro": t(nel_gioco(sp(MANOPOLA, l))), "asse_verso_fuori": t(dir_gioco(sp(pilota.D_MAN, l))), "polso": t(nel_gioco(sp(pilota.POLSO, l)))} for k, l in lati.items()},
        "piedi": {k: {"pedana": t(nel_gioco(sp(PEDANA, l))), "caviglia": t(nel_gioco(sp(pilota.CAVIGLIA, l)))} for k, l in lati.items()},
        "sella": t(nel_gioco(SELLA)), "bacino": t(nel_gioco(pilota.BAC)), "occhi": t(nel_gioco(pilota.dal_casco(np.array([[0.085, 0, 0.005]]))[0])),
        "faro": {"centro": t(nel_gioco([1.375, 0, 0.872])), "direzione": t(dir_gioco(unita(np.array([1.0, 0, -0.03]))))},
        "luce_stop": t(nel_gioco([-0.385, 0, 0.974])), "targa": t(nel_gioco([-0.432, 0, 0.770])),
        "frecce": {"davanti": [t(nel_gioco([1.291, l * 0.162, 0.958])) for l in (1, -1)], "dietro": [t(nel_gioco([-0.411, l * 0.090, 0.865])) for l in (1, -1)]},
        "scarichi": [{"uscita": t(nel_gioco(sp(motore.SIL_B + d_sc * 0.030, l))), "direzione": t(dir_gioco(sp(d_sc, l)))} for l in (1, -1)],
        "nodi": {n: {"padre": p, "perno": t(nel_gioco(c)) if c is not None else [0, 0, 0]} for n, (p, c, _) in NODI.items()},
        "pilota": {"altezza_in_piedi": 1.78, "ossa": ossa, "regola_assi": "Y = verso l'osso figlio; X = cerniera, rotazione positiva = piega di piu' (busto e testa: in avanti); Z = X x Y"},
        "distanze_lod": [12.0, 45.0],
        "triangoli": conteggi,
    }
    if (FUORI / "sm450.json").exists():
        prima = json.load(open(FUORI / "sm450.json")).get("triangoli", {})
        dati["triangoli"] = {**prima, **conteggi}
    json.dump(dati, open(FUORI / "sm450.json", "w"), ensure_ascii=False, indent=1)


if __name__ == "__main__":
    FUORI.mkdir(parents=True, exist_ok=True)
    esiti = {}
    if SOLO in ("tutto", "moto"):
        esiti["moto"] = crea_moto()[0]
    if SOLO in ("tutto", "pilota"):
        import pilota
        esiti["pilota"] = pilota.crea(FUORI, TMP, aggiungi_materiali)
    if "--integrale" not in ARG:
        scrivi_json(esiti)
