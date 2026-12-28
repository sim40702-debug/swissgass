//! La mappa piccola degli strumenti: un quadrato attorno al veicolo, ridisegnato in secondo piano ogni volta che ci si
//! avvicina al suo bordo. Girarla e spostarla costa niente: lo fa lo shader.

use super::Livelli;
use super::disegno::{Quadro, disegna, immagine};
use super::grande::Carte;
use crate::hud::LATO;
use crate::stato::{Pagina, Scelte, Schermo, Strumenti};
use crate::tema::Tela;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};

/// Metri dal centro al bordo del cerchio, per ogni ingrandimento.
pub const RAGGI: [f64; 5] = [1200.0, 700.0, 400.0, 230.0, 130.0];
/// L'immagine è larga così tante volte il cerchio.
const LARGA: f64 = 1.9;

pub struct VistaMini {
    pub immagine: Handle<Image>,
    pub centro: [f64; 2],
    /// Lato dell'immagine in metri.
    pub lato: f64,
    quadro: Quadro,
}

#[derive(Resource, Default)]
pub struct MiniViva {
    pub pronta: Option<VistaMini>,
    lavoro: Option<(Quadro, Task<Vec<u8>>)>,
}

pub(crate) fn disegna_mini(
    schermo: Res<Schermo>,
    s: Res<Strumenti>,
    scelte: Res<Scelte>,
    tela: Res<Tela>,
    carte: Res<Carte>,
    mut viva: ResMut<MiniViva>,
    mut immagini: ResMut<Assets<Image>>,
) {
    let h = &scelte.0.schermata;
    let serve = matches!(schermo.pagina(), Pagina::Guida | Pagina::Caricamento);
    let Some(a) = &carte.atlante else { return };
    if !serve || h.nascondi_mappa || h.essenziale || s.prova.is_some() {
        return;
    }
    if let Some((_, l)) = &mut viva.lavoro {
        let Some(dati) = block_on(poll_once(l)) else {
            return;
        };
        if let Some((quadro, _)) = viva.lavoro.take() {
            viva.pronta = Some(VistaMini {
                immagine: immagini.add(immagine(quadro.largo, quadro.alto, dati)),
                centro: quadro.centro,
                lato: f64::from(quadro.largo) / quadro.scala,
                quadro,
            });
        }
    }
    let raggio = RAGGI[usize::from(h.mappa_zoom).min(RAGGI.len() - 1)];
    let punti = f64::from(LATO * tela.scala);
    let q = Quadro {
        centro: [s.posizione[0], s.posizione[2]],
        scala: punti / (2.0 * raggio),
        largo: (punti * LARGA) as u32,
        alto: (punti * LARGA) as u32,
        notte: s.notte > 0.5,
        punto: tela.scala * 0.85,
        livelli: Livelli::default(),
        // le scritte girerebbero con la mappa: qui servono solo le strade
        nomi: false,
        evita: None,
    };
    let buona = viva.pronta.as_ref().is_some_and(|v| {
        let d = (v.centro[0] - q.centro[0]).hypot(v.centro[1] - q.centro[1]);
        v.quadro.scala == q.scala
            && v.quadro.notte == q.notte
            && v.quadro.largo == q.largo
            && d < raggio * (LARGA - 1.0) * 0.5
    });
    if !buona {
        let (a, k) = (a.clone(), q.clone());
        // un solo processore: intanto si guida
        viva.lavoro = Some((
            q,
            AsyncComputeTaskPool::get().spawn(async move {
                let inizio = std::time::Instant::now();
                let dati = disegna(&a, &k, false);
                debug!(
                    "minimappa {} punti in {:.0} ms",
                    k.largo,
                    inizio.elapsed().as_secs_f32() * 1000.0
                );
                dati
            }),
        ));
    }
}
