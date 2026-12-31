# Builds the setup as an MSI for the current user, only with what Windows brings along.
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Licenses,
    [Parameter(Mandatory)][string]$Icon,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$Out
)
$ErrorActionPreference = 'Stop'
$name = 'Tarkov Wiki Board'
$web = 'https://github.com/xXPBSXx/Tarkov-Wiki-Board'
# The same for every version, so that a new one replaces the old one.
$upgrade = '{7E0B4E0E-6B0C-4C53-9E1B-6C0C7B0C5A11}'
$part = '{0C2B0D0C-6E0A-4E53-8F2D-3E8B1B7D1A0%}'
# The setups up to 1.0.1 were made with Inno Setup and are removed first.
$oldSetup = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{2941135A-58DE-4984-9C30-02D17F6C6B5B}_is1'
$webView = 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'

function Call($o, $n) { [__ComObject].InvokeMember($n, 'InvokeMethod', $null, $o, $args) }
function Set-Prop($o, $n) { [void][__ComObject].InvokeMember($n, 'SetProperty', $null, $o, $args) }
function Guid { '{' + [guid]::NewGuid().ToString().ToUpper() + '}' }

function Sql($q, $rec) {
    try {
        $v = Call $db 'OpenView' $q
        if ($rec) { [void](Call $v 'Execute' $rec) } else { [void](Call $v 'Execute') }
        [void](Call $v 'Close')
    } catch { throw "$q : $($_.Exception.GetBaseException().Message)" }
}

# One row. `$null` stays empty, a file goes in with its content.
function Row($table, $vals) {
    $r = Call $inst 'CreateRecord' $vals.Count
    for ($i = 0; $i -lt $vals.Count; $i++) {
        $x = $vals[$i]
        if ($null -eq $x) { continue }
        if ($x -is [IO.FileInfo]) { [void](Call $r 'SetStream' ($i + 1) $x.FullName) }
        elseif ($x -is [int]) { Set-Prop $r 'IntegerData' ($i + 1) $x }
        else { Set-Prop $r 'StringData' ($i + 1) ([string]$x) }
    }
    $c = ($cols[$table][0..($vals.Count - 1)] | ForEach-Object { "``$_``" }) -join ', '
    Sql "INSERT INTO ``$table`` ($c) VALUES ($((@('?') * $vals.Count) -join ', '))" $r
}
function Add($t) { Row $t $args }

# s: text, l: text to translate, i: 16 bits, I: 32 bits, o: file; "!" must not be empty.
$tables = [ordered]@{
    Property = 1, 'Property s72! Value L!'
    Directory = 1, 'Directory s72! Directory_Parent s72 DefaultDir l255!'
    Component = 1, 'Component s72! ComponentId s38 Directory_ s72! Attributes i! Condition s255 KeyPath s72'
    File = 1, 'File s72! Component_ s72! FileName l255! FileSize I! Version s72 Language s20 Attributes i Sequence I!'
    Feature = 1, 'Feature s38! Feature_Parent s38 Title l64 Description l255 Display i Level i! Directory_ s72 Attributes i!'
    FeatureComponents = 2, 'Feature_ s38! Component_ s72!'
    Media = 1, 'DiskId i! LastSequence I! DiskPrompt l64 Cabinet s255 VolumeLabel s32 Source s72'
    Registry = 1, 'Registry s72! Root i! Key l255! Name l255 Value L Component_ s72!'
    Icon = 1, 'Name s72! Data o!'
    Binary = 1, 'Name s72! Data o!'
    Shortcut = 1, 'Shortcut s72! Directory_ s72! Name l128! Component_ s72! Target s72! Arguments s255 Description l255 Hotkey i Icon_ s72 IconIndex i ShowCmd i WkDir s72'
    RemoveFile = 1, 'FileKey s72! Component_ s72! FileName l255 DirProperty s72! InstallMode i!'
    Upgrade = 5, 'UpgradeCode s38! VersionMin s20 VersionMax s20 Language s255 Attributes I! Remove s255 ActionProperty s72!'
    LaunchCondition = 1, 'Condition s255! Description l255!'
    AppSearch = 2, 'Property s72! Signature_ s72!'
    Signature = 1, 'Signature s72! FileName s255! MinVersion s20 MaxVersion s20 MinSize I MaxSize I MinDate I MaxDate I Languages s255'
    RegLocator = 1, 'Signature_ s72! Root i! Key s255! Name s255 Type i'
    CustomAction = 1, 'Action s72! Type i! Source s72 Target s255'
    InstallExecuteSequence = 1, 'Action s72! Condition s255 Sequence i'
    InstallUISequence = 1, 'Action s72! Condition s255 Sequence i'
    Dialog = 1, 'Dialog s72! HCentering i! VCentering i! Width i! Height i! Attributes I Title l128 Control_First s50! Control_Default s50 Control_Cancel s50'
    Control = 2, 'Dialog_ s72! Control s50! Type s20! X i! Y i! Width i! Height i! Attributes I Property s50 Text L Control_Next s50 Help l50'
    ControlEvent = 5, 'Dialog_ s72! Control_ s50! Event s50! Argument s255! Condition s255 Ordering i'
    ControlCondition = 4, 'Dialog_ s72! Control_ s50! Action s50! Condition s255!'
    EventMapping = 3, 'Dialog_ s72! Control_ s50! Event s50! Attribute s50!'
    TextStyle = 1, 'TextStyle s72! FaceName s32! Size i! Color I StyleBits i'
    CheckBox = 1, 'Property s72! Value s64'
    ListBox = 2, 'Property s72! Order i! Value s64! Text l64'
}

$tmp = Join-Path ([IO.Path]::GetTempPath()) "twb-msi-$PID"
New-Item -ItemType Directory -Force $tmp | Out-Null
try {
    # The names in the cabinet are the keys of the table File.
    @"
.Set Cabinet=on
.Set Compress=on
.Set CompressionType=LZX
.Set CompressionMemory=21
.Set MaxDiskSize=0
.Set DiskDirectoryTemplate="$tmp"
.Set CabinetNameTemplate=files.cab
.Set RptFileName="$tmp\setup.rpt"
.Set InfFileName="$tmp\setup.inf"
"$Exe" ProgramExe
"$Licenses" LicensesTxt
"@ | Set-Content "$tmp\files.ddf" -Encoding ascii
    makecab /V0 /F "$tmp\files.ddf" | Out-Null
    if ($LASTEXITCODE) { throw 'makecab failed' }

    if (Test-Path $Out) { Remove-Item $Out }
    $inst = New-Object -ComObject WindowsInstaller.Installer
    $db = Call $inst 'OpenDatabase' $Out 3
    $cols = @{ _Streams = 'Name', 'Data' }
    foreach ($t in $tables.Keys) {
        $keys, $def = $tables[$t]
        $parts = $def -split ' '
        $cols[$t] = @(); $body = @()
        for ($i = 0; $i -lt $parts.Count; $i += 2) {
            $cols[$t] += $parts[$i]
            $null = $parts[$i + 1] -cmatch '^([a-zA-Z])(\d*)(!?)$'
            $sql = switch -CaseSensitive ($Matches[1]) { 's' { "CHAR($($Matches[2]))" } 'l' { "CHAR($($Matches[2]))" } 'L' { 'LONGCHAR' } 'i' { 'SHORT' } 'I' { 'LONG' } 'o' { 'OBJECT' } }
            if ($Matches[3]) { $sql += ' NOT NULL' }
            if ($Matches[1] -ieq 'l') { $sql += ' LOCALIZABLE' }
            $body += "``$($parts[$i])`` $sql"
        }
        $key = ($cols[$t][0..($keys - 1)] | ForEach-Object { "``$_``" }) -join ', '
        Sql "CREATE TABLE ``$t`` ($($body -join ', ') PRIMARY KEY $key)"
    }

    # MSIFASTINSTALL: without a restore point, which takes up to half a minute.
    # MSIRESTARTMANAGERCONTROL: ask to close the program, because Windows cannot do it.
    $props = [ordered]@{
        ProductCode = Guid; ProductName = $name; ProductVersion = $Version; Manufacturer = 'xXPBSXx'; ProductLanguage = '1033'; UpgradeCode = $upgrade
        SecureCustomProperties = 'DESKTOPICON;NEWERVERSION;OLDSETUP;OLDVERSION'
        ARPPRODUCTICON = 'app.ico'; ARPNOMODIFY = '1'; ARPURLINFOABOUT = $web; ARPHELPLINK = "$web/issues"; ARPURLUPDATEINFO = "$web/releases"
        MSIFASTINSTALL = '1'; MSIRESTARTMANAGERCONTROL = 'Disable'; DefaultUIFont = 'Normal'; ErrorDialog = 'ErrorDlg'; DESKTOPICON = '1'; STARTPROGRAM = '1'
    }
    foreach ($k in $props.Keys) { Add Property $k $props[$k] }

    # What is installed where.
    Add Directory TARGETDIR $null SourceDir
    Add Directory LocalAppDataFolder TARGETDIR .
    Add Directory ProgramsDir LocalAppDataFolder Programs
    Add Directory INSTALLDIR ProgramsDir "TARKOV~1|$name"
    Add Directory ProgramMenuFolder TARGETDIR .
    Add Directory DesktopFolder TARGETDIR .
    # 256: 64-bit, 4: a value in the registry shows whether the part is there.
    Add Component Program $part.Replace('%', '1') INSTALLDIR 256 $null ProgramExe
    Add Component Licenses $part.Replace('%', '2') INSTALLDIR 256 $null LicensesTxt
    Add Component StartMenu $part.Replace('%', '3') INSTALLDIR 260 $null StartMenu
    Add Component Desktop $part.Replace('%', '4') INSTALLDIR 260 DESKTOPICON Desktop
    $v = (Get-Item $Exe).VersionInfo
    Add File ProgramExe Program 'TARKOV~1.EXE|Tarkov-Wiki-Board.exe' ([int](Get-Item $Exe).Length) "$($v.FileMajorPart).$($v.FileMinorPart).$($v.FileBuildPart).$($v.FilePrivatePart)" '0' 512 1
    Add File LicensesTxt Licenses 'licenses.txt' ([int](Get-Item $Licenses).Length) $null $null 512 2
    Add Media 1 2 $null '#files.cab'
    Add Feature Main $null $name $null 1 1 INSTALLDIR 0
    foreach ($c in 'Program', 'Licenses', 'StartMenu', 'Desktop') { Add FeatureComponents Main $c }
    foreach ($c in ('StartMenu', 'ProgramMenuFolder'), ('Desktop', 'DesktopFolder')) {
        Add Registry $c[0] 1 "Software\$name" $c[0] '#1' $c[0]
        Add Shortcut $c[0] $c[1] "TARKOV~1|$name" $c[0] '[#ProgramExe]' $null $null $null $null $null $null INSTALLDIR
    }
    Add RemoveFile InstallDir StartMenu $null INSTALLDIR 2
    Add Icon app.ico (Get-Item $Icon)
    Add Binary app.ico (Get-Item $Icon)

    # Older versions are replaced, newer ones stay. 768: including both ends, 2: only look.
    Add Upgrade $upgrade '0.0.0' $Version $null 768 $null OLDVERSION
    Add Upgrade $upgrade $Version $null $null 2 $null NEWERVERSION
    Add LaunchCondition 'NOT NEWERVERSION' "A newer version of $name is already installed."
    # 2: the value as it is.
    Add RegLocator OldSetup 1 $oldSetup UninstallString 2
    Add RegLocator WebView 2 $webView pv 2
    Add RegLocator WebViewUser 1 $webView pv 2
    Add AppSearch OLDSETUP OldSetup
    Add AppSearch WEBVIEW WebView
    Add AppSearch WEBVIEWUSER WebViewUser
    # 34: a command line. The silent uninstallation leaves the boards alone.
    Add CustomAction RemoveOldSetup 34 TARGETDIR '[OLDSETUP] /VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
    # 18: the installed program, 192: without waiting for it.
    Add CustomAction StartProgram 210 ProgramExe

    $exec = [ordered]@{
        FindRelatedProducts = 25; AppSearch = 50; LaunchConditions = 100; ValidateProductID = 700; CostInitialize = 800; FileCost = 900; CostFinalize = 1000
        InstallValidate = 1400; RemoveOldSetup = 1420; RemoveExistingProducts = 1450; InstallInitialize = 1500; ProcessComponents = 1600; UnpublishFeatures = 1800
        RemoveRegistryValues = 2600; RemoveShortcuts = 3200; RemoveFiles = 3500; InstallFiles = 4000; CreateShortcuts = 4500
        WriteRegistryValues = 5000; RegisterUser = 6000; RegisterProduct = 6100; PublishFeatures = 6300; PublishProduct = 6400; InstallFinalize = 6600
    }
    $when = @{ RemoveOldSetup = 'OLDSETUP AND NOT Installed'; WelcomeDlg = 'NOT Installed'; RepairDlg = 'Installed AND NOT REMOVE' }
    foreach ($a in $exec.Keys) { Add InstallExecuteSequence $a $when[$a] $exec[$a] }
    $ui = [ordered]@{
        FindRelatedProducts = 25; AppSearch = 50; LaunchConditions = 100; CostInitialize = 800; FileCost = 900; CostFinalize = 1000
        WelcomeDlg = 1100; RepairDlg = 1110; ProgressDlg = 1200; ExecuteAction = 1300; DoneDlg = -1; CancelledDlg = -2; FailedDlg = -3
    }
    foreach ($a in $ui.Keys) { Add InstallUISequence $a $when[$a] $ui[$a] }

    # The windows. Attributes: 1 visible, 2 enabled (of a window: modal), 65536 transparent, 6291456 icon with 48 pixels.
    Add TextStyle Normal 'Segoe UI' 9
    Add TextStyle Big 'Segoe UI' 13 $null 1
    Add CheckBox DESKTOPICON '1'
    Add CheckBox STARTPROGRAM '1'
    function Dialog($d, $attr, $title, $text, $first, $default, $cancel) {
        Add Dialog $d 50 50 300 170 $attr "$name Setup" $first $default $cancel
        Add Control $d Icon Icon 14 14 36 36 6291459 $null app.ico
        Add Control $d Title Text 64 12 226 20 65539 $null "{\Big}$title"
        if ($text) { Add Control $d Text Text 64 38 226 46 65539 $null $text }
        Add Control $d Line Line 0 136 300 0 1
    }
    function Button($d, $c, $x, $text, $next) { Add Control $d $c PushButton $x 145 64 17 3 $null $text $next }
    function Check($d, $c, $y, $prop, $text, $next) { Add Control $d $c CheckBox 64 $y 226 14 3 $prop $text $next }

    Dialog WelcomeDlg 3 "$name $Version" 'This installs the program for you alone. It needs no administrator rights. If an older version is there, it is updated and your boards stay.' Install Install Cancel
    Check WelcomeDlg Desktop 92 DESKTOPICON 'Create a desktop icon' Install
    Button WelcomeDlg Install 152 '&Install' Cancel
    Button WelcomeDlg Cancel 222 'Cancel' Desktop
    Add ControlEvent WelcomeDlg Install EndDialog Return '1' 1
    Add ControlEvent WelcomeDlg Cancel EndDialog Exit '1' 1

    Dialog RepairDlg 3 "$name $Version" 'This version is already installed. You can repair it or uninstall it. Your boards stay in both cases.' Repair Repair Cancel
    Button RepairDlg Repair 82 '&Repair' Uninstall
    Button RepairDlg Uninstall 152 '&Uninstall' Cancel
    Button RepairDlg Cancel 222 'Cancel' Repair
    Add ControlEvent RepairDlg Repair ReinstallMode amus '1' 1
    Add ControlEvent RepairDlg Repair Reinstall ALL '1' 2
    Add ControlEvent RepairDlg Repair EndDialog Return '1' 3
    Add ControlEvent RepairDlg Uninstall '[REMOVING]' '1' '1' 1
    Add ControlEvent RepairDlg Uninstall Remove ALL '1' 2
    Add ControlEvent RepairDlg Uninstall EndDialog Return '1' 3
    Add ControlEvent RepairDlg Cancel EndDialog Exit '1' 1

    Dialog ProgressDlg 1 'One moment' $null Cancel Cancel Cancel
    Add Control ProgressDlg Action Text 64 38 226 20 65539
    Add Control ProgressDlg Bar ProgressBar 64 64 226 10 65537
    Button ProgressDlg Cancel 222 'Cancel'
    Add ControlEvent ProgressDlg Cancel EndDialog Exit '1' 1
    Add EventMapping ProgressDlg Action ActionText Text
    Add EventMapping ProgressDlg Bar SetProgress Progress

    Dialog DoneDlg 3 'Done' $null Close Close Close
    Add Control DoneDlg Installed Text 64 38 226 30 65539 $null "$name is installed. You find it in the start menu."
    Add Control DoneDlg Removed Text 64 38 226 30 65538 $null "$name is uninstalled. Your boards stay on this computer, in case you come back."
    Add Control DoneDlg WebView Hyperlink 64 64 226 30 65538 $null 'Pictures need the <a href="https://go.microsoft.com/fwlink/p/?LinkId=2124703">Microsoft Edge WebView2 Runtime</a>, which is missing on this computer. Texts work without it.'
    Check DoneDlg Start 100 STARTPROGRAM "Start $name" Close
    Button DoneDlg Close 222 '&Close' Start
    Add ControlCondition DoneDlg Installed Hide 'REMOVING'
    Add ControlCondition DoneDlg Removed Show 'REMOVING'
    Add ControlCondition DoneDlg Start Hide 'Installed'
    Add ControlCondition DoneDlg WebView Show 'NOT WEBVIEW AND NOT WEBVIEWUSER AND NOT REMOVING'
    Add ControlEvent DoneDlg Close DoAction StartProgram 'STARTPROGRAM AND NOT Installed' 1
    Add ControlEvent DoneDlg Close EndDialog Return '1' 2

    Dialog CancelledDlg 3 'Cancelled' 'Nothing has been changed.' Close Close Close
    Dialog FailedDlg 3 'That did not work' "Nothing has been changed. If $name is running, close it and try again." Close Close Close
    foreach ($d in 'CancelledDlg', 'FailedDlg') {
        Button $d Close 222 '&Close'
        Add ControlEvent $d Close EndDialog Exit '1' 1
    }

    # Windows opens the next two by their names.
    Dialog FilesInUse 19 'Still running' 'Please close this program, then choose "Try again". Everything on your boards is already saved.' Retry Retry Exit
    Add Control FilesInUse List ListBox 64 74 226 50 7 FileInUseProcess
    Button FilesInUse Retry 152 '&Try again' Exit
    Button FilesInUse Exit 222 'Cancel' Retry
    Add ControlEvent FilesInUse Retry EndDialog Retry '1' 1
    Add ControlEvent FilesInUse Exit EndDialog Exit '1' 1

    Add Dialog ErrorDlg 50 50 300 120 65539 "$name Setup" ErrorText
    Add Control ErrorDlg ErrorText Text 14 14 272 66 65539
    foreach ($b in ('Y', 'Yes', 'ErrorYes'), ('N', 'No', 'ErrorNo'), ('O', 'OK', 'ErrorOk'), ('R', 'Try again', 'ErrorRetry'), ('I', 'Ignore', 'ErrorIgnore'), ('A', 'Abort', 'ErrorAbort'), ('C', 'Cancel', 'ErrorCancel')) {
        Add Control ErrorDlg $b[0] PushButton 122 95 56 17 3 $null $b[1]
        Add ControlEvent ErrorDlg $b[0] EndDialog $b[2] '1' 1
    }

    Add _Streams files.cab (Get-Item "$tmp\files.cab")
    $sum = [__ComObject].InvokeMember('SummaryInformation', 'GetProperty', $null, $db, @(20))
    # 7: 64-bit and English, 14: needs Windows Installer 5, 15: packed and without administrator rights.
    $info = @{ 2 = 'Installation Database'; 3 = $name; 4 = 'xXPBSXx'; 5 = 'Installer'; 6 = "$name $Version"; 7 = 'x64;1033'; 9 = Guid; 14 = 500; 15 = 10; 18 = 'setup/msi.ps1'; 19 = 2 }
    foreach ($k in $info.Keys) { Set-Prop $sum 'Property' $k $info[$k] }
    [void](Call $sum 'Persist')
    [void](Call $db 'Commit')
} finally {
    foreach ($o in $sum, $db, $inst) { if ($o) { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($o) } }
    [GC]::Collect(); [GC]::WaitForPendingFinalizers()
    Remove-Item $tmp -Recurse -Force
}
