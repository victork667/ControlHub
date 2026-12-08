[Setup]
AppName=ControlHub PC
AppVersion=0.1.0
AppPublisher=Victor Bueno
AppPublisherURL=https://github.com/victork667/ControlHub
DefaultDirName={autopf}\ControlHub PC
DefaultGroupName=ControlHub PC
OutputDir=..\dist
OutputBaseFilename=ControlHub-PC-Setup-x64
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin

[Files]
Source: "..\target\release\controlhub-ui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\controlhub-service.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "install-service.ps1"; DestDir: "{app}\scripts"; Flags: ignoreversion
Source: "uninstall-service.ps1"; DestDir: "{app}\scripts"; Flags: ignoreversion
Source: "setup-environment.ps1"; DestDir: "{app}\scripts"; Flags: ignoreversion

[Icons]
Name: "{group}\ControlHub PC"; Filename: "{app}\controlhub-ui.exe"
Name: "{autodesktop}\ControlHub PC"; Filename: "{app}\controlhub-ui.exe"

[Run]
Filename: "sc.exe"; Parameters: "stop ControlHubService"; Flags: runhidden; Check: ServiceInstalled
Filename: "sc.exe"; Parameters: "delete ControlHubService"; Flags: runhidden; Check: ServiceInstalled
Filename: "sc.exe"; Parameters: "create ControlHubService binPath= ""\""{app}\controlhub-service.exe\"" --service"" start= auto DisplayName= ""ControlHub PC Hardware Service"""; Flags: runhidden
Filename: "sc.exe"; Parameters: "failure ControlHubService reset= 86400 actions= restart/5000/restart/5000/none/0"; Flags: runhidden
Filename: "sc.exe"; Parameters: "start ControlHubService"; Flags: runhidden
Filename: "{app}\controlhub-ui.exe"; Description: "Iniciar ControlHub PC"; Flags: nowait postinstall skipifsilent runasoriginaluser

[UninstallRun]
Filename: "sc.exe"; Parameters: "stop ControlHubService"; Flags: runhidden
Filename: "sc.exe"; Parameters: "delete ControlHubService"; Flags: runhidden

[Code]
function ServiceInstalled(): Boolean;
var
  ResultCode: Integer;
begin
  Result := Exec('sc.exe', 'query ControlHubService', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) and (ResultCode = 0);
end;
