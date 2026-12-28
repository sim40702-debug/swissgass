//! Lega il gioco al suono: a ogni fotogramma racconta a `sg_audio` com'è la situazione.

use crate::guida::{Guida, Muovi, SuoloVivo};
use crate::occhio::Vista;
use crate::qualita::Scelte;
use crate::sbuffi::Fiammata;
use bevy::math::DVec3;
use bevy::prelude::*;
use sg_audio::{Audio, StatoSuono, VoceMotore, Volumi};
use sg_fisica::Suolo;
use sg_grafica::ambiente::Ambiente;

/// Il suono sta nel filo principale: alcune schede audio non si lasciano passare di mano.
struct Suono {
    audio: Audio,
    stato: StatoSuono,
}

/// Il gioco è fermo (menu, mappa, garage): tutto tace.
pub use sg_ui::Pausa;

fn avvia(world: &mut World) {
    let audio = Audio::avvia_o_silenzio();
    if let Some(a) = audio.avviso() {
        warn!("suono: {a}");
    }
    world.insert_non_send(Suono {
        audio,
        stato: StatoSuono::default(),
    });
}

/// Quanto sono vicine le case sui due lati (per l'eco): si guarda ogni tanto, non a ogni fotogramma.
fn muri(suolo: &SuoloVivo, p: DVec3, ang: f64) -> f32 {
    let lato = DVec3::new(-ang.cos(), 0.0, ang.sin());
    let vicino = |s: f64| -> f32 {
        for k in 2..=12 {
            let q = p + lato * s * (k as f64) + DVec3::Y * 2.0;
            if suolo.suolo.dentro_edificio(q.x, q.z, q.y) {
                return 1.0 - (k as f32 - 2.0) / 11.0;
            }
        }
        0.0
    };
    (vicino(1.0) + vicino(-1.0)) * 0.5
}

fn racconta(
    tempo: Res<Time>,
    guida: Res<Guida>,
    suolo: Res<SuoloVivo>,
    scelte: Res<Scelte>,
    vista: Res<Vista>,
    amb: Res<Ambiente>,
    (pausa, vita, bench, mag): (
        Res<Pausa>,
        Res<crate::vita::TrafficoVivo>,
        Res<crate::benchmark::Benchmark>,
        Option<Res<sg_mondo::magazzino::Magazzino>>,
    ),
    mut suonini: MessageReader<sg_ui::Suonino>,
    mut fiammata: ResMut<Fiammata>,
    suono: Option<NonSendMut<Suono>>,
    mut attesa: Local<f32>,
    mut eco: Local<f32>,
    mut dintorni: Local<crate::dintorni::Dintorni>,
) {
    let Some(mut suono) = suono else { return };
    let Suono { audio, stato } = &mut *suono;
    let v = guida.sim.veicolo();
    stato.leggi_veicolo(v);
    for e in guida.sim.eventi() {
        stato.evento_fisica(e);
    }
    for m in suonini.read() {
        use sg_audio::TipoClic as T;
        stato.eventi.aggiungi(sg_audio::EventoSuono::Clic(match m {
            sg_ui::Suonino::Passa => T::Passa,
            sg_ui::Suonino::Conferma => T::Conferma,
            sg_ui::Suonino::Indietro => T::Indietro,
            sg_ui::Suonino::Errore => T::Errore,
        }));
    }
    *attesa -= tempo.delta_secs();
    if *attesa <= 0.0 {
        *attesa = 0.15;
        *eco = muri(&suolo, guida.posizione(), v.angolo);
    }
    let k = (tempo.delta_secs() * 4.0).min(1.0);
    stato.muri_vicini += (*eco - stato.muri_vicini) * k;
    stato.vista = if *vista == Vista::Casco {
        sg_audio::Vista::Casco
    } else {
        sg_audio::Vista::Esterna
    };
    stato.pioggia = amb.pioggia;
    stato.vento = amb.vento;
    stato.bagnato = amb.bagnato;
    crate::vita::voci::racconta(&vita, &amb, &guida, stato);
    if !pausa.0 {
        dintorni.racconta(mag.as_deref(), &guida, &amb, tempo.delta_secs(), stato);
    }
    // durante la misura silenzio: anche il suono costa
    stato.pausa = pausa.0 || bench.in_corso();
    let s = &scelte.0.suono;
    audio.imposta_volumi(Volumi {
        generale: s.generale,
        motore: s.motore,
        ambiente: s.ambiente,
        interfaccia: s.interfaccia,
        muto: s.muto,
    });
    audio.imposta_voce(if s.voce_ricca {
        VoceMotore::Ricca
    } else {
        VoceMotore::Predefinita
    });
    audio.imposta(stato);
    stato.eventi = sg_audio::Eventi::default();
    fiammata.0 = audio.scoppio_in_corso();
}

pub struct SuonoPlugin;

impl Plugin for SuonoPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pausa>()
            .add_message::<sg_ui::Suonino>()
            .add_systems(Startup, avvia)
            .add_systems(Update, racconta.after(Muovi));
    }
}
