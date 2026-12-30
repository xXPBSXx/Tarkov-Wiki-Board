; Built by build.ps1, which passes the version: ISCC /DVersion=1.0.0 setup.iss
#ifndef Version
  #error Run build.ps1, it passes the version
#endif
#define Name "Tarkov Wiki Board"
#define Exe "Tarkov-Wiki-Board.exe"

[Setup]
AppId={{2941135A-58DE-4984-9C30-02D17F6C6B5B}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name} {#Version}
AppPublisher=xXPBSXx
AppPublisherURL=https://github.com/xXPBSXx/Tarkov-Wiki-Board
AppSupportURL=https://github.com/xXPBSXx/Tarkov-Wiki-Board/issues
AppUpdatesURL=https://github.com/xXPBSXx/Tarkov-Wiki-Board/releases
VersionInfoVersion={#Version}
; For the current user only, so no administrator is needed.
PrivilegesRequired=lowest
; A desktop moved to another drive by a junction (OneDrive) must work. The guard
; is against gaining higher rights, and this setup never has any.
RedirectionGuard=no
DefaultDirName={localappdata}\Programs\{#Name}
DisableProgramGroupPage=yes
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
; The installed program holds this name while it runs.
AppMutex=TarkovWikiBoardRunning
CloseApplications=no
OutputDir=..\target\setup
OutputBaseFilename=Tarkov-Wiki-Board-Setup-{#Version}
SetupIconFile=..\icon.ico
UninstallDisplayIcon={app}\{#Exe}
UninstallDisplayName={#Name}
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
ShowLanguageDialog=auto

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[CustomMessages]
en.DeleteData=Also delete your boards and settings?%n%nThey stay on this computer if you choose No, and are there again after a new installation.
de.DeleteData=Auch deine Boards und Einstellungen löschen?%n%nBei Nein bleiben sie auf diesem Computer und sind nach einer neuen Installation wieder da.
en.NoWebView=Pictures need the Microsoft Edge WebView2 Runtime, which is missing on this computer. Texts work without it.%n%nOpen the download page of Microsoft now?
de.NoWebView=Für die Bilder fehlt auf diesem Computer die Microsoft Edge WebView2 Runtime. Texte gehen auch ohne.%n%nJetzt die Download-Seite von Microsoft öffnen?

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"

[Files]
Source: "..\target\dist\tarkov-wiki-board.exe"; DestDir: "{app}"; DestName: "{#Exe}"; Flags: ignoreversion
Source: "..\target\setup\licenses.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#Name}"; Filename: "{app}\{#Exe}"
Name: "{autodesktop}\{#Name}"; Filename: "{app}\{#Exe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#Exe}"; Description: "{cm:LaunchProgram,{#Name}}"; Flags: nowait postinstall skipifsilent

[Code]
const
  Client = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

function Has(Root: Integer; Key: String): Boolean;
var
  V: String;
begin
  Result := RegQueryStringValue(Root, Key, 'pv', V) and (V <> '') and (V <> '0.0.0.0');
end;

function HasWebView: Boolean;
begin
  Result := Has(HKLM32, 'SOFTWARE\' + Client) or Has(HKCU, 'Software\' + Client);
end;

procedure CurStepChanged(Step: TSetupStep);
var
  Code: Integer;
begin
  if (Step = ssPostInstall) and not WizardSilent and not HasWebView then
    if MsgBox(CustomMessage('NoWebView'), mbConfirmation, MB_YESNO) = IDYES then
      ShellExec('open', 'https://go.microsoft.com/fwlink/p/?LinkId=2124703', '', '', SW_SHOW, ewNoWait, Code);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Data: String;
begin
  Data := ExpandConstant('{localappdata}\{#Name}');
  if (Step = usPostUninstall) and not UninstallSilent and DirExists(Data) then
    if MsgBox(CustomMessage('DeleteData'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(Data, True, True, True);
end;
