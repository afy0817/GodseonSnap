; GodseonSnap Windows Installer (Inno Setup 6)
; Per-user install (%LOCALAPPDATA%\Programs\GodseonSnap) without administrator privileges.
; Bundles offline PaddleOCR ONNX models under {app}\resources\ocr. FFmpeg is not bundled.

#ifndef AppVersion
  #define AppVersion "0.1.2"
#endif
#ifndef AppNumVersion
  #define AppNumVersion AppVersion
#endif

[Setup]
AppId={{9A3E5F24-61B2-4F87-8C19-4D82F16E9B04}
AppName=GodseonSnap
AppVersion={#AppVersion}
AppVerName=GodseonSnap {#AppVersion}
AppPublisher=afy0817
AppPublisherURL=https://github.com/afy0817/GodseonSnap
AppSupportURL=https://github.com/afy0817/GodseonSnap/issues
DefaultDirName={localappdata}\Programs\GodseonSnap
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\release
OutputBaseFilename=GodseonSnap-{#AppVersion}-windows-setup
SetupIconFile=..\..\src-tauri\icons\icon.ico
UninstallDisplayIcon={app}\GodseonSnap.exe
UninstallDisplayName=GodseonSnap
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
VersionInfoVersion={#AppNumVersion}
VersionInfoTextVersion={#AppNumVersion}
VersionInfoProductName=GodseonSnap
VersionInfoProductVersion={#AppNumVersion}
VersionInfoProductTextVersion={#AppNumVersion}
VersionInfoCompany=afy0817
VersionInfoDescription=GodseonSnap Setup
VersionInfoCopyright=Copyright (c) 2026 afy0817. MIT License.
#ifdef SignUninstaller
SignedUninstaller=yes
SignedUninstallerDir=..\..\build\uninst
#endif

[Languages]
#ifexist AddBackslash(CompilerPath) + "Languages\Korean.isl"
Name: "korean"; MessagesFile: "compiler:Languages\Korean.isl"
#endif
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
WebView2Failed=GodseonSnap needs the Microsoft Edge WebView2 Runtime, but it could not be installed automatically. Install it from https://developer.microsoft.com/microsoft-edge/webview2/ and start GodseonSnap again.

[Files]
Source: "..\..\build\windows\GodseonSnap.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\build\windows\*.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\..\build\windows\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\build\windows\resources\ocr\*"; DestDir: "{app}\resources\ocr"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{userprograms}\GodseonSnap"; Filename: "{app}\GodseonSnap.exe"

[Registry]
Root: HKCU; Subkey: "Software\Classes\godseonsnap"; ValueType: string; ValueName: ""; ValueData: "URL:GodseonSnap Protocol"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\godseonsnap"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\godseonsnap\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\GodseonSnap.exe"",0"
Root: HKCU; Subkey: "Software\Classes\godseonsnap\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\GodseonSnap.exe"" ""%1"""

[Run]
Filename: "{app}\GodseonSnap.exe"; Description: "{cm:LaunchProgram,GodseonSnap}"; Flags: nowait postinstall skipifsilent

[Code]
const
  WebView2Client = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  WebView2Bootstrapper = 'https://go.microsoft.com/fwlink/p/?LinkId=2124703';

function WebView2VersionAt(RootKey: Integer; SubKey: String): String;
var
  Version: String;
begin
  Version := '';
  if not RegQueryStringValue(RootKey, SubKey, 'pv', Version) then
    Version := '';
  Result := Version;
end;

function WebView2Installed: Boolean;
var
  Version: String;
begin
  Version := WebView2VersionAt(HKLM, 'SOFTWARE\WOW6432Node\' + WebView2Client);
  if (Version = '') or (Version = '0.0.0.0') then
    Version := WebView2VersionAt(HKCU, 'Software\' + WebView2Client);
  Result := (Version <> '') and (Version <> '0.0.0.0');
end;

procedure InstallWebView2;
var
  ResultCode: Integer;
begin
  try
    DownloadTemporaryFile(WebView2Bootstrapper, 'MicrosoftEdgeWebview2Setup.exe', '', nil);
    if not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'), '/silent /install', '', SW_HIDE, ewWaitUntilTerminated, ResultCode)
      or (ResultCode <> 0) then
      SuppressibleMsgBox(CustomMessage('WebView2Failed'), mbInformation, MB_OK, IDOK);
  except
    SuppressibleMsgBox(CustomMessage('WebView2Failed'), mbInformation, MB_OK, IDOK);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and not WebView2Installed then
    InstallWebView2;
end;
