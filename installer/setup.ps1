# GTA 6 Lucia Nylon Mod - installer and uninstaller.
#
# Install.bat and Uninstall.bat start this script. It copies LuciaNylon.dll and
# the lace patterns into the mods folder of VODKA, of Larp More Better (LMB) or
# of both, or takes them out again. It needs no administrator rights and no
# internet, and changes nothing else on the PC: no registry, no settings of
# Windows, no settings of the runners.
#
# Every question comes before the first change. What is changed is noted for each
# runner by itself, and undone there if a later step fails.
param([ValidateSet('install', 'uninstall')][string]$Action = 'install')

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2

$Files = $PSScriptRoot
$Package = [IO.Path]::GetDirectoryName($Files)
$LogFile = [IO.Path]::Combine($Package, 'Install.log')
$Dll = 'LuciaNylon.dll'
$Data = 'LuciaNylon'
$Earlier = 'harisnya.dll' # this mod before its first release
# What is the player's: the settings with the presets, and the logs.
$Personal = @('LuciaNylon.ini', 'LuciaNylon.ini.bak', 'LuciaNylon.ini.new', 'LuciaNylon.log', 'LuciaNylon.old.log')
# None of these may run while files are copied.
$Programs = @('vodka', 'vodka-continued', 'larp', 'larp-launcher')
# The runners: the mods folder is beside one of Exes; Exe is for the player to read. Tested is what the mod was tried with.
$Vodka = [pscustomobject]@{ Id = 'vodka'; Name = 'VODKA'; Exe = 'vodka.exe or vodka-continued.exe'; Exes = @('vodka.exe', 'vodka-continued.exe'); Tested = 'VODKA 0.8.1 and Vodka Continued 1.1.3' }
$Lmb = [pscustomobject]@{ Id = 'lmb'; Name = 'Larp More Better (LMB)'; Exe = 'larp-launcher.exe'; Exes = @('larp-launcher.exe'); Tested = 'Larp More Better 0.9.1 and 0.8.1' }
$TestedCommit = 'da4549a76632' # VODKA 0.8.1, by the commit its files name
$TestedContinued = '1.1.3' # (confirmed by a player)
$TestedLmb = @('0.9.1', '0.8.1') # (0.8.1 has the older layout: confirmed by a player.)

$script:Version = '?'
$script:Changed = $false
$script:FirstLog = $true

# ---------------------------------------------------------------- the log

# (The user's name stays out of it: the log is sent with bug reports.)
function Hide-Name([string]$Text) {
    foreach ($pair in @(@($env:USERPROFILE, '%USERPROFILE%'), @($env:USERNAME, '<user>'))) {
        if ($pair[0] -and $pair[0].Length -gt 1) {
            $Text = [regex]::Replace($Text, [regex]::Escape($pair[0]), $pair[1].Replace('$', '$$'), 'IgnoreCase')
        }
    }
    $Text
}

function Write-Log([string]$Text) {
    try {
        if ($script:FirstLog) {
            $script:FirstLog = $false
            [IO.File]::AppendAllText($LogFile, "`r`n---- $([DateTime]::Now.ToString('yyyy-MM-dd HH:mm')) $Action`r`n")
        }
        [IO.File]::AppendAllText($LogFile, "$([DateTime]::Now.ToString('HH:mm:ss')) $(Hide-Name $Text)`r`n")
    } catch { } # (a folder that cannot be written to: then without a log)
}

# ---------------------------------------------------------------- the window

function Get-Wide { [Math]::Max(40, [Math]::Min([Console]::WindowWidth - 4, 100)) }

# Lines of at most $Wide, cut at blanks, or anywhere in a long path.
function Split-Text([string]$Text, [int]$Wide) {
    $lines = @()
    while ($Text.Length -gt $Wide) {
        $cut = $Text.LastIndexOf(' ', $Wide)
        if ($cut -lt $Wide / 2) { $cut = $Wide }
        $lines += $Text.Substring(0, $cut)
        $Text = $Text.Substring($cut).TrimStart()
    }
    $lines + $Text
}

function Say([string]$Text = '', [string]$Color = 'Gray', [int]$Indent = 0) {
    foreach ($line in @(Split-Text $Text ((Get-Wide) - $Indent))) {
        Write-Host ('  ' + ' ' * $Indent + $line) -ForegroundColor $Color
    }
}

function Show-Page([string]$Title) {
    Clear-Host
    $what = if ($Action -eq 'install') { 'Install' } else { 'Uninstall' }
    Write-Host ''
    Write-Host '  LUCIA NYLON' -ForegroundColor White -NoNewline
    Write-Host "   GTA 6 Lucia Nylon Mod $script:Version   $what" -ForegroundColor DarkCyan
    Write-Host ('  ' + '-' * (Get-Wide)) -ForegroundColor DarkGray
    Write-Host ''
    if ($Title) { Say $Title 'Cyan'; Say }
    Write-Log "[$Title]"
}

function Stop-Here { throw [OperationCanceledException]'stopped' }

# One of $Options (Text, Note, Value) with the arrow keys and Enter or by its
# number. Esc stops everything.
function Select-One($Options, [int]$Start = 0) {
    $Options = @($Options)
    $wide = Get-Wide
    $most = [Math]::Max(3, [Math]::Min(8, [int](([Console]::WindowHeight - 14) / 3)))
    $now = $Start; $first = 0; $typed = ''; $top = -1; $drawn = 0
    $cursor = $true
    try { $cursor = [Console]::CursorVisible; [Console]::CursorVisible = $false } catch { }
    try {
        while ($true) {
            if ($now -lt $first) { $first = $now }
            if ($now -ge $first + $most) { $first = $now - $most + 1 }
            $lines = @()
            if ($first -gt 0) { $lines += , @("      ... $first above", 'DarkGray') }
            for ($i = $first; $i -lt [Math]::Min($Options.Count, $first + $most); $i++) {
                $o = $Options[$i]
                $color = if ($i -eq $now) { 'White' } else { 'Gray' }
                $mark = if ($i -eq $now) { '>' } else { ' ' }
                $head = "$mark {0,2}  " -f ($i + 1)
                foreach ($part in @(Split-Text $o.Text ($wide - 8))) {
                    $lines += , @("  $head$part", $color)
                    $head = '      '
                }
                if ($o.Note) {
                    foreach ($part in @(Split-Text $o.Note ($wide - 8))) { $lines += , @("        $part", 'DarkGray') }
                }
            }
            $below = $Options.Count - $first - $most
            if ($below -gt 0) { $lines += , @("      ... $below below", 'DarkGray') }
            $lines += , @('', 'Gray')
            $hint = if ($script:Changed) { 'Up / Down and Enter, or type the number.' } else { 'Up / Down and Enter, or type the number. Esc stops: nothing has been changed.' }
            foreach ($part in @(Split-Text $hint $wide)) { $lines += , @("  $part", 'DarkGray') }
            if ($top -ge 0) { [Console]::SetCursorPosition(0, $top) }
            $width = [Console]::WindowWidth - 1
            foreach ($l in $lines) { Write-Host $l[0].PadRight($width).Substring(0, $width) -ForegroundColor $l[1] }
            for ($i = $lines.Count; $i -lt $drawn; $i++) { Write-Host (' ' * $width) }
            $drawn = [Math]::Max($drawn, $lines.Count)
            $top = [Math]::Max(0, [Console]::CursorTop - $drawn)

            $key = [Console]::ReadKey($true)
            $letter = [string]$key.KeyChar
            $done = $false
            switch ($key.Key) {
                'UpArrow' { $now = ($now + $Options.Count - 1) % $Options.Count; $typed = '' }
                'DownArrow' { $now = ($now + 1) % $Options.Count; $typed = '' }
                'Home' { $now = 0 }
                'End' { $now = $Options.Count - 1 }
                'Escape' { Stop-Here }
                'Enter' { $done = $true }
                default {
                    if ($letter -match '^[0-9]$') {
                        $number = [int]($typed + $letter)
                        if ($number -lt 1 -or $number -gt $Options.Count) { $typed = ''; $number = [int]$letter }
                        if ($number -ge 1 -and $number -le $Options.Count) {
                            $now = $number - 1
                            $typed = [string]$number
                            # (With twelve choices a 1 may become a 12.)
                            $done = $number * 10 -gt $Options.Count
                        }
                    } elseif ($letter -match '^[a-z]$') {
                        for ($i = 0; $i -lt $Options.Count; $i++) {
                            if ($Options[$i].Key -and $Options[$i].Key -eq $letter) { $now = $i; $done = $true }
                        }
                    }
                }
            }
            if ($done) {
                Write-Log "  answer: $($Options[$now].Text)"
                return $Options[$now].Value
            }
        }
    } finally {
        try { [Console]::CursorVisible = $cursor } catch { }
    }
}

function New-Choice([string]$Text, $Value, [string]$Note = '', [string]$Key = '') {
    [pscustomobject]@{ Text = $Text; Value = $Value; Note = $Note; Key = $Key }
}

function Confirm-It([string]$Yes, [string]$No, [int]$Start = 0) {
    Select-One @((New-Choice $Yes $true '' 'y'), (New-Choice $No $false '' 'n')) $Start
}

# A line of text; Ctrl+V and the mouse paste.
function Read-Text([string]$Prompt) {
    Say $Prompt
    Say 'Enter takes it. Esc stops: nothing has been changed.' 'DarkGray'
    Say
    Write-Host '  > ' -NoNewline -ForegroundColor Cyan
    $text = ''
    while ($true) {
        $key = [Console]::ReadKey($true)
        $add = ''
        if ($key.Key -eq 'Escape') { Stop-Here }
        elseif ($key.Key -eq 'Enter') { if ($text.Trim()) { Write-Host ''; return $text.Trim() } }
        elseif ($key.Key -eq 'Backspace') { if ($text) { $text = $text.Substring(0, $text.Length - 1); Write-Host "`b `b" -NoNewline } }
        elseif ([int]$key.KeyChar -eq 22) {
            try {
                Add-Type -AssemblyName System.Windows.Forms
                $add = ([Windows.Forms.Clipboard]::GetText() -split "[`r`n]")[0]
            } catch { }
        } elseif (-not [char]::IsControl($key.KeyChar)) { $add = [string]$key.KeyChar }
        if ($add) { $text += $add; Write-Host $add -NoNewline -ForegroundColor White }
    }
}

function Wait-End {
    Say
    Say 'Press any key to close this window.' 'DarkGray'
    try {
        while ([Console]::KeyAvailable) { [void][Console]::ReadKey($true) }
        [void][Console]::ReadKey($true)
    } catch { }
}

# ---------------------------------------------------------------- files

function Get-Bytes([string]$Path) {
    # (Also a file that a program has open.)
    $f = New-Object IO.FileStream($Path, 'Open', 'Read', ([IO.FileShare]'ReadWrite, Delete'))
    try {
        $bytes = New-Object byte[] $f.Length
        $at = 0
        while ($at -lt $bytes.Length) {
            $n = $f.Read($bytes, $at, $bytes.Length - $at)
            if ($n -eq 0) { throw [IO.EndOfStreamException]"$Path is cut short" }
            $at += $n
        }
        , $bytes
    } finally { $f.Dispose() }
}

function Get-Hash([string]$Path) {
    $sha = [Security.Cryptography.SHA256]::Create()
    try { [BitConverter]::ToString($sha.ComputeHash((Get-Bytes $Path))).Replace('-', '').ToLower() } finally { $sha.Dispose() }
}

# What stands in a file behind a mark, up to a semicolon.
function Get-Marked([string]$Path, [string]$Mark) {
    $text = [Text.Encoding]::GetEncoding(28591).GetString((Get-Bytes $Path))
    $m = [regex]::Match($text, [regex]::Escape($Mark) + '([!-:<-~]{1,60});')
    if ($m.Success) { $m.Groups[1].Value } else { $null }
}

function Join([string]$A, [string]$B) { [IO.Path]::Combine($A, $B) }

function Test-Busy([string]$Path) {
    if (-not [IO.File]::Exists($Path)) { return $false }
    try { ([IO.File]::Open($Path, 'Open', 'Read', 'None')).Dispose(); $false }
    catch [IO.IOException] { $true }
    catch { $false }
}

# ---- changes that can be undone

$script:Undo = New-Object Collections.Generic.List[object]

function New-Folder([string]$Path) {
    if ([IO.Directory]::Exists($Path)) { return }
    New-Folder ([IO.Path]::GetDirectoryName($Path))
    [void][IO.Directory]::CreateDirectory($Path)
    $script:Undo.Add(@('folder', $Path))
}

function Move-Noted([string]$From, [string]$To) {
    New-Folder ([IO.Path]::GetDirectoryName($To))
    [IO.File]::Move($From, $To)
    $script:Undo.Add(@('moved', $From, $To))
    Write-Log "  moved $From -> $To"
}

function Copy-Checked([string]$From, [string]$To) {
    New-Folder ([IO.Path]::GetDirectoryName($To))
    $script:Undo.Add(@('new', $To))
    # (By its bytes: Windows' mark of a downloaded file stays behind.)
    [IO.File]::WriteAllBytes($To, (Get-Bytes $From))
    if ((Get-Hash $From) -ne (Get-Hash $To)) { throw [IO.InvalidDataException]"$To is not what was copied" }
    Write-Log "  copied $To"
}

# Takes everything back; what could not be.
function Undo-All {
    $left = @()
    for ($i = $script:Undo.Count - 1; $i -ge 0; $i--) {
        $u = $script:Undo[$i]
        try {
            switch ($u[0]) {
                'new' { [IO.File]::Delete($u[1]) }
                'moved' { [IO.File]::Move($u[2], $u[1]) }
                'folder' { if (@([IO.Directory]::GetFileSystemEntries($u[1])).Count -eq 0) { [IO.Directory]::Delete($u[1]) } }
            }
            Write-Log "  undone: $($u -join ' ')"
        } catch {
            $left += $u[-1]
            Write-Log "  NOT undone: $($u -join ' '): $($_.Exception.Message)"
        }
    }
    $script:Undo.Clear()
    $left
}

# ---------------------------------------------------------------- the runners

# The usual places of vodka.exe and vodka-continued.exe. Not the whole disk: below the folders named
# here it goes only into folders with a likely name.
function Find-Vodka([int]$Seconds = 8) {
    $found = New-Object 'Collections.Generic.HashSet[string]' ([StringComparer]::OrdinalIgnoreCase)
    $seen = New-Object 'Collections.Generic.HashSet[string]' ([StringComparer]::OrdinalIgnoreCase)
    $look = New-Object Collections.Generic.Queue[object]
    # (VODKA's own setup program installs there; VI Vehicle Workshop keeps one in each of its drives.)
    $look.Enqueue(@((Join $env:LOCALAPPDATA 'VODKA'), 0))
    $look.Enqueue(@((Join $env:LOCALAPPDATA 'VI-Vehicle-Workshop'), 0))
    foreach ($d in 'Vodka Continued', 'Vodka-Continued', 'VodkaContinued') { $look.Enqueue(@((Join $env:LOCALAPPDATA $d), 0)) }
    if ($env:LUCIA_NYLON_SEARCH) {
        # (For the tests: beside those two only there.)
        foreach ($d in $env:LUCIA_NYLON_SEARCH -split ';') { $look.Enqueue(@($d, 0)) }
    } else {
        foreach ($p in @(Get-Process -Name 'vodka', 'vodka-continued' -ErrorAction SilentlyContinue)) {
            try { if ($p.Path) { [void]$found.Add($p.Path) } } catch { }
        }
        # (Read only: where a setup program says it installed VODKA.)
        foreach ($key in 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*', 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*') {
            foreach ($e in @(Get-ItemProperty -Path $key -ErrorAction SilentlyContinue)) {
                $name = $e.PSObject.Properties['DisplayName']
                $at = $e.PSObject.Properties['InstallLocation']
                if ($name -and $at -and "$($name.Value)" -match 'vodka') {
                    $dir = "$($at.Value)".Trim('"', ' ')
                    if ($dir) { $look.Enqueue(@($dir, 0)) }
                }
            }
        }
        foreach ($d in (Join $env:LOCALAPPDATA 'Programs'), (Join $env:USERPROFILE 'Games'), (Join $env:USERPROFILE 'Desktop'),
            (Join $env:USERPROFILE 'Downloads'), (Join $env:USERPROFILE 'Documents'), $env:USERPROFILE) { $look.Enqueue(@($d, 0)) }
        foreach ($d in [IO.DriveInfo]::GetDrives()) {
            if ($d.DriveType -eq 'Fixed' -and $d.IsReady) { $look.Enqueue(@($d.RootDirectory.FullName, 0)) }
        }
    }
    $good = 'vodka|larp|gta|grand.?theft|games?$|^sources?$|^target$|^release$|runner|xbox|emulat|^bin$|^drives$|\.vi$|launcher|program'
    $never = '^(windows|\$.*|system volume information|windowsapps|node_modules|\.git|\.cargo|\.rustup|deps|incremental|\.fingerprint|mods|perflogs|recovery|msocache|appdata|programdata|microsoft.*|steamapps)$'
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $n = 0
    while ($look.Count -gt 0 -and $clock.Elapsed.TotalSeconds -lt $Seconds) {
        $next = $look.Dequeue()
        $dir = [string]$next[0]; $deep = [int]$next[1]
        if (-not $seen.Add($dir.TrimEnd('\'))) { continue }
        if (++$n % 200 -eq 0) {
            while ([Console]::KeyAvailable) { if ([Console]::ReadKey($true).Key -eq 'Escape') { Stop-Here } }
        }
        try {
            foreach ($name in $Vodka.Exes) {
                $exe = Join $dir $name
                if ([IO.File]::Exists($exe)) { [void]$found.Add($exe) }
            }
            if ($deep -ge 10) { continue }
            foreach ($sub in [IO.Directory]::GetDirectories($dir)) {
                $name = [IO.Path]::GetFileName($sub)
                if ($name -match $never -or $name -notmatch $good) { continue }
                if ([IO.File]::GetAttributes($sub) -band [IO.FileAttributes]::ReparsePoint) { continue }
                $look.Enqueue(@($sub, ($deep + 1)))
            }
        } catch { } # (a folder that is not there, or may not be read)
    }
    Write-Log "  looked into $n folders in $([int]$clock.Elapsed.TotalSeconds) s: $($found.Count) found"
    @($found | Where-Object { [IO.File]::Exists($_) })
}

# LMB is always in the same folder; a running one tells where it is itself.
function Find-Lmb {
    $found = @(Join $env:LOCALAPPDATA "larp-more-better\$($Lmb.Exe)")
    if (-not $env:LUCIA_NYLON_SEARCH) {
        foreach ($p in @(Get-Process -Name 'larp-launcher' -ErrorAction SilentlyContinue)) {
            try { if ($p.Path -and $found -notcontains $p.Path) { $found += $p.Path } } catch { }
        }
    }
    @($found | Where-Object { [IO.File]::Exists($_) })
}

# What is known of a copy of a runner.
function Get-Runner($Kind, [string]$Exe) {
    $dir = [IO.Path]::GetDirectoryName($Exe)
    $mods = Join $dir 'mods'
    $count = 0
    $last = [DateTime]::MinValue
    $look = @($dir)
    if ([IO.Directory]::Exists($mods)) {
        $look += $mods
        try {
            $count = @([IO.Directory]::GetFiles($mods) | Where-Object { $_ -match '\.(dll|asi)$' }).Count
            $look += @([IO.Directory]::GetDirectories($mods))
        } catch { }
    }
    # (What a run of the game writes.)
    foreach ($d in $look) {
        try {
            foreach ($f in [IO.Directory]::GetFiles($d)) {
                if ($f -match '\.(log|state|status\.json)$') {
                    $t = [IO.File]::GetLastWriteTime($f)
                    if ($t -gt $last) { $last = $t }
                }
            }
        } catch { }
    }
    [pscustomobject]@{
        Kind = $Kind; Exe = $Exe; Dir = $dir; Mods = $mods; Count = $count; Last = $last
        Has = [IO.File]::Exists((Join $mods $Dll)) -or [IO.Directory]::Exists((Join $mods $Data))
        # (Names of copies, and folders with a date.)
        Spare = $dir -match '(?i)back.?up|\bbak\b|(^|[\\ _.-])(old|orig|original|copy|previous)([\\ _.()-]|$)|(?<![0-9a-f])(19|20)\d\d-?[01]\d-?[0-3]\d(?![0-9a-f])'
    }
}

function Get-RunnerChoice($Runner) {
    $note = if ($Runner.Count) { "$($Runner.Count) mod$(if ($Runner.Count -gt 1) { 's' })" } else { 'no mods yet' }
    if ($Runner.Last -gt [DateTime]::MinValue) { $note += ", last used $($Runner.Last.ToString('yyyy-MM-dd HH:mm'))" }
    if ($Runner.Has) { $note += ', Lucia Nylon is in it' }
    if ($Runner.Spare) { $note += ', by its name a backup' }
    New-Choice $Runner.Exe $Runner $note
}

# A file window or a typed path; $null goes back.
function Select-OwnRunner($Kind) {
    while ($true) {
        Show-Page "Choose $($Kind.Exe) yourself"
        if ($Kind.Id -eq 'vodka') { Say 'It is the program of the VODKA runner, not the game and not the launcher.' }
        else { Say 'It is the launcher of Larp More Better, not larp.exe and not the game.' }
        Say
        $how = Select-One @((New-Choice 'Open a file window' 'window'), (New-Choice 'Type or paste the path' 'type'), (New-Choice 'Back' 'back'))
        if ($how -eq 'back') { return $null }
        $path = ''
        if ($how -eq 'type') {
            Say
            $path = (Read-Text "The path of $($Kind.Exe), or of the folder it is in:").Trim('"', "'", ' ')
        } else {
            try {
                Add-Type -AssemblyName System.Windows.Forms
                $owner = New-Object Windows.Forms.Form -Property @{ TopMost = $true }
                $window = New-Object Windows.Forms.OpenFileDialog -Property @{ Title = "Lucia Nylon: choose $($Kind.Exe)"; Filter = "$($Kind.Name)|$($Kind.Exes -join ';')"; CheckFileExists = $true }
                try { if ($window.ShowDialog($owner) -eq 'OK') { $path = $window.FileName } } finally { $window.Dispose(); $owner.Dispose() }
            } catch {
                Write-Log "  file window: $($_.Exception.Message)"
                Say 'Windows did not open a file window. Please type or paste the path.' 'Yellow'
                Start-Sleep -Seconds 2
            }
            if (-not $path) { continue }
        }
        $wrong = "There is no $($Kind.Exe) there:"
        try {
            $path = [IO.Path]::GetFullPath($path)
            if ([IO.Directory]::Exists($path)) {
                $in = $path
                $path = @($Kind.Exes | ForEach-Object { Join $in $_ } | Where-Object { [IO.File]::Exists($_) }) + (Join $in $Kind.Exes[0]) | Select-Object -First 1
            }
            if ([IO.File]::Exists($path)) {
                if ($Kind.Exes -notcontains [IO.Path]::GetFileName($path)) { $wrong = "That is another file. Expected was $($Kind.Exe), not:" }
                elseif (-not (Test-Program $path)) { $wrong = "This file has the right name, but it is not a program. Expected was the real $($Kind.Exe), not:" }
                else {
                    Write-Log "  chosen: $path"
                    return Get-Runner $Kind $path
                }
            }
        } catch { }
        Write-Log "  not $($Kind.Exe): $path"
        Say
        Say $wrong 'Yellow'
        Say $path 'Yellow'
        Say
        if (-not (Confirm-It 'Try again' 'Stop, change nothing')) { Stop-Here }
    }
}

# Every program of Windows begins with MZ.
function Test-Program([string]$Path) {
    $f = New-Object IO.FileStream($Path, 'Open', 'Read', ([IO.FileShare]'ReadWrite, Delete'))
    try { $f.ReadByte() -eq 0x4D -and $f.ReadByte() -eq 0x5A } finally { $f.Dispose() }
}

# The copy of a runner to work on. $null: go on without this runner, which is
# offered only when there is another one ($Other).
function Select-Runner($Kind, [bool]$Other, [scriptblock]$Only = { $true }) {
    Show-Page "Looking for $($Kind.Name)"
    Say "Looking for $($Kind.Exe) in the usual places..."
    $paths = if ($Kind.Id -eq 'vodka') { Find-Vodka } else { Find-Lmb }
    $all = @($paths | ForEach-Object { Get-Runner $Kind $_ } | Where-Object $Only |
            Sort-Object Spare, @{ e = 'Last'; Descending = $true }, Exe)
    while ($true) {
        if ($all.Count -gt 1) {
            Show-Page $(if ($Action -eq 'install') { "Which $($Kind.Name) do you play with?" } else { "Remove it from which $($Kind.Name)?" })
            Say "There are $($all.Count). Pick the one you start the game with."
        } elseif ($all.Count) {
            Show-Page "$($Kind.Name) was found"
            Say 'Is this the right one?'
        } else {
            Show-Page "$($Kind.Name) was not found"
            if ($Action -eq 'install') { Say "There is no $($Kind.Exe) in the usual places." 'Yellow' }
            else { Say "No $($Kind.Name) with Lucia Nylon is in the usual places." 'Yellow' }
        }
        Say
        $choices = @($all | ForEach-Object { Get-RunnerChoice $_ })
        $choices += New-Choice "Choose $($Kind.Exe) myself" 'own'
        if ($Other) { $choices += New-Choice "Go on without $($Kind.Name)" 'without' }
        $answer = Select-One $choices
        if ($answer -is [string]) {
            if ($answer -eq 'without') { return $null }
            $answer = Select-OwnRunner $Kind
            if (-not $answer) { continue }
        }
        return $answer
    }
}

# What runs of VODKA and LMB. (One without a path that holds next to no memory
# is what is left of a game that ended.)
function Get-Running {
    foreach ($p in @(Get-Process -Name $Programs -ErrorAction SilentlyContinue)) {
        $path = $null
        try { $path = $p.Path } catch { }
        if ($path -or $p.WorkingSet64 -gt 20MB) { [pscustomobject]@{ Name = "$($p.ProcessName).exe"; Path = $path } }
    }
}

function Wait-Closed($Runners) {
    $watched = @($Runners | ForEach-Object { (Join $_.Mods $Dll), (Join $_.Mods $Earlier) })
    $said = $null
    while ($true) {
        $running = @(Get-Running)
        $busy = @($watched | Where-Object { Test-Busy $_ })
        if (-not $running.Count -and -not $busy.Count) { return }
        $now = (@($running | ForEach-Object { "$($_.Name) $($_.Path)" }) + $busy) -join '|'
        if ($now -ne $said) {
            $said = $now
            Show-Page 'Please close this first'
            if ($running.Count) {
                Say 'Nothing is copied or removed while one of these runs. Save your game, then close:' 'Yellow'
                foreach ($r in $running) {
                    Say $r.Name 'White' 2
                    if ($r.Path) { Say $r.Path 'DarkGray' 4 }
                }
            } else {
                Say 'A program still uses this file:' 'Yellow'
                foreach ($b in $busy) { Say $b 'Yellow' 2 }
                Say 'Close the game, and any program that has the file open.'
            }
            Say
            Say 'Waiting... This window goes on by itself when it is closed.'
            Say 'Esc stops: nothing has been changed.' 'DarkGray'
            Write-Log "  waiting: $now"
        }
        for ($i = 0; $i -lt 10; $i++) {
            while ([Console]::KeyAvailable) { if ([Console]::ReadKey($true).Key -eq 'Escape') { Stop-Here } }
            Start-Sleep -Milliseconds 100
        }
    }
}

# The game may have been started since: then this runner is left alone.
function Assert-Closed($Runner) {
    $running = @(Get-Running)
    if ($running.Count) { throw [ApplicationException]"$($running[0].Name) was started in the meantime. Close it, then run this again." }
}

# What is known of the runner's version: is it one the mod was tested with?
function Get-Doubt($Runner) {
    $tested = "The mod was tested with $($Runner.Kind.Tested)."
    if ($Runner.Kind.Id -eq 'lmb') {
        $version = $null
        $note = Join $Runner.Dir 'installed-version.txt'
        if ([IO.File]::Exists($note)) { $version = [IO.File]::ReadAllText($note).Trim() }
        Write-Log "  runner: $($Runner.Exe), version $version"
        # (The older layout has no runtime beside its launcher.)
        if ($TestedLmb -contains $version) { return $null }
        $runtime = @('larp_runtime.dll', 'larp_runtime_znver5.dll', 'native_vi_runtime.dll', 'native_vi_runtime_znver5.dll') | Where-Object { [IO.File]::Exists((Join $Runner.Dir $_)) }
        if (-not $runtime) { return "$tested This folder has no larp_runtime.dll: it may belong to another runner." }
        if ($version) { return "$tested This one is version $version." }
        return "$tested This one does not say which version it is."
    }
    if ([IO.Path]::GetFileName($Runner.Exe) -eq 'vodka-continued.exe') {
        # (Only a version it says itself, and another one, is a reason to ask.)
        $version = $null
        try { $version = [regex]::Match("$([Diagnostics.FileVersionInfo]::GetVersionInfo($Runner.Exe).ProductVersion)", '^\d+\.\d+\.\d+').Value } catch { }
        Write-Log "  runner: $($Runner.Exe), version '$version'"
        if (-not $version -or $version -eq '0.0.0' -or $version -eq $TestedContinued) { return $null }
        return "$tested This one is version $version."
    }
    $build = Get-Marked $Runner.Exe 'VODKA-BUILD-ID:'
    $commit = "$build"
    if ($build -eq 'dev') {
        # (Built on this PC: its launcher notes what from.)
        $dir = $Runner.Dir
        for ($i = 0; $i -lt 4 -and $dir; $i++) {
            $note = Join $dir '.launcher-source'
            if ([IO.File]::Exists($note)) {
                $m = [regex]::Match([IO.File]::ReadAllText($note), '(?m)^built=([0-9a-f]{12,40})\s*$')
                if ($m.Success) { $commit = $m.Groups[1].Value }
                break
            }
            $dir = [IO.Path]::GetDirectoryName($dir)
        }
    }
    Write-Log "  runner: $($Runner.Exe), build $build, source $commit"
    if ($commit.StartsWith($TestedCommit)) { return $null }
    if ($build) { return "$tested This one is another version (build $commit)." }
    "$tested This file does not say which version it is."
}

# True: go on with this runner. False: go on without it. Esc and Stop end it all.
function Confirm-Doubt([string]$Yes, [bool]$Other, $Kind) {
    if (-not $Other) {
        if (Confirm-It $Yes 'Stop, change nothing' 1) { return $true }
        Stop-Here
    }
    Confirm-It $Yes "Go on without $($Kind.Name)" 1
}

# ---------------------------------------------------------------- both ways

# The runners to work on, by the menu.
function Select-Kinds {
    switch (Select-One @((New-Choice 'VODKA' 1), (New-Choice 'Larp More Better (LMB)' 2), (New-Choice 'Both' 3))) {
        1 { $Vodka }
        2 { $Lmb }
        3 { $Vodka; $Lmb }
    }
}

function New-Result($Kind, [string]$State, [string]$Text, [string]$Path = '', [string[]]$More = @()) {
    Write-Log "$($Kind.Name): $State. $Text $Path $($More -join ' ')"
    [pscustomobject]@{ Kind = $Kind; State = $State; Text = $Text; Path = $Path; More = $More }
}

# What went wrong with one runner, once its changes are taken back.
function New-Failure($Kind, $What, [string]$Path) {
    $changed = $script:Undo.Count -gt 0
    $left = @(Undo-All)
    $said = $What.Exception
    while ($said.InnerException) { $said = $said.InnerException }
    Write-Log "ERROR $($said.GetType().Name): $($said.Message)`r`n$($What.ScriptStackTrace)"
    $more = @()
    if ($left.Count) { $more += 'These files could not be put back. Close the game and look at them:'; $more += $left }
    elseif ($changed) { $more += 'What had been changed there was put back: it is as it was.' }
    else { $more += 'Nothing was changed there.' }
    if ($said -isnot [ApplicationException]) { $more += "Windows says: $($said.Message)" }
    New-Result $Kind 'FAILED' (Get-Advice $What.Exception) $Path $more
}

# The last page: every runner by itself. The exit code.
function Show-Results($Results) {
    $Results = @($Results)
    $bad = @($Results | Where-Object { $_.State -eq 'FAILED' })
    Show-Page $(if (-not $bad.Count) { 'Finished' } elseif ($bad.Count -eq $Results.Count) { 'That did not work' } else { 'One worked, one did not' })
    foreach ($r in $Results) {
        $color = switch ($r.State) { 'DONE' { 'Green' } 'FAILED' { 'Red' } default { 'Yellow' } }
        Say "$($r.Kind.Name): $($r.State)" $color
        Say $r.Text 'White' 2
        if ($r.Path) { Say $r.Path 'Gray' 2 }
        foreach ($m in $r.More) { Say $m 'DarkGray' 2 }
        Say
    }
    if ($bad.Count) { Say "Log: $LogFile" 'DarkGray'; Say; return 12 }
    10
}

# ---------------------------------------------------------------- install

function Get-Laces { @([IO.Directory]::GetFiles((Join $Files 'lace'), '*.dds') | ForEach-Object { [IO.Path]::GetFileName($_) } | Sort-Object) }

# What there is to do for one runner, and its questions. Nothing is changed here.
# $null: go on without it.
function Get-Plan($Runner, [bool]$Other, [string]$Stamp) {
    $kind = $Runner.Kind
    $doubt = Get-Doubt $Runner
    if ($doubt) {
        Show-Page "This $($kind.Name) was not tested"
        Say $doubt 'Yellow'
        Say $Runner.Exe 'White'
        Say
        Say 'It will probably work, or do nothing: what does not match is left as the game has it.'
        Say 'You can remove the mod at any time with Uninstall.bat.'
        Say
        if (-not (Confirm-Doubt 'Install it anyway' $Other $kind)) { return $null }
    }

    # What is there already.
    $target = Join $Runner.Mods $Dll
    $old = $null
    if ([IO.File]::Exists($target)) {
        $old = Get-Marked $target 'LUCIA-NYLON-VERSION:'
        if (-not $old) { $old = 'of an unknown version' }
        $newer = $false
        try { $newer = [version]$old -gt [version]$script:Version } catch { }
        if ($newer) {
            Show-Page 'A newer version is installed'
            Say "$($kind.Name) has Lucia Nylon $old. This package has the older $script:Version." 'Yellow'
            Say
            if (-not (Confirm-Doubt "Go back to $script:Version" $Other $kind)) { return $null }
        }
    }
    $earlierAt = Join $Runner.Mods $Earlier
    $moveEarlier = [IO.File]::Exists($earlierAt)
    $backup = Join (Join $Runner.Dir 'LuciaNylon-backup') $Stamp
    if ($moveEarlier) {
        Show-Page 'The earlier version of this mod is there'
        Say "$Earlier is this mod before its first release. Only one of the two can work." 'Yellow'
        Say
        Say 'It would be moved to this folder, not deleted:'
        Say $backup 'White'
        if ([IO.File]::Exists((Join $Runner.Mods 'harisnya\harisnya.ini')) -and -not [IO.File]::Exists((Join $Runner.Mods "$Data\LuciaNylon.ini"))) {
            Say
            Say 'Your settings and presets are taken over when the game starts. The folder mods\harisnya stays as it is.'
        }
        Say
        if (-not (Confirm-Doubt "Move $Earlier" $Other $kind)) { return $null }
    }

    $jobs = @([pscustomobject]@{ From = (Join $Files $Dll); To = $target; Name = $Dll })
    foreach ($name in Get-Laces) {
        $jobs += [pscustomobject]@{ From = (Join (Join $Files 'lace') $name); To = (Join $Runner.Mods "$Data\lace\$name"); Name = "$Data\lace\$name" }
    }
    $jobs = @($jobs | ForEach-Object {
            $state = 'new'
            if ([IO.File]::Exists($_.To)) { $state = if ((Get-Hash $_.From) -eq (Get-Hash $_.To)) { 'same' } else { 'replace' } }
            $_ | Add-Member State $state -PassThru
        })
    [pscustomobject]@{
        Runner = $Runner; Jobs = $jobs; Old = $old; Backup = $backup
        Earlier = $(if ($moveEarlier) { $earlierAt } else { $null })
        Settings = [IO.File]::Exists((Join $Runner.Mods "$Data\LuciaNylon.ini"))
    }
}

function Get-Verb($Plan) {
    if (-not $Plan.Old) { 'New install' }
    elseif ($Plan.Old -eq $script:Version) { "Version $($Plan.Old) again" }
    else { "Update from $($Plan.Old)" }
}

function Show-Plan($Plan, [string]$Stamp) {
    Say "$($Plan.Runner.Kind.Name): $((Get-Verb $Plan).ToLower())" 'Cyan'
    Say 'Into this folder:'
    Say $Plan.Runner.Mods 'White'
    $words = @{ new = 'new'; same = 'already there, the same'; replace = 'replaces the one there' }
    Say ('{0,-26} {1}' -f $Dll, $words[$Plan.Jobs[0].State]) 'Gray' 2
    $laces = @($Plan.Jobs | Select-Object -Skip 1)
    $parts = foreach ($s in 'new', 'replace', 'same') {
        $n = @($laces | Where-Object { $_.State -eq $s }).Count
        if ($n) { "$n $(@{ new = 'new'; same = 'already there'; replace = 'replaced' }[$s])" }
    }
    Say ('{0,-26} {1}' -f "$Data\lace\", "$($laces.Count) files: $($parts -join ', ')") 'Gray' 2
    if ($Plan.Earlier) { Say ('{0,-26} {1}' -f $Earlier, 'is moved to the backup folder') 'Gray' 2 }
    if ($Plan.Earlier -or @($Plan.Jobs | Where-Object { $_.State -eq 'replace' }).Count) {
        Say "Replaced files are kept in LuciaNylon-backup\$Stamp, beside the mods folder." 'DarkGray' 2
    }
    if ($Plan.Settings) { Say 'Your settings, presets and own lace patterns stay as they are.' 'Green' 2 }
    Say
}

function Copy-Plan($Plan) {
    Assert-Closed $Plan.Runner
    $script:Changed = $true
    if ($Plan.Earlier) { Move-Noted $Plan.Earlier (Join $Plan.Backup $Earlier) }
    foreach ($j in $Plan.Jobs) {
        if ($j.State -eq 'same') { continue }
        if ($j.State -eq 'replace') { Move-Noted $j.To (Join $Plan.Backup $j.Name) }
        Copy-Checked $j.From $j.To
        Say "$($j.Name)" 'DarkGray' 2
    }
    foreach ($j in $Plan.Jobs) {
        if ((Get-Hash $j.From) -ne (Get-Hash $j.To)) { throw [IO.InvalidDataException]"$($j.To) is not what was copied" }
    }
    $script:Undo.Clear()
}

function Install-Mod {
    Show-Page 'Where do you want to install Lucia Nylon?'
    Say 'It puts sheer nylon on Lucia''s lace-top thigh-highs and fishnet tights, with a menu in the game (F1).' 'White'
    Say 'It copies one DLL and a folder with lace patterns into the mods folder of the runner you choose.'
    Say 'by majkremes, co-author Claude (AI)' 'DarkGray'
    Say
    $kinds = @(Select-Kinds)

    $runners = @()
    foreach ($kind in $kinds) {
        $r = Select-Runner $kind ($kinds.Count -gt 1 -and ($runners.Count -gt 0 -or $kind.Id -eq 'vodka'))
        if ($r) { $runners += $r }
    }
    Wait-Closed $runners

    # (A runner with a fault is noted, and the other goes on.)
    $stamp = [DateTime]::Now.ToString('yyyy-MM-dd_HHmmss')
    $results = @{}
    $plans = @()
    for ($i = 0; $i -lt $runners.Count; $i++) {
        $r = $runners[$i]
        $other = $plans.Count -gt 0 -or $i + 1 -lt $runners.Count
        try {
            $plan = Get-Plan $r $other $stamp
            if ($plan) { $plans += $plan }
        } catch [OperationCanceledException] { throw } catch { $results[$r.Kind.Id] = New-Failure $r.Kind $_ $r.Mods }
    }
    if ($plans.Count) {
        Show-Page 'Ready to install'
        foreach ($p in $plans) { Show-Plan $p $stamp }
        foreach ($r in $results.Values) { Say "$($r.Kind.Name) is left out: $($r.Text)" 'Yellow'; Say }
        if (-not (Confirm-It 'Yes, install' 'No, change nothing')) { Stop-Here }
        # (The game may have been started since.)
        Wait-Closed $runners
        Show-Page 'Installing'
        foreach ($p in $plans) {
            $kind = $p.Runner.Kind
            Say $kind.Name 'White'
            try {
                Copy-Plan $p
                $results[$kind.Id] = New-Result $kind 'DONE' "$(Get-Verb $p): Lucia Nylon $script:Version is in, all $($p.Jobs.Count) files were checked." $p.Runner.Mods
            } catch { $results[$kind.Id] = New-Failure $kind $_ $p.Runner.Mods }
        }
    }
    foreach ($kind in $kinds) {
        if (-not $results.ContainsKey($kind.Id)) { $results[$kind.Id] = New-Result $kind 'LEFT OUT' 'Nothing was changed there.' }
    }
    $code = Show-Results @($kinds | ForEach-Object { $results[$_.Id] })
    if (@($results.Values | Where-Object { $_.State -eq 'DONE' }).Count) {
        Say 'Now:' 'Cyan'
        Say '1. Start the game.'
        Say '2. Put on Lucia''s fishnet tights or the lace-top thigh-highs (README.txt says how to get them).'
        Say '3. Press F1 for the menu (or the key you set for it).'
        Say
        Say 'The first start may take a little longer. To remove the mod, run Uninstall.bat.' 'DarkGray'
    }
    $code
}

# ---------------------------------------------------------------- uninstall

# What there is to remove from one runner. Nothing is changed here.
function Get-Removal($Runner) {
    $folder = Join $Runner.Mods $Data
    $keep = $true
    $mine = @($Personal | Where-Object { [IO.File]::Exists((Join $folder $_)) })
    if ($mine.Count) {
        Show-Page "$($Runner.Kind.Name): your settings and presets"
        Say 'They are in LuciaNylon.ini. If you keep them, they are there again after the next install.'
        Say $folder 'White'
        Say
        $keep = Confirm-It 'Keep my settings, presets and logs' 'Remove them too'
    }
    $remove = @()
    $stay = @()
    if ([IO.File]::Exists((Join $Runner.Mods $Dll))) { $remove += $Dll }
    foreach ($name in $mine) { if ($keep) { $stay += "$Data\$name" } else { $remove += "$Data\$name" } }
    # (A pattern somebody changed or added is theirs.)
    $lace = Join $folder 'lace'
    $ours = @(Get-Laces)
    if ([IO.Directory]::Exists($lace)) {
        foreach ($at in [IO.Directory]::GetFiles($lace)) {
            $name = [IO.Path]::GetFileName($at)
            $same = $ours -contains $name -and (Get-Hash $at) -eq (Get-Hash (Join (Join $Files 'lace') $name))
            if ($same) { $remove += "$Data\lace\$name" } else { $stay += "$Data\lace\$name" }
        }
    }
    [pscustomobject]@{ Runner = $Runner; Folder = $folder; Lace = $lace; Remove = $remove; Stay = $stay }
}

function Show-Removal($Plan) {
    Say $Plan.Runner.Kind.Name 'Cyan'
    Say 'From this folder:'
    Say $Plan.Runner.Mods 'White'
    $laces = @($Plan.Remove | Where-Object { $_.StartsWith("$Data\lace\") })
    foreach ($name in $Plan.Remove) { if ($laces -notcontains $name) { Say "remove  $name" 'Gray' 2 } }
    if ($laces.Count) { Say "remove  $Data\lace\: the $($laces.Count) files of this package" 'Gray' 2 }
    foreach ($name in $Plan.Stay) { Say "keep    $name" 'Green' 2 }
    if (-not $Plan.Remove.Count) { Say 'There is nothing to remove.' 'Gray' 2 }
    Say
}

function Remove-Plan($Plan) {
    Assert-Closed $Plan.Runner
    $script:Changed = $true
    $more = @()
    # (Moved aside first: if one of them cannot be, all go back.)
    $aside = Join $Plan.Runner.Dir "LuciaNylon-removed-$([Guid]::NewGuid().ToString('N').Substring(0, 8))"
    foreach ($name in $Plan.Remove) { Move-Noted (Join $Plan.Runner.Mods $name) (Join $aside $name) }
    $script:Undo.Clear()
    try { if ([IO.Directory]::Exists($aside)) { [IO.Directory]::Delete($aside, $true) } } catch {
        Write-Log "  $aside is left: $($_.Exception.Message)"
        $more += 'It is out of the mods folder, but this folder could not be deleted. You can delete it yourself:'
        $more += $aside
    }
    foreach ($d in $Plan.Lace, $Plan.Folder) {
        try { if ([IO.Directory]::Exists($d) -and @([IO.Directory]::GetFileSystemEntries($d)).Count -eq 0) { [IO.Directory]::Delete($d) } }
        catch { Write-Log "  $d is left: $($_.Exception.Message)" }
    }
    if ($Plan.Stay.Count) { $more += "Kept: $($Plan.Stay.Count) files in $($Plan.Folder)" }
    $backups = Join $Plan.Runner.Dir 'LuciaNylon-backup'
    if ([IO.Directory]::Exists($backups)) { $more += "Files that an install replaced are still here, you can delete the folder: $backups" }
    $more
}

function Uninstall-Mod {
    Show-Page 'Where do you want to remove Lucia Nylon from?'
    $kinds = @(Select-Kinds)
    $runners = @()
    foreach ($kind in $kinds) {
        $r = Select-Runner $kind ($kinds.Count -gt 1 -and ($runners.Count -gt 0 -or $kind.Id -eq 'vodka')) { $_.Has }
        if ($r) { $runners += $r }
    }
    Wait-Closed $runners

    $results = @{}
    $plans = @()
    foreach ($r in $runners) {
        if (-not $r.Has) { $results[$r.Kind.Id] = New-Result $r.Kind 'NOT THERE' 'Lucia Nylon is not in it. Nothing was changed.' $r.Mods; continue }
        try { $plans += Get-Removal $r }
        catch [OperationCanceledException] { throw } catch { $results[$r.Kind.Id] = New-Failure $r.Kind $_ $r.Mods }
    }
    if ($plans.Count) {
        Show-Page 'Ready to remove'
        foreach ($p in $plans) { Show-Removal $p }
        if (@($plans | Where-Object { $_.Remove.Count }).Count) {
            if (-not (Confirm-It 'Yes, remove' 'No, change nothing')) { Stop-Here }
            Wait-Closed $runners
        }
        Show-Page 'Removing'
        foreach ($p in $plans) {
            $kind = $p.Runner.Kind
            if (-not $p.Remove.Count) { $results[$kind.Id] = New-Result $kind 'NOT THERE' 'There was nothing to remove.' $p.Runner.Mods; continue }
            try {
                $more = @(Remove-Plan $p)
                $results[$kind.Id] = New-Result $kind 'DONE' 'Lucia Nylon is removed. The game has its own look again at its next start.' $p.Runner.Mods $more
            } catch { $results[$kind.Id] = New-Failure $kind $_ $p.Runner.Mods }
        }
    }
    foreach ($kind in $kinds) {
        if (-not $results.ContainsKey($kind.Id)) { $results[$kind.Id] = New-Result $kind 'LEFT OUT' 'Nothing was changed there.' }
    }
    Show-Results @($kinds | ForEach-Object { $results[$_.Id] })
}

# ---------------------------------------------------------------- the start

# What to do about an error, in plain words.
function Get-Advice($Exception) {
    while ($Exception.InnerException) { $Exception = $Exception.InnerException }
    # (Our own words.)
    if ($Exception -is [ApplicationException]) { return $Exception.Message }
    $code = $Exception.HResult -band 0xFFFF
    if ($Exception -is [UnauthorizedAccessException]) {
        return 'Windows does not allow writing to that folder. Check that its files are not read-only and that your antivirus (Controlled folder access) does not block it, or move the runner to a folder of your own, such as C:\Games.'
    }
    if ($Exception -is [IO.IOException] -and $code -in 32, 33) { return 'A file is in use. Close the game and any program that has the mods folder open, then run this again.' }
    if ($Exception -is [IO.IOException] -and $code -in 39, 112) { return 'The disk is full. Free some space, then run this again.' }
    if ($Exception -is [IO.PathTooLongException]) { return 'The path of the folder is too long for Windows. Move the runner to a shorter one, such as C:\Games.' }
    if ($Exception -is [IO.InvalidDataException]) { return 'A copied file is not the same as in the package. Check the disk and your antivirus, extract the zip again and run this again.' }
    if ($Exception -is [IO.FileNotFoundException] -or $Exception -is [IO.DirectoryNotFoundException]) { return 'A file or folder is missing. Extract the whole zip again into a new folder and run this from there.' }
    'Restart the PC and run this again. If it happens again, send Install.log with a bug report.'
}

$exit = 10
try {
    try { [Console]::Title = 'Lucia Nylon' } catch { }
    $missing = @($Dll, 'lace') | Where-Object { -not (Test-Path -LiteralPath (Join $Files $_)) }
    if ($missing -or @(Get-Laces).Count -lt 10) {
        Show-Page 'Files are missing'
        Say 'Extract the whole zip first: right-click it and choose Extract All.' 'Yellow'
        Say 'Then run this again from the extracted folder. Nothing was changed.'
        $exit = 12
    } else {
        $script:Version = Get-Marked (Join $Files $Dll) 'LUCIA-NYLON-VERSION:'
        Write-Log "Lucia Nylon $script:Version, Windows $([Environment]::OSVersion.Version), PowerShell $($PSVersionTable.PSVersion)"
        $exit = if ($Action -eq 'install') { Install-Mod } else { Uninstall-Mod }
    }
} catch [OperationCanceledException] {
    Write-Log 'stopped by the user, nothing changed'
    Show-Page 'Stopped'
    Say 'Nothing was changed.' 'White'
    $exit = 11
} catch {
    $what = $_
    $left = @(Undo-All)
    Write-Log "ERROR $($what.Exception.GetType().Name): $($what.Exception.Message)`r`n$($what.ScriptStackTrace)"
    try {
        Show-Page 'That did not work'
        Say (Get-Advice $what.Exception) 'Yellow'
        Say
        if ($left.Count) {
            Say 'These files could not be put back. Close the game and look at them:' 'Red'
            foreach ($f in $left) { Say $f 'Red' 2 }
        } elseif ($script:Changed) { Say 'What had been changed was put back: everything is as it was.' 'White' }
        else { Say 'Nothing was changed.' 'White' }
        Say
        $said = $what.Exception
        while ($said.InnerException) { $said = $said.InnerException }
        Say "Windows says: $($said.Message)" 'DarkGray'
        Say "Log: $LogFile" 'DarkGray'
    } catch { }
    $exit = 12
}
Wait-End
exit $exit
