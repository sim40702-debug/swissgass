//! Gomme: rotolamento secondo il fondo, sassolini, stridio e fondo smosso quando strisciano.

use crate::base::{
    BLOCCO, Caso, Filtro, Impulso, Livello, Pezzo, Tempi, curva, giro, morbido, seno,
};
use crate::stato::StatoSuono;
use sg_dati::formato::Superficie;
use sg_fisica::IdVeicolo;

/// Quanti numeri descrivono un fondo.
const NUMERI: usize = 12;

/// Come suona un fondo. Cambiando fondo tutti i numeri scivolano da uno all'altro.
#[derive(Clone, Copy, Debug)]
struct Fondo {
    /// Rombo grave: Hz e peso.
    grave: (f32, f32),
    /// Fruscio: Hz e peso.
    fruscio: (f32, f32),
    /// Giunti, cubetti, assi: metri tra uno e l'altro, quanto sono irregolari, peso, risonanza in Hz.
    giunti: (f32, f32, f32, f32),
    /// Sassolini: quanti per metro e peso.
    sassi: (f32, f32),
    /// Quanto stride la gomma e quanto raschia il materiale smosso.
    striscia: (f32, f32),
}

#[rustfmt::skip]
const fn fondo(s: Superficie) -> Fondo {
    match s {
        Superficie::Asfalto     => Fondo { grave: (140.0, 0.50), fruscio: (850.0, 0.42), giunti: (4.0, 0.9, 0.05, 120.0), sassi: (0.02, 0.05), striscia: (1.0, 0.0) },
        Superficie::Marciapiede => Fondo { grave: (150.0, 0.50), fruscio: (900.0, 0.40), giunti: (0.8, 0.1, 0.35, 150.0), sassi: (0.02, 0.05), striscia: (0.8, 0.05) },
        Superficie::Lastre      => Fondo { grave: (160.0, 0.55), fruscio: (800.0, 0.40), giunti: (0.6, 0.15, 0.55, 170.0), sassi: (0.02, 0.05), striscia: (0.9, 0.05) },
        Superficie::Porfido     => Fondo { grave: (180.0, 0.80), fruscio: (700.0, 0.45), giunti: (0.10, 0.25, 0.80, 210.0), sassi: (0.05, 0.05), striscia: (0.6, 0.15) },
        Superficie::Legno       => Fondo { grave: (130.0, 0.70), fruscio: (450.0, 0.30), giunti: (0.16, 0.12, 1.50, 260.0), sassi: (0.0, 0.0), striscia: (0.4, 0.10) },
        Superficie::Ciottoli    => Fondo { grave: (170.0, 1.20), fruscio: (600.0, 0.45), giunti: (0.09, 0.8, 1.20, 160.0), sassi: (0.3, 0.12), striscia: (0.35, 0.30) },
        Superficie::Ghiaia      => Fondo { grave: (150.0, 0.80), fruscio: (1900.0, 0.55), giunti: (0.2, 0.9, 0.35, 130.0), sassi: (9.0, 0.60), striscia: (0.0, 1.0) },
        Superficie::Massicciata => Fondo { grave: (120.0, 1.30), fruscio: (1300.0, 0.55), giunti: (0.12, 0.9, 1.30, 110.0), sassi: (6.0, 0.80), striscia: (0.0, 1.0) },
        Superficie::Prato       => Fondo { grave: (90.0, 0.95), fruscio: (2600.0, 0.16), giunti: (0.35, 0.9, 0.35, 80.0), sassi: (0.0, 0.0), striscia: (0.0, 0.45) },
    }
}

impl Fondo {
    fn numeri(&self) -> [f32; NUMERI] {
        let (g, f, j, s, t) = (
            self.grave,
            self.fruscio,
            self.giunti,
            self.sassi,
            self.striscia,
        );
        [g.0, g.1, f.0, f.1, j.0, j.1, j.2, j.3, s.0, s.1, t.0, t.1]
    }
}

/// Una gomma che stride: la gomma si attacca e si stacca centinaia di volte al secondo.
#[derive(Clone, Copy, Debug)]
struct Stridio {
    fase: f32,
    deriva: f32,
    forza: Livello,
}

#[derive(Clone, Debug)]
pub(crate) struct Gomme {
    t: Tempi,
    caso: Caso,
    fondo: [Livello; NUMERI],
    pronto: bool,
    corsa: Livello,
    grave: [Filtro; 2],
    fruscio: [Filtro; 2],
    acqua: [Filtro; 2],
    giunto: Impulso,
    cassa: Filtro,
    al_prossimo: f32,
    sasso: Impulso,
    sassi: [Filtro; 3],
    volta: usize,
    pietrina: Impulso,
    lamiera: Filtro,
    tasselli: f32,
    stridii: [Stridio; 2],
    soffio: Filtro,
    raschio: Livello,
    terra: Filtro,
}

impl Gomme {
    pub fn new(t: &Tempi, seme: u32) -> Self {
        let stridio = Stridio {
            fase: 0.0,
            deriva: 0.0,
            forza: Livello::default(),
        };
        Self {
            t: *t,
            caso: Caso::new(seme),
            fondo: [Livello::default(); NUMERI],
            pronto: false,
            corsa: Livello::default(),
            grave: [Filtro::default(); 2],
            fruscio: [Filtro::default(); 2],
            acqua: [Filtro::new(t, 4200.0, 0.7), Filtro::new(t, 4700.0, 0.7)],
            giunto: Impulso::new(t, 0.0008, 0.006),
            cassa: Filtro::default(),
            al_prossimo: 0.0,
            sasso: Impulso::new(t, 0.0002, 0.0012),
            sassi: [
                Filtro::new(t, 1700.0, 4.0),
                Filtro::new(t, 2600.0, 5.0),
                Filtro::new(t, 3900.0, 5.0),
            ],
            volta: 0,
            pietrina: Impulso::new(t, 0.0002, 0.0015),
            lamiera: Filtro::new(t, 1450.0, 9.0),
            tasselli: 0.0,
            stridii: [stridio; 2],
            soffio: Filtro::new(t, 1400.0, 3.0),
            raschio: Livello::default(),
            terra: Filtro::new(t, 900.0, 0.6),
        }
    }

    pub fn rendi(&mut self, s: &StatoSuono, sinistra: &mut Pezzo, destra: &mut Pezzo) {
        let t = self.t;
        let v = s.velocita.abs();
        let a_terra = !s.in_aria && !s.caduto;
        let auto = s.veicolo == IdVeicolo::DriftGt;
        let mete = fondo(s.superficie).numeri();
        for (l, meta) in self.fondo.iter_mut().zip(mete) {
            l.verso(meta, if self.pronto { t.k(0.05) } else { 1.0 });
        }
        self.pronto = true;
        let n = self.fondo.map(|l| l.ora);

        let corsa = if a_terra {
            (v / 30.0).powf(1.25).min(2.2) * if auto { 1.25 } else { 1.0 }
        } else {
            0.0
        };
        let mut corsa = self.corsa.verso(corsa, t.k(0.03));
        let stridere = n[10] * (1.0 - 0.75 * s.bagnato);
        let raschiare = (n[11] + 0.35 * s.bagnato).min(1.0);
        let slitta = [s.slitta_davanti, s.slitta_dietro].map(|x| if a_terra { x } else { 0.0 });
        let massimo = slitta[0].max(slitta[1]);
        let mut raschio = self
            .raschio
            .verso(raschiare * massimo * curva(v, 0.5, 12.0), t.k(0.04));
        let muta = corsa.spenta() && raschio.spenta();
        let zitte = self.stridii.iter().all(|x| x.forza.ora < 1e-6);
        if muta && zitte && massimo == 0.0 {
            return;
        }

        for i in 0..2 {
            let lato = 1.0 + 0.06 * i as f32;
            self.grave[i].accorda(&t, n[0] * lato, 0.8);
            self.fruscio[i].accorda(&t, n[2] * lato * (0.75 + 0.01 * v), 0.7);
        }
        self.cassa.accorda(&t, n[7], 2.2);
        self.terra.accorda(&t, 700.0 + 14.0 * v, 0.6);
        let metri = v * t.dt;
        let sassi_qui = n[8] * metri;
        let tassellate = matches!(s.veicolo, IdVeicolo::Enduro450);
        // i tasselli fanno pulsare il fruscio, le gomme lisce no
        let peso_tasselli = if tassellate { 0.6 } else { 0.0 };

        // --- stridio: più si striscia e più sale; ogni ruota ha la sua nota
        let mut forze = [crate::base::Retta::default(); 2];
        let mut note = [0.0; 2];
        for (i, ruota) in self.stridii.iter_mut().enumerate() {
            let quanto = curva(slitta[i], 0.05, 0.9) * curva(v, 1.5, 9.0) * stridere;
            forze[i] = ruota.forza.verso(quanto, t.k(0.045));
            ruota.deriva += (self.caso.bianco() - ruota.deriva) * t.k(0.035);
            let base = if auto { 610.0 } else { 760.0 } * if i == 0 { 1.23 } else { 1.0 };
            note[i] = base * (1.0 + 0.35 * slitta[i] + 1.1 * ruota.deriva);
        }

        for i in 0..BLOCCO {
            let c = corsa.avanti();
            let bianchi = [self.caso.bianco(), self.caso.bianco()];
            let mut lati = [0.0; 2];
            for (lato, y) in lati.iter_mut().enumerate() {
                let x = bianchi[lato];
                *y = self.grave[lato].passa(x).basse * n[1] * 0.16
                    + self.fruscio[lato].passa(x).medie * n[3] * 0.10
                    + self.acqua[lato].passa(x).medie * s.bagnato * 0.10;
            }
            // giunti e cubetti: un colpetto a ogni passo di strada
            self.al_prossimo -= metri;
            if self.al_prossimo <= 0.0 {
                let caso = self.caso.bianco();
                self.giunto.scatta(n[6] * (0.75 + 0.35 * caso), 0.0);
                self.al_prossimo = (n[4] * (1.0 + n[5] * 0.8 * self.caso.bianco())).max(0.02);
            }
            let mut centro = self.cassa.passa(self.giunto.avanti()).medie * 0.16;
            // sassolini sotto le ruote, e ogni tanto uno sulla lamiera
            if sassi_qui > 0.0 {
                let dado = self.caso.unita() as f32;
                if dado < sassi_qui {
                    self.volta = (self.volta + 1) % 3;
                    self.sasso
                        .scatta(n[9] * (0.3 + 0.7 * dado / sassi_qui), 0.0);
                    if dado < sassi_qui * 0.02 {
                        self.pietrina.scatta(1.0, 0.0);
                    }
                }
            }
            let sasso = self.sasso.avanti();
            for (k, f) in self.sassi.iter_mut().enumerate() {
                centro += f.passa(if k == self.volta { sasso } else { 0.0 }).medie * 0.22;
            }
            centro += self.lamiera.passa(self.pietrina.avanti()).medie * 0.25;
            self.tasselli = giro(self.tasselli + v * 18.0 * t.dt);
            let ronzio = 1.0 + peso_tasselli * seno(self.tasselli);
            centro *= c;

            // gomme che strisciano
            let soffio = self.soffio.passa(bianchi[0]).medie;
            for (k, ruota) in self.stridii.iter_mut().enumerate() {
                let f = forze[k].avanti();
                if f > 1e-6 {
                    ruota.fase = giro(ruota.fase + note[k] * (1.0 + 0.10 * bianchi[k]) * t.dt);
                    let grido = morbido(2.2 * seno(ruota.fase) + 0.5 * seno(ruota.fase * 2.0));
                    centro += (grido * 0.055 + soffio * 0.22) * f;
                }
            }
            let r = raschio.avanti();
            if r > 1e-6 {
                centro +=
                    self.terra.passa(bianchi[1]).medie * r * (0.16 + 0.25 * sasso.abs().min(1.0));
            }
            sinistra[i] += lati[0] * c * ronzio + centro;
            destra[i] += lati[1] * c * ronzio + centro;
        }
    }
}
