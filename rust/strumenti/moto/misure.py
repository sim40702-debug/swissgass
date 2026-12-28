# Misure comuni di moto e pilota. Passo, raggi e altezze vengono dalla SM 450 attuale (tools/moto/crea_moto_450.py
# e anteprima/src/modelli3d.js). X = avanti, Y = sinistra, Z = su; perno ruota dietro a X = 0; terra a Z = 0.

import math

import numpy as np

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


PERNO_STERZO = asse_sterzo(0.70)
PERNO_FORCELLONE = np.array([0.575, 0.0, 0.415])
PIGNONE = np.array([0.668, 0.0, 0.425])
Y_CATENA = 0.085

# contatti del pilota
PEDANA = np.array([0.545, 0.205, 0.385])       # centro della pedana sinistra
MANOPOLA = np.array([1.012, 0.352, 1.140])     # centro della manopola sinistra
SELLA = np.array([0.52, 0.0, 0.930])           # punto della sella sotto il bacino
FARO = np.array([1.40, 0.0, 0.90])
