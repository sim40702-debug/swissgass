//! I segni di chi ci abita: panni stesi, climatizzatori, tende alle finestre, parabole, cavi, tubi, cassette delle lettere.

use super::casa::Casa;
use super::facciata::{Facciata, Tipo};
use super::guscio::{Guscio, Modo, SENZA_DIETRO, Telaio, Vernice};
use super::muri::tenda;
use super::pianta::Lato;
use super::stile::{Balconi, Famiglia};
use super::tetto::Livello;
use crate::caso::Caso;
use crate::strato::Strato;
use glam::{Vec2, Vec3};

const PANNI: [u32; 9] = [
    0xe8e6e0, 0xdfe6ee, 0x5a7fae, 0xb84a48, 0xe6d9a0, 0x6f8f6a, 0xd8a8b4, 0x3c4660, 0xf0efec,
];

pub fn vita(casa: &Casa, f: &Facciata, l: &Lato, t: &Telaio, liv: Livello, g: &mut Guscio) {
    let fam = casa.stile.famiglia;
    if !matches!(
        fam,
        Famiglia::Palazzo
            | Famiglia::Popolare
            | Famiglia::Paese
            | Famiglia::Condominio
            | Famiglia::Villa
    ) || f.indietro > 0.0
    {
        return;
    }
    let vicino = liv == Livello::Vicino;
    let casa_c = &mut Caso::nuovo(casa.id() ^ 0x5171);
    let tende = casa_c.capita(if fam == Famiglia::Palazzo { 0.12 } else { 0.24 });
    let tinta = *casa_c.scegli(&[0xb59a5a, 0x8a3f3a, 0x4d6b52, 0xc8bfa8, 0x6a7f90, 0xa8683c]);
    let righe = casa_c.capita(0.4);
    let (p_clima, p_panni) = match fam {
        Famiglia::Palazzo => (0.02, 0.015),
        Famiglia::Popolare => (0.05, 0.05),
        Famiglia::Condominio => (0.055, 0.02),
        Famiglia::Paese => (0.015, 0.06),
        _ => (0.03, 0.01),
    };
    // dietro si vede più disordine che sulla strada
    let dietro = if f.principale { 1.0 } else { 2.0 };
    for a in &f.aperture {
        if !a.tipo.di_vetro() || a.tipo == Tipo::Vetrina || a.larga() < 0.7 {
            continue;
        }
        let c = &mut Caso::nuovo(casa.id() ^ ((a.seme as u64) << 32) ^ (f.lato as u64 * 7919 + 3));
        let r = c.uno();
        let alto = a.y[0] - l.terra(a.mezzo());
        let finestra = a.tipo != Tipo::PortaFinestra;
        if finestra && alto > 2.6 && r < p_clima * dietro {
            clima(g, t, a.mezzo(), a.y[0] - 0.42, vicino);
        } else if finestra && alto > 3.2 && r < (p_clima + p_panni) * dietro {
            panni(g, t, a.s, a.y[0] - 0.2, c, vicino);
        } else if tende && a.arco == super::facciata::Arco::No && c.capita(0.4) {
            let s = [a.s[0] - 0.12, a.s[1] + 0.12];
            tenda(g, t, s, a.y[1] + 0.12, 0.62, 0.5, tinta, righe, vicino);
        }
    }
    // qualcosa sui balconi: panni sulla ringhiera, vasi
    for b in &f.balconi {
        let c = &mut Caso::nuovo(casa.id() ^ ((b.seme as u64) << 24) ^ (b.y * 100.0) as i64 as u64);
        let lungo = b.s[1] - b.s[0];
        if c.capita(0.22) {
            let s = b.s[0] + c.tra(0.1, (lungo - 0.9).max(0.11));
            let v = Vernice::nuova(Strato::Tessuto).esa(*c.scegli(&PANNI));
            let h = c.tra(0.45, 0.8);
            t.blocco(
                g,
                [s, s + c.tra(0.55, 0.85)],
                [b.y + 1.04 - h, b.y + 1.045],
                [b.profondo, b.profondo + 0.025],
                &v,
                0b1_1101,
                0.95,
            );
        }
        if vicino && c.capita(0.45) {
            for _ in 0..1 + c.intero(3) {
                let s = b.s[0] + c.tra(0.2, (lungo - 0.2).max(0.21));
                vaso(g, t.p(s, b.y, (b.profondo - 0.24).max(0.2)), c);
            }
        }
    }
    if !vicino {
        return;
    }
    // cavi lungo il muro sotto il primo piano, solo nelle case vecchie
    if matches!(
        fam,
        Famiglia::Palazzo | Famiglia::Popolare | Famiglia::Paese
    ) && f.principale
        && l.portico.is_none()
        && casa_c.capita(0.6)
        && let Some(y) = casa.piani.iter().find(|p| p.numero == 1).map(|p| p.y[0])
    {
        let nero = Vernice::nuova(Strato::Metallo).esa(0x26282a);
        for (k, dy) in [(0, -0.42), (1, -0.46)] {
            let d = 0.03 + 0.008 * k as f32;
            // tra un fissaggio e l'altro il cavo fa un po' di pancia
            let n = (l.l / 2.2).ceil().max(1.0) as usize;
            for i in 0..n {
                let (a, b) = (l.l * i as f32 / n as f32, l.l * (i + 1) as f32 / n as f32);
                let m = (a + b) / 2.0;
                let giu = 0.035 + 0.02 * k as f32;
                g.tubo(
                    t.p(a, y + dy, d),
                    t.p(m, y + dy - giu, d),
                    0.009,
                    3,
                    &nero,
                    0.9,
                );
                g.tubo(
                    t.p(m, y + dy - giu, d),
                    t.p(b, y + dy, d),
                    0.009,
                    3,
                    &nero,
                    0.9,
                );
            }
        }
    }
    // cassette delle lettere, citofono e contatore vicino al portone
    if let Some(a) = f
        .aperture
        .iter()
        .find(|a| a.tipo == Tipo::Portone && a.seme == 255)
    {
        let s = a.s[1] + a.cornice + 0.12;
        let y = a.y[0];
        let libero = f
            .aperture
            .iter()
            .all(|b| b.s[0] > s + 0.6 || b.s[1] < s || b.y[0] > y + 2.0);
        if libero && s + 0.5 < l.l {
            let ottone = Vernice::nuova(Strato::Metallo).esa(0xb09a5c);
            let grigio = Vernice::nuova(Strato::Metallo).esa(0x9a9ea0);
            t.blocco(
                g,
                [s, s + 0.14],
                [y + 1.3, y + 1.58],
                [0.0, 0.03],
                &ottone,
                SENZA_DIETRO,
                0.95,
            );
            t.blocco(
                g,
                [s, s + 0.38],
                [y + 0.85, y + 1.16],
                [0.0, 0.12],
                &grigio,
                SENZA_DIETRO,
                0.95,
            );
        }
    }
    // la parabola, vicino a un angolo in alto
    if casa_c.capita(0.3) && !f.principale && !matches!(casa.stile.balconi, Balconi::Logge) {
        let c = t.p(l.l * casa_c.tra(0.2, 0.8), casa.cima - 0.9, 0.35);
        if l.copertura(0.0, l.l) < casa.cima - 2.5 {
            parabola(g, c, t);
        }
    }
}

fn clima(g: &mut Guscio, t: &Telaio, s: f32, cima: f32, vicino: bool) {
    let v = Vernice::nuova(Strato::Lamiera).esa(0xd6d6d0);
    let (h, w) = (0.56, 0.42);
    t.blocco(
        g,
        [s - w, s + w],
        [cima - h, cima],
        [0.06, 0.38],
        &v,
        0b11_1101,
        0.95,
    );
    if vicino {
        let griglia = Vernice::nuova(Strato::Metallo)
            .esa(0x3a3d40)
            .modo(Modo::Doghe);
        t.piano(
            g,
            [s - w + 0.05, s + w * 0.45],
            [cima - h + 0.06, cima - 0.06],
            0.385,
            &griglia,
            [0.1; 2],
            [0.8; 2],
        );
        let ferro = Vernice::nuova(Strato::Metallo).esa(0x8a8d90);
        t.blocco(
            g,
            [s - w + 0.06, s - w + 0.1],
            [cima - h - 0.05, cima - h],
            [0.0, 0.4],
            &ferro,
            SENZA_DIETRO,
            0.7,
        );
        t.blocco(
            g,
            [s + w - 0.1, s + w - 0.06],
            [cima - h - 0.05, cima - h],
            [0.0, 0.4],
            &ferro,
            SENZA_DIETRO,
            0.7,
        );
        g.tubo(
            t.p(s + w, cima - h * 0.6, 0.1),
            t.p(s + w + 0.12, cima + 0.3, 0.03),
            0.014,
            4,
            &v,
            0.8,
        );
    }
}

fn panni(g: &mut Guscio, t: &Telaio, s: [f32; 2], y: f32, c: &mut Caso, vicino: bool) {
    let (a, b) = (s[0] - 0.35, s[1] + 0.35);
    if vicino {
        let ferro = Vernice::nuova(Strato::Metallo).esa(0x8a8d90);
        for x in [a, b] {
            g.tubo(t.p(x, y, 0.0), t.p(x, y, 0.45), 0.01, 3, &ferro, 0.9);
        }
        for d in [0.25, 0.43] {
            g.tubo(t.p(a, y, d), t.p(b, y - 0.01, d), 0.004, 3, &ferro, 1.0);
        }
    }
    for d in if vicino {
        &[0.25, 0.43][..]
    } else {
        &[0.4][..]
    } {
        let mut x = a + 0.06;
        while x < b - 0.3 {
            let w = c.tra(0.26, 0.6).min(b - x);
            if c.capita(0.8) {
                let h = c.tra(0.3, 0.75);
                let v = Vernice::nuova(Strato::Tessuto).esa(*c.scegli(&PANNI));
                // appena mosso dal vento
                let m = c.tra(-0.05, 0.05);
                let q = [
                    t.p(x, y - h, d + m),
                    t.p(x + w, y - h, d + m),
                    t.p(x + w, y, *d),
                    t.p(x, y, *d),
                ];
                g.quadro(q, &v, 0.95);
                g.quadro([q[1], q[0], q[3], q[2]], &v, 0.7);
            }
            x += w + 0.05;
        }
    }
}

fn vaso(g: &mut Guscio, p: Vec3, c: &mut Caso) {
    let cotto = Vernice::nuova(Strato::Coppi).esa(0x95543a);
    g.tubo(p, p + Vec3::Y * 0.24, 0.12, 6, &cotto, 0.85);
    let verde = Vernice::nuova(Strato::Muschio)
        .esa(*c.scegli(&[0x46602c, 0x55703a, 0x3a5228]))
        .modo(Modo::Siepe)
        .seme(c.u32() as u8);
    let r = c.tra(0.14, 0.24);
    let a = c.tra(0.0, 1.5);
    let (x, z) = (
        Vec3::new(a.cos(), 0.0, a.sin()),
        Vec3::new(-a.sin(), 0.0, a.cos()),
    );
    let su = p + Vec3::Y * (0.22 + r);
    // due scatole girate fanno un cespuglio
    g.scatola(
        su,
        x * r,
        Vec3::Y * r,
        x.cross(Vec3::Y) * r,
        &verde,
        0b01_1111,
        0.9,
    );
    let e = (x + z).normalize();
    g.scatola(
        su + Vec3::Y * 0.05,
        e * r,
        Vec3::Y * r,
        e.cross(Vec3::Y) * r,
        &verde,
        0b01_1111,
        0.9,
    );
}

fn parabola(g: &mut Guscio, c: Vec3, t: &Telaio) {
    let v = Vernice::nuova(Strato::Metallo).esa(0xd0d2d2);
    // guarda a sud, un po' in su
    let n = (Vec3::new(0.15, 0.55, 0.85) + t.n * 0.4).normalize();
    let (e, f) = n.any_orthonormal_pair();
    const LATI: usize = 10;
    let r = 0.36;
    let p = |k: usize| {
        let a = k as f32 / LATI as f32 * std::f32::consts::TAU;
        c + e * (r * a.cos()) + f * (r * a.sin()) + n * 0.09
    };
    for k in 0..LATI {
        let (a, b) = (p(k), p(k + 1));
        let q = if (a - c).cross(b - c).dot(n) > 0.0 {
            [c, a, b]
        } else {
            [c, b, a]
        };
        g.tre(q, [Vec2::ZERO; 3], &v, 0.0, 1.0);
        g.tre([q[0], q[2], q[1]], [Vec2::ZERO; 3], &v, 0.0, 0.7);
    }
    let ferro = Vernice::nuova(Strato::Metallo).esa(0x6a6e72);
    g.tubo(c, c + n * 0.38, 0.012, 3, &ferro, 0.9);
    g.tubo(c - t.n * 0.35, c, 0.02, 4, &ferro, 0.9);
}
