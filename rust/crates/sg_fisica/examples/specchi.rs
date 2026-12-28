use sg_dati::pacchetto::Pacchetto;
fn main() {
    let p = Pacchetto::apri(std::path::Path::new("dati/R_2696_1106.sgr")).unwrap();
    let r = p.regione().unwrap();
    println!("lago {} specchi {}", r.livello_lago, r.specchi.len());
    for s in &r.specchi {
        if s.quota.is_some() || s.contorno.len() > 300 {
            let (mut a, mut b) = ([f64::MAX; 2], [f64::MIN; 2]);
            for q in &s.contorno { for k in 0..2 { a[k] = a[k].min(q[k]); b[k] = b[k].max(q[k]); } }
            println!("{:?} punti {} buchi {} {a:.0?} {b:.0?}", s.quota, s.contorno.len(), s.buchi.len());
        }
    }
}
