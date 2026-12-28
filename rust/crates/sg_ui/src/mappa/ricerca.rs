//! Ricerca per nome: senza badare a maiuscole, accenti e apostrofi.

/// Un nome che si può cercare e dove porta.
#[derive(Clone, Debug, PartialEq)]
pub struct Luogo {
    pub nome: String,
    /// Come si presenta: "Città", "Paese", "Strada"…
    pub genere: &'static str,
    /// Tra due risultati uguali vince il numero più basso.
    pub peso: u8,
    pub x: f64,
    pub z: f64,
    /// Punti per metro con cui guardarlo.
    pub scala: f64,
    chiave: String,
}

impl Luogo {
    pub fn nuovo(nome: &str, genere: &'static str, peso: u8, x: f64, z: f64, scala: f64) -> Self {
        Self {
            nome: nome.into(),
            genere,
            peso,
            x,
            z,
            scala,
            chiave: normalizza(nome),
        }
    }
}

/// Minuscole, senza accenti; tutto ciò che non è lettera o numero diventa uno spazio solo.
pub fn normalizza(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            'ß' => 's',
            c if c.is_alphanumeric() => c,
            // accenti staccati dalla lettera (testi copiati dal Mac)
            '\u{300}'..='\u{36f}' => continue,
            _ => ' ',
        };
        if c != ' ' || !(s.is_empty() || s.ends_with(' ')) {
            s.push(c);
        }
    }
    s.truncate(s.trim_end().len());
    s
}

/// I posti nell'elenco di chi risponde meglio. Senza testo: solo zone, città e paesi (peso fino a 2), in ordine.
pub fn cerca(tutti: &[Luogo], testo: &str, massimo: usize) -> Vec<usize> {
    let q = normalizza(testo);
    let mut v: Vec<(u8, u8, &str, usize)> = tutti
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            let come = if q.is_empty() {
                if l.peso > 2 {
                    return None;
                }
                0
            } else if l.chiave == q {
                0
            } else if l.chiave.starts_with(&q) {
                1
            } else if l.chiave.contains(&format!(" {q}")) {
                // comincia una parola: "ver" trova "Valle Verzasca"
                2
            } else if l.chiave.contains(&q) {
                3
            } else {
                return None;
            };
            Some((come, l.peso, l.chiave.as_str(), i))
        })
        .collect();
    v.sort_unstable();
    v.truncate(massimo);
    v.into_iter().map(|x| x.3).collect()
}

#[cfg(test)]
mod prove {
    use super::*;

    fn elenco() -> Vec<Luogo> {
        [
            ("Valle Verzasca", "Zona", 0),
            ("Locarno", "Città", 1),
            ("Verscio", "Paese", 2),
            ("Via Verbano", "Strada", 5),
            ("Città Vecchia", "Quartiere", 3),
            ("Via all'Arbigo", "Strada", 5),
            ("Verbanella", "Strada", 5),
        ]
        .iter()
        .map(|(n, g, p)| Luogo::nuovo(n, g, *p, 0.0, 0.0, 1.0))
        .collect()
    }
    fn nomi(q: &str) -> Vec<String> {
        let e = elenco();
        cerca(&e, q, 10)
            .into_iter()
            .map(|i| e[i].nome.clone())
            .collect()
    }

    #[test]
    fn accenti_e_segni() {
        assert_eq!(normalizza("  Città  Vecchia "), "citta vecchia");
        assert_eq!(normalizza("Via all'Arbigo"), "via all arbigo");
        assert_eq!(normalizza("ZÜRICH – Hauptbahnhof"), "zurich hauptbahnhof");
        assert_eq!(normalizza("cita\u{300}"), "cita");
        assert_eq!(normalizza("'"), "");
    }

    #[test]
    fn prima_chi_comincia_poi_le_parole() {
        assert_eq!(
            nomi("ver"),
            ["Verscio", "Verbanella", "Valle Verzasca", "Via Verbano"]
        );
        assert_eq!(nomi("CITTA"), ["Città Vecchia"]);
        assert_eq!(nomi("arbigo"), ["Via all'Arbigo"]);
        assert_eq!(nomi("carno"), ["Locarno"]);
        assert!(nomi("zzz").is_empty());
    }

    #[test]
    fn senza_testo_solo_i_posti_principali() {
        assert_eq!(nomi(""), ["Valle Verzasca", "Locarno", "Verscio"]);
        assert_eq!(cerca(&elenco(), "", 2).len(), 2);
    }
}
