// PBR - l'operaio: un filo a parte che calcola le texture (strati, rilievi dei disegni) e comprime le foto aeree,
// cosi' ne' il caricamento ne' la guida aspettano. Lo usa pbr_texture.js; il lavoro vero sta in pbr_generatori.js.

import { STRATI, creaStrato, creaRumore, rilievoDaDisegno, rilievoDaAltezza, comprimiBC1, riduci, catenaBC1 } from "./pbr_generatori.js";

let tela = null;

const LAVORI = {
  strati: function (d) { return tuttiGliStrati(d.lato, d.bc1); },
  rumore: function (d) { return { dati: creaRumore(d.lato) }; },
  disegno: function (d) { return { dati: rilievoDaDisegno(d.pixel, d.largo, d.alto, d.opzioni) }; },
  altezza: function (d) { return { dati: rilievoDaAltezza(d.pixel, d.ruvido, d.largo, d.alto, d.opzioni) }; },
  foto: async function (d) {
    const r = await fetch(d.indirizzo);
    if (!r.ok) return { manca: true };
    const immagine = await createImageBitmap(await r.blob());
    const W = immagine.width, H = immagine.height;
    if (W % 4 !== 0 || H % 4 !== 0) return { manca: true };
    if (!tela || tela.canvas.width !== W || tela.canvas.height !== H) tela = new OffscreenCanvas(W, H).getContext("2d", { willReadFrequently: true });
    tela.drawImage(immagine, 0, 0);
    immagine.close();
    return { largo: W, alto: H, mip: catenaBC1(tela.getImageData(0, 0, W, H).data, W, H) };
  }
};

// Tutti gli strati uno dopo l'altro; il colore, se si puo', gia' compresso BC1 con le sue mipmap
export function tuttiGliStrati(L, bc1) {
  const n = STRATI.length, nrh = new Uint8Array(L * L * 4 * n), medie = [], livelli = [];
  let col = bc1 ? null : new Uint8Array(L * L * 4 * n);
  for (let i = 0; i < n; i++) {
    const s = creaStrato(i, L);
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
  return { nrh: nrh, col: col, mip: bc1 ? livelli : null, medie: medie, lato: L, n: n };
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
