; 星光播放器 StarlightPlayer —— Inno Setup 6 安装脚本
; 构建：ISCC.exe installer.iss（需要同目录 assets/、licenses/ 与 ..\dist\win\ 下的 Windows 产物）

#define MyAppName "星光播放器"
#define MyAppFullName "星光播放器 StarlightPlayer"
#define MyAppVersion "1.3.0"
#define MyAppPublisher "StarlightPlayer Project"
#define MyAppExeName "StarlightPlayer.exe"
#define MyAppId "{{B8F4C2E1-6D3A-4E9B-9C1F-2A7D5E8B3F64}"
#define InstallMarker ".starlight_marker"

[Setup]
AppId={#MyAppId}
AppName={#MyAppFullName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppCopyright=Copyright (C) 2026 StarlightPlayer Project
VersionInfoVersion=1.3.0.0
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription={#MyAppName} 安装程序
VersionInfoProductName={#MyAppFullName}
VersionInfoProductVersion={#MyAppVersion}

DefaultDirName={autopf}\StarlightPlayer
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
DisableWelcomePage=no
AllowNoIcons=yes
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=commandline
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0

OutputDir=..\dist\installer
OutputBaseFilename=StarlightPlayer-Setup-{#MyAppVersion}
SetupIconFile=..\assets\app.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppFullName}

WizardStyle=modern polar hidebevels
WizardSizePercent=120
WizardBackImageFile=assets\wizard_back_596x432.png,assets\wizard_back_796x576.png,assets\wizard_back_994x720.png
WizardImageFile=assets\wizard_hero_336x643.png
WizardSmallImageFile=assets\wizard_small_147.png
WizardImageStretch=yes
WizardBackColor=#F5F6F8
WizardImageBackColor=none
WizardSmallImageBackColor=none

LicenseFile=..\licenses\LICENSE.txt

Compression=lzma2/max
SolidCompression=yes
LZMANumBlockThreads=2
SetupLogging=yes
CloseApplications=no
RestartIfNeededByRun=no
ShowLanguageDialog=no
EnableDirDoesntExistWarning=yes

[Languages]
Name: "chinesesimplified"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"

[Messages]
FinishedLabel=星光播放器已安装完成。双击桌面或开始菜单里的“星光播放器”，把视频拖进窗口就会开始播放；在画面上点击右键可切换音轨、字幕、音画同步、循环与 A-B 及倍速。
FinishedLabelNoIcons=星光播放器已安装完成。打开开始菜单里的“星光播放器”，把视频拖进窗口就会开始播放；在画面上点击右键可切换音轨、字幕、音画同步、循环与 A-B 及倍速。

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式(&D)"; Flags: checkedonce

[Files]
Source: "..\dist\win\StarlightPlayer.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\win\components\libmpv-2.dll"; DestDir: "{app}\components"; Flags: ignoreversion
Source: "..\dist\win\resources\app.ico"; DestDir: "{app}\resources"; Flags: ignoreversion
Source: "..\dist\win\resources\app.png"; DestDir: "{app}\resources"; Flags: ignoreversion
Source: "..\dist\win\docs\使用说明.txt"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\dist\win\docs\许可协议.txt"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\dist\win\docs\第三方组件许可.txt"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "marker.txt"; DestDir: "{app}"; DestName: "{#InstallMarker}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\resources\app.ico"
Name: "{group}\使用说明"; Filename: "{app}\docs\使用说明.txt"
Name: "{group}\卸载 {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\resources\app.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "立即启动 {#MyAppName}"; Flags: nowait postinstall skipifsilent

[Code]
function GetFileAttributesW(FileName: String): DWORD; external 'GetFileAttributesW@kernel32.dll stdcall';

function IsSameOrUnder(const Path, Dir: String): Boolean;
var
  P, D: String;
begin
  P := LowerCase(RemoveBackslashUnlessRoot(Path));
  D := LowerCase(RemoveBackslashUnlessRoot(Dir));
  Result := (P = D) or ((Length(P) > Length(D)) and (Copy(P, 1, Length(D) + 1) = D + '\'));
end;

function SafeBaseDir(const Base: String): Boolean;
var
  B, Drive, P: String;
  Attr: DWORD;
begin
  Result := False;
  B := RemoveBackslashUnlessRoot(Base);
  // 拒绝盘符根、空路径与过短路径（例如 C:\ 只有 3 个字符）
  if Length(B) < 4 then Exit;
  if Copy(B, 2, 2) <> ':\' then Exit;
  if Pos('..', B) > 0 then Exit;
  // 拒绝盘符后出现额外冒号、通配符或引号，避免异常路径被写入/清理
  if Pos(':', Copy(B, 3, Length(B))) > 0 then Exit;
  if (Pos('*', B) > 0) or (Pos('?', B) > 0) or (Pos('"', B) > 0) or (Pos('|', B) > 0) then Exit;
  Drive := ExtractFileDrive(B);
  // 拒绝系统关键根目录（正常安装目录应为其子目录）
  if CompareText(B, Drive) = 0 then Exit;
  if IsSameOrUnder(B, Drive + '\Windows') then Exit;
  if CompareText(B, Drive + '\Program Files') = 0 then Exit;
  if CompareText(B, Drive + '\Program Files (x86)') = 0 then Exit;
  if CompareText(B, Drive + '\Users') = 0 then Exit;
  if CompareText(B, Drive + '\ProgramData') = 0 then Exit;
  // 安装目录及其每一级已有父目录都不能是链接 / 挂载点
  P := B;
  while Length(P) > 3 do
  begin
    Attr := GetFileAttributesW(P);
    if (Attr <> $FFFFFFFF) and ((Attr and FILE_ATTRIBUTE_REPARSE_POINT) <> 0) then Exit;
    P := RemoveBackslashUnlessRoot(ExtractFilePath(P));
  end;
  Result := True;
end;

procedure InitializeWizard();
begin
  WizardForm.Caption := '{#MyAppFullName} 安装向导';
  WizardForm.WelcomeLabel1.Caption := '欢迎安装 星光播放器';
  WizardForm.WelcomeLabel2.Caption :=
    '星光播放器 v{#MyAppVersion} 是一款轻量、克制的本地视频与音频播放器。Rust 界面搭配 libmpv 播放内核，' +
    '支持同目录剧集自动排队、多音轨与字幕选择、断点续播、音画同步微调、A-B 循环与全屏沉浸播放。';
  WizardForm.FinishedHeadingLabel.Caption := '安装完成';
  WizardForm.FinishedLabel.Caption :=
    '星光播放器已安装完成。双击桌面或开始菜单里的“星光播放器”，把视频拖进窗口就会开始播放；' +
    '在画面上点击右键可切换音轨、字幕、音画同步、循环与 A-B 及倍速。';
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if CurPageID = wpSelectDir then
  begin
    if not SafeBaseDir(WizardDirValue) then
    begin
      MsgBox('为了安全，不能安装到盘符根目录、Windows 系统目录、包含 .. 或链接/挂载点的路径。' + #13#10 +
        '请选择程序专用文件夹，例如 C:\Program Files\StarlightPlayer。', mbError, MB_OK);
      Result := False;
    end;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  // 静默安装、命令行 /DIR= 或升级跳过目录页时也必须经过同一套安全校验
  if not SafeBaseDir(WizardDirValue) then
  begin
    Result := '为了安全，安装目录不能是盘符根目录、Windows 系统目录、包含 .. 通配符或链接/挂载点的路径。' + #13#10 +
      '请改用程序专用文件夹，例如 C:\Program Files\StarlightPlayer。';
  end;
end;

procedure CleanUserConfig();
var
  Cfg, AppData: String;
begin
  AppData := RemoveBackslashUnlessRoot(ExpandConstant('{userappdata}'));
  Cfg := AppData + '\StarlightPlayer';
  if not IsSameOrUnder(Cfg, AppData) then Exit;
  if not DirExists(Cfg) then Exit;
  Log('清理用户配置目录: ' + Cfg);
  if not DelTree(Cfg, True, True, True) then
    Log('配置目录未完全清理: ' + Cfg);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    if not UninstallSilent then
    begin
      if MsgBox('是否同时删除星光播放器的配置文件？' + #13#10 + #13#10 +
        '将删除 %APPDATA%\StarlightPlayer 中的设置、最近播放与续播记录；' + #13#10 +
        '“图片\StarlightPlayer”中保存的截图以及你的媒体文件绝不会被删除。',
        mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      begin
        CleanUserConfig();
      end
      else
        Log('用户选择：保留配置文件');
    end
    else
      Log('静默卸载：保留用户配置（%APPDATA%\StarlightPlayer）');
  end;
end;