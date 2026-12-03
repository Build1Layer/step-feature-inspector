#ifndef MyAppVersion
  #define MyAppVersion "v0.2.0"
#endif

#ifndef MyAppVersionNumber
  #define MyAppVersionNumber "0.2.0"
#endif

#ifndef SourceExe
  #define SourceExe "..\dist\step-feature-inspector.exe"
#endif

#define MyAppName "STEP查看及特征提取器"
#define MyAppPublisher "Build1Layer"
#define MyAppExeName "step-feature-inspector.exe"

[Setup]
AppId={{B8C5A3E0-2F7D-4C61-9C2D-6E8F1A0B7D44}}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL=https://github.com/Build1Layer/step-feature-inspector
AppSupportURL=https://github.com/Build1Layer/step-feature-inspector/issues
AppUpdatesURL=https://github.com/Build1Layer/step-feature-inspector/releases
DefaultDirName={localappdata}\Programs\STEP Feature Inspector
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
PrivilegesRequired=lowest
DisableDirPage=no
DisableProgramGroupPage=no
OutputDir=..\dist
OutputBaseFilename=step-feature-inspector-{#MyAppVersion}-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName={#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}
SetupIconFile=..\assets\icons\app\windows\exports\step-feature-inspector.ico
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription={#MyAppName}
VersionInfoProductName={#MyAppName}
VersionInfoVersion={#MyAppVersionNumber}

[Languages]
Name: "chinesesimplified"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加任务:"

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
Source: "..\assets\icons\app\windows\exports\step-feature-inspector.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\CODE_SIGNING_POLICY.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\LICENSE-APACHE"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\LICENSE-MIT"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\NOTICE"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\ATTRIBUTION.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}\docs"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\step-feature-inspector.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon; IconFilename: "{app}\step-feature-inspector.ico"
Name: "{group}\卸载 {#MyAppName}"; Filename: "{uninstallexe}"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "立即运行"; Flags: nowait postinstall skipifsilent
