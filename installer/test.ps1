# Tries the installer of the built zip as a player would: Install.bat and
# Uninstall.bat in a console of their own, by keys, in made-up folders under the
# temp folder, which are deleted afterwards. It never goes near a real runner.
#   powershell -ExecutionPolicy Bypass -File installer\test.ps1
# -Real also starts the finder on this PC as it is, and leaves it with Esc.
param([string]$Zip = '', [string]$Case = '', [string]$Room = '', [switch]$Real)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2
$root = [IO.Path]::GetDirectoryName($PSScriptRoot)
$utf8 = New-Object Text.UTF8Encoding $false

$cases = [ordered]@{}
# ---------------------------------------------------------------- the helpers

function Join([string]$A, [string]$B) { [IO.Path]::Combine($A, $B) }
function Put([string]$Path, [string]$Text) {
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($Path))
    [IO.File]::WriteAllText($Path, $Text, $utf8)
}
# Every file below a folder, by its hash.
function Get-State([string]$Dir) {
    $state = @{}
    if ([IO.Directory]::Exists($Dir)) {
        foreach ($f in [IO.Directory]::GetFiles($Dir, '*', 'AllDirectories')) { $state[$f.Substring($Dir.Length + 1)] = (Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash }
    }
    $state
}
function Assert([bool]$Is, [string]$What) { if (-not $Is) { throw "not so: $What" } }
function Assert-Same($Before, $After, [string]$What, [string]$But = '^$') {
    foreach ($k in $Before.Keys) { if ($k -notmatch $But) { Assert ($After.ContainsKey($k) -and $After[$k] -eq $Before[$k]) "$What`: $k is as it was" } }
    foreach ($k in $After.Keys) { if ($k -notmatch $But) { Assert $Before.ContainsKey($k) "$What`: $k is not new" } }
}
function New-Vodka([string]$Dir, [string]$Build = 'da4549a76632') { Put (Join $Dir 'vodka.exe') "MZ VODKA-BUILD-ID:$Build;"; $Dir }
function New-Lmb([string]$Version = '0.9.1') {
    $dir = Join $script:Local 'larp-more-better'
    Put (Join $dir 'larp-launcher.exe') 'MZ launcher'
    Put (Join $dir 'larp.exe') 'MZ title'
    Put (Join $dir 'larp_runtime.dll') 'MZ runtime'
    Put (Join $dir 'installed-version.txt') $Version
    Put (Join $dir 'lmb.toml') 'profile = "custom"'
    Put (Join $dir 'packs\data\a.txp') 'pack'
    $dir
}
# A mods folder that is in use: an older mod, its settings, logs, a pattern of the player's, another mod.
function Add-Used([string]$Dir, [string]$Version = '1.3.2') {
    Put (Join $Dir 'mods\LuciaNylon.dll') "MZ LUCIA-NYLON-VERSION:$Version;"
    Put (Join $Dir 'mods\LuciaNylon\LuciaNylon.ini') "[combfix]`r`nprofile = mine`r`n[profile.mine]`r`ncolor = #102030`r`n"
    Put (Join $Dir 'mods\LuciaNylon\LuciaNylon.ini.bak') 'before'
    Put (Join $Dir 'mods\LuciaNylon\LuciaNylon.log') 'log'
    Put (Join $Dir 'mods\LuciaNylon\LuciaNylon.old.log') 'old log'
    Put (Join $Dir 'mods\LuciaNylon\lace\My own.dds') 'mine'
    Put (Join $Dir 'mods\Other.dll') 'MZ other'
    Put (Join $Dir 'mods\Other\other.ini') 'x = 1'
}
function Assert-Installed([string]$Dir) {
    $mods = Join $Dir 'mods'
    $want = Get-State (Join $script:Package 'files\lace')
    Assert ($want.Count -eq 20) 'twenty lace files in the package'
    $have = Get-State (Join $mods 'LuciaNylon\lace')
    foreach ($k in $want.Keys) { Assert ($have[$k] -eq $want[$k]) "$k is in $mods" }
    Assert ((Get-FileHash -LiteralPath (Join $mods 'LuciaNylon.dll')).Hash -eq (Get-FileHash -LiteralPath (Join $script:Package 'files\LuciaNylon.dll')).Hash) "the DLL is in $mods"
}

# ---- the console of the installer

function Start-It([string]$Bat = 'Install.bat') {
    $info = New-Object Diagnostics.ProcessStartInfo
    $info.FileName = Join $script:Package $Bat
    $info.UseShellExecute = $true
    $info.WindowStyle = 'Hidden'
    $script:Child = [Diagnostics.Process]::Start($info)
    $script:Attached = $false
    $clock = [Diagnostics.Stopwatch]::StartNew()
    [void][LuciaTest.Con]::FreeConsole()
    while (-not $script:Attached -and $clock.Elapsed.TotalSeconds -lt 15) {
        $script:Attached = [LuciaTest.Con]::AttachConsole($script:Child.Id)
        if (-not $script:Attached) { Start-Sleep -Milliseconds 100 }
    }
    Assert $script:Attached 'the console of the installer is there'
}
function Wait-Text([string]$Text, [int]$Seconds = 20) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $screen = ''
    while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
        $screen = [LuciaTest.Con]::Screen()
        if ($screen.Contains($Text)) {
            # (Until the page stands still: it is drawn line by line.)
            do { $was = $screen; Start-Sleep -Milliseconds 200; $screen = [LuciaTest.Con]::Screen() } while ($was -ne $screen -and $clock.Elapsed.TotalSeconds -lt $Seconds)
            $script:Seen += "---- $Text`r`n$screen`r`n"
            return $screen
        }
        Start-Sleep -Milliseconds 100
    }
    throw "'$Text' did not come. The screen:`r`n$screen"
}
function Send([string]$Keys) { [LuciaTest.Con]::Send($Keys) }
# The last page: its text, and what the .bat gave back.
function Wait-Finish([string]$Text, [int]$Code) {
    $screen = Wait-Text $Text
    [void](Wait-Text 'Press any key to close')
    Send ' '
    Assert ($script:Child.WaitForExit(15000)) 'the installer ended'
    Assert ($script:Child.ExitCode -eq $Code) "exit code $Code, not $($script:Child.ExitCode)"
    $screen
}
$esc = [string][char]27
$enter = [string][char]13

# ---------------------------------------------------------------- the cases

$cases['vodka: new install'] = {
    $v = New-Vodka (Join $Games 'VODKA')
    $l = New-Lmb; $was = Get-State $l
    Start-It
    $s = Wait-Text 'Where do you want to install Lucia Nylon?'
    foreach ($t in '1  VODKA', '2  Larp More Better (LMB)', '3  Both') { Assert ($s.Contains($t)) "the menu has '$t'" }
    Send '1'
    Assert ((Wait-Text 'VODKA was found').Contains('no mods yet')) 'the note'
    Send $enter
    Assert ((Wait-Text 'Ready to install').Contains('20 files: 20 new')) 'the plan'
    Assert (-not (Test-Path -LiteralPath (Join $v 'mods'))) 'nothing is copied before the answer'
    Send '1'
    Assert ((Wait-Finish 'VODKA: DONE' 0).Contains('New install')) 'said to be new'
    Assert-Installed $v
    Assert-Same $was (Get-State $l) 'LMB'
}
$cases['Vodka Continued: found, no question'] = {
    $v = Join $Games 'Vodka Continued'
    Put (Join $v 'vodka-continued.exe') 'MZ continued'
    Start-It; [void](Wait-Text 'Where do you want'); Send '1'
    Assert ((Wait-Text 'VODKA was found').Contains('vodka-continued.exe')) 'its exe is named'
    Send $enter
    [void](Wait-Text 'Ready to install'); Send '1'
    [void](Wait-Finish 'VODKA: DONE' 0)
    Assert-Installed $v
}
$cases['LMB: update keeps the settings'] = {
    $l = New-Lmb; Add-Used $l '1.4.2'; $was = Get-State $l
    $v = New-Vodka (Join $Games 'VODKA'); $wasV = Get-State $v
    Start-It; [void](Wait-Text 'Where do you want'); Send '2'
    Assert ((Wait-Text 'Larp More Better (LMB) was found').Contains('Lucia Nylon is in it')) 'the note'
    Send $enter
    $s = Wait-Text 'Ready to install'
    Assert ($s.Contains('update from 1.4.2') -and $s.Contains('replaces the one there') -and $s.Contains('stay as they are')) 'the plan'
    Send '1'
    Assert ((Wait-Finish 'Larp More Better (LMB): DONE' 0).Contains('Update from 1.4.2')) 'said to be an update'
    Assert-Installed $l
    Assert-Same $was (Get-State $l) 'LMB' '^mods\\LuciaNylon\.dll$|^LuciaNylon-backup\\|^mods\\LuciaNylon\\lace\\(?!My own)'
    Assert (@(Get-State (Join $l 'LuciaNylon-backup')).Count -eq 1) 'the old DLL is kept'
    Assert-Same $wasV (Get-State $v) 'VODKA'
}
$cases['both: odd folder names'] = {
    $v = New-Vodka (Join $script:Local 'VI-Vehicle-Workshop\drives\0123456789abcdef.vi\bin'); Add-Used $v '1.5.0'
    $l = New-Lmb
    Start-It; [void](Wait-Text 'Where do you want'); Send '3'
    [void](Wait-Text 'VODKA was found'); Send $enter
    [void](Wait-Text 'Larp More Better (LMB) was found'); Send $enter
    $s = Wait-Text 'Ready to install'
    Assert ($s.Contains('VODKA: update from 1.5.0') -and $s.Contains('Larp More Better (LMB): new install')) 'the plan has both'
    Send '1'
    $s = Wait-Finish 'Larp More Better (LMB): DONE' 0
    Assert ($s.Contains('VODKA: DONE') -and $s.Contains('Update from 1.5.0') -and $s.Contains('New install')) 'each by itself'
    Assert-Installed $v; Assert-Installed $l
}
$cases['both: LMB missing'] = {
    $v = New-Vodka (Join $Games 'VODKA')
    Start-It; [void](Wait-Text 'Where do you want'); Send '3'
    [void](Wait-Text 'VODKA was found'); Send $enter
    Assert ((Wait-Text 'Larp More Better (LMB) was not found').Contains('Go on without')) 'the way on'
    Send '2'
    [void](Wait-Text 'Ready to install'); Send '1'
    Assert ((Wait-Finish 'VODKA: DONE' 0).Contains('Larp More Better (LMB): LEFT OUT')) 'LMB is named'
    Assert-Installed $v
}
$cases['both: VODKA fails, LMB does not'] = {
    $v = New-Vodka (Join $Games 'VODKA')
    Put (Join $v 'mods\LuciaNylon.dll') 'MZ LUCIA-NYLON-VERSION:1.3.2;'
    Put (Join $v 'mods\LuciaNylon') 'a file where the folder should be'
    $was = Get-State $v
    $l = New-Lmb
    Start-It; [void](Wait-Text 'Where do you want'); Send '3'
    [void](Wait-Text 'VODKA was found'); Send $enter
    [void](Wait-Text 'Larp More Better (LMB) was found'); Send $enter
    [void](Wait-Text 'Ready to install'); Send '1'
    $s = Wait-Finish 'VODKA: FAILED' 1
    Assert ($s.Contains('Larp More Better (LMB): DONE') -and $s.Contains('was put back')) 'each by itself'
    Assert-Same $was (Get-State $v) 'VODKA'
    Assert (-not (Test-Path -LiteralPath (Join $v 'LuciaNylon-backup'))) 'no backup folder is left'
    Assert-Installed $l
}
$cases['several VODKAs: a list'] = {
    $a = New-Vodka (Join $Games 'VODKA 1'); $b = New-Vodka (Join $Games 'VODKA 2')
    Put (Join $a 'vodka.log') 'x'
    [IO.File]::SetLastWriteTime((Join $a 'vodka.log'), [DateTime]'2026-12-01')
    $was = Get-State $a
    Start-It; [void](Wait-Text 'Where do you want'); Send '1'
    $s = Wait-Text 'Which VODKA do you play with?'
    Assert ($s.Contains('There are 2') -and $s.Contains('last used 2026-12-01')) 'the list'
    Send '2'
    [void](Wait-Text 'Ready to install'); Send '1'
    [void](Wait-Finish 'VODKA: DONE' 0)
    Assert-Installed $b
    Assert-Same $was (Get-State $a) 'the other VODKA'
}
$cases['wrong program picked'] = {
    $other = Join $Games 'Elsewhere'
    Put (Join $other 'larp.exe') 'MZ'
    Put (Join $other 'text\larp-launcher.exe') 'no program'
    Put (Join $other 'right\larp-launcher.exe') 'MZ'; Put (Join $other 'right\larp_runtime.dll') 'MZ'; Put (Join $other 'right\installed-version.txt') "0.9.1`r`n"
    Start-It; [void](Wait-Text 'Where do you want'); Send '2'
    [void](Wait-Text 'Larp More Better (LMB) was not found'); Send '1'
    foreach ($try in @((Join $other 'larp.exe'), 'Expected was larp-launcher.exe'), @((Join $other 'text\larp-launcher.exe'), 'it is not a program'), @($Games, 'There is no larp-launcher.exe there')) {
        [void](Wait-Text 'Choose larp-launcher.exe yourself'); Send '2'
        [void](Wait-Text 'or of the folder it is in'); Send "$($try[0])$enter"
        [void](Wait-Text $try[1]); Send '1'
    }
    [void](Wait-Text 'Choose larp-launcher.exe yourself'); Send '2'
    [void](Wait-Text 'or of the folder it is in'); Send "$(Join $other 'right')$enter"
    [void](Wait-Text 'Ready to install'); Send '1'
    [void](Wait-Finish 'Larp More Better (LMB): DONE' 0)
    Assert-Installed (Join $other 'right')
}
$cases['LMB 0.8.1: no question about its version'] = {
    $l = New-Lmb '0.8.1'; [IO.File]::Delete((Join $l 'larp_runtime.dll'))
    Start-It; [void](Wait-Text 'Where do you want'); Send '2'
    [void](Wait-Text 'was found'); Send $enter
    [void](Wait-Text 'Ready to install'); Send '1'
    [void](Wait-Finish 'Larp More Better (LMB): DONE' 0)
    Assert-Installed $l
}
$cases['another version: asks, Esc changes nothing'] = {
    $l = New-Lmb '0.9.9'; Add-Used $l '9.0.0'; $was = Get-State $l
    Start-It; [void](Wait-Text 'Where do you want'); Send '2'
    [void](Wait-Text 'was found'); Send $enter
    Assert ((Wait-Text 'was not tested').Contains('This one is version 0.9.9')) 'its version'
    Send '1'
    [void](Wait-Text 'A newer version is installed'); Send '1'
    [void](Wait-Text 'Ready to install'); Send $esc
    [void](Wait-Finish 'Nothing was changed.' 0)
    Assert-Same $was (Get-State $l) 'LMB'
}
$cases['uninstall: keep the settings'] = {
    $l = New-Lmb; Add-Used $l; $was = Get-State $l
    foreach ($f in Get-ChildItem -LiteralPath (Join $script:Package 'files\lace')) { [IO.File]::Copy($f.FullName, (Join $l "mods\LuciaNylon\lace\$($f.Name)")) }
    Start-It 'Uninstall.bat'; [void](Wait-Text 'Where do you want to remove Lucia Nylon from?'); Send '2'
    [void](Wait-Text 'was found'); Send $enter
    [void](Wait-Text 'your settings and presets'); Send '1'
    [void](Wait-Text 'Ready to remove'); Send '1'
    [void](Wait-Finish 'Larp More Better (LMB): DONE' 0)
    Assert (-not (Test-Path -LiteralPath (Join $l 'mods\LuciaNylon.dll'))) 'the DLL is gone'
    Assert-Same $was (Get-State $l) 'LMB' '^mods\\LuciaNylon\.dll$'
}
$cases['uninstall: both, without the settings'] = {
    $l = New-Lmb; $wasL = Get-State $l; Add-Used $l
    $v = New-Vodka (Join $Games 'VODKA'); $wasV = Get-State $v; Add-Used $v
    Start-It 'Uninstall.bat'; [void](Wait-Text 'Where do you want to remove'); Send '3'
    [void](Wait-Text 'VODKA was found'); Send $enter
    [void](Wait-Text 'Larp More Better (LMB) was found'); Send $enter
    [void](Wait-Text 'VODKA: your settings and presets'); Send '2'
    [void](Wait-Text 'Larp More Better (LMB): your settings and presets'); Send '2'
    [void](Wait-Text 'Ready to remove'); Send '1'
    Assert ((Wait-Finish 'Larp More Better (LMB): DONE' 0).Contains('VODKA: DONE')) 'both'
    foreach ($p in @($l, $wasL), @($v, $wasV)) {
        $now = Get-State $p[0]
        Assert $now.ContainsKey('mods\LuciaNylon\lace\My own.dds') 'the own pattern stays'
        Assert-Same $p[1] $now 'the runner' '^mods\\(Other|LuciaNylon\\lace\\My own)'
    }
}
# (Its programs are seen by every installer that runs, so it comes last, alone.)
$last = 'a runner is running'
$cases[$last] = {
    $v = New-Vodka (Join $Games 'VODKA')
    foreach ($name in 'larp-launcher', 'larp', 'vodka-continued', 'vodka') {
        $exe = Join $Room "running\$name.exe"
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($exe))
        Add-Type -TypeDefinition "class P_$($name.Replace('-', '_')) { static void Main() { System.Threading.Thread.Sleep(90000); } }" -OutputAssembly $exe -OutputType WindowsApplication
        $program = [Diagnostics.Process]::Start($exe)
        try {
            Start-It; [void](Wait-Text 'Where do you want'); Send '1'
            [void](Wait-Text 'VODKA was found'); Send $enter
            Assert ((Wait-Text 'Please close this first').Contains("$name.exe")) "$name.exe is named"
            Start-Sleep -Seconds 2
            Assert (-not $program.HasExited) "$name.exe still runs"
            Assert (-not (Test-Path -LiteralPath (Join $v 'mods'))) 'nothing is copied'
            if ($name -ne 'vodka') { Send $esc; [void](Wait-Finish 'Nothing was changed.' 0) }
        } finally { if (-not $program.HasExited) { $program.Kill(); $program.WaitForExit() } }
    }
    # (Closed: it goes on by itself.)
    [void](Wait-Text 'Ready to install'); Send '1'
    [void](Wait-Finish 'VODKA: DONE' 0)
    Assert-Installed $v
}
$onThisPc = 'the finder on this PC'
if ($Real -or $Case -eq $onThisPc) {
    $cases[$onThisPc] = {
        Remove-Item Env:LUCIA_NYLON_SEARCH
        $env:LOCALAPPDATA = $env:LUCIA_TEST_LOCAL
        foreach ($k in '1', '2') {
            Start-It; [void](Wait-Text 'Where do you want'); Send $k
            [void](Wait-Text 'myself'); Send $esc
            [void](Wait-Finish 'Nothing was changed.' 0)
        }
    }
}

# ---------------------------------------------------------------- one case, in a process of its own

if ($Case) {
    Add-Type -Namespace LuciaTest -Name Con -UsingNamespace System.Text -MemberDefinition @'
[DllImport("kernel32")] public static extern bool FreeConsole();
[DllImport("kernel32")] public static extern bool AttachConsole(int pid);
[DllImport("kernel32", CharSet = CharSet.Unicode)] static extern IntPtr CreateFileW(string n, uint a, uint s, IntPtr p, uint c, uint f, IntPtr t);
[DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
[StructLayout(LayoutKind.Sequential)] public struct Info { public short W, H, X, Y; public ushort A; public short L, T, R, B, MW, MH; }
[DllImport("kernel32")] static extern bool GetConsoleScreenBufferInfo(IntPtr h, out Info i);
[DllImport("kernel32", CharSet = CharSet.Unicode)] static extern bool ReadConsoleOutputCharacterW(IntPtr h, [Out] char[] b, uint n, uint at, out uint read);
[StructLayout(LayoutKind.Explicit, CharSet = CharSet.Unicode)] struct Rec {
  [FieldOffset(0)] public ushort Type; [FieldOffset(4)] public int Down; [FieldOffset(8)] public ushort Repeat;
  [FieldOffset(10)] public ushort Vk; [FieldOffset(12)] public ushort Scan; [FieldOffset(14)] public char C; [FieldOffset(16)] public uint State; }
[DllImport("kernel32", CharSet = CharSet.Unicode)] static extern bool WriteConsoleInputW(IntPtr h, Rec[] r, uint n, out uint done);
static IntPtr Open(string n) { return CreateFileW(n, 0xC0000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero); }
public static string Screen() {
  IntPtr h = Open("CONOUT$"); var all = new StringBuilder();
  try { Info i; if (!GetConsoleScreenBufferInfo(h, out i)) return "";
    for (int y = 0; y <= i.Y; y++) { var b = new char[i.W]; uint n; ReadConsoleOutputCharacterW(h, b, (uint)i.W, (uint)(y << 16), out n); all.Append(new string(b, 0, (int)n).TrimEnd()).Append("\r\n"); }
  } finally { CloseHandle(h); } return all.ToString(); }
public static void Send(string keys) {
  IntPtr h = Open("CONIN$");
  try { foreach (char c in keys) { var r = new Rec[2];
      for (int i = 0; i < 2; i++) { r[i].Type = 1; r[i].Down = 1 - i; r[i].Repeat = 1; r[i].C = c; r[i].Vk = (ushort)(c == 13 ? 13 : c == 27 ? 27 : c >= '0' && c <= '9' ? c : 0); }
      uint n; WriteConsoleInputW(h, r, 2, out n); }
  } finally { CloseHandle(h); } }
'@
    $script:Seen = ''
    $script:Child = $null
    $script:Package = Join $Room 'Letöltés (1) [új] & más!\LuciaNylonMod'
    $script:Local = Join $Room 'Ádám & Éva (x86)!\Local'
    $Games = Join $Room 'Játékok & más (2)! games'
    $env:LUCIA_TEST_LOCAL = $env:LOCALAPPDATA
    $env:LOCALAPPDATA = $script:Local
    $env:LUCIA_NYLON_SEARCH = $Games
    $said = 'ok'
    try {
        foreach ($d in $script:Local, $Games) { [void][IO.Directory]::CreateDirectory($d) }
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory($Zip, $script:Package)
        & $cases[$Case]
    } catch { $said = "FAILED: $($_.Exception.Message)`r`n$($_.ScriptStackTrace)" }
    finally {
        # (Only what this case started: the .bat, and the PowerShell below it.)
        if ($script:Child -and -not $script:Child.HasExited) { & taskkill.exe /T /F /PID $script:Child.Id 2>$null | Out-Null }
    }
    [IO.File]::WriteAllText((Join $Room 'seen.txt'), $script:Seen, $utf8)
    [IO.File]::WriteAllText((Join $Room 'result.txt'), $said, $utf8)
    exit 0
}

# ---------------------------------------------------------------- all of them

if (-not $Zip) {
    $version = [regex]::Match([IO.File]::ReadAllText((Join $root 'Cargo.toml')), '(?m)^version = "(.+?)"').Groups[1].Value
    $Zip = Join $root "dist\LuciaNylonMod-$version.zip"
}
$Zip = [IO.Path]::GetFullPath($Zip)
if (@(Get-Process -Name vodka, vodka-continued, larp, larp-launcher -ErrorAction SilentlyContinue).Count) { throw 'Close VODKA and LMB first: the installer waits while one of them runs.' }
$base = Join ([IO.Path]::GetTempPath()) "lucia-nylon-installer-$([Guid]::NewGuid().ToString('N').Substring(0, 8))"
[void][IO.Directory]::CreateDirectory($base)
$bad = 0
try {
    $wait = New-Object Collections.Generic.Queue[string]
    foreach ($c in $cases.Keys) { if ($c -ne $last) { $wait.Enqueue($c) } }
    $wait.Enqueue($last)
    $run = @{}
    $n = 0
    while ($wait.Count -or $run.Count) {
        while ($wait.Count -and $run.Count -lt 4 -and ($wait.Peek() -ne $last -or -not $run.Count)) {
            $c = $wait.Dequeue()
            $room = Join $base ([string]++$n)
            [void][IO.Directory]::CreateDirectory($room)
            $p = Start-Process powershell.exe -WindowStyle Hidden -PassThru -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`" -Zip `"$Zip`" -Case `"$c`" -Room `"$room`""
            [void]$p.Handle
            $run[$c] = @($p, $room)
        }
        foreach ($c in @($run.Keys)) {
            $p, $room = $run[$c]
            if (-not $p.HasExited) {
                if (([DateTime]::Now - $p.StartTime).TotalSeconds -lt 90) { continue }
                & taskkill.exe /T /F /PID $p.Id | Out-Null # (it hangs)
                $p.WaitForExit()
            }
            $run.Remove($c)
            $file = Join $room 'result.txt'
            $said = if ([IO.File]::Exists($file)) { [IO.File]::ReadAllText($file) } else { "FAILED: no result, exit code $($p.ExitCode)" }
            if ($said -ne 'ok') { $bad++ }
            Write-Output ('{0,-46} {1}' -f $c, $said)
            if ($env:LUCIA_TEST_SEEN -and [IO.File]::Exists((Join $room 'seen.txt'))) { [IO.File]::Copy((Join $room 'seen.txt'), (Join $env:LUCIA_TEST_SEEN "$($c -replace '[^\w ]', '').txt"), $true) }
        }
        Start-Sleep -Milliseconds 100
    }
} finally {
    for ($i = 0; $i -lt 20 -and [IO.Directory]::Exists($base); $i++) { try { [IO.Directory]::Delete($base, $true) } catch { Start-Sleep -Milliseconds 250 } }
    if ([IO.Directory]::Exists($base)) { Write-Output "NOT deleted: $base"; $bad++ }
}
Write-Output "$($n - $bad) of $n passed"
exit [int]($bad -gt 0)
