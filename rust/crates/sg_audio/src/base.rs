//! Mattoni comuni: numeri a caso con seme, livelli che si muovono senza scatti, filtri, impulsi.
//!
//! Tutto lavora a blocchi di [`BLOCCO`] campioni: i comandi si leggono all'inizio del blocco e i valori si
//! interpolano campione per campione, così niente fa "clic".

use std::f32::consts::PI;

/// Campioni calcolati per volta (1,3 ms a 48 kHz).
pub(crate) const BLOCCO: usize = 64;
/// Un canale di un blocco.
pub(crate) type Pezzo = [f32; BLOCCO];

/// Aggiunta ai circuiti con memoria: tiene i numeri lontani da quelli minuscoli, lentissimi da calcolare.
pub(crate) const BRICIOLA: f32 = 1e-18;

/// Numeri a caso con seme (mulberry32: identico, cifra per cifra, a quello usato nel confronto con Chromium).
#[derive(Clone, Debug)]
pub(crate) struct Caso(u32);

impl Caso {
    pub fn new(seme: u32) -> Self {
        Self(seme)
    }
    /// Come se fossero già stati estratti `quanti` numeri.
    pub fn salta(&mut self, quanti: u32) {
        self.0 = self.0.wrapping_add(quanti.wrapping_mul(0x6D2B_79F5));
    }
    fn intero(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }
    /// Tra 0 e 1 (1 escluso), come `Math.random()`.
    pub fn unita(&mut self) -> f64 {
        f64::from(self.intero()) / 4_294_967_296.0
    }
    pub fn tra(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unita() as f32
    }
    /// Rumore bianco tra -1 e 1.
    #[inline]
    pub fn bianco(&mut self) -> f32 {
        self.intero() as i32 as f32 * (1.0 / 2_147_483_648.0)
    }
}

/// Un valore che insegue la meta senza scatti.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Livello {
    pub ora: f32,
}

/// Il tratto percorso da un [`Livello`] in un blocco: valore all'inizio e passo per campione.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Retta {
    pub v: f32,
    pub passo: f32,
}

impl Retta {
    #[inline]
    pub fn avanti(&mut self) -> f32 {
        self.v += self.passo;
        self.v
    }
    pub fn spenta(&self) -> bool {
        self.v.abs() < 1e-6 && self.passo.abs() < 1e-8
    }
}

impl Livello {
    pub const fn new(ora: f32) -> Self {
        Self { ora }
    }
    /// Avanza di un blocco verso `meta`; `k` viene da [`Tempi::k`].
    pub fn verso(&mut self, meta: f32, k: f32) -> Retta {
        let v = self.ora;
        self.ora += (meta - v) * k;
        if (self.ora - meta).abs() < 1e-7 {
            self.ora = meta;
        }
        Retta {
            v,
            passo: (self.ora - v) / BLOCCO as f32,
        }
    }
}

/// Conversioni che dipendono dalla frequenza di campionamento.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tempi {
    pub fc: f32,
    /// Durata di un campione.
    pub dt: f32,
    /// Durata di un blocco.
    pub dt_blocco: f32,
}

impl Tempi {
    pub fn new(fc: f32) -> Self {
        Self {
            fc,
            dt: 1.0 / fc,
            dt_blocco: BLOCCO as f32 / fc,
        }
    }
    /// Quota di strada fatta in un blocco da un livello con costante di tempo `tau` secondi.
    pub fn k(&self, tau: f32) -> f32 {
        1.0 - (-self.dt_blocco / tau).exp()
    }
    /// Fattore per campione di qualcosa che si spegne con costante `tau` secondi.
    pub fn spegne(&self, tau: f32) -> f32 {
        (-self.dt / tau.max(1e-5)).exp()
    }
}

/// Seno di una fase in giri (0-1 = un giro intero), con meno dello 0,1 % di errore.
#[inline]
pub(crate) fn seno(fase: f32) -> f32 {
    let x = fase - (fase + 0.5).floor();
    let y = 8.0 * x - 16.0 * x * x.abs();
    0.224 * (y * y.abs() - y) + y
}

/// Porta la fase tra 0 e 1.
#[inline]
pub(crate) fn giro(fase: f32) -> f32 {
    fase - fase.floor()
}

/// Saturazione morbida: vicino a zero non cambia niente, oltre si piega fino a ±1.
#[inline]
pub(crate) fn morbido(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

/// Quanto pesa la distanza: 1 vicino, scende con dolcezza.
pub(crate) fn curva(x: f32, da: f32, a: f32) -> f32 {
    let t = ((x - da) / (a - da)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Filtro a stato variabile (Simper): frequenza e risonanza si possono muovere mentre suona.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Filtro {
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
    s1: f32,
    s2: f32,
}

/// Le uscite del filtro.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bande {
    pub basse: f32,
    /// Passa banda con guadagno 1 al centro.
    pub medie: f32,
}

impl Filtro {
    pub fn new(t: &Tempi, hz: f32, q: f32) -> Self {
        let mut f = Self::default();
        f.accorda(t, hz, q);
        f
    }
    pub fn accorda(&mut self, t: &Tempi, hz: f32, q: f32) {
        let hz = hz.clamp(5.0, t.fc * 0.45);
        let g = (PI * hz * t.dt).tan();
        self.k = 1.0 / q.max(0.1);
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }
    #[inline]
    pub fn passa(&mut self, x: f32) -> Bande {
        let v3 = x - self.s2;
        let v1 = self.a1 * self.s1 + self.a2 * v3;
        let v2 = self.s2 + self.a2 * self.s1 + self.a3 * v3;
        self.s1 = 2.0 * v1 - self.s1 + BRICIOLA;
        self.s2 = 2.0 * v2 - self.s2 + BRICIOLA;
        Bande {
            basse: v2,
            medie: v1 * self.k,
        }
    }
}

/// Filtro a un polo, il più economico.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Polo {
    k: f32,
    s: f32,
}

impl Polo {
    pub fn new(t: &Tempi, hz: f32) -> Self {
        let mut p = Self::default();
        p.accorda(t, hz);
        p
    }
    pub fn accorda(&mut self, t: &Tempi, hz: f32) {
        self.k = 1.0 - (-2.0 * PI * hz.clamp(0.01, t.fc * 0.45) * t.dt).exp();
    }
    #[inline]
    pub fn basse(&mut self, x: f32) -> f32 {
        self.s += (x - self.s) * self.k + BRICIOLA;
        self.s
    }
    #[inline]
    pub fn alte(&mut self, x: f32) -> f32 {
        x - self.basse(x)
    }
}

/// Un impulso che sale in fretta e si spegne piano. Parte sempre da zero e gli impulsi si sommano: può scattare in
/// qualunque momento, anche a metà tra due campioni, senza fare "clic".
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Impulso {
    a: f32,
    b: f32,
    ka: f32,
    kb: f32,
    /// Porta il massimo a 1.
    norma: f32,
    sa: f32,
    sb: f32,
}

impl Impulso {
    pub fn new(t: &Tempi, attacco: f32, durata: f32) -> Self {
        let mut i = Self::default();
        i.accorda(t, attacco, durata);
        i
    }
    pub fn accorda(&mut self, t: &Tempi, attacco: f32, durata: f32) {
        let attacco = attacco.max(1e-5);
        let tb = 1.0 / (1.0 / attacco + 1.0 / durata);
        self.sa = t.dt / durata;
        self.sb = t.dt / tb;
        self.ka = (-self.sa).exp();
        self.kb = (-self.sb).exp();
        // il massimo di e^(-t/durata) - e^(-t/tb) sta dove le due pendenze sono uguali
        let quando = (durata / tb).ln() / (1.0 / tb - 1.0 / durata);
        let massimo = (-quando / durata).exp() - (-quando / tb).exp();
        self.norma = 1.0 / massimo.max(1e-3);
    }
    /// Scatta con forza `f`, `resto` campioni fa (0-1).
    #[inline]
    pub fn scatta(&mut self, f: f32, resto: f32) {
        let f = f * self.norma;
        self.a += f * (1.0 - self.sa * resto);
        self.b += f * (-self.sb * resto).exp();
    }
    #[inline]
    pub fn avanti(&mut self) -> f32 {
        let y = self.a - self.b;
        self.a = self.a * self.ka + BRICIOLA;
        self.b = self.b * self.kb + BRICIOLA;
        y
    }
    pub fn spento(&self) -> bool {
        self.a.abs() < 1e-6
    }
}

/// Linea di ritardo a lunghezza fissa massima (la memoria si prende una volta sola, alla partenza).
#[derive(Clone, Debug)]
pub(crate) struct Ritardo {
    memoria: Vec<f32>,
    maschera: usize,
    dove: usize,
}

impl Ritardo {
    pub fn new(campioni: usize) -> Self {
        let n = (campioni + 4).next_power_of_two();
        Self {
            memoria: vec![0.0; n],
            maschera: n - 1,
            dove: 0,
        }
    }
    #[inline]
    pub fn scrivi(&mut self, x: f32) {
        self.dove = (self.dove + 1) & self.maschera;
        self.memoria[self.dove] = x;
    }
    /// Il campione scritto `indietro` passi fa (0 = l'ultimo).
    #[inline]
    pub fn leggi(&self, indietro: usize) -> f32 {
        self.memoria[self.dove.wrapping_sub(indietro) & self.maschera]
    }
    /// Come [`Self::leggi`], anche tra due campioni.
    #[inline]
    pub fn leggi_tra(&self, indietro: f32) -> f32 {
        let i = indietro as usize;
        let f = indietro - i as f32;
        self.leggi(i) * (1.0 - f) + self.leggi(i + 1) * f
    }
    pub fn vuota(&mut self) {
        self.memoria.fill(0.0);
    }
}

/// Un modo di vibrare che si spegne (barra, lamiera, campana). Un colpo cambia la velocità e non la posizione, quindi
/// si può colpire anche mentre suona.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Modo {
    re: f32,
    im: f32,
    c: f32,
    s: f32,
}

impl Modo {
    /// `t60`: secondi per scendere di 60 dB.
    pub fn new(t: &Tempi, hz: f32, t60: f32) -> Self {
        let r = (-6.91 * t.dt / t60).exp();
        // sopra il limite della scheda audio il modo resta muto
        let r = if hz > t.fc * 0.45 { 0.0 } else { r };
        let w = 2.0 * PI * hz * t.dt;
        Self {
            re: 0.0,
            im: 0.0,
            c: r * w.cos(),
            s: r * w.sin(),
        }
    }
    #[inline]
    pub fn colpisci(&mut self, f: f32) {
        self.re += f;
    }
    #[inline]
    pub fn avanti(&mut self) -> f32 {
        let re = self.re * self.c - self.im * self.s;
        self.im = self.re * self.s + self.im * self.c + BRICIOLA;
        self.re = re + BRICIOLA;
        self.im
    }
    pub fn energia(&self) -> f32 {
        self.re.abs() + self.im.abs()
    }
}

/// Posizione nello stereo (-1 sinistra, 1 destra) a potenza costante.
pub(crate) fn lati(dove: f32) -> (f32, f32) {
    let a = (dove.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
    (a.cos(), a.sin())
}
