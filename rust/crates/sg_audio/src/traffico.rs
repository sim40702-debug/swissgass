//! I veicoli vicini: rotolamento, motore, distanza, lato ed effetto Doppler.

use crate::base::{BLOCCO, Caso, Filtro, Livello, Pezzo, Tempi, curva, giro, lati, seno};
use crate::stato::{Sorgente, TipoTraffico};

/// Più dei sei posti dello stato: chi se ne va sfuma mentre arriva il prossimo.
const VOCI: usize = 8;
const SUONO: f32 = 340.0;

#[derive(Clone, Copy, Debug)]
struct Voce {
    s: Sorgente,
    occupata: bool,
    presente: bool,
    forza: Livello,
    lato: Livello,
    doppler: Livello,
    veloce: Livello,
    fruscio: Filtro,
    aria: Filtro,
    fase: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct Traffico {
    t: Tempi,
    caso: Caso,
    voci: [Voce; VOCI],
}

impl Traffico {
    pub fn new(t: &Tempi, seme: u32) -> Self {
        let voce = Voce {
            s: Sorgente::default(),
            occupata: false,
            presente: false,
            forza: Livello::default(),
            lato: Livello::default(),
            doppler: Livello::new(1.0),
            veloce: Livello::default(),
            fruscio: Filtro::new(t, 800.0, 0.6),
            aria: Filtro::new(t, 4000.0, 0.6),
            fase: 0.0,
        };
        Self {
            t: *t,
            caso: Caso::new(seme),
            voci: [voce; VOCI],
        }
    }

    fn assegna(&mut self, vicini: &[Option<Sorgente>; 6]) {
        for v in &mut self.voci {
            v.presente = false;
        }
        for s in vicini.iter().flatten() {
            let nota = self
                .voci
                .iter()
                .position(|v| v.occupata && v.s.id == s.id && v.s.tipo == s.tipo && !v.presente);
            let posto = nota.or_else(|| self.voci.iter().position(|v| !v.occupata));
            if let Some(i) = posto {
                let v = &mut self.voci[i];
                v.s = *s;
                v.presente = true;
                if nota.is_none() {
                    v.occupata = true;
                    v.forza = Livello::default();
                    v.lato = Livello::new(da_che_lato(s));
                    v.doppler = Livello::new(doppler(s));
                    v.veloce = Livello::new(s.velocita.abs());
                }
            }
        }
    }

    pub fn rendi(
        &mut self,
        vicini: &[Option<Sorgente>; 6],
        bagnato: f32,
        sinistra: &mut Pezzo,
        destra: &mut Pezzo,
    ) {
        let t = self.t;
        self.assegna(vicini);
        for v in &mut self.voci {
            if !v.occupata {
                continue;
            }
            let s = v.s;
            let lontano = s.x.hypot(s.z);
            // potenza che cala con la distanza, mai infinita; oltre 250 m tace
            let vicinanza = 6.0 / (6.0 + lontano) * (1.0 - curva(lontano, 120.0, 250.0));
            v.veloce.verso(s.velocita.abs(), t.k(0.2));
            let andatura = v.veloce.ora;
            let meta = if v.presente { vicinanza } else { 0.0 };
            let mut forza = v.forza.verso(meta, t.k(0.05));
            if !v.presente && v.forza.ora < 1e-5 {
                v.occupata = false;
            }
            if forza.spenta() {
                continue;
            }
            v.lato.verso(da_che_lato(&s), t.k(0.05));
            v.doppler.verso(doppler(&s), t.k(0.05));
            let (a, b) = lati(v.lato.ora * 0.85);
            let (taglio, rotola, motore, base, scoppi) = match s.tipo {
                TipoTraffico::Auto => (850.0, 0.20, 0.05, 28.0, 1.7),
                TipoTraffico::Moto => (1000.0, 0.10, 0.16, 45.0, 3.2),
                TipoTraffico::Pesante => (520.0, 0.30, 0.22, 24.0, 1.3),
                TipoTraffico::Treno => (380.0, 0.55, 0.05, 40.0, 0.5),
            };
            let d = v.doppler.ora;
            v.fruscio.accorda(
                &t,
                taglio * d * (1.0 + 0.6 * bagnato) * (0.7 + 0.015 * andatura),
                0.6,
            );
            // l'aria e la distanza mangiano gli acuti
            v.aria.accorda(&t, 600.0 + 9000.0 * vicinanza, 0.6);
            let rotola = rotola * (andatura / 22.0).powf(1.3).min(2.0) * (1.0 + 0.8 * bagnato);
            // un cambio finto: i giri salgono e ricadono con la velocità
            let marcia = giro((andatura / 9.0).max(0.12).sqrt() * 1.7);
            let nota = (base + scoppi * andatura * (0.7 + 0.5 * marcia)) * d;
            for i in 0..BLOCCO {
                let f = forza.avanti();
                v.fase = giro(v.fase + nota * t.dt);
                let onda = seno(v.fase)
                    + 0.6 * seno(v.fase * 2.0)
                    + 0.4 * seno(v.fase * 3.0)
                    + 0.25 * seno(v.fase * 5.0);
                let x =
                    v.fruscio.passa(self.caso.bianco()).medie * rotola * 1.5 + onda * motore * 0.45;
                let y = v.aria.passa(x).basse * f;
                sinistra[i] += y * a;
                destra[i] += y * b;
            }
        }
    }
}

/// -1 tutto a sinistra, 1 tutto a destra; chi è addosso sta al centro.
fn da_che_lato(s: &Sorgente) -> f32 {
    s.x / (s.x.hypot(s.z) + 2.0)
}

/// Rapporto tra nota sentita e nota vera.
fn doppler(s: &Sorgente) -> f32 {
    let d = s.x.hypot(s.z).max(1.0);
    let si_allontana = (s.x * s.vx + s.z * s.vz) / d;
    (SUONO / (SUONO + si_allontana)).clamp(0.6, 1.8)
}
