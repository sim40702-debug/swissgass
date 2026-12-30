# Prova il gioco su un Windows vero: installatore, avvio, immagine dello schermo, versione portatile, disinstallazione.
param([string]$v)
$male = 0
$casa = "$env:LOCALAPPDATA\Programs\Swissgass-rs"
Get-CimInstance Win32_VideoController | Format-List Name, DriverVersion
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Schermo($f) {
  try {
    $r = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object System.Drawing.Bitmap $r.Width, $r.Height
    [System.Drawing.Graphics]::FromImage($b).CopyFromScreen($r.Location, [System.Drawing.Point]::Empty, $r.Size)
    $b.Save("$PWD\esito\$f.png")
  } catch { Write-Host "niente immagine: $_" }
}
function Guarda($nome, $secondi) {
  for ($k = 15; $k -le $secondi; $k += 15) {
    Start-Sleep 15
    $p = Get-Process Swissgass -ErrorAction SilentlyContinue
    if (-not $p) { Write-Host "${nome}: CHIUSO DA SOLO prima di $k s"; $script:male = 1; return }
    Schermo "$nome-$k"
  }
  Write-Host "${nome}: vivo dopo $secondi s, $([int]($p.WorkingSet64 / 1MB)) MB, finestra '$($p.MainWindowTitle)', risponde $($p.Responding)"
  Stop-Process -Name Swissgass -Force; Start-Sleep 3
}
Write-Host "=== installatore"
$i = Start-Process ".\Swissgass-rs-$v-Windows-Installazione.exe" -ArgumentList "/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART" -PassThru
if (-not $i.WaitForExit(300000)) { Write-Host "installatore fermo"; $male = 1 } else { Write-Host "codice $($i.ExitCode)" }
Get-ChildItem $casa | Select-Object Name, Length | Format-Table
# in silenzio l'installatore riapre il gioco da solo, come dopo un aggiornamento
Guarda "installata" 90
Write-Host "=== disinstallazione"
Start-Process "$casa\unins000.exe" -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES" -Wait; Start-Sleep 8
if (Test-Path "$casa\Swissgass.exe") { Write-Host "NON disinstallata"; $male = 1 } else { Write-Host "tolta" }
Write-Host "=== portatile"
Expand-Archive "Swissgass-rs-$v-Windows-Portatile.zip" portatile
$env:RUST_LOG = "info"
Start-Process ".\portatile\Swissgass.exe" -RedirectStandardError esito\portatile.txt -RedirectStandardOutput esito\portatile_o.txt
Guarda "portatile" 60
Get-ChildItem -Recurse "portatile\Dati personali" -ErrorAction SilentlyContinue | Select-Object FullName
Select-String -Path esito\portatile*.txt -Pattern "ERROR|panicked|AdapterInfo" | Select-Object -First 10
exit $male
