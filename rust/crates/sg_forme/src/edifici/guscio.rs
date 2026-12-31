//! Il contenitore di geometria delle case: più compatto di [`crate::forma::Forma`] (40 byte per vertice), perché di case
//! vicine ce ne sono decine e ogni vertice porta anche il centro della sua casa, da cui dipende il livello di dettaglio.

use crate::forma::{lineare, triangola};
use crate::strato::Strato;
use glam::{Vec2, Vec3};

/// Come lo shader `casa.wesl` legge la superficie (i numeri sono gli stessi).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Modo {
    /// Materiale e tinta.
    #[default]
    Semplice = 0,
    /// Intonaco: macchie larghe, colature e sporco dove il vertice lo dice.
    Muro = 1,
    /// Anta di persiana: uv = metri dentro l'anta, extra = larghezza e altezza (passo 2 cm).
    Persiana = 2,
    /// Ringhiera vista da lontano: si dissolve a puntini, quindi si vede attraverso.
    Rada = 3,
    /// Falda di tetto.
    Tetto = 4,
    /// Muro lontano con le finestre disegnate dallo shader: uv = campate e piani.
    Facciata = 5,
    /// Bugnato: giunti incisi ogni 40 cm.
    Bugnato = 6,
    /// Tenda a righe.
    Righe = 7,
    /// Porta a riquadri: uv = metri dentro la porta, extra = larghezza e altezza (passo 2 cm).
    Porta = 8,
    /// Serranda o portone a doghe orizzontali.
    Doghe = 9,
    /// Siepe: foglie disegnate dallo shader.
    Siepe = 10,
    /// Neve sulle sporgenze: extra.x = centimetri di cui il vertice scende quando la neve manca.
    Neve = 11,
    /// Sbarra sottile: extra = verso (x, z) e raggio dall'asse. Da lontano lo shader la tiene larga almeno un punto dello
    /// schermo e la sfuma di altrettanto, se no si spezza.
    Sottile = 12,
}

/// Con che cosa si disegna.
#[derive(Clone, Copy, Debug)]
pub struct Vernice {
    pub strato: Strato,
    pub tinta: [f32; 3],
    pub modo: Modo,
    pub seme: u8,
    pub extra: [u8; 4],
}

impl Vernice {
    pub fn nuova(strato: Strato) -> Self {
        Self {
            strato,
            tinta: [1.0; 3],
            modo: Modo::Semplice,
            seme: 0,
            extra: [0; 4],
        }
    }
    pub fn tinta(mut self, t: [f32; 3]) -> Self {
        self.tinta = t;
        self
    }
    /// Tinta tale che il colore medio finale sia quello voluto (lineare).
    pub fn colore(mut self, voluto: [f32; 3]) -> Self {
        let [r, g, b] = self.strato.tinta();
        let medio = lineare(((r as u32) << 16) | ((g as u32) << 8) | b as u32);
        self.tinta = std::array::from_fn(|i| voluto[i] / medio[i].max(0.02));
        self
    }
    pub fn esa(self, esadecimale: u32) -> Self {
        self.colore(lineare(esadecimale))
    }
    pub fn modo(mut self, m: Modo) -> Self {
        self.modo = m;
        self
    }
    pub fn seme(mut self, s: u8) -> Self {
        self.seme = s;
        self
    }
    pub fn extra(mut self, e: [u8; 4]) -> Self {
        self.extra = e;
        self
    }
    /// Illuminata di notte da lampade vicine, tanti lux: vale a ogni distanza e non costa una luce vera.
    pub fn notte(mut self, lux: f32) -> Self {
        self.extra[3] = (lux / 2.0).clamp(0.0, 255.0) as u8;
        self
    }
    pub fn per(mut self, k: f32) -> Self {
        self.tinta = self.tinta.map(|t| t * k);
        self
    }
}

/// Quanto conta un metro nel campo `casa` (passo di 10 cm).
pub const PASSO_CENTRO: f32 = 0.1;

#[derive(Clone, Debug, Default)]
pub struct Guscio {
    pub posizioni: Vec<[f32; 3]>,
    pub normali: Vec<[i8; 4]>,
    pub uv: Vec<[f32; 2]>,
    /// Strato, modo, sporco, seme.
    pub dati: Vec<[u8; 4]>,
    pub extra: Vec<[u8; 4]>,
    /// Radice della tinta divisa per 4, e occlusione.
    pub colori: Vec<[u8; 4]>,
    /// Centro della casa rispetto al centro del gruppo, in passi da 10 cm.
    pub casa: Vec<[i16; 2]>,
    pub indici: Vec<u32>,
    pub centro: [i16; 2],
}

pub fn otto(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Una tinta lineare 0-4 in un byte per canale.
pub fn chiudi_tinta(t: [f32; 3]) -> [u8; 3] {
    t.map(|v| otto((v.max(0.0) / 4.0).sqrt()))
}

impl Guscio {
    pub fn vuoto(&self) -> bool {
        self.indici.is_empty()
    }
    pub fn triangoli(&self) -> usize {
        self.indici.len() / 3
    }

    pub fn vertice(
        &mut self,
        p: Vec3,
        n: Vec3,
        uv: Vec2,
        v: &Vernice,
        sporco: f32,
        ao: f32,
    ) -> u32 {
        let i = self.posizioni.len() as u32;
        self.posizioni.push(p.to_array());
        let q = |x: f32| (x.clamp(-1.0, 1.0) * 127.0).round() as i8;
        self.normali.push([q(n.x), q(n.y), q(n.z), 0]);
        self.uv.push(uv.to_array());
        self.dati
            .push([v.strato as u8, v.modo as u8, otto(sporco), v.seme]);
        self.extra.push(v.extra);
        let [r, g, b] = chiudi_tinta(v.tinta);
        self.colori.push([r, g, b, otto(ao)]);
        self.casa.push(self.centro);
        i
    }

    /// Quadrilatero qualunque, antiorario visto da davanti.
    pub fn quattro(
        &mut self,
        p: [Vec3; 4],
        uv: [Vec2; 4],
        v: &Vernice,
        sporco: [f32; 4],
        ao: [f32; 4],
    ) {
        let n = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or(Vec3::Y);
        let b = self.posizioni.len() as u32;
        for k in 0..4 {
            self.vertice(p[k], n, uv[k], v, sporco[k], ao[k]);
        }
        self.indici
            .extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    /// Quadrilatero con uv in metri (u lungo a→b, v verso il basso).
    pub fn quadro(&mut self, p: [Vec3; 4], v: &Vernice, ao: f32) {
        let u = (p[1] - p[0]).normalize_or(Vec3::X);
        let n = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or(Vec3::Y);
        let w = n.cross(u);
        let uv = p.map(|q| Vec2::new((q - p[0]).dot(u), -(q - p[0]).dot(w)));
        self.quattro(p, uv, v, [0.0; 4], [ao; 4]);
    }

    pub fn tre(&mut self, p: [Vec3; 3], uv: [Vec2; 3], v: &Vernice, sporco: f32, ao: f32) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        let b = self.posizioni.len() as u32;
        for k in 0..3 {
            self.vertice(p[k], n, uv[k], v, sporco, ao);
        }
        self.indici.extend_from_slice(&[b, b + 1, b + 2]);
    }

    /// Scatola: centro e tre semiassi destrorsi (x, y, z). `facce`: bit 0 +z, 1 -z, 2 +x, 3 -x, 4 +y, 5 -y.
    pub fn scatola(&mut self, c: Vec3, x: Vec3, y: Vec3, z: Vec3, v: &Vernice, facce: u8, ao: f32) {
        let q = |a: f32, b: f32, d: f32| c + x * a + y * b + z * d;
        let f = [
            [
                q(-1., -1., 1.),
                q(1., -1., 1.),
                q(1., 1., 1.),
                q(-1., 1., 1.),
            ],
            [
                q(1., -1., -1.),
                q(-1., -1., -1.),
                q(-1., 1., -1.),
                q(1., 1., -1.),
            ],
            [
                q(1., -1., 1.),
                q(1., -1., -1.),
                q(1., 1., -1.),
                q(1., 1., 1.),
            ],
            [
                q(-1., -1., -1.),
                q(-1., -1., 1.),
                q(-1., 1., 1.),
                q(-1., 1., -1.),
            ],
            [
                q(-1., 1., 1.),
                q(1., 1., 1.),
                q(1., 1., -1.),
                q(-1., 1., -1.),
            ],
            [
                q(-1., -1., -1.),
                q(1., -1., -1.),
                q(1., -1., 1.),
                q(-1., -1., 1.),
            ],
        ];
        for (i, p) in f.into_iter().enumerate() {
            if facce & (1 << i) != 0 {
                self.quadro(p, v, if i == 5 { ao * 0.6 } else { ao });
            }
        }
    }

    /// Unisce i vertici identici: la scheda video ne calcola meno.
    pub fn salda(&mut self) {
        type Chiave = ([u32; 5], [i8; 4], [u8; 12], [i16; 2]);
        let mut visti: std::collections::HashMap<Chiave, u32> =
            std::collections::HashMap::with_capacity(self.posizioni.len());
        let mut nuovo = Vec::with_capacity(self.posizioni.len());
        let mut n = 0;
        for i in 0..self.posizioni.len() {
            let ([x, y, z], [u, v]) = (self.posizioni[i], self.uv[i]);
            let mut b = [0u8; 12];
            b[..4].copy_from_slice(&self.dati[i]);
            b[4..8].copy_from_slice(&self.extra[i]);
            b[8..].copy_from_slice(&self.colori[i]);
            let k = (
                [x, y, z, u, v].map(|a| (a + 0.0).to_bits()),
                self.normali[i],
                b,
                self.casa[i],
            );
            let posto = *visti.entry(k).or_insert(n);
            if posto == n {
                let q = n as usize;
                self.posizioni[q] = self.posizioni[i];
                self.normali[q] = self.normali[i];
                self.uv[q] = self.uv[i];
                self.dati[q] = self.dati[i];
                self.extra[q] = self.extra[i];
                self.colori[q] = self.colori[i];
                self.casa[q] = self.casa[i];
                n += 1;
            }
            nuovo.push(posto);
        }
        let n = n as usize;
        self.posizioni.truncate(n);
        self.normali.truncate(n);
        self.uv.truncate(n);
        self.dati.truncate(n);
        self.extra.truncate(n);
        self.colori.truncate(n);
        self.casa.truncate(n);
        for i in &mut self.indici {
            *i = nuovo[*i as usize];
        }
    }

    /// I vertici aggiunti da `da` in poi sono una sbarra con l'asse per `centro` lungo `asse` (unitario): modo `Sottile`.
    /// extra: angolo attorno alla verticale, raggio in quarti di millimetro, seno dell'altezza.
    pub fn sottile(&mut self, da: usize, centro: Vec3, asse: Vec3) {
        for k in da..self.posizioni.len() {
            let v = Vec3::from(self.posizioni[k]) - centro;
            let v = v - asse * v.dot(asse);
            let r = v.length();
            let n = v.normalize_or(Vec3::Y);
            let giro = n.z.atan2(n.x) / std::f32::consts::TAU + 0.5;
            self.dati[k][1] = Modo::Sottile as u8;
            self.extra[k] = [
                (giro * 255.0).round() as u8,
                (r * 4000.0).round().clamp(1.0, 255.0) as u8,
                ((n.y * 0.5 + 0.5) * 254.0).round() as u8,
                0,
            ];
        }
    }

    /// Tubo a sezione regolare tra due punti, senza tappi.
    pub fn tubo(&mut self, a: Vec3, b: Vec3, raggio: f32, lati: u32, v: &Vernice, ao: f32) {
        let t = (b - a).normalize_or(Vec3::Y);
        let (e, f) = t.any_orthonormal_pair();
        let l = a.distance(b);
        let base = self.posizioni.len() as u32;
        for k in 0..=lati {
            let g = k as f32 / lati as f32 * std::f32::consts::TAU;
            let n = e * g.cos() + f * g.sin();
            let u = g * raggio;
            self.vertice(a + n * raggio, n, Vec2::new(u, 0.0), v, 0.0, ao);
            self.vertice(b + n * raggio, n, Vec2::new(u, l), v, 0.0, ao);
        }
        // la terna (e, f, t) è destrorsa: girando in avanti il davanti è fuori
        let dritta = e.cross(f).dot(t) > 0.0;
        for k in 0..lati {
            let (p, q, r, s) = (
                base + k * 2,
                base + k * 2 + 2,
                base + k * 2 + 3,
                base + k * 2 + 1,
            );
            if dritta {
                self.indici.extend_from_slice(&[p, q, r, p, r, s]);
            } else {
                self.indici.extend_from_slice(&[p, r, q, p, s, r]);
            }
        }
    }

    /// Poligono piano nello spazio, dato in pianta (x, z) con la quota di ogni punto, rivolto in su o in giù.
    /// `asse` = direzione (in pianta) lungo cui corre la u; la v scende lungo la pendenza.
    pub fn poligono(&mut self, p: &[Vec3], su: bool, asse: Vec2, v: &Vernice, ao: f32) {
        let pianta: Vec<Vec2> = p.iter().map(|q| Vec2::new(q.x, q.z)).collect();
        let tri = triangola(&pianta);
        // normale di Newell: regge anche se i primi tre punti sono in fila
        let mut n = Vec3::ZERO;
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            n += Vec3::new(
                (a.y - b.y) * (a.z + b.z),
                (a.z - b.z) * (a.x + b.x),
                (a.x - b.x) * (a.y + b.y),
            );
        }
        let mut n = n.normalize_or(Vec3::Y);
        if n.y < 0.0 {
            n = -n;
        }
        let u = Vec3::new(asse.x, 0.0, asse.y);
        let giu = n.cross(u).normalize_or(Vec3::Z);
        let giu = if giu.y > 0.0 { -giu } else { giu };
        let nn = if su { n } else { -n };
        let base = self.posizioni.len() as u32;
        for q in p {
            self.vertice(*q, nn, Vec2::new(q.dot(u), q.dot(giu)), v, 0.0, ao);
        }
        for [a, b, c] in tri {
            // un contorno che si accavalla può dare triangoli rovesciati: si raddrizzano, meglio che un buco
            let (b, c) = if (pianta[b] - pianta[a]).perp_dot(pianta[c] - pianta[a]) > 0.0 {
                (c, b)
            } else {
                (b, c)
            };
            let (a, b, c) = (base + a as u32, base + b as u32, base + c as u32);
            if su {
                self.indici.extend_from_slice(&[a, b, c]);
            } else {
                self.indici.extend_from_slice(&[a, c, b]);
            }
        }
    }

    /// Neve appoggiata: solleva di `alta` i vertici creati da `da` in poi che stanno sopra `y(x, z)`.
    fn neve_da(&mut self, da: usize, alta: f32, sopra: impl Fn(&[f32; 3]) -> bool) {
        for i in da..self.posizioni.len() {
            if sopra(&self.posizioni[i]) {
                self.extra[i][0] = (alta * 100.0) as u8;
            }
        }
    }

    /// Coltre su una falda: `p` è il poligono già alla quota delle tegole.
    pub fn neve_falda(&mut self, p: &[Vec3], asse: Vec2, alta: f32) {
        let da = self.posizioni.len();
        let v = Vernice::nuova(Strato::Neve).modo(Modo::Neve);
        let su: Vec<Vec3> = p.iter().map(|q| *q + Vec3::Y * alta).collect();
        self.poligono(&su, true, asse, &v, 1.0);
        self.neve_da(da, alta, |_| true);
    }
    /// Il fianco della coltre lungo la gronda.
    pub fn neve_bordo(&mut self, a: Vec3, b: Vec3, alta: f32) {
        let v = Vernice::nuova(Strato::Neve).modo(Modo::Neve);
        let i = self.posizioni.len();
        let su = Vec3::Y * alta;
        self.quadro([a - su * 0.15, b - su * 0.15, b + su, a + su], &v, 0.95);
        for k in [i + 2, i + 3] {
            self.extra[k][0] = (alta * 100.0) as u8;
        }
    }

    /// Lastra di vetro o insegna: gli attributi hanno il significato di `vetro.wesl`.
    pub fn vetro(
        &mut self,
        p: [Vec3; 4],
        uv: [Vec2; 4],
        dati: [u8; 4],
        extra: [u8; 4],
        colore: [u8; 4],
    ) {
        let n = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or(Vec3::Y);
        let q = |x: f32| (x.clamp(-1.0, 1.0) * 127.0).round() as i8;
        let b = self.posizioni.len() as u32;
        for k in 0..4 {
            self.posizioni.push(p[k].to_array());
            self.normali.push([q(n.x), q(n.y), q(n.z), 0]);
            self.uv.push(uv[k].to_array());
            self.dati.push(dati);
            self.extra.push(extra);
            self.colori.push(colore);
            self.casa.push(self.centro);
        }
        self.indici
            .extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    pub fn unisci(&mut self, a: &Guscio) {
        let base = self.posizioni.len() as u32;
        self.posizioni.extend_from_slice(&a.posizioni);
        self.normali.extend_from_slice(&a.normali);
        self.uv.extend_from_slice(&a.uv);
        self.dati.extend_from_slice(&a.dati);
        self.extra.extend_from_slice(&a.extra);
        self.colori.extend_from_slice(&a.colori);
        self.casa.extend_from_slice(&a.casa);
        self.indici.extend(a.indici.iter().map(|i| i + base));
    }

    /// Controllo per le prove.
    pub fn controlla(&self) -> Result<(), String> {
        let n = self.posizioni.len();
        if [
            self.normali.len(),
            self.uv.len(),
            self.dati.len(),
            self.extra.len(),
            self.colori.len(),
            self.casa.len(),
        ]
        .iter()
        .any(|l| *l != n)
        {
            return Err("attributi di lunghezza diversa".into());
        }
        if !self.indici.len().is_multiple_of(3) || self.indici.iter().any(|i| *i as usize >= n) {
            return Err("indici sbagliati".into());
        }
        for (i, p) in self.posizioni.iter().enumerate() {
            if p.iter().any(|v| !v.is_finite()) || self.uv[i].iter().any(|v| !v.is_finite()) {
                return Err(format!("vertice {i} non valido: {p:?} {:?}", self.uv[i]));
            }
        }
        Ok(())
    }
}

/// Riferimento di una parete: `p(s, y, d)` = metri lungo il muro (da sinistra, visto da fuori), quota, distanza verso fuori.
#[derive(Clone, Copy, Debug)]
pub struct Telaio {
    pub o: Vec3,
    pub u: Vec3,
    pub n: Vec3,
}

impl Telaio {
    pub fn nuovo(a: Vec2, u: Vec2, n: Vec2) -> Self {
        Self {
            o: Vec3::new(a.x, 0.0, a.y),
            u: Vec3::new(u.x, 0.0, u.y),
            n: Vec3::new(n.x, 0.0, n.y),
        }
    }
    pub fn p(&self, s: f32, y: f32, d: f32) -> Vec3 {
        self.o + self.u * s + self.n * d + Vec3::Y * y
    }
    /// Rettangolo parallelo al muro, rivolto fuori. `sporco` e `ao` = sotto e sopra.
    pub fn piano(
        &self,
        g: &mut Guscio,
        s: [f32; 2],
        y: [f32; 2],
        d: f32,
        v: &Vernice,
        sporco: [f32; 2],
        ao: [f32; 2],
    ) {
        if s[1] - s[0] < 1e-3 || y[1] - y[0] < 1e-3 {
            return;
        }
        g.quattro(
            [
                self.p(s[0], y[0], d),
                self.p(s[1], y[0], d),
                self.p(s[1], y[1], d),
                self.p(s[0], y[1], d),
            ],
            [
                Vec2::new(s[0], -y[0]),
                Vec2::new(s[1], -y[0]),
                Vec2::new(s[1], -y[1]),
                Vec2::new(s[0], -y[1]),
            ],
            v,
            [sporco[0], sporco[0], sporco[1], sporco[1]],
            [ao[0], ao[0], ao[1], ao[1]],
        );
    }
    /// Un mucchietto di neve su una sporgenza: cresce e cala con la neve vera (lo sposta lo shader).
    pub fn neve(&self, g: &mut Guscio, s: [f32; 2], y: f32, d: [f32; 2], alta: f32) {
        let da = g.posizioni.len();
        let v = Vernice::nuova(Strato::Neve).modo(Modo::Neve);
        // la cima è più stretta della base: i bordi sono smussati
        let k = (alta * 0.7).min((s[1] - s[0]) * 0.3);
        let e = (alta * 0.6).min((d[1] - d[0]) * 0.4);
        let (b, c) = (y - 0.012, y + alta);
        let giu = [
            self.p(s[0], b, d[1]),
            self.p(s[1], b, d[1]),
            self.p(s[1], b, d[0]),
            self.p(s[0], b, d[0]),
        ];
        let su = [
            self.p(s[0] + k, c, d[1] - e),
            self.p(s[1] - k, c, d[1] - e),
            self.p(s[1] - k, c, d[0]),
            self.p(s[0] + k, c, d[0]),
        ];
        g.quadro(su, &v, 1.0);
        g.quadro([giu[0], giu[1], su[1], su[0]], &v, 0.95);
        g.quadro([giu[1], giu[2], su[2], su[1]], &v, 0.9);
        g.quadro([giu[3], giu[0], su[0], su[3]], &v, 0.9);
        g.neve_da(da, alta, |p| p[1] > y + alta * 0.5);
    }
    /// Sporgenza a scatola tra le distanze `d` (facce come in [`Guscio::scatola`]: +z è fuori, +x è a destra).
    pub fn blocco(
        &self,
        g: &mut Guscio,
        s: [f32; 2],
        y: [f32; 2],
        d: [f32; 2],
        v: &Vernice,
        facce: u8,
        ao: f32,
    ) {
        if s[1] - s[0] < 1e-3 || y[1] - y[0] < 1e-3 {
            return;
        }
        let c = self.p(
            (s[0] + s[1]) / 2.0,
            (y[0] + y[1]) / 2.0,
            (d[0] + d[1]) / 2.0,
        );
        g.scatola(
            c,
            self.u * ((s[1] - s[0]) / 2.0),
            Vec3::Y * ((y[1] - y[0]) / 2.0),
            self.n * ((d[1] - d[0]) / 2.0),
            v,
            facce,
            ao,
        );
    }
}

/// Facce di una sporgenza attaccata a un muro: tutte tranne quella dietro.
pub const SENZA_DIETRO: u8 = 0b11_1101;
pub const TUTTE: u8 = 0b11_1111;

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn pareti_e_blocchi_guardano_fuori() {
        // muro verso nord: da est a ovest visto da fuori (u = -x), fuori = -z
        let t = Telaio::nuovo(
            Vec2::new(4.0, 0.0),
            Vec2::new(-1.0, 0.0),
            Vec2::new(0.0, -1.0),
        );
        let mut g = Guscio::default();
        t.piano(
            &mut g,
            [0.0, 4.0],
            [0.0, 3.0],
            0.0,
            &Vernice::nuova(Strato::Bianco),
            [0.0; 2],
            [1.0; 2],
        );
        t.blocco(
            &mut g,
            [0.0, 1.0],
            [0.0, 1.0],
            [0.0, 0.2],
            &Vernice::nuova(Strato::Bianco),
            SENZA_DIETRO,
            1.0,
        );
        g.tubo(
            Vec3::ZERO,
            Vec3::Y * 3.0,
            0.1,
            6,
            &Vernice::nuova(Strato::Metallo),
            1.0,
        );
        assert!(g.controlla().is_ok());
        assert_eq!(g.normali[0], [0, 0, -127, 0]);
        for t in g.indici.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(g.posizioni[i as usize]));
            let n = g.normali[t[0] as usize];
            let n = Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32);
            assert!((b - a).cross(c - a).dot(n) > 0.0);
        }
    }

    #[test]
    fn falda_con_la_v_verso_il_basso() {
        let mut g = Guscio::default();
        let p = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(4.0, 2.0, -4.0),
            Vec3::new(0.0, 2.0, -4.0),
        ];
        g.poligono(&p, true, Vec2::X, &Vernice::nuova(Strato::Coppi), 1.0);
        assert!(g.normali[0][1] > 0);
        // la gronda (y = 0) ha v più grande del colmo
        assert!(g.uv[0][1] > g.uv[2][1] + 4.0);
        let t = &g.indici[..3];
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(g.posizioni[i as usize]));
        assert!((b - a).cross(c - a).y > 0.0);
    }
}
