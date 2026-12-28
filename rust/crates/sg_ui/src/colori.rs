//! Tinte del garage. La scelta si salva in `Impostazioni.garage`: veicolo → parte → chiave della tinta.

use sg_dati::impostazioni::Impostazioni;

pub struct Tinta {
    pub chiave: &'static str,
    pub nome: &'static str,
    /// sRGB.
    pub colore: [u8; 3],
}

const fn t(chiave: &'static str, nome: &'static str, colore: [u8; 3]) -> Tinta {
    Tinta {
        chiave,
        nome,
        colore,
    }
}

/// Vernici vere: né bianchi né neri assoluti, se no la luce non li modella.
pub const TINTE: [Tinta; 16] = [
    t("nero", "Nero", [22, 22, 24]),
    t("antracite", "Antracite", [62, 65, 70]),
    t("argento", "Argento", [168, 172, 178]),
    t("bianco", "Bianco", [232, 232, 228]),
    t("sabbia", "Sabbia", [196, 178, 142]),
    t("oro", "Oro", [206, 158, 62]),
    t("giallo", "Giallo", [244, 196, 24]),
    t("arancione", "Arancione", [238, 104, 20]),
    t("rosso", "Rosso", [198, 20, 26]),
    t("bordeaux", "Bordeaux", [104, 16, 30]),
    t("rosa", "Rosa", [224, 84, 138]),
    t("viola", "Viola", [98, 48, 150]),
    t("blu", "Blu", [22, 62, 158]),
    t("azzurro", "Azzurro", [64, 158, 214]),
    t("petrolio", "Petrolio", [14, 96, 98]),
    t("verde", "Verde", [48, 142, 44]),
];

pub fn tinta(chiave: &str) -> Option<&'static Tinta> {
    TINTE.iter().find(|t| t.chiave == chiave)
}

/// Quella scelta per una parte di un veicolo; `None` = come esce di fabbrica.
pub fn scelta(i: &Impostazioni, veicolo: &str, parte: &str) -> Option<&'static Tinta> {
    tinta(i.garage.get(veicolo)?.get(parte)?)
}

/// Sceglie una tinta (chiave vuota = di fabbrica: la riga sparisce).
pub fn scegli(i: &mut Impostazioni, veicolo: &str, parte: &str, chiave: &str) {
    if tinta(chiave).is_some() {
        i.garage
            .entry(veicolo.into())
            .or_default()
            .insert(parte.into(), chiave.into());
        return;
    }
    if let Some(v) = i.garage.get_mut(veicolo) {
        v.remove(parte);
        if v.is_empty() {
            i.garage.remove(veicolo);
        }
    }
}

/// Nome da mostrare per una parte del modello.
pub fn nome_parte(chiave: &str) -> String {
    match chiave {
        "telaio" => "Telaio".into(),
        "carena" => "Carena".into(),
        "serbatoio" => "Serbatoio".into(),
        "grafica" => "Grafica".into(),
        "sella" => "Sella".into(),
        "cerchi" => "Cerchi".into(),
        "mozzi" => "Mozzi".into(),
        "forcella" => "Forcella".into(),
        "pinze" => "Pinze".into(),
        "gabbia" => "Gabbia".into(),
        "cinture" => "Cinture".into(),
        altro => {
            // una parte nuova si legge comunque: "copri_catena" → "Copri catena"
            let s = altro.replace('_', " ");
            let mut c = s.chars();
            c.next()
                .map_or_else(String::new, |p| p.to_uppercase().chain(c).collect())
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn scelte_per_veicolo() {
        let mut i = Impostazioni::default();
        assert!(scelta(&i, "sm450", "telaio").is_none());
        scegli(&mut i, "sm450", "telaio", "blu");
        scegli(&mut i, "driftgt", "telaio", "giallo");
        assert_eq!(scelta(&i, "sm450", "telaio").map(|t| t.nome), Some("Blu"));
        assert_eq!(
            scelta(&i, "driftgt", "telaio").map(|t| t.nome),
            Some("Giallo")
        );
        scegli(&mut i, "sm450", "telaio", "");
        assert!(
            !i.garage.contains_key("sm450"),
            "di fabbrica: niente da salvare"
        );
        // un nome sconosciuto nel file non rompe niente
        i.garage
            .entry("sm450".into())
            .or_default()
            .insert("sella".into(), "fucsia".into());
        assert!(scelta(&i, "sm450", "sella").is_none());
    }

    #[test]
    fn nomi_delle_parti() {
        assert_eq!(nome_parte("cerchi"), "Cerchi");
        assert_eq!(nome_parte("copri_catena"), "Copri catena");
        assert_eq!(nome_parte(""), "");
    }
}
