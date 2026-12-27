// PBR - l'operaio: un filo a parte che calcola le texture (strati, rilievi dei disegni) e comprime le foto aeree,
// cosi' ne' il caricamento ne' la guida aspettano. Lo usa pbr_texture.js; il lavoro vero sta in pbr_generatori.js.

import { STRATI, creaStrato, creaRumore, rilievoDaDisegno, rilievoDaAltezza, comprimiBC1, riduci, catenaBC1, stratoDaFoto, conChiaroscuro, CHIAROSCURO } from "./pbr_generatori.js";

// JPEG -> punti RGBA (riga 0 in alto). ImageDecoder lavora solo nel processore; la strada del canvas passa dal processo grafico,
// e con la scheda video occupata ogni lettura aspettava un fotogramma intero (80 s in tutto con la grafica software).
async function decodifica(blob) {
  if (typeof ImageDecoder !== "undefined") {
    try {
      const d = new ImageDecoder({ data: await blob.arrayBuffer(), type: blob.type || "image/jpeg", colorSpaceConversion: "none" });
      const { image } = await d.decode();
      const come = { format: "RGBA", colorSpace: "srgb" }, W = image.displayWidth, H = image.displayHeight;
      const punti = new Uint8Array(image.allocationSize(come)), piano = await image.copyTo(punti, come);
      image.close();
      d.close();
      if (piano[0].stride === W * 4 && piano[0].offset === 0) return { punti: punti, largo: W, alto: H };
    } catch (errore) {
      // formato non gestito: si passa dal canvas
    }
  }
  const im = await createImageBitmap(blob), W = im.width, H = im.height;
  const c = new OffscreenCanvas(W, H).getContext("2d", { willReadFrequently: true });
  c.drawImage(im, 0, 0);
  im.close();
  return { punti: c.getImageData(0, 0, W, H).data, largo: W, alto: H };
}

const LAVORI = {
  strati: function (d) { return tuttiGliStrati(d.lato, d.bc1, d.cartella); },
  rumore: function (d) { return { dati: creaRumore(d.lato) }; },
  disegno: function (d) { return { dati: rilievoDaDisegno(d.pixel, d.largo, d.alto, d.opzioni) }; },
  altezza: function (d) { return { dati: rilievoDaAltezza(d.pixel, d.ruvido, d.largo, d.alto, d.opzioni) }; },
  foto: async function (d) {
    const r = await fetch(d.indirizzo);
    if (!r.ok) return { manca: true };
    const f = await decodifica(await r.blob());
    if (f.largo % 4 !== 0 || f.alto % 4 !== 0) return { manca: true };
    return { largo: f.largo, alto: f.alto, mip: catenaBC1(f.punti, f.largo, f.alto) };
  }
};

// Tutti gli strati uno dopo l'altro; il colore, se si puo', gia' compresso BC1 con le sue mipmap
async function immagine(indirizzo, L) {
  const r = await fetch(indirizzo);
  if (!r.ok) throw new Error("manca " + indirizzo);
  let q = await decodifica(await r.blob());
  if (q.largo !== q.alto || q.largo < L) throw new Error("misura non prevista: " + indirizzo);
  while (q.largo > L) q = { punti: riduci(q.punti, q.largo, q.alto), largo: q.largo >> 1, alto: q.alto >> 1 };
  return q.punti;
}
function leggiFoto(i, L, cartella) {
  const f = cartella + STRATI[i].nome + "/";
  return Promise.all([immagine(f + "colore.jpg", L), immagine(f + "rilievo.jpg", L), immagine(f + "altezza.jpg", L)]).catch(function () { return null; });
}
// Lo strato fotografico se i file ci sono, altrimenti quello calcolato
function strato(i, L, foto) {
  const s = foto ? stratoDaFoto(foto[0], foto[1], foto[2], L) : creaStrato(i, L);
  if (CHIAROSCURO.includes(STRATI[i].nome)) conChiaroscuro(s);
  return s;
}

export async function tuttiGliStrati(L, bc1, cartella) {
  let foto = 0, chieste = 0;
  const inArrivo = [];
  const inizio = Date.now();
  const n = STRATI.length, nrh = new Uint8Array(L * L * 4 * n), medie = [], livelli = [];
  let col = bc1 ? null : new Uint8Array(L * L * 4 * n);
  for (let i = 0; i < n; i++) {
    // le immagini si chiedono con anticipo (6 strati, circa 70 MB): mentre una si decodifica si lavora su un'altra
    while (chieste < n && chieste < i + 6) { inArrivo[chieste] = STRATI[chieste].foto && cartella ? leggiFoto(chieste, L, cartella) : null; chieste++; }
    const f = await inArrivo[i], s = strato(i, L, f);
    inArrivo[i] = null;
    if (f) foto++;
    nrh.set(s.nrh, L * L * 4 * i);
    medie.push(s.media);
    if (!bc1) { col.set(s.col, L * L * 4 * i); continue; }
    let p = s.col, lato = L;
    for (let k = 0; ; k++) {
      const b = comprimiBC1(p, lato, lato);
      if (!livelli[k]) livelli[k] = { data: new Uint8Array(b.length * n), width: lato, height: lato };
      livelli[k].data.set(b, b.length * i);
      if (lato === 1) break;
      p = riduci(p, lato, lato); lato >>= 1;
    }
  }
  return { nrh: nrh, col: col, mip: bc1 ? livelli : null, medie: medie, lato: L, n: n, foto: foto, inizio: inizio, fine: Date.now() };
}

export async function lavora(tipo, dati) { return LAVORI[tipo](dati); }

function buffer(o, lista) {
  if (!o || typeof o !== "object") return lista;
  if (ArrayBuffer.isView(o)) { lista.push(o.buffer); return lista; }
  for (const v of Object.values(o)) buffer(v, lista);
  return lista;
}

// solo dentro l'operaio (importato dal filo principale questo file non fa nulla)
if (typeof WorkerGlobalScope !== "undefined" && self instanceof WorkerGlobalScope) {
  self.onmessage = async function (e) {
    try {
      const ris = await lavora(e.data.tipo, e.data.dati);
      self.postMessage({ id: e.data.id, ris: ris }, buffer(ris, []));
    } catch (errore) {
      self.postMessage({ id: e.data.id, errore: String(errore && errore.message || errore) });
    }
  };
  self.postMessage({ pronto: true });
}
