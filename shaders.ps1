# Compiles src\menu\shaders\glass.hlsl with the Windows SDK's fxc.
$ErrorActionPreference = 'Stop'
$fxc = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\fxc.exe" | Sort-Object FullName | Select-Object -Last 1
$at = Join-Path $PSScriptRoot 'src\menu\shaders'
foreach ($s in @(@('ROOT', 'rootsig_1_0'), @('vertex', 'vs_5_0'), @('first', 'ps_5_0'), @('second', 'ps_5_0'), @('blur', 'ps_5_0'), @('compose', 'ps_5_0'))) {
    $strip = if ($s[0] -eq 'ROOT') { @() } else { @('/Qstrip_debug', '/Qstrip_reflect') }
    & $fxc.FullName /nologo /O3 @strip /T $s[1] /E $s[0] /Fo "$at\$($s[0]).cso" "$at\glass.hlsl"
    if ($LASTEXITCODE -ne 0) { exit 1 }
}
