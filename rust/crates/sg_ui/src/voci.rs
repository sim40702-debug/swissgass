//! Le voci delle impostazioni: nome, spiegazione, tipo di comando e come si leggono e si scrivono in [`Impostazioni`].
//! Ogni valore è un numero: 0/1 per gli interruttori, il posto nell'elenco per le scelte, il valore per i cursori.

use sg_dati::impostazioni::{Effetto, Impostazioni, Profilo, Scala};
use sg_grafica::ambiente::Meteo;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Voce {
    Profilo,
    Effetto(Effetto),
    ScalaDinamica,
    ScalaFissa,
    LimiteFps,
    Sincronia,
    SchermoIntero,
    Luminosita,
    Generale,
    Motore,
    Ambiente,
    Interfaccia,
    Muto,
    VoceRicca,
    CampoBase,
    Campo,
    Vibrazione,
    Sfocatura,
    Meteo,
    Ora,
    Ciclo,
    Realistico,
    Mese,
    Traffico,
    Essenziale,
    Minimappa,
    MappaRuota,
    MappaZoom,
    Scritte,
    MenoMovimento,
    Focale,
    Inclinazione,
    FuocoDaSolo,
    Distanza,
    Apertura,
    Doppia,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tipo {
    Interruttore,
    Scelta(&'static [&'static str]),
    Cursore { min: f32, max: f32, passo: f32 },
}

const LIMITI: [u32; 4] = [0, 30, 40, 60];
const MESI: [&str; 12] = [
    "Gen", "Feb", "Mar", "Apr", "Mag", "Giu", "Lug", "Ago", "Set", "Ott", "Nov", "Dic",
];
const METEO: [&str; 9] = [
    "Sereno",
    "Parz. nuvoloso",
    "Nuvoloso",
    "Nebbia",
    "Pioggia leggera",
    "Pioggia intensa",
    "Neve leggera",
    "Neve intensa",
    "Automatico",
];

fn da_uno(v: bool) -> f32 {
    if v { 1.0 } else { 0.0 }
}

/// Limiti della focale (mm equivalenti) e della distanza di fuoco (m).
pub const FOCALI: [f32; 2] = [14.0, 200.0];
pub const DISTANZE: [f32; 2] = [0.4, 300.0];
/// Numeri f; 0 = tutto a fuoco.
const APERTURE: [f32; 11] = [1.2, 1.4, 1.8, 2.0, 2.8, 4.0, 5.6, 8.0, 11.0, 16.0, 0.0];

/// Da un valore al suo posto 0-1 tra i limiti, per rapporti (come i numeri su un obiettivo), e ritorno.
fn rapporto(v: f32, [a, b]: [f32; 2]) -> f32 {
    ((v / a).ln() / (b / a).ln()).clamp(0.0, 1.0)
}
fn tra(t: f32, [a, b]: [f32; 2]) -> f32 {
    a * (b / a).powf(t)
}

/// Metri con le cifre che servono: 0,85 m, 4,2 m, 120 m.
pub fn testo_metri(m: f32) -> String {
    let t = match m {
        m if m < 1.0 => format!("{m:.2}"),
        m if m < 10.0 => format!("{m:.1}"),
        m => format!("{m:.0}"),
    };
    format!("{} m", t.replace('.', ","))
}

/// Per esempio 14.5 → "14:30".
pub fn testo_ora(ora: f32) -> String {
    let minuti = (ora.rem_euclid(24.0) * 60.0).round() as u32 % (24 * 60);
    format!("{:02}:{:02}", minuti / 60, minuti % 60)
}

impl Voce {
    pub fn nome(self) -> &'static str {
        match self {
            Self::Profilo => "Profilo",
            Self::Effetto(e) => e.nome(),
            Self::ScalaDinamica => "Risoluzione dinamica",
            Self::ScalaFissa => "Risoluzione fissa",
            Self::LimiteFps => "Limite di FPS",
            Self::Sincronia => "Sincronia con lo schermo",
            Self::SchermoIntero => "Schermo intero",
            Self::Luminosita => "Luminosità",
            Self::Generale => "Volume generale",
            Self::Motore => "Motore",
            Self::Ambiente => "Ambiente",
            Self::Interfaccia => "Menu e avvisi",
            Self::Muto => "Silenzioso",
            Self::VoceRicca => "Voce ricca della SM 450",
            Self::CampoBase => "Campo visivo",
            Self::Campo => "Effetto velocità",
            Self::Vibrazione => "Vibrazione",
            Self::Sfocatura => "Sfocatura di movimento",
            Self::Meteo => "Meteo",
            Self::Ora => "Ora del giorno",
            Self::Ciclo => "Il tempo scorre",
            Self::Realistico => "Meteo realistico",
            Self::Mese => "Mese",
            Self::Traffico => "Traffico",
            Self::Essenziale => "Strumenti essenziali",
            Self::Minimappa => "Minimappa",
            Self::MappaRuota => "La minimappa gira con te",
            Self::MappaZoom => "Ingrandimento della minimappa",
            Self::Scritte => "Grandezza delle scritte",
            Self::MenoMovimento => "Meno movimento",
            Self::Focale => "Focale",
            Self::Inclinazione => "Inclinazione",
            Self::FuocoDaSolo => "Fuoco automatico",
            Self::Distanza => "Distanza di fuoco",
            Self::Apertura => "Apertura",
            Self::Doppia => "Risoluzione doppia",
        }
    }

    pub fn spiegazione(self) -> &'static str {
        match self {
            Self::Profilo => {
                "Bassa è il più veloce. Ultra portatile è fatto per i portatili sottili. Ultra è per le schede video potenti. \
                 Sotto puoi spegnere ogni effetto da solo."
            }
            Self::Effetto(e) => match e {
                Effetto::Ombre => "Ombre nitide vicino a te. Spegnerle dà molti FPS.",
                Effetto::OmbreMonti => "La sera i monti fanno ombra sulle valli, come dal vero.",
                Effetto::OmbreCase => {
                    "Le case vicine fanno ombra sulla strada. Spegnerle alleggerisce i centri abitati."
                }
                Effetto::Occlusione => {
                    "Scurisce gli angoli e sotto le macchine: tutto sembra più appoggiato a terra."
                }
                Effetto::Riflessi => "Le luci e le case si specchiano nelle pozze e nel lago.",
                Effetto::Nuvole => "Nuvole vere nel cielo. Spente resta il colore del cielo.",
                Effetto::Foschia => "Raggi di sole e di lampioni che si vedono nella nebbia.",
                Effetto::Bagliore => "Un alone attorno ai fari, ai lampioni e al sole.",
                Effetto::Stanze => "Dietro le finestre si vedono le stanze.",
                Effetto::Erba => "Fili d'erba ai bordi della strada.",
                Effetto::Particelle => "Fumo delle gomme, polvere, spruzzi, scintille.",
                Effetto::Segni => "Le strisce nere che restano sull'asfalto.",
                Effetto::Gocce => "Quando piove, le gocce sulla visiera nella vista casco.",
                Effetto::SfocaturaMovimento => "I bordi si sfocano quando vai forte.",
                Effetto::Grana => "Un po' di grana, come al cinema. È questione di gusti.",
                Effetto::Nitidezza => {
                    "Rende più netta l'immagine quando la risoluzione interna è bassa."
                }
            },
            Self::ScalaDinamica => {
                "Il gioco abbassa da solo la risoluzione della scena quando serve per restare fluido. Le scritte restano sempre \
                 nitide."
            }
            Self::ScalaFissa => {
                "Risoluzione della scena rispetto allo schermo, sempre la stessa. Vale se la dinamica è spenta."
            }
            Self::LimiteFps => "Meno FPS: meno calore, meno rumore, batteria più lunga.",
            Self::Sincronia => "Toglie le righe che spezzano l'immagine nei movimenti veloci.",
            Self::SchermoIntero => "Spento, il gioco sta in una finestra.",
            Self::Luminosita => "Schiarisce o scurisce tutta la scena.",
            Self::Generale => "Vale per tutti i suoni.",
            Self::Motore => "Motore e scarico.",
            Self::Ambiente => "Vento, pioggia, gomme, natura, traffico.",
            Self::Interfaccia => "Suoni dei menu.",
            Self::Muto => "Spegne tutti i suoni.",
            Self::VoceRicca => {
                "La voce normale è quella di oggi. La voce ricca è una versione più piena, con più bassi e scoppi: provala e tieni \
                 quella che ti piace."
            }
            Self::CampoBase => {
                "Quanto si vede ai lati. Più largo: più senso di velocità, ma tutto sembra più lontano."
            }
            Self::Campo => {
                "Quanto la vista si allarga quando vai forte. A zero resta sempre uguale."
            }
            Self::Vibrazione => "Quanto trema la telecamera ad alta velocità. A zero sta ferma.",
            Self::Sfocatura => {
                "Quanto si sfoca il movimento. L'effetto si accende nella scheda Grafica."
            }
            Self::Meteo => "Automatico cambia da solo ogni 10 minuti, seguendo il mese.",
            Self::Ora => {
                "Si cambia anche dal menu e, guidando, con il tasto di «Cambia ora del giorno»."
            }
            Self::Ciclo => "Un giorno intero dura 8 minuti.",
            Self::Realistico => {
                "La neve cade e resta solo dove fa abbastanza freddo, secondo la quota e il mese."
            }
            Self::Traffico => {
                "Quante macchine, moto e bus ci sono sulle strade. A zero le strade sono vuote."
            }
            Self::Mese => "Cambia l'altezza del sole e la quota della neve.",
            Self::Essenziale => "Solo velocità e marcia, piccole. Il resto sparisce.",
            Self::Minimappa => "La piccola mappa rotonda in basso a sinistra.",
            Self::MappaRuota => "Spento, il nord resta sempre in alto.",
            Self::MappaZoom => "Verso destra si vede più da vicino.",
            Self::MenoMovimento => {
                "Per chi soffre il mal di mare: niente vibrazione, effetto velocità, sfocatura e pannelli che scivolano."
            }
            Self::Scritte => "Ingrandisce tutte le scritte e gli strumenti.",
            Self::Focale => {
                "Numeri piccoli: vista larga. Numeri grandi: avvicina e schiaccia le distanze."
            }
            Self::Inclinazione => "Piega l'orizzonte.",
            Self::FuocoDaSolo => "A fuoco c'è sempre quello che sta al centro.",
            Self::Distanza => "Quanto è lontano quello che deve essere nitido.",
            Self::Apertura => "Numeri piccoli: sfondo più sfocato.",
            Self::Doppia => "Il doppio dei punti per lato: ci vuole più tempo.",
        }
    }

    pub fn tipo(self) -> Tipo {
        let c = |min, max, passo| Tipo::Cursore { min, max, passo };
        match self {
            Self::Profilo => Tipo::Scelta(&["Bassa", "Media", "Ultra portatile", "Alta", "Ultra"]),
            Self::LimiteFps => Tipo::Scelta(&["Nessuno", "30", "40", "60"]),
            Self::Meteo => Tipo::Scelta(&METEO),
            Self::Mese => Tipo::Scelta(&MESI),
            Self::ScalaFissa => c(0.3, 1.0, 0.05),
            Self::Luminosita => c(-1.0, 1.0, 0.1),
            Self::Generale | Self::Motore | Self::Ambiente | Self::Interfaccia | Self::Traffico => {
                c(0.0, 1.0, 0.05)
            }
            Self::CampoBase => c(50.0, 90.0, 1.0),
            Self::Campo | Self::Vibrazione => c(0.0, 2.0, 0.1),
            Self::Sfocatura | Self::Scritte => c(0.0, 1.0, 0.1),
            Self::Ora => c(0.0, 23.75, 0.25),
            Self::MappaZoom => c(0.0, 4.0, 1.0),
            // focale e distanza vanno per rapporti: ogni passo cambia della stessa parte
            Self::Focale | Self::Distanza => c(0.0, 1.0, 0.01),
            Self::Inclinazione => c(-45.0, 45.0, 1.0),
            Self::Apertura => c(0.0, APERTURE.len() as f32 - 1.0, 1.0),
            Self::Effetto(_)
            | Self::ScalaDinamica
            | Self::Sincronia
            | Self::SchermoIntero
            | Self::Muto
            | Self::VoceRicca
            | Self::Ciclo
            | Self::Realistico
            | Self::Essenziale
            | Self::Minimappa
            | Self::MappaRuota
            | Self::FuocoDaSolo
            | Self::Doppia
            | Self::MenoMovimento => Tipo::Interruttore,
        }
    }

    pub fn leggi(self, i: &Impostazioni) -> f32 {
        let (g, s, t, p, h) = (
            &i.grafica,
            &i.suono,
            &i.telecamera,
            &i.partita,
            &i.schermata,
        );
        match self {
            Self::Profilo => Profilo::TUTTI
                .iter()
                .position(|x| *x == g.profilo())
                .unwrap_or(0) as f32,
            Self::Effetto(e) => da_uno(g.acceso(e)),
            Self::ScalaDinamica => da_uno(g.scala == Scala::Dinamica),
            Self::ScalaFissa => match g.scala {
                Scala::Fissa(v) => v,
                Scala::Dinamica => 0.7,
            },
            Self::LimiteFps => LIMITI.iter().position(|x| *x == g.limite_fps).unwrap_or(0) as f32,
            Self::Sincronia => da_uno(g.sincronia),
            Self::SchermoIntero => da_uno(g.schermo_intero),
            Self::Luminosita => g.luminosita,
            Self::Generale => s.generale,
            Self::Motore => s.motore,
            Self::Ambiente => s.ambiente,
            Self::Interfaccia => s.interfaccia,
            Self::Muto => da_uno(s.muto),
            Self::VoceRicca => da_uno(s.voce_ricca),
            Self::CampoBase => t.campo_base,
            Self::Campo => t.campo,
            Self::Vibrazione => t.vibrazione,
            Self::Sfocatura => t.sfocatura,
            Self::Meteo => Meteo::TUTTI
                .iter()
                .position(|m| m.chiave() == p.meteo)
                .unwrap_or(0) as f32,
            Self::Ora => p.ora,
            Self::Ciclo => da_uno(p.ciclo),
            Self::Realistico => da_uno(p.realistico),
            Self::Traffico => p.traffico,
            Self::Mese => p.mese.clamp(1, 12) as f32 - 1.0,
            Self::Essenziale => da_uno(h.essenziale),
            Self::Minimappa => da_uno(!h.nascondi_mappa),
            Self::MappaRuota => da_uno(h.mappa_ruota),
            Self::MappaZoom => f32::from(h.mappa_zoom),
            Self::Scritte => h.scritte,
            Self::MenoMovimento => da_uno(h.meno_movimento),
            Self::Focale => rapporto(i.foto.focale, FOCALI),
            Self::Inclinazione => i.foto.inclinazione,
            Self::FuocoDaSolo => da_uno(i.foto.fuoco_da_solo),
            Self::Distanza => rapporto(i.foto.distanza, DISTANZE),
            Self::Apertura => APERTURE
                .iter()
                .position(|a| *a == i.foto.apertura)
                .unwrap_or(5) as f32,
            Self::Doppia => da_uno(i.foto.doppia),
        }
    }

    /// Scrive il valore, riportato dentro i limiti.
    pub fn scrivi(self, i: &mut Impostazioni, v: f32) {
        let v = match self.tipo() {
            Tipo::Interruttore => da_uno(v > 0.5),
            Tipo::Scelta(e) => v.round().clamp(0.0, e.len() as f32 - 1.0),
            Tipo::Cursore { min, max, passo } => {
                // al multiplo del passo, senza code di decimali
                let n = ((v - min) / passo).round() * passo + min;
                ((n * 1000.0).round() / 1000.0).clamp(min, max)
            }
        };
        let si = v > 0.5;
        let posto = v as usize;
        match self {
            Self::Profilo => i.grafica.profilo = Some(Profilo::TUTTI[posto]),
            Self::Effetto(e) => i.grafica.imposta(e, si),
            Self::ScalaDinamica => {
                i.grafica.scala = if si {
                    Scala::Dinamica
                } else {
                    Scala::Fissa(0.7)
                }
            }
            Self::ScalaFissa => i.grafica.scala = Scala::Fissa(v),
            Self::LimiteFps => i.grafica.limite_fps = LIMITI[posto],
            Self::Sincronia => i.grafica.sincronia = si,
            Self::SchermoIntero => i.grafica.schermo_intero = si,
            Self::Luminosita => i.grafica.luminosita = v,
            Self::Generale => i.suono.generale = v,
            Self::Motore => i.suono.motore = v,
            Self::Ambiente => i.suono.ambiente = v,
            Self::Interfaccia => i.suono.interfaccia = v,
            Self::Muto => i.suono.muto = si,
            Self::VoceRicca => i.suono.voce_ricca = si,
            Self::CampoBase => i.telecamera.campo_base = v,
            Self::Campo => i.telecamera.campo = v,
            Self::Vibrazione => i.telecamera.vibrazione = v,
            Self::Sfocatura => i.telecamera.sfocatura = v,
            Self::Meteo => i.partita.meteo = Meteo::TUTTI[posto].chiave().into(),
            Self::Ora => i.partita.ora = v,
            Self::Ciclo => i.partita.ciclo = si,
            Self::Realistico => i.partita.realistico = si,
            Self::Traffico => i.partita.traffico = v,
            Self::Mese => i.partita.mese = posto as u32 + 1,
            Self::Essenziale => i.schermata.essenziale = si,
            Self::Minimappa => i.schermata.nascondi_mappa = !si,
            Self::MappaRuota => i.schermata.mappa_ruota = si,
            Self::MappaZoom => i.schermata.mappa_zoom = v as u8,
            Self::Scritte => i.schermata.scritte = v,
            Self::MenoMovimento => i.schermata.meno_movimento = si,
            Self::Focale => i.foto.focale = tra(v, FOCALI),
            Self::Inclinazione => i.foto.inclinazione = v,
            Self::FuocoDaSolo => i.foto.fuoco_da_solo = si,
            Self::Distanza => i.foto.distanza = tra(v, DISTANZE),
            Self::Apertura => i.foto.apertura = APERTURE[posto],
            Self::Doppia => i.foto.doppia = si,
        }
    }

    /// Il valore come lo legge chi gioca.
    pub fn testo(self, v: f32) -> String {
        match self {
            Self::Ora => testo_ora(v),
            Self::Traffico if v < 0.01 => "Nessuno".into(),
            Self::CampoBase => format!("{v:.0}°"),
            Self::Luminosita if v.abs() < 0.05 => "Normale".into(),
            Self::Luminosita => format!("{v:+.1}").replace('.', ","),
            Self::Scritte if v < 0.05 => "Normale".into(),
            Self::Scritte => format!("+{:.0} %", v * INGRANDIMENTO * 100.0),
            Self::MappaZoom => format!("{:.0} di 5", v + 1.0),
            Self::Focale => format!("{:.0} mm", tra(v, FOCALI)),
            Self::Inclinazione => format!("{v:.0}°"),
            Self::Distanza => testo_metri(tra(v, DISTANZE)),
            Self::Apertura => match APERTURE.get(v as usize) {
                Some(a) if *a > 0.0 => format!("f/{a}").replace('.', ","),
                _ => "Tutto a fuoco".into(),
            },
            _ => match self.tipo() {
                Tipo::Interruttore => if v > 0.5 { "Acceso" } else { "Spento" }.into(),
                Tipo::Scelta(e) => e.get(v as usize).copied().unwrap_or_default().into(),
                Tipo::Cursore { .. } => format!("{:.0} %", v * 100.0),
            },
        }
    }
}

/// Quanto crescono al massimo scritte e strumenti con "Grandezza delle scritte".
pub const INGRANDIMENTO: f32 = 0.4;

/// Un gruppo di voci con il suo titolo.
pub struct Gruppo {
    pub titolo: &'static str,
    pub voci: Vec<Voce>,
    /// Interruttori piccoli su due colonne.
    pub fitto: bool,
}

/// Le voci di una scheda, in ordine.
pub fn gruppi(s: crate::stato::Scheda) -> Vec<Gruppo> {
    use crate::stato::Scheda as S;
    let g = |titolo, voci: &[Voce]| Gruppo {
        titolo,
        voci: voci.to_vec(),
        fitto: false,
    };
    match s {
        S::Grafica => vec![
            g("Qualità", &[Voce::Profilo]),
            Gruppo {
                titolo: "Effetti",
                voci: Effetto::TUTTI.map(Voce::Effetto).to_vec(),
                fitto: true,
            },
            g(
                "Fluidità",
                &[
                    Voce::ScalaDinamica,
                    Voce::ScalaFissa,
                    Voce::LimiteFps,
                    Voce::Sincronia,
                ],
            ),
            g("Schermo", &[Voce::SchermoIntero, Voce::Luminosita]),
        ],
        S::Suono => vec![
            g(
                "Volumi",
                &[
                    Voce::Muto,
                    Voce::Generale,
                    Voce::Motore,
                    Voce::Ambiente,
                    Voce::Interfaccia,
                ],
            ),
            g("Motore", &[Voce::VoceRicca]),
        ],
        S::Telecamera => vec![g(
            "Vista",
            &[
                Voce::MenoMovimento,
                Voce::CampoBase,
                Voce::Campo,
                Voce::Vibrazione,
                Voce::Sfocatura,
            ],
        )],
        S::Meteo => vec![
            g("Adesso", &[Voce::Meteo, Voce::Ora, Voce::Ciclo]),
            g("Stagione", &[Voce::Mese, Voce::Realistico]),
            g("Strade", &[Voce::Traffico]),
        ],
        S::Schermo => vec![
            g("Strumenti", &[Voce::Essenziale, Voce::Scritte]),
            g(
                "Minimappa",
                &[Voce::Minimappa, Voce::MappaRuota, Voce::MappaZoom],
            ),
        ],
        S::Tasti => Vec::new(),
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::stato::Scheda;

    fn tutte() -> Vec<Voce> {
        Scheda::TUTTE
            .into_iter()
            .flat_map(gruppi)
            .flat_map(|g| g.voci)
            .chain(crate::foto::VOCI)
            .collect()
    }

    #[test]
    fn ogni_voce_si_scrive_e_si_rilegge() {
        for v in tutte() {
            let valori: Vec<f32> = match v.tipo() {
                Tipo::Interruttore => vec![0.0, 1.0],
                Tipo::Scelta(e) => (0..e.len()).map(|i| i as f32).collect(),
                Tipo::Cursore { min, max, passo } => vec![min, min + passo * 3.0, max],
            };
            for x in valori {
                let mut i = Impostazioni::default();
                v.scrivi(&mut i, x);
                assert!(
                    (v.leggi(&i) - x).abs() < 1e-3,
                    "{v:?}: {x} diventa {}",
                    v.leggi(&i)
                );
                assert!(!v.testo(x).is_empty());
            }
            assert!(!v.nome().is_empty() && !v.spiegazione().is_empty());
        }
    }

    #[test]
    fn fuori_dai_limiti_si_ferma() {
        let mut i = Impostazioni::default();
        Voce::CampoBase.scrivi(&mut i, 400.0);
        assert_eq!(i.telecamera.campo_base, 90.0);
        Voce::Meteo.scrivi(&mut i, -3.0);
        assert_eq!(i.partita.meteo, "sereno");
        Voce::Generale.scrivi(&mut i, 0.3333);
        assert_eq!(i.suono.generale, 0.35);
    }

    #[test]
    fn nomi_del_meteo_nell_ordine_giusto() {
        assert_eq!(METEO.len(), Meteo::TUTTI.len());
        for (n, m) in METEO.iter().zip(Meteo::TUTTI) {
            assert!(
                n.split(' ').next_back() == m.nome().split(' ').next_back(),
                "{n} / {}",
                m.nome()
            );
        }
    }

    #[test]
    fn numeri_della_fotografia() {
        let mut i = Impostazioni::default();
        Voce::Focale.scrivi(&mut i, 0.0);
        assert_eq!(i.foto.focale, 14.0);
        Voce::Focale.scrivi(&mut i, 1.0);
        assert!((i.foto.focale - 200.0).abs() < 0.01);
        assert_eq!(Voce::Apertura.testo(4.0), "f/2,8");
        assert_eq!(Voce::Apertura.testo(10.0), "Tutto a fuoco");
        assert_eq!(
            [0.85, 4.23, 118.7].map(testo_metri),
            ["0,85 m", "4,2 m", "119 m"]
        );
    }

    #[test]
    fn ore() {
        assert_eq!(testo_ora(14.5), "14:30");
        assert_eq!(testo_ora(23.999), "00:00");
        assert_eq!(testo_ora(7.0), "07:00");
    }
}
