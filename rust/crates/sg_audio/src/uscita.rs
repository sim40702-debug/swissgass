//! La scheda audio. Un filo di servizio apre l'uscita e la riapre se sparisce (cuffie staccate); il filo di `cpal`
//! calcola i campioni senza prendere memoria né aspettare: riceve gli stati da una coda senza blocchi.

use crate::regia::Regia;
use crate::sintesi::{Messaggio, Sintesi};
use crate::stato::{StatoSuono, VoceMotore, Volumi};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig, SupportedBufferSize,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Perché non si può suonare.
#[derive(Debug, thiserror::Error)]
pub enum ErroreAudio {
    #[error("nessuna scheda audio trovata")]
    NessunaScheda,
    #[error("la scheda audio non risponde: {0}")]
    Scheda(#[from] cpal::Error),
    #[error("formato della scheda audio non gestito: {0}")]
    Formato(SampleFormat),
    #[error("impossibile avviare il filo del suono: {0}")]
    Filo(#[from] std::io::Error),
}

/// Stati in attesa nella coda: mezzo secondo a 120 fotogrammi al secondo.
const CODA: usize = 64;
/// Campioni per volta chiesti alla scheda (11 ms a 48 kHz): poco ritardo, senza rischiare buchi.
const RICHIESTA: u32 = 512;
/// Ogni quanto si riprova quando la scheda è sparita.
const RIPROVA: Duration = Duration::from_secs(2);
const SEME: u32 = 0x5315_5641;

enum Ordine {
    /// La scheda è sparita o va riaperta.
    Guasto,
    Chiudi,
}

/// Ciò che serve per suonare. Vive nel filo di `cpal`; quando l'uscita si chiude torna al filo di servizio, così la
/// stessa coda si riattacca alla scheda nuova.
struct Nucleo {
    coda: rtrb::Consumer<Messaggio>,
    ultimo: Option<Messaggio>,
}

struct Suonatore {
    nucleo: Option<Nucleo>,
    sintesi: Box<Sintesi>,
    ritorno: Sender<Nucleo>,
    /// Campioni consegnati alla scheda.
    consegnati: Arc<AtomicU64>,
}

impl Drop for Suonatore {
    fn drop(&mut self) {
        if let Some(nucleo) = self.nucleo.take() {
            // se il filo di servizio non c'è più, la coda non serve a nessuno
            let _ = self.ritorno.send(nucleo);
        }
    }
}

impl Suonatore {
    fn suona<T: SizedSample + FromSample<f32>>(&mut self, uscita: &mut [T], canali: usize) {
        if let Some(n) = &mut self.nucleo {
            while let Ok(m) = n.coda.pop() {
                self.sintesi.ricevi(&m);
                n.ultimo = Some(m);
            }
        }
        let mut misto = [0.0f32; 256];
        for parte in uscita.chunks_mut(canali * misto.len() / 2) {
            let quanti = parte.len() / canali;
            let misto = &mut misto[..quanti * 2];
            self.sintesi.rendi(misto);
            for (posti, lr) in parte.chunks_mut(canali).zip(misto.as_chunks::<2>().0) {
                match posti {
                    [uno] => *uno = T::from_sample(0.5 * (lr[0] + lr[1])),
                    [a, b, altri @ ..] => {
                        *a = T::from_sample(lr[0]);
                        *b = T::from_sample(lr[1]);
                        altri.fill(T::EQUILIBRIUM);
                    }
                    [] => {}
                }
            }
        }
        self.consegnati
            .fetch_add((uscita.len() / canali) as u64, Ordering::Relaxed);
    }
}

/// Dati comuni al gioco e al filo di servizio.
#[derive(Default)]
struct Comune {
    consegnati: Arc<AtomicU64>,
    /// Vuoto quando tutto va bene. Lo toccano solo il gioco e il filo di servizio, mai quello che suona.
    avviso: Mutex<Option<String>>,
}

impl Comune {
    fn avvisa(&self, testo: Option<String>) {
        *self.avviso.lock().unwrap_or_else(PoisonError::into_inner) = testo;
    }
}

struct Collegato {
    ordini: Sender<Ordine>,
    filo: Option<JoinHandle<()>>,
}

/// Il suono del gioco. Si crea una volta e si aggiorna a ogni fotogramma con [`Self::imposta`]; quando si butta via, il
/// suono si ferma.
pub struct Audio {
    coda: Option<rtrb::Producer<Messaggio>>,
    /// Chiude il filo di servizio quando il suono si butta via.
    _collegato: Option<Collegato>,
    comune: Arc<Comune>,
    regia: Regia,
    prima: Option<Instant>,
    volumi: Volumi,
    voce: VoceMotore,
}

impl Audio {
    /// Apre la scheda audio di sistema. Se non c'è, vedi [`Self::avvia_o_silenzio`].
    pub fn avvia() -> Result<Self, ErroreAudio> {
        let (produce, consuma) = rtrb::RingBuffer::new(CODA);
        let comune = Arc::new(Comune::default());
        let (ordini, arrivati) = channel();
        let (esito, aspetta) = channel();
        let servizio = Servizio {
            comune: Arc::clone(&comune),
            ordini: ordini.clone(),
            arrivati,
        };
        let nucleo = Nucleo {
            coda: consuma,
            ultimo: None,
        };
        let filo = std::thread::Builder::new()
            .name("suono".into())
            .spawn(move || servizio.lavora(nucleo, &esito))?;
        // se il filo muore senza rispondere vale come scheda assente
        aspetta.recv().map_err(|_| ErroreAudio::NessunaScheda)??;
        Ok(Self {
            coda: Some(produce),
            _collegato: Some(Collegato {
                ordini,
                filo: Some(filo),
            }),
            comune,
            ..Self::silenzioso(None)
        })
    }

    /// Come [`Self::avvia`], ma senza scheda audio il gioco continua muto e [`Self::avviso`] dice perché.
    pub fn avvia_o_silenzio() -> Self {
        Self::avvia().unwrap_or_else(|e| Self::silenzioso(Some(format!("Suono spento: {e}"))))
    }

    fn silenzioso(avviso: Option<String>) -> Self {
        Self {
            coda: None,
            _collegato: None,
            comune: Arc::new(Comune {
                consegnati: Arc::default(),
                avviso: Mutex::new(avviso),
            }),
            regia: Regia::new(SEME),
            prima: None,
            volumi: Volumi::default(),
            voce: VoceMotore::default(),
        }
    }

    /// Da chiamare a ogni fotogramma, anche in pausa (con `stato.pausa`).
    pub fn imposta(&mut self, stato: &StatoSuono) {
        let adesso = Instant::now();
        let dt = self
            .prima
            .map_or(0.0, |prima| adesso.duration_since(prima).as_secs_f64());
        self.prima = Some(adesso);
        let fotogramma = self.regia.fotogramma(stato, dt);
        if let Some(coda) = &mut self.coda {
            // coda piena = scheda ferma: questo fotogramma si perde, il prossimo porta comunque lo stato intero
            let _ = coda.push(Messaggio {
                fotogramma,
                volumi: self.volumi,
                voce: self.voce,
            });
        }
    }

    /// Vero per 7 centesimi di secondo a ogni scoppio dello scarico: accende la fiammata. Funziona anche senza scheda
    /// audio e con il suono spento.
    pub fn scoppio_in_corso(&self) -> bool {
        let dopo = self.prima.map_or(0.0, |p| p.elapsed().as_secs_f64());
        self.regia.scoppio_in_corso(dopo)
    }

    /// Valgono dal prossimo [`Self::imposta`]. La forza è il quadrato del cursore; 1 = i livelli della 0.18.0.
    pub fn imposta_volumi(&mut self, volumi: Volumi) {
        self.volumi = volumi.pulito();
    }
    pub fn volumi(&self) -> Volumi {
        self.volumi
    }
    pub fn imposta_voce(&mut self, voce: VoceMotore) {
        self.voce = voce;
    }
    pub fn voce(&self) -> VoceMotore {
        self.voce
    }
    /// Cosa non va, da mostrare a chi gioca. `None` se si sente tutto.
    pub fn avviso(&self) -> Option<String> {
        self.comune
            .avviso
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
    /// Campioni (per canale) consegnati alla scheda da quando il suono è partito: se cresce, si sta suonando.
    pub fn campioni_consegnati(&self) -> u64 {
        self.comune.consegnati.load(Ordering::Relaxed)
    }
}

impl Drop for Collegato {
    fn drop(&mut self) {
        let _ = self.ordini.send(Ordine::Chiudi);
        if let Some(filo) = self.filo.take() {
            let _ = filo.join();
        }
    }
}

/// Il filo che tiene aperta la scheda.
struct Servizio {
    comune: Arc<Comune>,
    ordini: Sender<Ordine>,
    arrivati: Receiver<Ordine>,
}

impl Servizio {
    fn lavora(self, nucleo: Nucleo, esito: &Sender<Result<(), ErroreAudio>>) {
        let (ritorno, tornati) = channel();
        let mut uscita = match self.apri(nucleo, &ritorno) {
            Ok(u) => {
                let _ = esito.send(Ok(()));
                Some(u)
            }
            Err(e) => {
                let _ = esito.send(Err(e));
                return;
            }
        };
        loop {
            let ordine = if uscita.is_some() {
                self.arrivati
                    .recv()
                    .map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                self.arrivati.recv_timeout(RIPROVA)
            };
            match ordine {
                Ok(Ordine::Chiudi) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(Ordine::Guasto) => {
                    if uscita.take().is_some() {
                        self.comune.avvisa(Some(
                            "Suono interrotto: la scheda audio non risponde più".into(),
                        ));
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    // chiudendo l'uscita il nucleo è tornato qui
                    let Ok(nucleo) = tornati.try_recv() else {
                        continue;
                    };
                    if let Ok(u) = self.apri(nucleo, &ritorno) {
                        uscita = Some(u);
                        self.comune.avvisa(None);
                    }
                }
            }
        }
    }

    fn apri(&self, nucleo: Nucleo, ritorno: &Sender<Nucleo>) -> Result<cpal::Stream, ErroreAudio> {
        // qualunque cosa vada storta, il nucleo torna indietro per il prossimo tentativo
        let mut suonatore = Suonatore {
            nucleo: Some(nucleo),
            sintesi: Box::new(Sintesi::new(48_000.0, SEME)),
            ritorno: ritorno.clone(),
            consegnati: Arc::clone(&self.comune.consegnati),
        };
        let scheda = cpal::default_host()
            .default_output_device()
            .ok_or(ErroreAudio::NessunaScheda)?;
        let offerta = scheda.default_output_config()?;
        // 48 kHz se la scheda li accetta, altrimenti la sua frequenza
        let formato = offerta.sample_format();
        let offerta = scheda
            .supported_output_configs()?
            .filter(|c| c.channels() == offerta.channels() && c.sample_format() == formato)
            .find_map(|c| c.try_with_sample_rate(48_000))
            .unwrap_or(offerta);
        let mut assetto = offerta.config();
        let fissa = matches!(offerta.buffer_size(), SupportedBufferSize::Range { min, max } if (*min..=*max).contains(&RICHIESTA));
        assetto.buffer_size = if fissa {
            BufferSize::Fixed(RICHIESTA)
        } else {
            BufferSize::Default
        };
        if assetto.sample_rate != 48_000 {
            suonatore.sintesi = Box::new(Sintesi::new(assetto.sample_rate as f32, SEME));
        }
        if let Some(m) = suonatore.nucleo.as_ref().and_then(|n| n.ultimo) {
            suonatore.sintesi.ricevi(&Messaggio {
                fotogramma: m.fotogramma.senza_eventi(),
                ..m
            });
        }
        let uscita = match formato {
            SampleFormat::F32 => self.costruisci::<f32>(&scheda, assetto, suonatore),
            SampleFormat::I16 => self.costruisci::<i16>(&scheda, assetto, suonatore),
            SampleFormat::U16 => self.costruisci::<u16>(&scheda, assetto, suonatore),
            SampleFormat::I24 => self.costruisci::<cpal::I24>(&scheda, assetto, suonatore),
            SampleFormat::I32 => self.costruisci::<i32>(&scheda, assetto, suonatore),
            SampleFormat::F64 => self.costruisci::<f64>(&scheda, assetto, suonatore),
            altro => return Err(ErroreAudio::Formato(altro)),
        }?;
        uscita.play()?;
        Ok(uscita)
    }

    fn costruisci<T: SizedSample + FromSample<f32>>(
        &self,
        scheda: &cpal::Device,
        assetto: StreamConfig,
        mut suonatore: Suonatore,
    ) -> Result<cpal::Stream, ErroreAudio> {
        let canali = usize::from(assetto.channels.max(1));
        let ordini = self.ordini.clone();
        let uscita = scheda.build_output_stream(
            assetto,
            move |dati: &mut [T], _: &cpal::OutputCallbackInfo| suonatore.suona(dati, canali),
            move |errore: cpal::Error| match errore.kind() {
                // piccoli inciampi: si continua
                ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged => {}
                _ => {
                    let _ = ordini.send(Ordine::Guasto);
                }
            },
            None,
        )?;
        Ok(uscita)
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use sg_fisica::ORDINE;

    /// Conta le richieste di memoria del filo che sta provando.
    #[allow(unsafe_code)]
    mod memoria {
        use std::alloc::{GlobalAlloc, Layout, System};
        use std::cell::Cell;

        thread_local!(static RICHIESTE: Cell<u64> = const { Cell::new(0) });

        struct Conta;

        // SAFETY: ogni chiamata passa identica all'allocatore di sistema; il contatore non prende memoria.
        unsafe impl GlobalAlloc for Conta {
            unsafe fn alloc(&self, l: Layout) -> *mut u8 {
                RICHIESTE.with(|r| r.set(r.get() + 1));
                unsafe { System.alloc(l) }
            }
            unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
                RICHIESTE.with(|r| r.set(r.get() + 1));
                unsafe { System.dealloc(p, l) }
            }
        }

        #[global_allocator]
        static CONTA: Conta = Conta;

        pub fn richieste() -> u64 {
            RICHIESTE.with(Cell::get)
        }
    }

    fn suonatore() -> (rtrb::Producer<Messaggio>, Suonatore, Receiver<Nucleo>) {
        let (produce, coda) = rtrb::RingBuffer::new(CODA);
        let (ritorno, tornati) = channel();
        let s = Suonatore {
            nucleo: Some(Nucleo { coda, ultimo: None }),
            sintesi: Box::new(Sintesi::new(48_000.0, 1)),
            ritorno,
            consegnati: Arc::default(),
        };
        (produce, s, tornati)
    }

    fn messaggio(regia: &mut Regia, n: usize) -> Messaggio {
        let mut stato = StatoSuono {
            veicolo: ORDINE[n / 40 % 8],
            giri: 7000.0,
            gas: if n % 20 < 10 { 1.0 } else { 0.0 },
            marcia: 1 + (n / 15 % 6) as u8,
            motore_acceso: n % 170 > 20,
            velocita: 25.0,
            slitta_dietro: 0.5,
            strisciata: 0.3,
            muri_vicini: 1.0,
            pioggia: 1.0,
            fiume: 1.0,
            campane: 1.0,
            treno: 1.0,
            ..StatoSuono::default()
        };
        stato
            .eventi
            .aggiungi(crate::EventoSuono::Caduta { forza: 1.0 });
        stato
            .eventi
            .aggiungi(crate::EventoSuono::Clic(crate::TipoClic::Conferma));
        Messaggio {
            fotogramma: regia.fotogramma(&stato, 0.016),
            volumi: Volumi::default(),
            voce: if n % 100 < 50 {
                VoceMotore::Ricca
            } else {
                VoceMotore::Predefinita
            },
        }
    }

    #[test]
    fn il_filo_del_suono_non_chiede_memoria() {
        let (mut produce, mut s, _tornati) = suonatore();
        let mut regia = Regia::new(1);
        let mut uscita = vec![0i16; 2 * 733];
        for n in 0..700 {
            assert!(produce.push(messaggio(&mut regia, n)).is_ok());
            let prima = memoria::richieste();
            s.suona(&mut uscita, 2);
            assert_eq!(memoria::richieste(), prima, "fotogramma {n}");
        }
        assert!(memoria::richieste() > 0, "il contatore conta");
        assert!(uscita.iter().any(|&x| x != 0));
        assert_eq!(s.consegnati.load(Ordering::Relaxed), 700 * 733);
    }

    #[test]
    fn ogni_numero_di_canali_e_ogni_misura() {
        let suona = |canali: usize, pezzo: usize| {
            let (mut produce, mut s, _tornati) = suonatore();
            let m = messaggio(&mut Regia::new(1), 45);
            assert!(produce.push(m).is_ok());
            let mut tutto = Vec::new();
            while tutto.len() < 9600 * canali {
                let mut parte = vec![9.0f32; pezzo * canali];
                s.suona(&mut parte, canali);
                tutto.extend(parte);
            }
            tutto.truncate(9600 * canali);
            tutto
        };
        let stereo = suona(2, 512);
        // il suono non dipende da quanto chiede per volta la scheda
        for pezzo in [1, 37, 441, 4096] {
            assert_eq!(suona(2, pezzo), stereo, "pezzi da {pezzo}");
        }
        for (n, x) in suona(1, 512).iter().enumerate() {
            assert_eq!(*x, 0.5 * (stereo[2 * n] + stereo[2 * n + 1]));
        }
        for (posti, lr) in suona(6, 512).chunks(6).zip(stereo.chunks(2)) {
            assert_eq!(posti[..2], *lr);
            assert_eq!(posti[2..], [0.0; 4]);
        }
    }

    #[test]
    fn chiudendo_la_scheda_la_coda_torna_indietro() {
        let (mut produce, s, tornati) = suonatore();
        drop(s);
        assert!(produce.push(messaggio(&mut Regia::new(1), 1)).is_ok());
        let mut nucleo = tornati.try_recv().ok().unwrap();
        assert!(nucleo.coda.pop().is_ok());
    }

    #[test]
    fn senza_scheda_il_gioco_continua() {
        let mut audio = Audio::silenzioso(Some("prova".into()));
        let mut stato = StatoSuono {
            giri: 9000.0,
            gas: 1.0,
            ..StatoSuono::default()
        };
        audio.imposta(&stato);
        stato.gas = 0.0;
        audio.imposta(&stato);
        // le fiammate si accendono anche senza suono
        let inizio = Instant::now();
        let mut accesa = false;
        while inizio.elapsed() < Duration::from_secs(1) && !accesa {
            accesa = audio.scoppio_in_corso();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(accesa);
        assert_eq!(audio.avviso().as_deref(), Some("prova"));
    }
}
