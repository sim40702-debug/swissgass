//! La fisica delle moto: port di `aggiornaMoto` (moto.js 0.18.0). L'ordine dei conti è quello dell'originale.

use crate::comandi::Comandi;
use crate::matematica::{
    FOTOGRAMMA, atan, atan2, avvicina, cos, hypot, passo_lineare, per_fotogramma, pow, segno, sin,
    smorza, sposta, tan,
};
use crate::motore::calcola_marcia;
use crate::suolo::{Suolo, aderenza, vibrazione};
use crate::veicolo::{Finestra, Motivo, Veicolo};
use crate::volo::Volo;
use sg_dati::formato::Superficie;

/// Gravità (m/s²).
pub(crate) const G: f64 = 9.81;
const ADERENZA_ASFALTO: f64 = 1.05;
const ADERENZA_PRATO: f64 = 0.75;
/// Altezza del baricentro moto + pilota (m).
const BARICENTRO_ALTO: f64 = 0.68;
/// Distanza del baricentro dalla ruota dietro (m).
const BARICENTRO_DIETRO: f64 = 0.62;
/// Angolo tenuto dalla mappa impennate (circa 41 gradi).
const ANGOLO_MAPPA: f64 = 0.72;
/// Sotto questa corsa un grilletto si considera non premuto.
const SFIORATO: f64 = 0.02;

fn cadi(m: &mut Veicolo, motivo: Motivo, velocita_urto: f64) {
    if m.caduta > 0.0 {
        return;
    }
    m.caduta = 3.0;
    m.motivo_caduta = Some(motivo);
    m.velocita_urto = velocita_urto.abs() * 3.6;
    m.nuova_caduta = true;
    m.lato_caduta = if m.piega >= 0.0 { 1.0 } else { -1.0 };
    let caso = [
        m.casuale.prossimo(),
        m.casuale.prossimo(),
        m.casuale.prossimo(),
    ];
    m.volo = Some(Volo::stacca(
        &m.posa,
        m.scheda.posto_pilota,
        m.angolo,
        velocita_urto,
        caso,
    ));
}

/// A terra dopo una caduta: la moto scivola e si ferma, poi si riparte.
fn a_terra(m: &mut Veicolo, dt: f64, suolo: &(impl Suolo + ?Sized)) {
    m.finestra = Finestra::default();
    m.caduta -= dt;
    if let Some(volo) = &mut m.volo {
        volo.aggiorna(dt, m.y, suolo);
    }
    m.velocita -= segno(m.velocita) * m.velocita.abs().min(7.0 * dt);
    m.x += -sin(m.angolo) * m.velocita * dt;
    m.z += -cos(m.angolo) * m.velocita * dt;
    m.y = suolo.quota_suolo(m.x, m.z, m.y).y;
    m.vy = 0.0;
    m.in_aria = false;
    m.gas = 0.0;
    m.piega += (m.lato_caduta * 1.45 - m.piega) * smorza(6.0, dt);
    m.posa.posizione = [m.x, m.y, m.z];
    m.posa.rotazione = [0.0, m.angolo, m.piega];
    m.posa.metti_pilota(m.volo.as_ref());
    if m.caduta <= 0.0 {
        m.riparti = true;
    }
}

pub(crate) fn passo(m: &mut Veicolo, c: &Comandi, dt: f64, suolo: &(impl Suolo + ?Sized)) {
    if m.caduta > 0.0 {
        a_terra(m, dt, suolo);
        return;
    }
    let s = m.scheda;
    let fine_finestra = m.avanza_finestra(dt);

    let avanti = c.gas > SFIORATO;
    let frena_davanti = c.freno_davanti > SFIORATO;
    let frena_dietro = c.freno_dietro > SFIORATO;
    // Lo sterzo non è tutto o niente: arriva al massimo in circa 0,3 s. Dentro la fisica è positivo a sinistra.
    m.sterzo_dolce = avvicina(m.sterzo_dolce, -c.sterzo, dt * 3.5);
    m.gas += (c.gas - m.gas) * smorza(6.0, dt);

    // Dove sono? Strada, prato o lago
    let sotto = suolo.quota_suolo(m.x, m.z, m.y);
    if !m.in_aria {
        m.su_strada = sotto.su_strada;
        m.strada = sotto.strada;
        m.in_galleria = sotto.galleria;
    }
    let nel_lago = !m.su_strada && sotto.y < suolo.livello_lago(m.x, m.z) + 0.3;

    let vmax = s.vmax / 3.6;
    let mut massima = if m.su_strada {
        vmax
    } else {
        s.fuoristrada / 3.6
    };
    if nel_lago {
        massima = 3.0;
    }

    // Aderenza: quanta forza le gomme possono dare, in curva e in frenata insieme
    if !m.in_aria {
        m.superficie = if m.su_strada {
            sotto.superficie
        } else {
            Superficie::Prato
        };
    }
    let presa = if !m.su_strada {
        ADERENZA_PRATO
    } else if m.in_aria || !sotto.su_strada {
        ADERENZA_ASFALTO
    } else {
        aderenza(sotto.superficie)
    };
    // più di 1: il dietro parte prima
    let scivola = if m.su_strada {
        ADERENZA_ASFALTO / presa
    } else {
        1.0
    };
    let limite = presa.min(tan(s.piega_max)) * G;

    let mut acc_motore = 0.0;
    let mut acc_freni = 0.0;
    if !m.in_aria {
        if avanti {
            // vicino alla velocità massima si accelera poco
            let quanto = (1.0 - pow(m.velocita.max(0.0) / vmax, 2.0)).max(0.0);
            acc_motore = s.accelerazione_max().min(presa * G) * quanto * c.gas;
            // Senza peso indietro la moto non impenna da sola: si toglie la potenza che alzerebbe il davanti
            if !m.mappa_attiva() {
                let senza_peso = G * BARICENTRO_DIETRO / BARICENTRO_ALTO - 0.3;
                acc_motore =
                    acc_motore.min(senza_peso + (11.0 - senza_peso).max(0.0) * c.peso_dietro);
            }
            m.velocita += acc_motore * dt;
        }
        // Con la ruota in aria quel freno non frena
        let freno_max = s.frenata.min(presa * G);
        if frena_davanti && m.velocita > 0.5 && m.impennata < 0.05 {
            acc_freni += freno_max * c.freno_davanti;
        }
        if frena_dietro && m.velocita > 0.5 && m.impennata > -0.05 {
            acc_freni += freno_max * 0.4 * c.freno_dietro;
        }
        if acc_freni > 0.0 {
            m.velocita = (m.velocita - acc_freni * dt).max(0.0);
        }
        if m.velocita <= 0.5 {
            if c.freno_davanti > 0.5 {
                // retromarcia a spinta, piano
                m.velocita = (m.velocita - 3.0 * dt).max(-4.0);
            } else if frena_davanti {
                m.velocita -=
                    segno(m.velocita) * m.velocita.abs().min(freno_max * c.freno_davanti * dt);
            }
        }
        // Freno motore quando si chiude il gas
        let rilascio = (1.0 - c.gas) * (1.0 - c.freno_davanti);
        if rilascio > 0.0 {
            m.velocita -= segno(m.velocita) * m.velocita.abs().min(1.4 * rilascio * dt);
        }
        if m.velocita > massima {
            m.velocita = (m.velocita - 10.0 * dt).max(massima);
        }
        // Salite e discese
        m.velocita -= G * sin(m.beccheggio) * dt;
    }
    // Aria (vale anche in volo)
    m.velocita -= m.velocita * m.velocita.abs() * 0.0012 * dt;

    let v = m.velocita.abs();

    if !m.in_aria {
        impennata(m, c, dt, v, avanti, frena_dietro, acc_motore, acc_freni);
    }

    // --- Derapata: freno dietro tirato forte + sterzo, in velocità: la ruota dietro si blocca e scivola fuori.
    // (con il grilletto comincia oltre un terzo della corsa)
    let tirato = ((c.freno_dietro - 0.3) / 0.7).max(0.0);
    let voluta = if tirato > 0.0 && v > 6.0 && !m.in_aria && m.impennata < 0.05 {
        m.sterzo_dolce * (0.6 * scivola).min(0.75) * (v / 15.0).min(1.0) * tirato
    } else {
        0.0
    };
    let rapidita = if voluta != 0.0 { 2.5 } else { 3.5 };
    m.derapata = avvicina(m.derapata, voluta, rapidita * dt);

    // --- Curva: da piano si gira con il manubrio, in velocità si piega. Sterzo al massimo = tutta l'aderenza.
    let giro_manubrio = m.sterzo_dolce * s.agilita * (v / 3.0).min(1.0) / (1.0 + v * 0.05);
    let giro_gomme = (m.sterzo_dolce * 0.97 * limite) / v.max(1.0);
    let mut giro = if giro_manubrio.abs() < giro_gomme.abs() {
        giro_manubrio
    } else {
        giro_gomme
    };
    if m.in_aria {
        giro = 0.0;
    }
    if m.impennata > 0.1 {
        giro *= 0.35; // ruota davanti in aria: si gira poco
    }
    // In frenata resta meno aderenza per curvare (cerchio di aderenza; il pilota dosa: conta il 70 %)
    let disponibile = (limite * limite - (acc_freni * 0.7) * (acc_freni * 0.7))
        .max(0.5)
        .sqrt();
    let laterale = v * giro.abs();
    if m.derapata.abs() > 0.08 {
        // la gomma dietro scivola di proposito: si gira di più e non si accumula slittamento;
        // ma oltre i 100 km/h di traverso si va per terra
        giro *= 1.0 + m.derapata.abs().min(0.6);
        m.slittamento = 0.0;
        if v > 33.0 && m.derapata.abs() > 0.45 {
            let urto = m.velocita;
            cadi(m, Motivo::Highside, urto);
        }
    } else if laterale > disponibile && v > 1.0 {
        // si chiede troppo: la curva si allarga e le gomme cominciano a scivolare
        giro = giro * disponibile / laterale;
        m.slittamento += dt * (laterale / disponibile - 1.0) * 3.0;
    } else {
        m.slittamento = (m.slittamento - dt).max(0.0);
    }
    let verso = if m.velocita == 0.0 {
        1.0
    } else {
        segno(m.velocita)
    };
    m.angolo += giro * dt * verso;
    // Si cade solo insistendo: forte (oltre 90 km/h) oppure frenando forte in piega
    if m.slittamento > 1.5 && (v > 25.0 || (acc_freni > 0.0 && v > 14.0)) {
        let urto = m.velocita;
        cadi(m, Motivo::Scivolata, urto);
    }

    // --- Movimento
    let dir_x = -sin(m.angolo);
    let dir_z = -cos(m.angolo);
    let (mut x, mut z, fuori) = suolo
        .limiti(m.x, m.z)
        .dentro(m.x + dir_x * m.velocita * dt, m.z + dir_z * m.velocita * dt);
    if fuori {
        m.velocita = 0.0;
    }
    // Contro la montagna: schianto
    if fine_finestra && m.urto_contro_montagna(x, z, v, suolo) {
        let urto = m.velocita * 1.8;
        cadi(m, Motivo::Montagna, urto);
        m.velocita = 0.0;
        // si resta dov'era cominciata la finestra (a 60 passi al secondo: dove si era)
        (x, z) = (m.finestra.x, m.finestra.z);
        (m.x, m.y, m.z) = (x, m.finestra.y, z);
    }
    // In un edificio non si entra mai: piano si rimbalza, forte ci si schianta
    if !m.in_galleria && suolo.dentro_edificio(x, z, m.y + 0.5) {
        if v > 8.0 {
            let urto = m.velocita;
            cadi(m, Motivo::Edificio, urto);
            m.velocita = 0.0;
        } else {
            m.velocita = -m.velocita * 0.2;
        }
        (x, z) = (m.x, m.z);
    }
    m.x = x;
    m.z = z;

    appoggio(m, dt, v, fine_finestra, suolo);

    // Sospensioni: tornano su piano; in frenata la forcella affonda, in accelerazione il muso si alza un po'
    m.molla += (0.0 - m.molla) * smorza(6.0, dt);
    let affondamento = ((acc_motore - acc_freni) * 0.006).clamp(-0.06, 0.035);
    m.affondamento += (affondamento - m.affondamento) * smorza(8.0, dt);

    // Inclinazione avanti/indietro: a terra segue la strada, in volo il muso segue la traiettoria
    if m.in_aria {
        m.beccheggio += (atan2(m.vy, v.max(1.0)) - m.beccheggio) * smorza(2.0, dt);
    } else {
        let quota = |lato: f64| {
            suolo
                .quota_suolo(m.x + dir_x * lato, m.z + dir_z * lato, m.y)
                .y
        };
        let voluta = atan2(quota(0.8) - quota(-0.8), 1.6);
        m.beccheggio += (voluta - m.beccheggio) * smorza(8.0, dt);
    }

    // Piega in curva: tan(piega) = accelerazione laterale / g
    let piega = segno(giro) * atan(v * giro.abs() / G).min(s.piega_max);
    m.piega += (piega - m.piega) * smorza(5.0, dt);
    // Ruota davanti: molto sterzo da fermi, poco in velocità
    let sterzo = m.sterzo_dolce * 0.45 / (1.0 + v * 0.25);
    m.sterzo_visto += (sterzo - m.sterzo_visto) * smorza(8.0, dt);

    calcola_marcia(m, dt);

    m.posa_moto(dir_x, dir_z);
    m.posa.ruota_davanti -= (m.velocita * dt) / s.raggio_davanti;
    m.posa.ruota_dietro -= (m.velocita * dt) / s.raggio_dietro;
    m.posa.sterzo = m.sterzo_visto;
    if fine_finestra {
        m.finestra = Finestra::default();
    }
}

/// Impennata e stoppie. Momento attorno alla ruota che resta a terra: l'accelerazione alza il davanti, la frenata alza
/// il dietro, la gravità riporta giù. Con il peso indietro si impenna prima, con il peso avanti si va prima in stoppie.
fn impennata(
    m: &mut Veicolo,
    c: &Comandi,
    dt: f64,
    v: f64,
    avanti: bool,
    frena_dietro: bool,
    acc_motore: f64,
    acc_freni: f64,
) {
    let h = BARICENTRO_ALTO;
    let b = BARICENTRO_DIETRO - 0.18 * c.peso_dietro;
    let d = m.scheda.passo - BARICENTRO_DIETRO - 0.25 * c.peso_avanti;
    let angolo = m.impennata.abs();
    let (cs, sn) = (cos(angolo), sin(angolo));
    let alfa_su = ((acc_motore - acc_freni * c.freno_dietro) * h * cs - G * (b * cs - h * sn))
        / (b * b + h * h);
    let alfa_giu = (acc_freni * h * cs - G * (d * cs - h * sn)) / (d * d + h * h);
    let prima = m.vel_impennata;
    // una spinta costante (rad/s²) e una parte che si perde a ogni fotogramma, nell'ordine di moto.js
    let vel = |spinta: f64, persa: f64, dopo: f64| {
        let resta = 1.0 - persa;
        let aggiunta = (spinta * resta + dopo) * FOTOGRAMMA;
        passo_lineare(prima, resta, aggiunta, dt)
    };
    if m.mappa_attiva() && !frena_dietro && (m.impennata > 0.0 || (avanti && v > 2.0)) {
        // MAPPA IMPENNATE: col gas la moto si alza e resta da sola a un angolo sicuro, senza gas torna giù piano
        let voluto = if avanti && v > 2.0 { ANGOLO_MAPPA } else { 0.0 };
        let (forza, freno) = if avanti { (16.0, 7.0) } else { (5.0, 4.0) };
        m.vel_impennata = vel(0.0, freno * FOTOGRAMMA, (voluto - m.impennata) * forza);
        m.impennata += sposta(prima, m.vel_impennata, dt);
        m.impennata = m.impennata.min(ANGOLO_MAPPA + 0.1);
        if m.impennata <= 0.005 && !avanti {
            m.impennata = 0.0;
            m.vel_impennata = 0.0;
        }
    } else if m.impennata > 0.0 || (alfa_su > 0.0 && v > 1.0) {
        let freno = c.freno_dietro;
        let accompagna = 2.2 * FOTOGRAMMA * (1.0 - freno);
        m.vel_impennata = if m.impennata <= 0.0 {
            vel(alfa_su, 0.0, 0.0)
        } else if !frena_dietro {
            // il pilota accompagna la moto: l'impennata non parte a razzo
            vel(alfa_su, accompagna, 0.0)
        } else {
            // FRENO DIETRO in impennata: un colpetto ferma la salita e abbassa un po', tenuto riporta giù la ruota
            let sale = prima + alfa_su * FOTOGRAMMA > 0.0;
            let persa = if sale { 40.0 * FOTOGRAMMA * freno } else { 0.0 };
            let persa = 1.0 - (1.0 - persa) * (1.0 - accompagna);
            vel(alfa_su, persa, -11.0 * freno).max(-1.5) // scende decisa ma non sbatte
        };
        m.impennata += sposta(prima, m.vel_impennata, dt);
        if m.impennata <= 0.0 {
            m.impennata = 0.0;
            m.vel_impennata = 0.0;
        }
    } else if m.impennata < 0.0 || (alfa_giu > 0.0 && v > 1.0) {
        m.vel_impennata -= alfa_giu * dt;
        m.impennata += sposta(prima, m.vel_impennata, dt);
        if m.impennata >= 0.0 || v < 0.5 {
            m.impennata = 0.0;
            m.vel_impennata = 0.0;
        }
    }
    let urto = m.velocita.max(9.0);
    if m.impennata > 1.3 {
        cadi(m, Motivo::Ribaltamento, urto);
    }
    if m.impennata < -0.95 {
        cadi(m, Motivo::Stoppie, urto);
    }
}

/// Gravità: la moto non è incollata alla strada.
fn appoggio(m: &mut Veicolo, dt: f64, v: f64, fine_finestra: bool, suolo: &(impl Suolo + ?Sized)) {
    let sotto = suolo.quota_suolo(m.x, m.z, m.y);
    let mut dt_volo = dt;
    if !m.in_aria {
        let f = m.finestra;
        // dove sarebbe la moto cadendo dall'inizio della finestra
        let cadendo = f.y + f.vy * f.tempo - 0.5 * G * f.tempo * f.tempo;
        // Si stacca solo se il suolo "sparisce" di almeno 25 cm in 1/60 s (una cresta vera, un dosso preso forte)
        let soglia = 0.25 * (f.tempo / FOTOGRAMMA).min(1.0);
        let sparito = sotto.y < cadendo - soglia && v > 10.0;
        if sparito && fine_finestra {
            m.in_aria = true;
            (m.y, m.vy) = (f.y, f.vy);
            dt_volo = f.tempo;
        } else if sparito {
            // a metà finestra non si sa ancora se è un salto o un gradino: per ora si cade
            m.finestra.sospeso = true;
            m.y = cadendo.max(sotto.y);
        } else {
            let da_capo = f.sospeso && fine_finestra;
            let (y0, vy0, tempo) = if da_capo {
                (f.y, f.vy, f.tempo)
            } else {
                (m.y, m.vy, dt)
            };
            // velocità verticale ammorbidita: un gradino nei dati non diventa un trampolino
            let voluta = ((sotto.y - y0) / tempo).clamp(-v * 0.5, v * 0.5);
            m.vy = vy0 + (voluta - vy0) * per_fotogramma(0.3, tempo);
            if !m.vy.is_finite() {
                m.vy = 0.0;
            }
            if fine_finestra {
                // Dettaglio vero: su un cordolo le ruote salgono subito e le sospensioni lo assorbono
                if sotto.dettaglio {
                    let salto = sotto.y - f.y - tan(m.beccheggio) * m.velocita * f.tempo;
                    if salto.abs() > 0.04 && salto.abs() < 0.4 {
                        m.molla = (m.molla + salto).clamp(-0.2, 0.2);
                    }
                }
                let vibra = if sotto.su_strada {
                    vibrazione(sotto.superficie)
                } else {
                    0.0
                };
                if vibra > 0.0 {
                    m.molla += vibra * (v / 14.0).min(1.5) * sin(m.x * 9.1 + m.z * 7.3);
                }
            }
            m.y = sotto.y;
        }
    }
    if m.in_aria {
        let prima = m.vy;
        m.vy -= G * dt_volo;
        m.y += sposta(prima, m.vy, dt_volo);
        if m.y <= sotto.y {
            if m.vy < -11.0 {
                let urto = hypot(m.vy, m.velocita * 0.3);
                cadi(m, Motivo::Atterraggio, urto);
            }
            m.molla = (-m.vy * 0.015).min(0.12); // le sospensioni si schiacciano
            m.y = sotto.y;
            m.vy = 0.0;
            m.in_aria = false;
            m.finestra = Finestra::default();
        }
    }
}

impl Veicolo {
    /// Posa del telaio. Impennata: la moto ruota attorno alla ruota dietro (stoppie: attorno a quella davanti), quindi
    /// il centro si alza e si sposta verso la ruota che tocca terra.
    fn posa_moto(&mut self, dir_x: f64, dir_z: f64) {
        let mezzo = self.scheda.passo / 2.0;
        let su = mezzo * sin(self.impennata.abs());
        let verso = if self.impennata >= 0.0 { 1.0 } else { -1.0 };
        let indietro = mezzo * (1.0 - cos(self.impennata)) * verso;
        self.posa.posizione = [
            self.x - dir_x * indietro,
            self.y - self.molla + su,
            self.z - dir_z * indietro,
        ];
        self.posa.rotazione = [
            self.beccheggio + self.impennata + self.affondamento,
            self.angolo + self.derapata,
            self.piega,
        ];
        self.posa.metti_pilota(self.volo.as_ref());
    }

    /// Posa di un veicolo appena posizionato.
    pub(crate) fn posa_ferma(&mut self) {
        self.posa.posizione = [self.x, self.y, self.z];
        self.posa.rotazione = [0.0, self.angolo, 0.0];
        self.posa.metti_pilota(None);
    }
}
