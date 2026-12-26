// Aggiornamenti dell'app: controlla le release su GitHub, scarica, TOGLIE la versione vecchia,
// installa la nuova e la riavvia. Alla fine non resta nessun file in giro.
//
// - Mac: scarica il .dmg, cancella l'app vecchia e mette la nuova nello stesso posto
//   (se l'app girava dal .dmg o da una cartella "di passaggio" del Mac, la mette in Applicazioni).
// - Windows (installazione): avvia il programma di installazione in silenzio; lui disinstalla
//   la versione vecchia, installa la nuova nella stessa cartella e la riapre.
// - Windows (portatile): appena il gioco si chiude, il nuovo .exe prende il posto di quello vecchio.

const { app, net, shell } = require("electron");
const { execFileSync, spawn } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");

const URL_ULTIMA_RELEASE = "https://api.github.com/repos/sim40702-debug/swissgass/releases/latest";
// Riserva: l'API di GitHub accetta poche richieste all'ora per ogni connessione (con le reti mobili si divide con altri)
const URL_PAGINA_RELEASE = "https://github.com/sim40702-debug/swissgass/releases/latest";
const URL_SCARICO = "https://github.com/sim40702-debug/swissgass/releases/download/";
// La versione in preparazione: tra l'unione in main e la pubblicazione passano parecchi minuti
const URL_VERSIONE_MAIN = "https://raw.githubusercontent.com/sim40702-debug/swissgass/main/anteprima/package.json";
const PREFISSO_TAG = "anteprima-v";

// "0.2.10" -> [0, 2, 10]  (per confrontare le versioni numero per numero)
function numeriVersione(testo) {
  return testo.split(".").map(function (parte) {
    return parseInt(parte, 10) || 0;
  });
}

function versionePiuNuova(nuova, attuale) {
  const a = numeriVersione(nuova);
  const b = numeriVersione(attuale);
  for (let i = 0; i < 3; i++) {
    if ((a[i] || 0) > (b[i] || 0)) return true;
    if ((a[i] || 0) < (b[i] || 0)) return false;
  }
  return false;
}

// Come finisce il nome del file che serve a questo computer (null = sistema non previsto)
function fineDelNome() {
  if (process.platform === "darwin") return "-Mac-" + process.arch + ".dmg";      // arm64 oppure x64
  if (process.platform === "win32") return process.env.PORTABLE_EXECUTABLE_FILE ? "-Windows-Portatile.exe" : "-Windows-Installazione.exe";
  return null;
}

// Mai dalla memoria: la risposta deve essere quella di adesso
async function leggi(url, tipo) {
  const risposta = await net.fetch(url, { cache: "no-store", headers: { "User-Agent": "Swissgass", "Accept": tipo, "Cache-Control": "no-cache" } });
  if (!risposta.ok) throw new Error("GitHub non risponde (" + risposta.status + ")");
  return risposta;
}

// Ultima release pubblicata: { nuova, url, nome, note }. url e' null se manca il file per questo computer.
async function ultimaRelease() {
  const fine = fineDelNome();
  try {
    const release = await (await leggi(URL_ULTIMA_RELEASE, "application/vnd.github+json")).json();
    const file = fine === null ? null : release.assets.find(function (f) { return f.name.endsWith(fine); }) || null;
    return {
      nuova: release.tag_name.replace(PREFISSO_TAG, ""),
      url: file ? file.browser_download_url : null,
      nome: file ? file.name : null,
      note: release.body || ""
    };
  } catch (errore) {
    // Riserva: la pagina web dell'ultima release. Prende la versione piu' alta del gioco che ci trova.
    console.log("API di GitHub non disponibile (" + errore.message + "): leggo la pagina web");
    let testo;
    try {
      testo = await (await leggi(URL_PAGINA_RELEASE, "text/html")).text();
    } catch (altroErrore) {
      throw errore;
    }
    let nuova = null;
    for (const trovato of testo.matchAll(/\/releases\/tag\/anteprima-v(\d+\.\d+\.\d+)/g)) {
      if (nuova === null || versionePiuNuova(trovato[1], nuova)) nuova = trovato[1];
    }
    if (nuova === null) throw errore;
    const nome = fine === null ? null : "Swissgass-" + nuova + fine;
    return { nuova: nuova, url: nome ? URL_SCARICO + PREFISSO_TAG + nuova + "/" + nome : null, nome: nome, note: "" };
  }
}

// Versione gia' in main ma non ancora pubblicata (null se non c'e' o non si riesce a sapere)
async function inPreparazione(pubblicata) {
  try {
    const versione = (await (await leggi(URL_VERSIONE_MAIN, "application/json")).json()).version;
    return versionePiuNuova(versione, pubblicata) ? versione : null;
  } catch (errore) {
    return null;
  }
}

async function controlla() {
  const ultima = await ultimaRelease();
  const attuale = app.getVersion();
  const piuNuova = versionePiuNuova(ultima.nuova, attuale);
  const prossima = await inPreparazione(ultima.nuova);
  return {
    attuale: attuale,
    nuova: ultima.nuova,
    disponibile: piuNuova && ultima.url !== null,
    senzaFile: piuNuova && ultima.url === null,
    prossima: prossima !== null && versionePiuNuova(prossima, attuale) ? prossima : null,
    url: ultima.url,
    nome: ultima.nome,
    note: ultima.note
  };
}

// Scarica il file e intanto dice a che punto e' (0-100)
async function scarica(url, destinazione, avanzamento) {
  const risposta = await net.fetch(url);
  if (!risposta.ok) {
    throw new Error("Download non riuscito (" + risposta.status + ")");
  }
  const totale = parseInt(risposta.headers.get("content-length") || "0", 10);
  const lettore = risposta.body.getReader();
  const file = fs.createWriteStream(destinazione);
  let ricevuti = 0;
  let ultimo = -1;
  while (true) {
    const { done, value } = await lettore.read();
    if (done) break;
    file.write(Buffer.from(value));
    ricevuti += value.length;
    const percento = totale > 0 ? Math.floor((ricevuti / totale) * 100) : 0;
    if (percento !== ultimo) {
      ultimo = percento;
      avanzamento(percento);
    }
  }
  await new Promise(function (fatto) {
    file.end(fatto);
  });
}

function installaMac(dmg) {
  // Cartella dell'app che sta girando: .../Swissgass.app (o il nome di prima: "MRW Anteprima Ticino.app")
  const appAttuale = path.resolve(process.execPath, "..", "..", "..");
  // Dove mettere la nuova: al posto della vecchia, oppure in Applicazioni se la vecchia
  // gira dal .dmg (/Volumes) o da una copia temporanea del Mac (AppTranslocation)
  const inApplicazioni = !appAttuale.endsWith(".app") || appAttuale.startsWith("/Volumes/") || appAttuale.includes("/AppTranslocation/");
  let destinazione = appAttuale;
  try {
    fs.accessSync(inApplicazioni ? "/Applications" : path.dirname(appAttuale), fs.constants.W_OK);
  } catch (errore) {
    // non posso scrivere li': apro il .dmg e il resto lo fa l'utente
    shell.openPath(dmg);
    return "aperto";
  }

  const montaggio = path.join(os.tmpdir(), "mrw-aggiornamento");
  try {
    execFileSync("hdiutil", ["detach", montaggio, "-force"], { stdio: "ignore" });
  } catch (errore) {
    // non era montato: va bene
  }
  execFileSync("hdiutil", ["attach", dmg, "-nobrowse", "-noautoopen", "-mountpoint", montaggio]);
  let nomeApp = "";
  try {
    nomeApp = fs.readdirSync(montaggio).find(function (nome) {
      return nome.endsWith(".app");
    });
    // la nuova prende il nome che ha nel .dmg (dalla 0.16.1 "Swissgass.app"), nella stessa cartella della vecchia
    destinazione = path.join(inApplicazioni ? "/Applications" : path.dirname(appAttuale), nomeApp);
    // 1) copio la nuova ACCANTO alla vecchia (prima si cancellava subito la vecchia: se il Mac
    //    bloccava la copia a meta', restava un'app senza i dati del terreno)
    execFileSync("rm", ["-rf", destinazione + ".nuova"]);
    execFileSync("ditto", [path.join(montaggio, nomeApp), destinazione + ".nuova"]);
  } catch (errore) {
    console.log("Aggiornamento non riuscito: " + errore.message);
    try {
      execFileSync("rm", ["-rf", destinazione + ".nuova"]);
    } catch (altroErrore) {
      // pazienza
    }
    nomeApp = "";
  } finally {
    execFileSync("hdiutil", ["detach", montaggio, "-force"]);
  }

  // 2) controllo che la copia nuova sia completa (dati del terreno compresi)
  const datiNuovi = path.join(destinazione + ".nuova", "Contents", "Resources", "app", "dati", "terreno.json");
  if (nomeApp === "" || !fs.existsSync(datiNuovi)) {
    // la vecchia e' ancora intatta: tolgo la copia incompleta, apro il .dmg
    // e l'utente trascina l'app in Applicazioni
    try {
      execFileSync("rm", ["-rf", destinazione + ".nuova"]);
    } catch (errore) {
      // pazienza
    }
    shell.openPath(dmg);
    return "aperto";
  }

  // 3) scambio: la vecchia diventa ".vecchia", la nuova prende il suo posto, poi tolgo la vecchia
  try {
    if (fs.existsSync(destinazione)) {
      execFileSync("rm", ["-rf", destinazione + ".vecchia"]);
      fs.renameSync(destinazione, destinazione + ".vecchia");
    }
    fs.renameSync(destinazione + ".nuova", destinazione);
  } catch (errore) {
    console.log("Scambio non riuscito: " + errore.message);
    // rimetto a posto la vecchia se serve
    if (!fs.existsSync(destinazione) && fs.existsSync(destinazione + ".vecchia")) {
      fs.renameSync(destinazione + ".vecchia", destinazione);
    }
    shell.openPath(dmg);
    return "aperto";
  }
  try {
    execFileSync("rm", ["-rf", destinazione + ".vecchia"]);
  } catch (errore) {
    // se non riesce a toglierla non e' grave
  }
  if (!inApplicazioni && destinazione !== appAttuale) {
    // l'app ha cambiato nome: tolgo quella vecchia, che altrimenti resterebbe accanto alla nuova
    try {
      execFileSync("rm", ["-rf", appAttuale]);
    } catch (errore) {
      // se non riesce non e' grave
    }
  }
  try {
    execFileSync("xattr", ["-cr", destinazione]);
  } catch (errore) {
    // se non riesce non e' grave
  }
  fs.unlinkSync(dmg);   // il .dmg scaricato non serve piu'
  spawn("open", ["-n", destinazione], { detached: true, stdio: "ignore" }).unref();
  setTimeout(function () {
    app.quit();
  }, 500);
  return "riavvio";
}

// Toglie i programmi di installazione lasciati nella cartella Download dalle versioni vecchie
function puliziaDownloadWindows() {
  try {
    const cartella = app.getPath("downloads");
    for (const nome of fs.readdirSync(cartella)) {
      if (/^(MRW-Anteprima-Ticino|Swissgass)-[0-9.]+-Windows-Installazione\.exe$/.test(nome)) {
        fs.unlinkSync(path.join(cartella, nome));
      }
    }
  } catch (errore) {
    // non importa
  }
}

function installaWindows(exe) {
  puliziaDownloadWindows();
  if (process.env.PORTABLE_EXECUTABLE_FILE) {
    // Versione portatile: il .exe che gira non si puo' cancellare finche' il gioco e' aperto.
    // Un piccolo script aspetta che si chiuda, cancella il vecchio, mette il nuovo al suo posto e lo avvia.
    const vecchio = process.env.PORTABLE_EXECUTABLE_FILE;
    const script = path.join(os.tmpdir(), "mrw-aggiorna.cmd");
    const righe = [
      "@echo off",
      ":riprova",
      'del /f /q "' + vecchio + '" >nul 2>&1',
      'if exist "' + vecchio + '" (timeout /t 1 /nobreak >nul & goto riprova)',
      'move /y "' + exe + '" "' + vecchio + '" >nul',
      'start "" "' + vecchio + '"',
      'del "%~f0"'
    ];
    fs.writeFileSync(script, righe.join("\r\n"));
    spawn("cmd.exe", ["/c", script], { detached: true, stdio: "ignore", windowsHide: true }).unref();
  } else {
    // Installazione: /S = senza finestre (disinstalla la vecchia e installa la nuova nella stessa cartella),
    // --force-run = alla fine riapre il gioco
    spawn(exe, ["/S", "--force-run"], { detached: true, stdio: "ignore" }).unref();
  }
  setTimeout(function () {
    app.quit();
  }, 500);
  return "riavvio";
}

async function installa(info, avanzamento) {
  // Si scarica nella cartella temporanea: niente file lasciati in Download
  const cartella = os.tmpdir();
  const destinazione = path.join(cartella, info.nome);
  await scarica(info.url, destinazione, avanzamento);
  if (process.platform === "darwin") return installaMac(destinazione);
  if (process.platform === "win32") return installaWindows(destinazione);
  return "aperto";
}

module.exports = { controlla, installa, versionePiuNuova };
