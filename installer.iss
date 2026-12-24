#ifndef AppVersion
  #define AppVersion "1.0.0"
#endif
#ifndef ExeName
  #define ExeName "YT_install.exe"
#endif

[Setup]
AppName=YT_install
AppVersion={#AppVersion}
AppPublisher=Corex Institut
DefaultDirName={localappdata}\Programs\YT_install
DefaultGroupName=YT_install
PrivilegesRequired=lowest
OutputDir=Output
OutputBaseFilename=YT_install-Setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#ExeName}

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "app\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\YT_install"; Filename: "{app}\{#ExeName}"; WorkingDir: "{app}"
Name: "{autodesktop}\YT_install"; Filename: "{app}\{#ExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#ExeName}"; WorkingDir: "{app}"; Description: "{cm:LaunchProgram,YT_install}"; Flags: nowait postinstall skipifsilent
