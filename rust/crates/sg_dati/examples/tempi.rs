//! Quanto dura aprire i tasselli di un pacchetto: `tempi FILE.sgr`.
fn main() -> Result<(), sg_dati::pacchetto::Errore> {
    let f = std::env::args().nth(1).unwrap_or_default();
    let p = sg_dati::pacchetto::Pacchetto::apri(std::path::Path::new(&f))?;
    let mut ids: Vec<_> = p.voci().filter(|v| v.cuore).map(|v| v.id).collect();
    ids.sort();
    let t = std::time::Instant::now();
    let presi: Vec<_> = ids.iter().step_by(7).collect();
    for id in &presi {
        p.tassello(**id)?;
    }
    println!(
        "{:.2} ms per tassello",
        t.elapsed().as_secs_f64() * 1000.0 / presi.len().max(1) as f64
    );
    Ok(())
}
