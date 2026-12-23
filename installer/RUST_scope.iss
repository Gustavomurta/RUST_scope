#ifndef AppVersion
  #define AppVersion "1.5.6"
#endif

#define AppName "RUST_scope"
#define AppExeName "rust_scope.exe"

[Setup]
AppId={{A3D45E76-8C2F-4B91-9A62-4E6B5C0F1D38}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=RUST_scope
DefaultDirName={autopf}\RUST_scope
DefaultGroupName=RUST_scope
OutputDir=..\dist
OutputBaseFilename=RUST_scope_Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64
UninstallDisplayIcon={app}\{#AppExeName}
LicenseFile=..\LICENSE
SetupLogging=yes

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"; Flags: unchecked

[Files]
Source: "..\target\release\{#AppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\USER_MANUAL.md"; DestDir: "{app}\docs"; Flags: ignoreversion

[Icons]
Name: "{group}\RUST_scope"; Filename: "{app}\{#AppExeName}"
Name: "{autodesktop}\RUST_scope"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "Launch RUST_scope"; Flags: postinstall nowait skipifsilent
