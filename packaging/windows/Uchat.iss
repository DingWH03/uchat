#ifndef AppVersion
  #define AppVersion "1.1.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\..\flutter\uchat_app\build\windows\x64\runner\Release"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\dist"
#endif
#ifndef IconFile
  #define IconFile "..\..\flutter\uchat_app\windows\runner\resources\app_icon.ico"
#endif

#define AppName "Uchat"
#define AppExeName "uchat_app.exe"

[Setup]
AppId={{A7E5F2C1-3B9D-4F26-8C41-2D6B7E9A1C3D}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=DingVero
AppPublisherURL=https://github.com/DingWH03/uchat
AppSupportURL=https://github.com/DingWH03/uchat/issues
DefaultDirName={autopf}\Uchat
DefaultGroupName=Uchat
DisableProgramGroupPage=yes
OutputDir={#OutputDir}
OutputBaseFilename=Uchat_{#AppVersion}_windows-x64-setup
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\{#AppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog commandline
SetupLogging=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Uchat"; Filename: "{app}\{#AppExeName}"
Name: "{autoprograms}\Uninstall Uchat"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Uchat"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,Uchat}"; Flags: nowait postinstall skipifsilent
