#ifndef AppVersion
  #error AppVersion must be supplied
#endif
#ifndef SourceDir
  #error SourceDir must be supplied
#endif
#ifndef OutputDir
  #error OutputDir must be supplied
#endif

[Setup]
AppId={{8F9D8772-5C62-4A98-BA52-C4AE21AD4239}
AppName=KvantX
AppVersion={#AppVersion}
DefaultDirName={autopf}\KvantX
DefaultGroupName=KvantX
OutputDir={#OutputDir}
OutputBaseFilename=KvantX-{#AppVersion}-windows-x64-setup
SetupIconFile={#SourceDir}\img\kvantx-ico.ico
UninstallDisplayIcon={app}\kvantx.exe
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2
SolidCompression=yes
LicenseFile={#SourceDir}\LICENSE

[Files]
Source: "{#SourceDir}\target\release\kvantx.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\KvantX"; Filename: "{app}\kvantx.exe"

[Run]
Filename: "{app}\kvantx.exe"; Description: "Launch KvantX"; Flags: nowait postinstall skipifsilent
