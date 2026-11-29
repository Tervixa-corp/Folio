; Folio Windows Setup Wizard (Inno Setup 6)
; Crafted by Tervixa Forge · Tervixa Corp (https://tervixa.in)
;
; Build with:
;   ISCC.exe /DVersion=3.0.0 /DBinDir=..\..\target\x86_64-pc-windows-msvc\release /DOutDir=..\..\dist packaging\windows\folio-setup.iss

#ifndef Version
  #define Version "3.0.0"
#endif
#ifndef BinDir
  #define BinDir "..\..\target\x86_64-pc-windows-msvc\release"
#endif
#ifndef OutDir
  #define OutDir "..\..\dist"
#endif
#ifndef ArchLabel
  #define ArchLabel "x64"
#endif

[Setup]
AppId={{C8E4B7F1-6A9D-4F2E-9C3B-81D5E2A7F904}
AppName=Folio
AppVersion={#Version}
AppVerName=Folio {#Version}
AppPublisher=Tervixa Corp
AppPublisherURL=https://tervixa.in
AppSupportURL=https://tervixa.in
AppUpdatesURL=https://github.com/Tervixa-corp/Folio/releases
DefaultDirName={autopf}\Tervixa\Folio
DefaultGroupName=Folio
AllowNoIcons=yes
LicenseFile=license.rtf
OutputDir={#OutDir}
OutputBaseFilename=Folio-{#Version}-{#ArchLabel}-Setup
SetupIconFile=..\..\assets\app-icon\folio.ico
UninstallDisplayIcon={app}\folio.exe
UninstallDisplayName=Folio
VersionInfoVersion={#Version}.0
VersionInfoCompany=Tervixa Corp
VersionInfoDescription=Folio {#Version} Setup Installer
VersionInfoProductName=Folio
VersionInfoProductVersion={#Version}
VersionInfoCopyright=Copyright (c) 2026 Tervixa Corp (Tervixa Forge)
Compression=lzma2/fast
SolidCompression=no
WizardStyle=modern
WizardImageFile=wix-dialog.bmp
WizardSmallImageFile=wix-banner.bmp
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ChangesAssociations=yes
ChangesEnvironment=yes
CloseApplications=yes
RestartApplications=no
MinVersion=10.0.17763

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &Desktop shortcut"; GroupDescription: "Additional shortcuts:"
Name: "fileassoc"; Description: "Register Folio in Windows Open With & Default Apps (.docx, .doc, .odt, .rtf, .md)"; GroupDescription: "File integration:"
Name: "addpath"; Description: "Add Folio CLI (`folio-cli`) to PATH"; GroupDescription: "Command-line tools:"; Flags: unchecked

[Dirs]
; Folio's dedicated installation and workspace folders
Name: "{app}\Templates"
Name: "{app}\Dictionaries"
Name: "{app}\Plugins"
Name: "{app}\Themes"
Name: "{userappdata}\Folio"
Name: "{userappdata}\Folio\Templates"
Name: "{userappdata}\Folio\Dictionaries"
Name: "{userappdata}\Folio\AutoRecover"
Name: "{userappdata}\Folio\Themes"
Name: "{userappdata}\Folio\Logs"

[Files]
Source: "{#BinDir}\folio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BinDir}\folio-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE-MIT"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\NOTICE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\ATTRIBUTION.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "README-folders.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Folio"; Filename: "{app}\folio.exe"; WorkingDir: "{app}"; Comment: "Modern pure-Rust native word processor by Tervixa Forge"; AppUserModelID: "Tervixa.Folio"
Name: "{group}\Folio Templates"; Filename: "{userappdata}\Folio\Templates"; Comment: "Open your Folio personal templates folder"
Name: "{group}\Uninstall Folio"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Folio"; Filename: "{app}\folio.exe"; WorkingDir: "{app}"; Comment: "Modern pure-Rust native word processor by Tervixa Forge"; AppUserModelID: "Tervixa.Folio"; Tasks: desktopicon

[Registry]
; App metadata & Windows App Paths
Root: HKA; Subkey: "Software\Tervixa\Folio"; ValueType: string; ValueName: "InstallDir"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Tervixa\Folio"; ValueType: string; ValueName: "Version"; ValueData: "{#Version}"
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\folio.exe"; ValueType: string; ValueData: "{app}\folio.exe"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\folio.exe"; ValueType: string; ValueName: "Path"; ValueData: "{app}"
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\folio-cli.exe"; ValueType: string; ValueData: "{app}\folio-cli.exe"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\folio-cli.exe"; ValueType: string; ValueName: "Path"; ValueData: "{app}"

; Windows Default Apps registration & OpenWithProgids
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Folio"; ValueData: "Software\Tervixa\Folio\Capabilities"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Tervixa\Folio\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Folio"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Tervixa\Folio\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Modern pure-Rust native word processor by Tervixa Forge (Tervixa Corp)."; Tasks: fileassoc
Root: HKA; Subkey: "Software\Tervixa\Folio\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc

Root: HKA; Subkey: "Software\Tervixa\Folio\Capabilities\FileAssociations"; ValueType: string; ValueName: ".docx"; ValueData: "Folio.Document.docx"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Tervixa\Folio\Capabilities\FileAssociations"; ValueType: string; ValueName: ".docm"; ValueData: "Folio.Document.docm"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Tervixa\Folio\Capabilities\FileAssociations"; ValueType: string; ValueName: ".dotx"; ValueData: "Folio.Template.dotx"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Tervixa\Folio\Capabilities\FileAssociations"; ValueType: string; ValueName: ".dotm"; ValueData: "Folio.Template.dotm"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Tervixa\Folio\Capabilities\FileAssociations"; ValueType: string; ValueName: ".doc"; ValueData: "Folio.Document.doc"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Tervixa\Folio\Capabilities\FileAssociations"; ValueType: string; ValueName: ".dot"; ValueData: "Folio.Template.dot"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Tervixa\Folio\Capabilities\FileAssociations"; ValueType: string; ValueName: ".rtf"; ValueData: "Folio.Document.rtf"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Tervixa\Folio\Capabilities\FileAssociations"; ValueType: string; ValueName: ".odt"; ValueData: "Folio.Document.odt"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Tervixa\Folio\Capabilities\FileAssociations"; ValueType: string; ValueName: ".md"; ValueData: "Folio.Document.md"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Tervixa\Folio\Capabilities\FileAssociations"; ValueType: string; ValueName: ".txt"; ValueData: "Folio.Document.txt"; Tasks: fileassoc

; ProgIds & Explorer Shell Metadata
Root: HKA; Subkey: "Software\Classes\Folio.Document.docx"; ValueType: string; ValueData: "Word Document (Folio)"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.docx"; ValueType: string; ValueName: "InfoTip"; ValueData: "prop:System.ItemTypeText;System.Size;System.DateModified;System.Author;System.Title;System.Document.WordCount;System.Document.PageCount"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.docx"; ValueType: string; ValueName: "PreviewDetails"; ValueData: "prop:System.Title;System.Author;System.DateModified;System.Size;System.Document.WordCount;System.Document.PageCount"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.docx"; ValueType: string; ValueName: "FullDetails"; ValueData: "prop:System.PropGroup.Description;System.Title;System.Subject;System.Author;System.Keywords;System.Comment;System.PropGroup.Content;System.Document.WordCount;System.Document.PageCount;System.PropGroup.FileSystem;System.ItemNameDisplay;System.ItemTypeText;System.Size;System.DateModified"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.docx\DefaultIcon"; ValueType: string; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.docx\shell\open\command"; ValueType: string; ValueData: """{app}\folio.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.docx\shell\edit"; ValueType: string; ValueData: "Edit with Folio"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.docx\shell\edit"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.docx\shell\edit\command"; ValueType: string; ValueData: """{app}\folio.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.docx"; ValueType: string; ValueName: "PerceivedType"; ValueData: "document"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.docx"; ValueType: string; ValueName: "Content Type"; ValueData: "application/vnd.openxmlformats-officedocument.wordprocessingml.document"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.docx\OpenWithProgids"; ValueType: string; ValueName: "Folio.Document.docx"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\Folio.Document.docm"; ValueType: string; ValueData: "Macro-Enabled Word Document (Folio)"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.docm\DefaultIcon"; ValueType: string; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.docm\shell\open\command"; ValueType: string; ValueData: """{app}\folio.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.docm\OpenWithProgids"; ValueType: string; ValueName: "Folio.Document.docm"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\Folio.Template.dotx"; ValueType: string; ValueData: "Word Template (Folio)"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Template.dotx\DefaultIcon"; ValueType: string; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Template.dotx\shell\open\command"; ValueType: string; ValueData: """{app}\folio.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.dotx\OpenWithProgids"; ValueType: string; ValueName: "Folio.Template.dotx"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\Folio.Template.dotm"; ValueType: string; ValueData: "Macro-Enabled Word Template (Folio)"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Template.dotm\DefaultIcon"; ValueType: string; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Template.dotm\shell\open\command"; ValueType: string; ValueData: """{app}\folio.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.dotm\OpenWithProgids"; ValueType: string; ValueName: "Folio.Template.dotm"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\Folio.Document.doc"; ValueType: string; ValueData: "Word 97-2003 Document (Folio)"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.doc\DefaultIcon"; ValueType: string; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.doc\shell\open\command"; ValueType: string; ValueData: """{app}\folio.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.doc\OpenWithProgids"; ValueType: string; ValueName: "Folio.Document.doc"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\Folio.Template.dot"; ValueType: string; ValueData: "Word 97-2003 Template (Folio)"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Template.dot\DefaultIcon"; ValueType: string; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Template.dot\shell\open\command"; ValueType: string; ValueData: """{app}\folio.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.dot\OpenWithProgids"; ValueType: string; ValueName: "Folio.Template.dot"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\Folio.Document.rtf"; ValueType: string; ValueData: "Rich Text Document (Folio)"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.rtf\DefaultIcon"; ValueType: string; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.rtf\shell\open\command"; ValueType: string; ValueData: """{app}\folio.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.rtf\OpenWithProgids"; ValueType: string; ValueName: "Folio.Document.rtf"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\Folio.Document.odt"; ValueType: string; ValueData: "OpenDocument Text (Folio)"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.odt"; ValueType: string; ValueName: "InfoTip"; ValueData: "prop:System.ItemTypeText;System.Size;System.DateModified;System.Author;System.Title"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.odt"; ValueType: string; ValueName: "PreviewDetails"; ValueData: "prop:System.Title;System.Author;System.DateModified;System.Size"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.odt\DefaultIcon"; ValueType: string; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.odt\shell\open\command"; ValueType: string; ValueData: """{app}\folio.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.odt"; ValueType: string; ValueName: "PerceivedType"; ValueData: "document"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.odt"; ValueType: string; ValueName: "Content Type"; ValueData: "application/vnd.oasis.opendocument.text"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.odt\OpenWithProgids"; ValueType: string; ValueName: "Folio.Document.odt"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\Folio.Document.md"; ValueType: string; ValueData: "Markdown Document (Folio)"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.md"; ValueType: string; ValueName: "InfoTip"; ValueData: "prop:System.ItemTypeText;System.Size;System.DateModified"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.md\DefaultIcon"; ValueType: string; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.md\shell\open\command"; ValueType: string; ValueData: """{app}\folio.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.md\shell\edit"; ValueType: string; ValueData: "Edit with Folio"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.md\shell\edit"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.md\shell\edit\command"; ValueType: string; ValueData: """{app}\folio.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.md"; ValueType: string; ValueName: "PerceivedType"; ValueData: "text"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.md"; ValueType: string; ValueName: "Content Type"; ValueData: "text/markdown"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.md\OpenWithProgids"; ValueType: string; ValueName: "Folio.Document.md"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.md\ShellNew"; ValueType: string; ValueName: "NullFile"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\Folio.Document.txt"; ValueType: string; ValueData: "Text Document (Folio)"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.txt\DefaultIcon"; ValueType: string; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Folio.Document.txt\shell\open\command"; ValueType: string; ValueData: """{app}\folio.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.txt\OpenWithProgids"; ValueType: string; ValueName: "Folio.Document.txt"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc

; Windows Explorer Open-With Applications\folio.exe registration
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Folio"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\DefaultIcon"; ValueType: string; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\shell\open"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Folio"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\shell\open\command"; ValueType: string; ValueData: """{app}\folio.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\shell\edit"; ValueType: string; ValueData: "Edit with Folio"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\shell\edit"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\folio.exe,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\shell\edit\command"; ValueType: string; ValueData: """{app}\folio.exe"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\SupportedTypes"; ValueType: string; ValueName: ".docx"; ValueData: ""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\SupportedTypes"; ValueType: string; ValueName: ".docm"; ValueData: ""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\SupportedTypes"; ValueType: string; ValueName: ".dotx"; ValueData: ""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\SupportedTypes"; ValueType: string; ValueName: ".dotm"; ValueData: ""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\SupportedTypes"; ValueType: string; ValueName: ".doc"; ValueData: ""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\SupportedTypes"; ValueType: string; ValueName: ".dot"; ValueData: ""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\SupportedTypes"; ValueType: string; ValueName: ".rtf"; ValueData: ""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\SupportedTypes"; ValueType: string; ValueName: ".odt"; ValueData: ""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\SupportedTypes"; ValueType: string; ValueName: ".md"; ValueData: ""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\folio.exe\SupportedTypes"; ValueType: string; ValueName: ".txt"; ValueData: ""; Tasks: fileassoc

[Run]
Filename: "{app}\folio.exe"; Description: "Launch Folio"; Flags: nowait postinstall skipifsilent

[Code]
procedure AddToPath(NewDir: String);
var
  PathKey, OldPath: String;
  RootKey: Integer;
begin
  if IsAdminInstallMode then begin
    RootKey := HKEY_LOCAL_MACHINE;
    PathKey := 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment';
  end else begin
    RootKey := HKEY_CURRENT_USER;
    PathKey := 'Environment';
  end;
  if not RegQueryStringValue(RootKey, PathKey, 'Path', OldPath) then
    OldPath := '';
  if Pos(LowerCase(NewDir), LowerCase(OldPath)) = 0 then begin
    if (Length(OldPath) > 0) and (OldPath[Length(OldPath)] <> ';') then
      OldPath := OldPath + ';';
    RegWriteExpandStringValue(RootKey, PathKey, 'Path', OldPath + NewDir);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addpath') then
    AddToPath(ExpandConstant('{app}'));
end;
