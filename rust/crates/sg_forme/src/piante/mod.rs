//! Le piante: alberi con uno scheletro di rami vero, arbusti, erba, felci, sassi e tronchi caduti.
//!
//! Tutto nasce da specie e numero di variante: stessa richiesta, stessa pianta. Ogni pianta ha più livelli di dettaglio
//! che partono dallo stesso scheletro, così da lontano la sagoma non cambia. Le foglie stanno su piccole carte con
//! l'immagine di un rametto intero ([`rametti::Rametto`]) grande quanto nella realtà.
//!
//! Posizioni in metri dal piede della pianta, y verso l'alto.

pub mod chioma;
pub mod conifere;
pub mod erba;
pub mod latifoglie;
pub mod palme;
pub mod rametti;
pub mod sassi;
pub mod scheletro;

use glam::{Vec2, Vec3};

/// Cambia quando cambia la forma delle piante: le immagini lontane di `natura.sgn` vanno rifatte.
pub const VERSIONE_PIANTE: u32 = 4;

/// Che cosa rappresenta un vertice: lo shader si comporta di conseguenza.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Genere {
    /// Corteccia o roccia: `strato` = strato della libreria dei materiali, uv in metri.
    #[default]
    Legno = 0,
    /// Carta con un rametto: `strato` = [`rametti::Rametto`], uv 0-1.
    Foglia = 1,
    /// Filo d'erba: uv.x = da un bordo all'altro (0-1), uv.y = dal piede alla punta (0-1).
    Filo = 2,
    /// Immagine dell'albero intero (lontano).
    Immagine = 3,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Vertice {
    pub p: Vec3,
    /// Quanto si muove col vento (0-1).
    pub flette: f32,
    pub n: Vec3,
    /// Quanto cielo arriva qui dentro la chioma (0-1).
    pub ao: f32,
    pub uv: Vec2,
    pub strato: u8,
    pub genere: Genere,
    /// Differenza di tono da ramo a ramo (0-255, 128 = medio).
    pub tono: u8,
    /// Numero a caso per foglie e fili: fase del vento e ordine con cui spariscono da lontano.
    pub fase: u8,
}

/// Geometria di un livello di dettaglio.
#[derive(Clone, Debug, Default)]
pub struct FormaVerde {
    pub vertici: Vec<Vertice>,
    pub indici: Vec<u32>,
}

impl FormaVerde {
    pub fn triangoli(&self) -> usize {
        self.indici.len() / 3
    }
    /// Quadrilatero a, b, c, d (antiorario visto da davanti).
    pub fn quadro(&mut self, v: [Vertice; 4]) {
        let b = self.vertici.len() as u32;
        self.vertici.extend(v);
        self.indici.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    /// Controllo per le prove.
    pub fn controlla(&self) -> Result<(), String> {
        if self.indici.is_empty() || !self.indici.len().is_multiple_of(3) {
            return Err("indici vuoti o spaiati".into());
        }
        if self
            .indici
            .iter()
            .any(|i| *i as usize >= self.vertici.len())
        {
            return Err("indice fuori".into());
        }
        for (i, v) in self.vertici.iter().enumerate() {
            if !v.p.is_finite() || !v.n.is_finite() || !v.uv.is_finite() {
                return Err(format!("vertice {i} non valido: {v:?}"));
            }
            if (v.n.length() - 1.0).abs() > 0.05 {
                return Err(format!("normale {i} lunga {}", v.n.length()));
            }
            if !(0.0..=1.0).contains(&v.ao) || !(0.0..=1.0).contains(&v.flette) {
                return Err(format!("vertice {i}: ao {} flette {}", v.ao, v.flette));
            }
        }
        Ok(())
    }
}

/// Una pianta pronta, dal livello più ricco al più semplice. Il quarto livello, dove c'è, serve solo per fare
/// ombra e il quinto per le ombre lontane.
#[derive(Clone, Debug, Default)]
pub struct Pianta {
    pub livelli: Vec<FormaVerde>,
    /// Misure vere della forma ricca (m).
    pub altezza: f32,
    pub raggio: f32,
}

impl Pianta {
    fn da_livelli(livelli: Vec<FormaVerde>) -> Self {
        let (mut altezza, mut raggio) = (0.0f32, 0.0f32);
        if let Some(f) = livelli.first() {
            for v in &f.vertici {
                altezza = altezza.max(v.p.y);
                raggio = raggio.max(v.p.x.hypot(v.p.z));
            }
        }
        Self {
            livelli,
            altezza,
            raggio,
        }
    }
}

macro_rules! specie {
    ($($(#[$d:meta])* $nome:ident = $chiave:literal, $varianti:literal, $immagini:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(u8)]
        pub enum Specie { $($(#[$d])* $nome),* }
        impl Specie {
            pub const TUTTE: &'static [Specie] = &[$(Specie::$nome),*];
            pub fn chiave(self) -> &'static str { match self { $(Specie::$nome => $chiave),* } }
            /// Quante piante diverse ci sono di questa specie.
            pub fn varianti(self) -> usize { match self { $(Specie::$nome => $varianti),* } }
            /// Quante varianti hanno l'immagine per la distanza (0 = da lontano non si disegna).
            pub fn immagini(self) -> usize { match self { $(Specie::$nome => $immagini),* } }
        }
    };
}

specie! {
    Castagno = "castagno", 5, 2;
    Faggio = "faggio", 4, 2;
    Betulla = "betulla", 4, 1;
    Tiglio = "tiglio", 4, 1;
    /// Potato a ombrello, da lungolago.
    Platano = "platano", 4, 1;
    /// Lasciato crescere, da parco.
    PlatanoAlto = "platano_alto", 3, 1;
    Robinia = "robinia", 4, 1;
    Nocciolo = "nocciolo", 3, 1;
    Abete = "abete", 5, 2;
    Larice = "larice", 4, 1;
    Cipresso = "cipresso", 3, 1;
    /// Palma cinese (Trachycarpus fortunei), quella dei giardini ticinesi.
    PalmaCinese = "palma_cinese", 4, 1;
    /// Palma delle Canarie, con le foglie a penna.
    PalmaPennata = "palma_pennata", 3, 1;
    Alberello = "alberello", 4, 1;
    Alloro = "alloro", 3, 1;
    Oleandro = "oleandro", 3, 0;
    Siepe = "siepe", 2, 0;
    Rovo = "rovo", 3, 0;
    Felce = "felce", 3, 0;
    ErbaTosata = "erba_tosata", 2, 0;
    ErbaPrato = "erba_prato", 3, 0;
    ErbaAlta = "erba_alta", 3, 0;
    Masso = "masso", 4, 0;
    TroncoCaduto = "tronco_caduto", 2, 0;
    Ceppo = "ceppo", 2, 0;
    /// Canneto delle rive naturali.
    Canna = "canna", 3, 0;
    /// Cedro alto 30 m, a palchi larghi e piatti: quello accanto alla stazione di Locarno.
    Cedro = "cedro", 2, 1;
}

impl Specie {
    /// Erba: una zolla da un metro che segue la pendenza e si dirada con la distanza invece di cambiare livello di colpo.
    pub fn erba(self) -> bool {
        matches!(
            self,
            Specie::ErbaTosata | Specie::ErbaPrato | Specie::ErbaAlta
        )
    }
    /// Perde le foglie d'inverno.
    pub fn caduca(self) -> bool {
        matches!(
            self,
            Specie::Castagno
                | Specie::Faggio
                | Specie::Betulla
                | Specie::Tiglio
                | Specie::Platano
                | Specie::PlatanoAlto
                | Specie::Robinia
                | Specie::Nocciolo
                | Specie::Larice
                | Specie::Alberello
                | Specie::Rovo
        )
    }
}

/// Costruisce una pianta con tutti i suoi livelli.
pub fn costruisci(s: Specie, variante: usize) -> Pianta {
    let seme = 1000 * (s as u64 + 1) + variante as u64;
    let livelli = match s {
        Specie::Abete | Specie::Larice | Specie::Cipresso | Specie::Cedro => {
            conifere::costruisci(s, variante, seme)
        }
        Specie::PalmaCinese | Specie::PalmaPennata => palme::costruisci(s, variante, seme),
        Specie::ErbaTosata
        | Specie::ErbaPrato
        | Specie::ErbaAlta
        | Specie::Felce
        | Specie::Canna => erba::costruisci(s, variante, seme),
        Specie::Masso | Specie::TroncoCaduto | Specie::Ceppo => {
            sassi::costruisci(s, variante, seme)
        }
        _ => latifoglie::costruisci(s, variante, seme),
    };
    Pianta::da_livelli(livelli)
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn tutte_le_piante_sono_sane_e_leggere() {
        for s in Specie::TUTTE {
            for v in 0..s.varianti() {
                let p = costruisci(*s, v);
                assert!(!p.livelli.is_empty(), "{s:?}");
                let mut prima = usize::MAX;
                let mut conti = Vec::new();
                for (l, f) in p.livelli.iter().enumerate() {
                    f.controlla()
                        .unwrap_or_else(|e| panic!("{s:?} {v} livello {l}: {e}"));
                    let t = f.triangoli();
                    // l'ombra lontana ha gli stessi triangoli di quella vicina: costa meno perché è piena
                    assert!(
                        t < prima || (l == 4 && t == prima),
                        "{s:?} {v}: il livello {l} non è più leggero ({t})"
                    );
                    prima = t;
                    conti.push(t);
                }
                println!(
                    "{:14} {v}  alta {:5.1}  raggio {:4.1}  triangoli {conti:?}",
                    s.chiave(),
                    p.altezza,
                    p.raggio
                );
                assert!(conti[0] <= 12_000, "{s:?} troppo pesante: {}", conti[0]);
            }
        }
    }

    #[test]
    fn stessa_richiesta_stessa_pianta() {
        let (a, b) = (
            costruisci(Specie::Castagno, 1),
            costruisci(Specie::Castagno, 1),
        );
        assert_eq!(a.livelli[0].vertici.len(), b.livelli[0].vertici.len());
        assert!(
            a.livelli[0]
                .vertici
                .iter()
                .zip(&b.livelli[0].vertici)
                .all(|(x, y)| x.p == y.p)
        );
        let c = costruisci(Specie::Castagno, 2);
        assert_ne!(a.livelli[0].vertici.len(), c.livelli[0].vertici.len());
    }
}
