//! Macchina da drift: port di `aggiornaAuto` (auto.js 0.18.0).
//! Trazione dietro: con tanto gas in curva, o tirando il freno a mano, le gomme dietro perdono presa e si va di traverso.
//! `angolo` = dove punta il muso, `direzione` = dove va davvero; la differenza è la derapata.

use crate::comandi::Comandi;
use crate::matematica::{atan2, avvicina, cos, insegui, normale, pow, segno, sin, smorza, tan};
use crate::moto::G;
use crate::motore::calcola_marcia;
use crate::suolo::{IdStrada, Suolo, aderenza};
use crate::veicolo::{Finestra, Motivo, Veicolo};

const ADERENZA_ASFALTO: f64 = 1.05;
const SFIORATO: f64 = 0.02;

fn urto(a: &mut Veicolo, motivo: Motivo, quanto: f64) {
    if a.caduta > 0.0 {
        return;
    }
    a.caduta = 2.5;
    a.motivo_caduta = Some(motivo);
    a.velocita_urto = a.velocita.abs() * 3.6 * quanto;
    a.nuova_caduta = true;
    a.velocita = 0.0;
}

pub(crate) fn passo(a: &mut Veicolo, c: &Comandi, dt: f64, suolo: &(impl Suolo + ?Sized)) {
    let s = a.scheda;
    if a.caduta > 0.0 {
        // dopo un urto forte: ferma qualche secondo, poi si riparte dalla strada
        a.finestra = Finestra::default();
        a.caduta -= dt;
        a.gas = 0.0;
        if a.caduta <= 0.0 {
            a.riparti = true;
        }
        return;
    }
    let fine_finestra = a.avanza_finestra(dt);
    let avanti = c.gas > SFIORATO;

    // lo sterzo entra piano (più piano se si va forte) e torna dritto in fretta: niente scatti
    let sterzo = -c.sterzo;
    let verso_centro = sterzo.abs() < a.sterzo_dolce.abs() || sterzo * a.sterzo_dolce < 0.0;
    let rapidita = if verso_centro {
        6.0
    } else {
        3.2 / (1.0 + a.velocita.abs() * 0.02)
    };
    a.sterzo_dolce = avvicina(a.sterzo_dolce, sterzo, dt * rapidita);
    a.gas += (c.gas - a.gas) * smorza(6.0, dt);

    let sotto = suolo.quota_suolo(a.x, a.z, a.y);
    // fuori strada solo dopo 0,3 s senza asfalto sotto: un buco tra due pezzi di strada non frena la macchina
    a.senza_asfalto = if sotto.su_strada {
        0.0
    } else {
        a.senza_asfalto + dt
    };
    a.su_strada = a.senza_asfalto < 0.3;
    if sotto.su_strada {
        a.strada = sotto.strada;
    } else if !a.su_strada {
        a.strada = IdStrada::Nessuna;
    }
    a.in_galleria = sotto.galleria;
    a.superficie = sotto.superficie;

    let vmax = s.vmax / 3.6;
    let mut v = a.velocita;
    // gas, freno, retromarcia, aria
    if avanti {
        let quanto = (1.0 - pow(v.max(0.0) / vmax, 2.0)).max(0.0);
        v += s.accelerazione_max() * quanto * c.gas * dt;
    }
    if c.freno_davanti > SFIORATO {
        if v > 0.5 {
            v -= s.frenata * c.freno_davanti * dt;
        } else if c.freno_davanti > 0.5 {
            v = (v - 4.0 * dt).max(-6.0);
        } else {
            v -= segno(v) * v.abs().min(s.frenata * c.freno_davanti * dt);
        }
    }
    if c.freno_dietro > SFIORATO && v > 0.0 {
        v = (v - 3.0 * c.freno_dietro * dt).max(0.0); // il freno a mano frena un po'
    }
    let rilascio = (1.0 - c.gas) * (1.0 - c.freno_davanti);
    if rilascio > 0.0 {
        v -= segno(v) * v.abs().min(1.2 * rilascio * dt);
    }
    v -= v * v.abs() * 0.0009 * dt;
    // sul prato la macchina rallenta (non si blocca di colpo)
    if !a.su_strada && v > s.fuoristrada / 3.6 {
        v = (v - 7.0 * dt).max(s.fuoristrada / 3.6);
    }
    v -= G * sin(a.beccheggio) * dt;

    // --- sterzo e derapata
    // aiuto al controsterzo: di traverso e senza freno a mano le ruote si raddrizzano da sole
    let aiuto = (-normale(a.angolo - a.direzione) * 0.9).clamp(-0.5, 0.5) * (1.0 - c.freno_dietro);
    // più si va forte, meno si sterza: stabile in rettilineo
    let angolo_ruote = (a.sterzo_dolce + aiuto).clamp(-1.0, 1.0) * 0.6 / (1.0 + v.abs() * 0.035);
    // le gomme hanno un limite: 1,25 g di lato su asfalto, 0,75 g sul prato
    let presa = if sotto.su_strada {
        aderenza(sotto.superficie) / ADERENZA_ASFALTO
    } else {
        1.0
    };
    let giro_max = (if a.su_strada { 12.3 * presa } else { 7.4 }) * (1.0 + 0.5 * c.freno_dietro)
        / v.abs().max(4.0);
    let giro_voluto = (v * tan(angolo_ruote) / s.passo).clamp(-giro_max, giro_max);
    // quanta presa hanno le gomme dietro
    let mut presa_dietro = if avanti && a.sterzo_dolce.abs() > 0.8 && v > 18.0 {
        1.0 - 0.22 * c.gas // troppo gas in curva
    } else {
        1.0
    };
    if v.abs() > 3.0 {
        presa_dietro += (0.35 - presa_dietro) * c.freno_dietro; // freno a mano
    }
    presa_dietro *= if a.su_strada { presa } else { 0.7 };
    // con poca presa dietro la macchina gira più di quanto vorrebbe lo sterzo (sovrasterzo)
    let giro_derapata = giro_voluto * (1.0 + (1.0 - presa_dietro) * 0.9);
    a.giro_auto += (giro_derapata - a.giro_auto) * smorza(3.5, dt);
    a.angolo += a.giro_auto * dt;

    // la direzione insegue il muso: veloce con presa, lenta in derapata
    a.direzione += normale(a.angolo - a.direzione) * smorza(presa_dietro * 6.0 + 1.2, dt);
    let derapata = normale(a.angolo - a.direzione);
    // di traverso si perde velocità (le gomme strisciano)
    v -= sin(derapata).abs() * v * 0.3 * dt;
    // testacoda: oltre 100 gradi la macchina gira su se stessa e si ferma piano
    if derapata.abs() > 1.75 {
        a.direzione = a.angolo - segno(derapata) * 1.75;
        v *= 1.0 - smorza(1.5, dt);
    }
    a.derapata = if derapata.abs() > 0.12 { derapata } else { 0.0 };
    a.velocita = v;

    // --- movimento e muri
    let (mut x, mut z, _) = suolo.limiti(a.x, a.z).dentro(
        a.x - sin(a.direzione) * v * dt,
        a.z - cos(a.direzione) * v * dt,
    );
    if fine_finestra && a.urto_contro_montagna(x, z, v.abs(), suolo) {
        urto(a, Motivo::AutoMontagna, 1.8);
        (x, z) = (a.finestra.x, a.finestra.z);
        (a.x, a.y, a.z) = (x, a.finestra.y, z);
    }
    if !a.in_galleria && suolo.dentro_edificio(x, z, a.y + 0.5) {
        if v.abs() > 11.0 {
            urto(a, Motivo::AutoEdificio, 1.0);
        } else {
            a.velocita = -v * 0.3; // sotto i 40 km/h rimbalza e basta
        }
        (x, z) = (a.x, a.z);
    }
    a.x = x;
    a.z = z;

    // --- appoggio sul terreno: quota, inclinazione avanti/indietro e di lato
    let (ax, az) = (-sin(a.angolo), -cos(a.angolo));
    let (mp, mc) = (s.passo / 2.0, s.carreggiata / 2.0);
    let quota = |dx: f64, dz: f64| suolo.quota_suolo(a.x + dx, a.z + dz, a.y).y;
    let davanti = quota(ax * mp, az * mp);
    let dietro = quota(-ax * mp, -az * mp);
    let sinistra = quota(az * mc, -ax * mc);
    let destra = quota(-az * mc, ax * mc);
    // il telaio insegue la quota con un piccolo ritardo, che conta nella prova contro la montagna
    let quota = (davanti + dietro + sinistra + destra) / 4.0;
    a.y = insegui(a.y, a.quota_auto.unwrap_or(quota), quota, 0.2, dt);
    a.quota_auto = Some(quota);
    a.beccheggio += (atan2(davanti - dietro, s.passo) - a.beccheggio) * smorza(8.0, dt);
    // rollio: la pendenza della strada, più la carrozzeria che si inclina fuori curva
    let rollio_curva = (-a.giro_auto * v * 0.012).clamp(-0.07, 0.07);
    let rollio = atan2(destra - sinistra, s.carreggiata) + rollio_curva;
    a.piega += (rollio - a.piega) * smorza(6.0, dt);

    calcola_marcia(a, dt);

    a.posa.posizione = [a.x, a.y, a.z];
    a.posa.rotazione = [a.beccheggio, a.angolo, a.piega];
    let gira = (v * dt) / s.raggio_dietro;
    a.posa.ruota_davanti -= gira;
    a.posa.ruota_dietro -= gira;
    a.posa.sterzo = angolo_ruote;
    a.posa.pilota = None;
    if fine_finestra {
        a.finestra = Finestra::default();
    }
}
