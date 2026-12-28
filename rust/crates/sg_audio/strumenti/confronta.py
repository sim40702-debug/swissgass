"""Confronta la voce "oggi" di Rust con l'audio.js vero reso da Chromium (`originale.mjs`). Serve numpy e scipy.

    python3 confronta.py [cartella uscite/audio]
"""
import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import stft

cartella = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parents[3] / "uscite/audio"
FC, RITARDO = 48000, 64  # il limitatore finale consegna un blocco più tardi


def mono(nome):
    return wavfile.read(cartella / f"{nome}.wav")[1].astype(float).mean(axis=1) / 32767


def terzi(x):
    """Livello in dB nelle bande di un terzo d'ottava, nel tempo."""
    f, _, z = stft(x, FC, nperseg=8192, noverlap=6144)
    p = np.abs(z) ** 2
    centri = 1000 * 2 ** (np.arange(-17, 13) / 3)
    bande = [p[(f >= c / 2 ** (1 / 6)) & (f < c * 2 ** (1 / 6))].sum(axis=0) for c in centri]
    return centri, 10 * np.log10(np.array(bande) + 1e-12)


vero = np.fromfile(cartella / "sm450_originale.f32", dtype=np.float32).astype(float)
c, tv = terzi(vero)
for nome in ("sm450_oggi", "sm450_ricca"):
    nostro = mono(nome)[RITARDO:]
    n = min(len(vero), len(nostro))
    a, b = vero[:n], nostro[:n]
    _, tn = terzi(np.pad(b, (0, len(vero) - n)))
    udibile = tv > tv.max() - 60
    d = np.abs(tn - tv)[udibile]
    print(f"{nome}: scarto rispetto all'originale {10 * np.log10(np.sum((a - b) ** 2) / np.sum(a**2)):.1f} dB, "
          f"correlazione {np.corrcoef(a, b)[0, 1]:.6f}")
    print(f"  terzi d'ottava: scarto mediano {np.median(d):.3f} dB, 99 % entro {np.percentile(d, 99):.2f} dB, massimo {d.max():.2f} dB")
    medio_v, medio_n = (10 * np.log10((10 ** (t / 10)).mean(axis=1) + 1e-12) for t in (tv, tn))
    print("  spettro medio, dB in più dell'originale: " +
          " ".join(f"{int(h)}:{y - x:+.1f}" for h, x, y in zip(c, medio_v, medio_n) if x > medio_v.max() - 60))
    for nome_tratto, da, fino in (("minimo", 0.5, 2), ("accelera", 2.2, 10), ("rilascio", 10, 11.5), ("impennata", 15, 18.4)):
        i, j = int(da * FC), int(fino * FC)
        e = 10 * np.log10(np.sum((a[i:j] - b[i:j]) ** 2) / np.sum(a[i:j] ** 2))
        r = 20 * np.log10(np.std(b[i:j]) / np.std(a[i:j]))
        print(f"  {nome_tratto}: scarto {e:.1f} dB, volume {r:+.2f} dB")
