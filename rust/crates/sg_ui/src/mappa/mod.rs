//! Le mappe: un solo motore di disegno (`disegno.rs`) per la minimappa, la mappa della regione e quella del cantone.
//! Si disegna in secondo piano su un'immagine più grande dello schermo; mentre si trascina si sposta solo quella.

pub mod atlante;
pub mod cantone;
pub mod disegno;
pub mod grande;
pub mod mini;
pub mod ricerca;
pub mod scritte;
pub mod tavolozza;

use bevy::prelude::*;

/// Cosa si può accendere e spegnere nella mappa della regione.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Livello {
    Rilievo,
    Quartieri,
    Edifici,
    Boschi,
    Acque,
    Strade,
    NomiStrade,
    Ferrovie,
    Luoghi,
    Zone,
    Interesse,
}

impl Livello {
    pub const TUTTI: [Self; 11] = [
        Self::Rilievo,
        Self::Quartieri,
        Self::Edifici,
        Self::Boschi,
        Self::Acque,
        Self::Strade,
        Self::NomiStrade,
        Self::Ferrovie,
        Self::Luoghi,
        Self::Zone,
        Self::Interesse,
    ];
    pub fn chiave(self) -> &'static str {
        match self {
            Self::Rilievo => "rilievo",
            Self::Quartieri => "quartieri",
            Self::Edifici => "edifici",
            Self::Boschi => "boschi",
            Self::Acque => "acque",
            Self::Strade => "strade",
            Self::NomiStrade => "nomi_strade",
            Self::Ferrovie => "ferrovie",
            Self::Luoghi => "luoghi",
            Self::Zone => "zone",
            Self::Interesse => "interesse",
        }
    }
    pub fn nome(self) -> &'static str {
        match self {
            Self::Rilievo => "Rilievo",
            Self::Quartieri => "Quartieri",
            Self::Edifici => "Edifici",
            Self::Boschi => "Boschi e verde",
            Self::Acque => "Laghi e fiumi",
            Self::Strade => "Strade",
            Self::NomiStrade => "Nomi delle strade",
            Self::Ferrovie => "Ferrovie e teleferiche",
            Self::Luoghi => "Città e paesi",
            Self::Zone => "Zone e valli",
            Self::Interesse => "Punti di interesse",
        }
    }
}

/// Livelli accesi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Livelli(u16);

impl Default for Livelli {
    fn default() -> Self {
        Self(u16::MAX)
    }
}

impl Livelli {
    pub fn senza(spenti: &[String]) -> Self {
        let mut l = Self::default();
        for v in Livello::TUTTI {
            if spenti.iter().any(|s| s == v.chiave()) {
                l.0 &= !(1 << v as u8);
            }
        }
        l
    }
    pub fn acceso(self, l: Livello) -> bool {
        self.0 & (1 << l as u8) != 0
    }
}

/// Pulsanti della mappa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesto {
    Piu,
    Meno,
    DoveSono,
    Parti,
    Risultato(usize),
    /// Mostra l'elenco dei luoghi (falso) o i livelli (vero).
    Linguetta(bool),
    Livello(Livello),
    /// Clic nella casella della ricerca.
    Scrivi,
}

/// Dove stanno i file pronti (`cantone.json`).
#[derive(Resource, Clone, Debug, Default)]
pub struct CartellaRisorse(pub std::path::PathBuf);

/// Coordinate svizzere come si scrivono qui: 2'704'804 / 1'114'018.
pub fn testo_lv95(x: f64, z: f64) -> String {
    let (e, n) = sg_dati::coord::a_lv95(x, z);
    format!("{} / {}", migliaia(e), migliaia(n))
}

fn migliaia(v: f64) -> String {
    let n = v.round() as i64;
    let cifre = n.unsigned_abs().to_string();
    let mut s = String::new();
    for (i, c) in cifre.chars().enumerate() {
        if i > 0 && (cifre.len() - i).is_multiple_of(3) {
            s.push('\'');
        }
        s.push(c);
    }
    if n < 0 { format!("-{s}") } else { s }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn lv95_leggibile() {
        assert_eq!(testo_lv95(804.0, -18.0), "2'704'804 / 1'114'018");
        assert_eq!(migliaia(999.6), "1'000");
        assert_eq!(migliaia(-12.0), "-12");
        // andata e ritorno: quello che si salva riporta nello stesso posto
        let (e, n) = sg_dati::coord::a_lv95(-5123.25, 7777.5);
        assert_eq!(sg_dati::coord::da_lv95(e, n), (-5123.25, 7777.5));
    }

    #[test]
    fn livelli_spenti() {
        let l = Livelli::senza(&["edifici".into(), "che cosa".into()]);
        assert!(!l.acceso(Livello::Edifici));
        assert!(Livello::TUTTI.into_iter().filter(|x| l.acceso(*x)).count() == 10);
    }
}
