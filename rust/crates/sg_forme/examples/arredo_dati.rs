//! Stampa in JSON i dati attorno a Locarno che servono all'arredo (per guardarli con altri strumenti).
use sg_dati::pacchetto::Pacchetto;
use std::fmt::Write;
fn main() {
    let f = std::env::args().nth(1).unwrap_or("dati/R_2696_1106.sgr".into());
    let p = Pacchetto::apri(std::path::Path::new(&f)).unwrap();
    let r = p.regione().unwrap();
    let mut o = String::from("{");
    let a = &r.arredo;
    write!(o, "\"semafori\":{:?},\"stop\":{:?},\"precedenze\":{:?},\"lampioni\":{:?},\"strisce\":{:?},\"panchine\":{:?},\"cestini\":{:?},\"fontane\":{:?},\"dissuasori\":{:?}", a.semafori, a.stop, a.precedenze, a.lampioni, a.strisce, a.panchine, a.cestini, a.fontane, a.dissuasori).unwrap();
    let dentro = |x: f64, z: f64| (-1500.0..3500.0).contains(&x) && (-2500.0..1500.0).contains(&z);
    let strada = |s: &sg_dati::formato::Strada, i: usize| format!("{{\"i\":{i},\"nome\":{:?},\"tipo\":\"{:?}\",\"w\":{},\"g\":{},\"b\":{},\"rot\":{},\"riemp\":{},\"uni\":{},\"volta\":{},\"corsie\":{},\"sp\":{},\"sup\":\"{:?}\",\"p\":{:?}}}", s.nome, s.tipo, s.larghezza, s.galleria, s.ponte, s.rotonda, s.riempimento, s.senso_unico, s.volta, s.corsie, s.sotto_piazza, s.superficie, s.punti);
    let v: Vec<String> = r.strade.iter().enumerate().filter(|(_, s)| s.punti.iter().any(|q| dentro(q[0], q[2]))).map(|(i, s)| strada(s, i)).collect();
    write!(o, ",\"strade\":[{}]", v.join(",")).unwrap();
    let v: Vec<String> = r.pedonali.iter().enumerate().map(|(i, s)| strada(s, i)).collect();
    write!(o, ",\"pedonali\":[{}]", v.join(",")).unwrap();
    let v: Vec<String> = r.ferrovie.iter().map(|s| format!("{{\"nome\":{:?},\"tipo\":{:?},\"ponte\":{},\"galleria\":{},\"staz\":{},\"p\":{:?}}}", s.nome, s.tipo, s.ponte, s.galleria, s.nella_stazione, s.punti)).collect();
    write!(o, ",\"ferrovie\":[{}]", v.join(",")).unwrap();
    let v: Vec<String> = r.funivie.iter().map(|s| format!("{{\"nome\":{:?},\"tipo\":{:?},\"p\":{:?}}}", s.nome, s.tipo, s.punti.iter().map(|q| [q.0[0], q.0[1], q.0[2], q.1 as u8 as f64]).collect::<Vec<_>>())).collect();
    write!(o, ",\"funivie\":[{}]", v.join(",")).unwrap();
    let v: Vec<String> = r.piazze.iter().map(|s| format!("{{\"nome\":{:?},\"sup\":\"{:?}\",\"staz\":{},\"v\":{:?},\"i\":{:?}}}", s.nome, s.superficie, s.stazione, s.vertici, s.indici)).collect();
    write!(o, ",\"piazze\":[{}]", v.join(",")).unwrap();
    let v: Vec<String> = r.incroci.iter().filter(|n| dentro(n.centro[0], n.centro[2])).map(|n| format!("{{\"c\":{:?},\"b\":{:?}}}", n.centro, n.bracci.iter().map(|b| [b.strada as i64, b.punto as i64, b.verso as i64]).collect::<Vec<_>>())).collect();
    write!(o, ",\"incroci\":[{}]", v.join(",")).unwrap();
    write!(o, ",\"portici\":{:?},\"perimetro\":{:?},\"barriere\":[{}]", r.portici, r.perimetro_locarno, r.barriere.iter().map(|b| format!("{{\"t\":{},\"h\":{},\"p\":{:?}}}", b.tipo, b.altezza, b.punti)).collect::<Vec<_>>().join(",")).unwrap();
    write!(o, ",\"localita\":[{}]", r.localita.iter().map(|l| format!("[{:?},{:?},{},{}]", l.nome, l.tipo, l.x, l.z)).collect::<Vec<_>>().join(",")).unwrap();
    let mut e = Vec::new();
    let mut alberi = Vec::new();
    for v in p.voci() {
        let (cx, cz) = v.id.centro();
        if !dentro(cx, cz) { continue; }
        let t = p.tassello(v.id).unwrap();
        let (ax, az) = v.id.angolo();
        for q in &t.edifici {
            e.push(format!("{{\"b\":{},\"c\":{},\"u\":{},\"port\":{},\"p\":{:?}}}", q.base, q.cima, q.solo_urti, !q.portici.is_empty(), q.contorno.iter().map(|k| [ax + k[0] as f64 / 100.0, az + k[1] as f64 / 100.0]).collect::<Vec<_>>()));
        }
        for q in &t.alberi { alberi.push([ax + q.x as f64 / 100.0, az + q.z as f64 / 100.0]); }
    }
    write!(o, ",\"edifici\":[{}],\"alberi\":{:?}", e.join(","), alberi).unwrap();
    if let Some(s) = &r.stazione {
        let pos = |v: &[sg_dati::formato::Posato]| v.iter().map(|c| format!("{{\"t\":{:?},\"c\":{:?},\"a\":{:?},\"m\":{:?},\"v\":{}}}", c.tipo, c.centro, c.avanti, c.misure, c.variante)).collect::<Vec<_>>().join(",");
        write!(o, ",\"stazione\":{{\"binari\":[{}],\"tetti\":[{}],\"portali\":{:?},\"colonne\":[{}],\"treni\":[{}],\"respingenti\":[{}],\"bus\":[{}],\"auto\":[{}],\"cabine\":[{}],\"ascensori\":{:?},\"ringhiere\":{:?},\"stalli\":{:?},\"stalli_piazza\":{:?},\"aiuola\":{:?},\"palma\":{:?},\"bandiere\":{:?},\"fontanelle\":{:?}}}",
            s.binari.iter().map(|b| format!("{{\"n\":{:?},\"p\":{:?}}}", b.nome, b.punti)).collect::<Vec<_>>().join(","),
            s.tetti.iter().map(|b| format!("{{\"n\":{:?},\"p\":{:?}}}", b.nome, b.contorno)).collect::<Vec<_>>().join(","),
            s.portali, pos(&s.colonne), pos(&s.treni), pos(&s.respingenti), pos(&s.bus), pos(&s.auto), pos(&s.cabine), s.ascensori, s.ringhiere, s.stalli, s.stalli_piazza, s.aiuola, s.palma, s.bandiere, s.fontanelle).unwrap();
    }
    o.push('}');
    std::fs::write(std::env::args().nth(2).unwrap(), o).unwrap();
}
