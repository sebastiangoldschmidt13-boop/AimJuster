# Runs cargo for AimJuster with MSYS2's MinGW binutils on PATH (with the GNU Rust toolchain the
# bundled dlltool may fail to start its assembler). Set CARGO_TARGET_DIR to build elsewhere.
# Usage: powershell -ExecutionPolicy Bypass -File scripts\cargo.ps1 test --release
$env:PATH = "$env:USERPROFILE\.cargo\bin;C:\msys64\mingw64\bin;$env:PATH"
Set-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
cargo @args 2>&1 | ForEach-Object { "$_" }
exit $LASTEXITCODE
