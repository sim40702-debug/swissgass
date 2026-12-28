; Installatore per Windows (Inno Setup). Lo usa prepara.sh.
#define Versione GetEnv("SG_VERSIONE")
[Setup]
AppId={{7E1C1C5B-6E1B-4C0E-9C55-5A6E7F0B2A19}
AppName=Swissgass
AppVersion={#Versione}
AppPublisher=Swissgass
DefaultDirName={localappdata}\Programs\Swissgass-rs
DefaultGroupName=Swissgass
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputBaseFilename=Swissgass-rs-{#Versione}-Windows-Installazione
OutputDir=..\..\uscite\consegna
SetupIconFile=icona.ico
UninstallDisplayIcon={app}\Swissgass.exe
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern

[Languages]
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"

[Tasks]
Name: "scrivania"; Description: "Crea un'icona sul desktop"

[Files]
Source: "..\..\uscite\pronto\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{group}\Swissgass"; Filename: "{app}\Swissgass.exe"
Name: "{userdesktop}\Swissgass"; Filename: "{app}\Swissgass.exe"; Tasks: scrivania

[Run]
Filename: "{app}\Swissgass.exe"; Description: "Avvia Swissgass"; Flags: nowait postinstall skipifsilent
; aggiornamento chiesto dal gioco (/SILENT): alla fine si riapre da solo
Filename: "{app}\Swissgass.exe"; Flags: nowait; Check: WizardSilent
