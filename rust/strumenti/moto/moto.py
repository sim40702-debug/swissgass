# Monta la moto intera nei suoi nodi.

import carene
import ciclistica as cic
import motore as mot
from forme import O, officina
from misure import *


def costruisci(lod):
    officina({0: 1.0, 1: 0.5, 2: 0.28}[lod], lod)
    with O.nodo("ruota_davanti"):
        cic.ruota(DAVANTI, R_DAV, 0.122, 0.089, 17, True)
    with O.nodo("ruota_dietro"):
        cic.ruota(DIETRO, R_DIE, 0.150, 0.120, 17, False)
    with O.nodo("catena"):
        maglie = cic.catena()
    with O.nodo("forcellone"):
        cic.forcellone()
    with O.nodo("forcella_bassa"):
        cic.forcella_bassa()
    with O.nodo("sterzo"):
        cic.sterzo()
    with O.nodo("telaio"):
        mot.telaio()
        mot.motore()
        mot.radiatori()
        mot.ammortizzatore()
        mot.scarico()
        mot.pedane()
        carene.serbatoio()
        carene.convogliatori()
        carene.fianchetti()
        carene.coda()
        carene.sella()
    return list(O.pezzi), maglie
