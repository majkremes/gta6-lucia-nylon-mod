# The release build: target\release\LuciaNylon.dll, without the builder's own
# paths in it, and the same bytes from the same source in any folder.
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$rustup = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
$flags = @('-Ctarget-feature=+crt-static', "--remap-path-prefix=$PSScriptRoot=lucia-nylon",
    "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$rustup=rustup",
    '-Clink-arg=/PDBALTPATH:LuciaNylon.pdb', '-Clink-arg=/Brepro')
# (Separated by 0x1F, so that a path may have spaces.)
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1F
try { cargo build --release --locked --lib } finally { Remove-Item Env:CARGO_ENCODED_RUSTFLAGS }
exit $LASTEXITCODE
