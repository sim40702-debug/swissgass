# Misure comuni di moto e pilota. Passo, raggi e altezze vengono dalla SM 450 attuale (tools/moto/crea_moto_450.py
# e anteprima/src/modelli3d.js). X = avanti, Y = sinistra, Z = su; perno ruota dietro a X = 0; terra a Z = 0.

#
# Gli altri veicoli usano gli stessi attrezzi con misure proprie: il nome sta nella variabile d'ambiente SG_VEICOLO
# (la mette crea_veicolo.py) e i valori diversi dalla SM 450 sono nella tabella ALTRI, in fondo.

import math
import os

import numpy as np

VEICOLO = os.environ.get("SG_VEICOLO", "sm450")
LEGGERO = VEICOLO != "sm450"                   # gli altri veicoli usano dettagli un po' piu' leggeri (file sotto i 6 MB)
PASSO = 1.48
R_DAV, R_DIE = 0.30, 0.31
DIETRO = np.array([0.0, 0.0, R_DIE])
DAVANTI = np.array([PASSO, 0.0, R_DAV])
INCL = math.radians(26.0)                                        # inclinazione dello sterzo
ASSE = np.array([-math.sin(INCL), 0.0, math.cos(INCL)])          # lungo la forcella, verso l'alto
AVANTI = np.array([math.cos(INCL), 0.0, math.sin(INCL)])         # davanti alla forcella
OFF_PERNO, OFF_PIASTRE = 0.015, 0.022
Y_STELI = 0.099


def forc(s, avanti=0.0, y=0.0):
    """Punto a quota s lungo gli steli (0 = altezza del perno ruota), `avanti` metri davanti alla linea degli steli."""
    return DAVANTI + ASSE * s + AVANTI * (avanti - OFF_PERNO) + np.array([0, y, 0])


def asse_sterzo(s):
    return forc(s, -OFF_PIASTRE)


OFF_BASSO = OFF_PERNO                          # come OFF_PERNO, per la parte bassa della forcella


def forc_basso(s, avanti=0.0, y=0.0):
    """Come forc, ma riferito sempre al perno vero della ruota (nell'enduro la ruota e' piu' grande)."""
    return DAVANTI + ASSE * s + AVANTI * (avanti - OFF_BASSO) + np.array([0, y, 0])


PERNO_STERZO = asse_sterzo(0.70)
PERNO_FORCELLONE = np.array([0.575, 0.0, 0.415])
PIGNONE = np.array([0.668, 0.0, 0.425])
Y_CATENA = 0.085

# contatti del pilota
PEDANA = np.array([0.545, 0.205, 0.385])       # centro della pedana sinistra
MANOPOLA = np.array([1.012, 0.352, 1.140])     # centro della manopola sinistra
SELLA = np.array([0.52, 0.0, 0.930])           # punto della sella sotto il bacino
FARO = np.array([1.40, 0.0, 0.90])
S_TESTA = (0.605, 0.790)                       # quote delle due piastre lungo la forcella
ALZA = 0.0                                     # quanto si alza tutto il disegno (enduro: ruote piu' grandi)
BACINO = np.array([0.503, 0.0, 1.030])
D_MANOPOLA = np.array([-0.03, 1.0, 0.02])      # direzione della manopola sinistra, verso fuori

ALTRI = {
    # passo e raggi: scheda.rs. bacino: posto_pilota della scheda, meno 3-4 cm (perno del bacino, come sulla SM 450)
    "sm690": dict(R_DAV=0.31, R_DIE=0.31, BACINO=(0.515, 0, 1.040), SELLA=(0.53, 0, 0.940)),
    # ruote da 21 e 18 pollici: tutto il disegno sta 4 cm piu' in alto
    "enduro450": dict(R_DAV=0.33, R_DIE=0.31, ALZA=0.04, BACINO=(0.520, 0, 1.040), SELLA=(0.53, 0, 0.940)),
    "strada700": dict(PASSO=1.45, R_DAV=0.31, R_DIE=0.32, INCL=26.0, OFF_PERNO=0.010, OFF_PIASTRE=0.030, Y_STELI=0.098, S_TESTA=(0.575, 0.725),
                      PERNO_FORCELLONE=(0.520, 0, 0.420), PIGNONE=(0.618, 0, 0.428), Y_CATENA=0.104,
                      PEDANA=(0.560, 0.215, 0.345), MANOPOLA=(0.905, 0.350, 1.075), D_MANOPOLA=(-0.20, 1, -0.05), BACINO=(0.375, 0, 0.920), SELLA=(0.39, 0, 0.815)),
    "naked890": dict(PASSO=1.42, R_DAV=0.31, R_DIE=0.32, INCL=25.0, OFF_PERNO=0.012, OFF_PIASTRE=0.028, Y_STELI=0.102, S_TESTA=(0.555, 0.700),
                     PERNO_FORCELLONE=(0.515, 0, 0.425), PIGNONE=(0.612, 0, 0.432), Y_CATENA=0.106,
                     PEDANA=(0.465, 0.215, 0.385), MANOPOLA=(0.955, 0.355, 1.050), D_MANOPOLA=(-0.13, 1, -0.02), BACINO=(0.435, 0, 0.940), SELLA=(0.45, 0, 0.835)),
    "sport1000": dict(PASSO=1.40, R_DAV=0.31, R_DIE=0.32, INCL=23.5, OFF_PERNO=0.012, OFF_PIASTRE=0.026, Y_STELI=0.106, S_TESTA=(0.490, 0.620),
                      PERNO_FORCELLONE=(0.520, 0, 0.440), PIGNONE=(0.612, 0, 0.445), Y_CATENA=0.110,
                      PEDANA=(0.360, 0.215, 0.440), MANOPOLA=(1.030, 0.315, 0.868), D_MANOPOLA=(-0.34, 1, -0.14), BACINO=(0.455, 0, 0.965), SELLA=(0.46, 0, 0.855)),
    "scooter125": dict(PASSO=1.33, R_DAV=0.24, R_DIE=0.24, INCL=27.0, OFF_PERNO=0.0, OFF_PIASTRE=0.034, Y_STELI=0.088, S_TESTA=(0.300, 0.330),
                       PERNO_FORCELLONE=(0.340, 0, 0.300), PIGNONE=(0.300, 0, 0.30), PEDANA=(0.690, 0.140, 0.322), MANOPOLA=(0.862, 0.325, 1.000),
                       D_MANOPOLA=(-0.16, 1, -0.03), BACINO=(0.305, 0, 0.895), SELLA=(0.30, 0, 0.790)),
}
# la macchina: passo, raggio, carreggiata e posto del pilota da scheda.rs (guida a sinistra)
ALTRI["driftgt"] = dict(PASSO=2.55, R_DAV=0.32, R_DIE=0.32, BACINO=(1.050, 0.38, 0.470), SELLA=(1.05, 0.38, 0.37), INCL=0.0, OFF_PERNO=0.0, OFF_PIASTRE=0.0)
CARREGGIATA = 1.52
if VEICOLO in ALTRI:
    _d = {k: (np.array(v, dtype=float) if isinstance(v, tuple) and len(v) == 3 else v) for k, v in ALTRI[VEICOLO].items()}
    globals().update({k: v for k, v in _d.items() if k != "INCL"})
    DIETRO = np.array([0.0, 0.0, R_DIE])
    DAVANTI = np.array([PASSO, 0.0, R_DAV])
    if "INCL" in _d:
        INCL = math.radians(_d["INCL"])
        ASSE = np.array([-math.sin(INCL), 0.0, math.cos(INCL)])
        AVANTI = np.array([math.cos(INCL), 0.0, math.sin(INCL)])
    OFF_BASSO = OFF_PERNO
    PERNO_STERZO = asse_sterzo((S_TESTA[0] + S_TESTA[1]) / 2)
    if VEICOLO == "enduro450":                 # il telaio resta quello del disegno base: cambia solo la parte bassa della forcella
        _ALTO = np.array([1.48, 0.0, 0.30])
        OFF_BASSO = 0.015 + 0.03 * math.sin(INCL)

        def forc(s, avanti=0.0, y=0.0):
            return _ALTO + ASSE * s + AVANTI * (avanti - OFF_PERNO) + np.array([0, y, 0])

        PERNO_STERZO = asse_sterzo(0.70)
