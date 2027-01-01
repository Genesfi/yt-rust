[Setup]
AppId=Genesfi.yt-rust
AppName=YT-Rust
AppVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\yt-rust
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\app.ico
UninstallDisplayIcon={app}\yt-rust.exe
WizardStyle=modern
OutputDir=..
OutputBaseFilename=yt-rust-{#AppVersion}-windows-x86_64-setup
Compression=lzma2
SolidCompression=yes

[Files]
Source: "..\dist\yt-rust.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\YT-Rust"; Filename: "{app}\yt-rust.exe"

[Run]
Filename: "{app}\yt-rust.exe"; Description: "{cm:LaunchProgram,YT-Rust}"; Flags: nowait postinstall skipifsilent
