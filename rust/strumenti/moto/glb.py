# Scrive i file .glb. Qui avviene il passaggio agli assi del gioco: +Y su, -Z avanti, +X destra,
# origine a terra a meta' del passo.

import json
import struct

import numpy as np

from misure import ALZA, PASSO



def nel_gioco(P):
    P = np.asarray(P, dtype=np.float64)
    return np.stack([-P[..., 1], P[..., 2] + ALZA, PASSO / 2 - P[..., 0]], -1)


def dir_gioco(D):
    D = np.asarray(D, dtype=np.float64)
    return np.stack([-D[..., 1], D[..., 2], -D[..., 0]], -1)


def quaternione(R):
    """Matrice 3x3 -> quaternione (x, y, z, w)."""
    m = np.asarray(R, dtype=np.float64)
    t = np.trace(m)
    if t > 0:
        s = np.sqrt(t + 1) * 2
        q = [(m[2, 1] - m[1, 2]) / s, (m[0, 2] - m[2, 0]) / s, (m[1, 0] - m[0, 1]) / s, s / 4]
    else:
        i = int(np.argmax(np.diag(m)))
        j, k = (i + 1) % 3, (i + 2) % 3
        s = np.sqrt(1 + m[i, i] - m[j, j] - m[k, k]) * 2
        q = [0, 0, 0, (m[k, j] - m[j, k]) / s]
        q[i], q[j], q[k] = s / 4, (m[j, i] + m[i, j]) / s, (m[k, i] + m[i, k]) / s
    q = np.array(q)
    return (q / np.linalg.norm(q)).tolist()


class Glb:
    def __init__(self):
        self.g = {"asset": {"version": "2.0", "generator": "Swissgass crea.py"}, "scene": 0, "scenes": [{"nodes": []}],
                  "nodes": [], "meshes": [], "materials": [], "accessors": [], "bufferViews": [], "buffers": []}
        self.bin = bytearray()
        self.mat = {}

    def vista(self, dati, target=None):
        while len(self.bin) % 4:
            self.bin.append(0)
        v = {"buffer": 0, "byteOffset": len(self.bin), "byteLength": len(dati)}
        if target:
            v["target"] = target
        self.bin += dati
        self.g["bufferViews"].append(v)
        return len(self.g["bufferViews"]) - 1

    def accessor(self, A, tipo, comp, target=None, norm=False, limiti=False):
        a = {"bufferView": self.vista(A.tobytes(), target), "componentType": comp, "count": len(A), "type": tipo}
        if norm:
            a["normalized"] = True
        if limiti:
            a["min"], a["max"] = A.min(axis=0).tolist(), A.max(axis=0).tolist()
        self.g["accessors"].append(a)
        return len(self.g["accessors"]) - 1

    def immagine(self, percorso, ripeti=True):
        dati = open(percorso, "rb").read()
        mime = "image/png" if dati[:4] == b"\x89PNG" else "image/jpeg"
        self.g.setdefault("images", []).append({"bufferView": self.vista(dati), "mimeType": mime, "name": percorso.stem})
        self.g.setdefault("samplers", []).append({"magFilter": 9729, "minFilter": 9987, "wrapS": 10497 if ripeti else 33071, "wrapT": 10497 if ripeti else 33071})
        self.g.setdefault("textures", []).append({"source": len(self.g["images"]) - 1, "sampler": len(self.g["samplers"]) - 1})
        return len(self.g["textures"]) - 1

    def materiale(self, nome, colore=(1, 1, 1), metallo=0.0, ruvido=0.5, tex=None, normale=None, orm=None, forza_normale=1.0,
                  luce=None, tex_luce=None, alfa=1.0, vernice=0.0, vernice_ruvida=0.05, doppio=False):
        m = {"name": nome, "pbrMetallicRoughness": {"baseColorFactor": [*map(float, colore), alfa], "metallicFactor": metallo, "roughnessFactor": ruvido}}
        if tex is not None:
            m["pbrMetallicRoughness"]["baseColorTexture"] = {"index": tex}
        if orm is not None:
            m["pbrMetallicRoughness"]["metallicRoughnessTexture"] = {"index": orm}
            m["occlusionTexture"] = {"index": orm}
        if normale is not None:
            m["normalTexture"] = {"index": normale, "scale": forza_normale}
        if luce is not None:
            m["emissiveFactor"] = list(map(float, luce))
        if tex_luce is not None:
            m["emissiveTexture"] = {"index": tex_luce}
        if alfa < 1:
            m["alphaMode"] = "BLEND"
        if vernice > 0:
            m["extensions"] = {"KHR_materials_clearcoat": {"clearcoatFactor": vernice, "clearcoatRoughnessFactor": vernice_ruvida}}
            self.g["extensionsUsed"] = ["KHR_materials_clearcoat"]
        if doppio:
            m["doubleSided"] = True
        self.g["materials"].append(m)
        self.mat[nome] = len(self.g["materials"]) - 1

    def nodo(self, nome, padre=None, pos=None, rot=None, mesh=None, skin=None, extra=None):
        n = {"name": nome}
        if pos is not None:
            n["translation"] = [float(x) for x in pos]
        if rot is not None:
            n["rotation"] = [float(x) for x in rot]
        if mesh is not None:
            n["mesh"] = mesh
        if skin is not None:
            n["skin"] = skin
        if extra:
            n["extras"] = extra
        self.g["nodes"].append(n)
        i = len(self.g["nodes"]) - 1
        if padre is None:
            self.g["scenes"][0]["nodes"].append(i)
        else:
            self.g["nodes"][padre].setdefault("children", []).append(i)
        return i

    def mesh(self, nome, parti):
        """parti: lista di dict con mat, P, N, F e, se servono, uv, col (4 valori 0-1), giunti, pesi."""
        prim = []
        for p in parti:
            a = {"POSITION": self.accessor(p["P"].astype(np.float32), "VEC3", 5126, 34962, limiti=True),
                 "NORMAL": self.accessor(p["N"].astype(np.float32), "VEC3", 5126, 34962)}
            if p.get("uv") is not None:
                a["TEXCOORD_0"] = self.accessor(p["uv"].astype(np.float32), "VEC2", 5126, 34962)
            if p.get("col") is not None:
                c = np.clip(np.round(p["col"] * 255), 0, 255).astype(np.uint8)
                a["COLOR_0"] = self.accessor(c, "VEC4", 5121, 34962, norm=True)
            if p.get("giunti") is not None:
                a["JOINTS_0"] = self.accessor(p["giunti"].astype(np.uint8), "VEC4", 5121, 34962)
                a["WEIGHTS_0"] = self.accessor(p["pesi"].astype(np.float32), "VEC4", 5126, 34962)
            piccolo = len(p["P"]) < 65535
            I = p["F"].reshape(-1).astype(np.uint16 if piccolo else np.uint32)
            prim.append({"attributes": a, "indices": self.accessor(I, "SCALAR", 5123 if piccolo else 5125, 34963), "material": self.mat[p["mat"]]})
        self.g["meshes"].append({"name": nome, "primitives": prim})
        return len(self.g["meshes"]) - 1

    def scrivi(self, percorso):
        while len(self.bin) % 4:
            self.bin.append(0)
        self.g["buffers"] = [{"byteLength": len(self.bin)}]
        g = {k: v for k, v in self.g.items() if v != []}
        j = json.dumps(g, separators=(",", ":"), ensure_ascii=False).encode()
        j += b" " * (-len(j) % 4)
        tot = 12 + 8 + len(j) + 8 + len(self.bin)
        with open(percorso, "wb") as f:
            f.write(struct.pack("<4sII", b"glTF", 2, tot) + struct.pack("<I4s", len(j), b"JSON") + j
                    + struct.pack("<I4s", len(self.bin), b"BIN\0") + bytes(self.bin))
        return tot
