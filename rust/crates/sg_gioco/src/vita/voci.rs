//! Che cosa si sente del traffico: i sei mezzi che fanno più rumore attorno a chi ascolta.

use super::TrafficoVivo;
use crate::guida::Guida;
use bevy::prelude::*;
use glam::{DVec2, DVec3};
use sg_audio::{Sorgente, StatoSuono, TipoTraffico};
use sg_grafica::ambiente::Ambiente;
use sg_vita::mezzi::Mezzo;

/// Oltre non si sente più niente (m).
const RAGGIO: f64 = 160.0;

fn tipo(m: Mezzo) -> TipoTraffico {
    match m {
        Mezzo::Scooter => TipoTraffico::Moto,
        Mezzo::Camion | Mezzo::Bus | Mezzo::Coda => TipoTraffico::Pesante,
        _ => TipoTraffico::Auto,
    }
}

/// Una sorgente vista da chi ascolta: x a destra, z davanti.
fn sorgente(
    id: u32,
    tipo: TipoTraffico,
    p: DVec3,
    v: DVec3,
    io: DVec3,
    mia: DVec3,
    angolo: f64,
) -> Sorgente {
    let avanti = DVec2::new(-angolo.sin(), -angolo.cos());
    let destra = DVec2::new(-avanti.y, avanti.x);
    let (r, w) = (p - io, v - mia);
    let (r2, w2) = (DVec2::new(r.x, r.z), DVec2::new(w.x, w.z));
    Sorgente {
        id,
        tipo,
        x: r2.dot(destra) as f32,
        z: r2.dot(avanti) as f32,
        vx: w2.dot(destra) as f32,
        vz: w2.dot(avanti) as f32,
        velocita: v.length() as f32,
    }
}

/// Riempie i posti del traffico. Ogni mezzo tiene il suo posto finché resta tra i più forti: il suono non salta.
pub fn racconta(vivo: &TrafficoVivo, amb: &Ambiente, guida: &Guida, stato: &mut StatoSuono) {
    let Some(t) = &vivo.traffico else {
        stato.traffico = [None; 6];
        stato.treno = 0.0;
        return;
    };
    let io = DVec3::from_array(guida.posizione().to_array());
    let me = guida.sim.veicolo();
    let mia = DVec3::new(-me.angolo.sin(), 0.0, -me.angolo.cos()) * me.velocita;
    let mut v: Vec<(f64, Sorgente)> = Vec::new();
    for q in &t.veicoli {
        let p = t.posa(q, vivo.tra);
        let d = p.p.distance(io);
        if d < RAGGIO {
            let vel = DVec3::new(-p.angolo.sin(), 0.0, -p.angolo.cos()) * q.velocita;
            // un camion si sente da più lontano, un'auto ferma quasi niente
            let forte = if q.mezzo.pesante() { 2.0 } else { 1.0 } * (0.4 + q.velocita / 10.0);
            v.push((
                forte / (d + 3.0),
                sorgente(q.id, tipo(q.mezzo), p.p, vel, io, mia, me.angolo),
            ));
        }
    }
    let ora = f64::from(amb.tempo);
    let mut treno = 0.0f64;
    for (k, q) in vivo.treni.iter().enumerate() {
        if q.distanza_da(io) > 700.0 {
            continue;
        }
        let vel = q.velocita(ora);
        let vicina = q
            .vetture(ora)
            .into_iter()
            .map(|c| c.p)
            .min_by(|a, b| a.distance(io).total_cmp(&b.distance(io)));
        if let Some(p) = vicina {
            let d = p.distance(io);
            treno = treno.max((1.0 - d / 700.0).clamp(0.0, 1.0) * (vel.length() / 12.0).min(1.0));
            if d < RAGGIO {
                v.push((
                    4.0 * (0.2 + vel.length() / 10.0) / (d + 3.0),
                    sorgente(
                        1 << 30 | k as u32,
                        TipoTraffico::Treno,
                        p,
                        vel,
                        io,
                        mia,
                        me.angolo,
                    ),
                ));
            }
        }
    }
    stato.treno = treno as f32;
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.truncate(stato.traffico.len());
    // prima chi c'era già, nel suo posto; poi i nuovi nei posti vuoti
    for posto in &mut stato.traffico {
        *posto = posto
            .and_then(|s| v.iter().position(|q| q.1.id == s.id))
            .map(|i| v.swap_remove(i).1);
    }
    let mut nuovi = v.into_iter();
    for posto in stato.traffico.iter_mut().filter(|p| p.is_none()) {
        *posto = nuovi.next().map(|q| q.1);
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn destra_e_davanti() {
        // chi ascolta guarda a nord (-z): est è a destra
        let s = sorgente(
            1,
            TipoTraffico::Auto,
            DVec3::new(5.0, 0.0, -20.0),
            DVec3::new(0.0, 0.0, 10.0),
            DVec3::ZERO,
            DVec3::new(0.0, 0.0, -10.0),
            0.0,
        );
        assert!(
            (s.x - 5.0).abs() < 1e-4 && (s.z - 20.0).abs() < 1e-4,
            "{s:?}"
        );
        // ci viene incontro: davanti e velocità relativa verso di noi
        assert!(
            (s.vz + 20.0).abs() < 1e-4 && s.vx.abs() < 1e-4 && (s.velocita - 10.0).abs() < 1e-4
        );
    }
}
