; GodseonSnap Windows Installer (Inno Setup 6)
; Per-user install (%LOCALAPPDATA%\Programs\GodseonSnap) without administrator privileges.
; Bundles offline PaddleOCR ONNX models under {app}\resources\ocr. FFmpeg is not bundled.

#ifndef AppVersion
  #define AppVersion "0.1.8"
#endif
#ifndef AppNumVersion
  #define AppNumVersion AppVersion
#endif

[Setup]
AppId={{9A3E5F24-61B2-4F87-8C19-4D82F16E9B04}
AppName=Godseon Snap
AppVersion={#AppVersion}
AppVerName=Godseon Snap {#AppVersion}
AppPublisher=afy0817
AppPublisherURL=https://github.com/afy0817/GodseonSnap
AppSupportURL=https://github.com/afy0817/GodseonSnap/issues
AppComments=스크린샷 캡처, 주석 편집, 오프라인 OCR, QR 스캔, 화면 녹화 도구 (Screenshot, Annotation, OCR, QR, Screen Recorder)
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
UninstallDisplayName=Godseon Snap
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
RestartApplications=no
VersionInfoVersion={#AppNumVersion}
VersionInfoTextVersion={#AppNumVersion}
VersionInfoProductName=Godseon Snap
VersionInfoProductVersion={#AppNumVersion}
VersionInfoProductTextVersion={#AppNumVersion}
VersionInfoCompany=afy0817
VersionInfoDescription=Godseon Snap Setup — Screenshot & Screen Recorder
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
WebView2Failed=Godseon Snap needs the Microsoft Edge WebView2 Runtime, but it could not be installed automatically. Install it from https://developer.microsoft.com/microsoft-edge/webview2/ and start Godseon Snap again.
VcRedistFailed=Godseon Snap needs the Microsoft Visual C++ Redistributable (x64), but it could not be installed automatically. Install it from https://aka.ms/vs/17/release/vc_redist.x64.exe and start Godseon Snap again.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
Type: files; Name: "{userprograms}\GodseonSnap.lnk"
Type: files; Name: "{userdesktop}\GodseonSnap.lnk"

[Files]
Source: "..\..\build\windows\GodseonSnap.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\build\windows\*.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\..\build\windows\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\build\windows\resources\ocr\*"; DestDir: "{app}\resources\ocr"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{userprograms}\Godseon Snap"; Filename: "{app}\GodseonSnap.exe"; Comment: "스크린샷 캡처, 주석 편집, 오프라인 OCR, QR 스캔, 화면 녹화 (Screenshot, Annotation, OCR, QR, Screen Recorder)"; AppUserModelID: "com.godseon.snap"
Name: "{userdesktop}\Godseon Snap"; Filename: "{app}\GodseonSnap.exe"; Comment: "스크린샷 캡처, 주석 편집, 오프라인 OCR, QR 스캔, 화면 녹화 (Screenshot, Annotation, OCR, QR, Screen Recorder)"; AppUserModelID: "com.godseon.snap"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Classes\godseonsnap"; ValueType: string; ValueName: ""; ValueData: "URL:Godseon Snap Protocol"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\godseonsnap"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\godseonsnap\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\GodseonSnap.exe"",0"
Root: HKCU; Subkey: "Software\Classes\godseonsnap\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\GodseonSnap.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Applications\GodseonSnap.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Godseon Snap"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\GodseonSnap.exe"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "스크린샷 캡처, 주석 편집, 오프라인 OCR, QR 스캔, 화면 녹화 (Screenshot, Annotation, OCR, QR, Screen Recorder)"
Root: HKCU; Subkey: "Software\Classes\Applications\GodseonSnap.exe\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\GodseonSnap.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\GodseonSnap.exe"; ValueType: string; ValueName: ""; ValueData: "{app}\GodseonSnap.exe"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\GodseonSnap.exe"; ValueType: string; ValueName: "Path"; ValueData: "{app}"

[Run]
Filename: "{app}\GodseonSnap.exe"; Description: "{cm:LaunchProgram,Godseon Snap}"; Flags: nowait postinstall skipifsilent

[Code]
const
  WebView2Client = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  WebView2Bootstrapper = 'https://go.microsoft.com/fwlink/p/?LinkId=2124703';
  VcRedistKey = 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64';
  VcRedistUrl = 'https://aka.ms/vs/17/release/vc_redist.x64.exe';

procedure CloseRunningApp;
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM GodseonSnap.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(300);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseRunningApp;
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  CloseRunningApp;
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Godseon Snap');
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'GodseonSnap');
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'godseon-snap');
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run', 'Godseon Snap');
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run', 'GodseonSnap');
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run', 'godseon-snap');
  end;
end;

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

function VcRedistInstalled: Boolean;
var
  Installed: Cardinal;
begin
  Result := RegQueryDWordValue(HKLM, VcRedistKey, 'Installed', Installed) and (Installed = 1);
end;

procedure InstallVcRedist;
var
  ErrorCode: Integer;
begin
  try
    DownloadTemporaryFile(VcRedistUrl, 'vc_redist.x64.exe', '', nil);
    if not ShellExec('', ExpandConstant('{tmp}\vc_redist.x64.exe'), '/install /passive /norestart', '', SW_SHOWNORMAL, ewWaitUntilTerminated, ErrorCode)
      or not VcRedistInstalled then
      SuppressibleMsgBox(CustomMessage('VcRedistFailed'), mbInformation, MB_OK, IDOK);
  except
    SuppressibleMsgBox(CustomMessage('VcRedistFailed'), mbInformation, MB_OK, IDOK);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    if not WebView2Installed then
      InstallWebView2;
    if not VcRedistInstalled then
      InstallVcRedist;
  end;
end;
