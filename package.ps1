# Makes dist\LuciaNylonMod-<version>.zip, the player's zip, and the source as
# LuciaNylonMod-<version>-source.zip, beside it and in it, and prints their hashes.
# The version and the names come from Cargo.toml.
# -NoBuild takes target\release\LuciaNylon.dll as it is.
param([switch]$NoBuild)
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
$root = $PSScriptRoot
if (-not $NoBuild) {
    & powershell -NoProfile -ExecutionPolicy Bypass -File "$root\build.ps1"
    if ($LASTEXITCODE -ne 0) { throw 'the build failed' }
}
$toml = [IO.File]::ReadAllText("$root\Cargo.toml")
$of = { param($pattern) [regex]::Match($toml, "(?m)^$pattern").Groups[1].Value }
$version = & $of 'version = "(.+?)"'
$author, $with = (& $of 'authors = \["(.+?)"\]') -split '", "'

# The files, by their place in the zip.
$utf8 = New-Object Text.UTF8Encoding $false
$files = [ordered]@{}
function Add-Text([string]$To, [string]$From) {
    $t = [IO.File]::ReadAllText("$root\$From").Replace('{VERSION}', $version).Replace('{AUTHOR}', $author).Replace('{WITH}', $with)
    $files[$To] = $utf8.GetBytes(($t -replace "`r?`n", "`r`n"))
}
Add-Text 'Install.bat' 'installer\Install.bat'
Add-Text 'Uninstall.bat' 'installer\Uninstall.bat'
Add-Text 'README.txt' 'installer\README.txt'
Add-Text 'LICENSE.txt' 'LICENSE'
Add-Text 'THIRD-PARTY.txt' 'THIRD-PARTY.md'
Add-Text 'files/setup.ps1' 'installer\setup.ps1'
$files['files/LuciaNylon.dll'] = [IO.File]::ReadAllBytes("$root\target\release\LuciaNylon.dll")
foreach ($f in [IO.Directory]::GetFiles("$root\lace", '*.dds') | Sort-Object) { $files['files/lace/' + [IO.Path]::GetFileName($f)] = [IO.File]::ReadAllBytes($f) }

# The source: all but what is built.
$source = [ordered]@{}
foreach ($f in Get-ChildItem -LiteralPath $root -Recurse -File -Force | Sort-Object FullName) {
    $name = $f.FullName.Substring($root.Length + 1).Replace('\', '/')
    if ($name -match '^(target|dist|\.git)/' -or $name -match '\.(log|pdb)$') { continue }
    $source["LuciaNylonMod-$version-source/$name"] = [IO.File]::ReadAllBytes($f.FullName)
}

# Nothing of the PC it was built on may be in either.
$latin = [Text.Encoding]::GetEncoding(28591)
$own = @($env:USERNAME, $env:USERPROFILE, $env:COMPUTERNAME, $root) | Where-Object { $_ -and $_.Length -gt 2 }
function Test-Private($In, [string[]]$Private) {
    foreach ($name in $In.Keys) {
        $text = $name + "`n" + $latin.GetString($In[$name])
        foreach ($p in $Private) {
            foreach ($as in $p, $p.Replace('\', '/'), $latin.GetString([Text.Encoding]::Unicode.GetBytes($p))) {
                if ($text.IndexOf($as, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "${name}: has '$p' in it" }
            }
        }
    }
}
Test-Private $files ($own + '\Users\', '/Users/', '.pdb"')
Test-Private $source $own

# The same zip from the same files: one date for all.
Add-Type -AssemblyName System.IO.Compression
$dist = [IO.Directory]::CreateDirectory("$root\dist").FullName
function Write-Zip([string]$To, $From) {
    $out = [IO.File]::Create($To)
    try {
        $archive = New-Object IO.Compression.ZipArchive($out, [IO.Compression.ZipArchiveMode]::Create)
        try {
            foreach ($name in $From.Keys) {
                $entry = $archive.CreateEntry($name, [IO.Compression.CompressionLevel]::Optimal)
                $entry.LastWriteTime = [DateTimeOffset]'2026-12-29T00:00:00Z'
                $s = $entry.Open()
                try { $s.Write($From[$name], 0, $From[$name].Length) } finally { $s.Dispose() }
            }
        } finally { $archive.Dispose() }
    } finally { $out.Dispose() }
}
$zips = "$dist\LuciaNylonMod-$version.zip", "$dist\LuciaNylonMod-$version-source.zip"
Write-Zip $zips[1] $source
$files[[IO.Path]::GetFileName($zips[1])] = [IO.File]::ReadAllBytes($zips[1])
Write-Zip $zips[0] $files

$sums = foreach ($f in $zips + "$root\target\release\LuciaNylon.dll") { "$((Get-FileHash -Algorithm SHA256 -LiteralPath $f).Hash.ToLower())  $([IO.Path]::GetFileName($f))" }
[IO.File]::WriteAllText("$dist\SHA256SUMS.txt", ($sums -join "`n") + "`n")
$sums
