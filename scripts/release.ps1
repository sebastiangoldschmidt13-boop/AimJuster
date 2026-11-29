# Builds the release exe, runs every check, and puts AimJuster.exe (+ licence and readme) in dist\.
# Usage: powershell -ExecutionPolicy Bypass -File scripts\release.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$cargo = Join-Path $PSScriptRoot "cargo.ps1"
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $root "target" }

"== unit tests"
powershell -ExecutionPolicy Bypass -File $cargo test --release
if ($LASTEXITCODE -ne 0) { throw "unit tests failed" }

"== release build"
powershell -ExecutionPolicy Bypass -File $cargo build --release
if ($LASTEXITCODE -ne 0) { throw "build failed" }
$exe = Join-Path $env:CARGO_TARGET_DIR "release\aimjuster.exe"

"== end-to-end self-test"
& $exe --selftest | Out-String
if ($LASTEXITCODE -ne 0) { throw "self-test failed" }

"== AimJuster Driver"
powershell -ExecutionPolicy Bypass -File (Join-Path $root "driver\build.ps1")
if ($LASTEXITCODE -ne 0) { throw "driver build failed" }

"== package"
$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item $exe (Join-Path $dist "AimJuster.exe") -Force
Copy-Item (Join-Path $root "LICENSE") (Join-Path $dist "LICENSE.txt") -Force
Copy-Item (Join-Path $root "README.md") (Join-Path $dist "README.md") -Force
Copy-Item (Join-Path $root "CHANGELOG.md") (Join-Path $dist "CHANGELOG.md") -Force
Copy-Item (Join-Path $root "THIRD_PARTY_NOTICES.md") (Join-Path $dist "THIRD_PARTY_NOTICES.md") -Force
# AimJuster Driver is built and tested above but not shipped until it has a Microsoft signature
# (Windows won't load it otherwise). Pass -WithDriver to include it anyway (for testers).
$ddist = Join-Path $dist "driver"
if (Test-Path $ddist) { Remove-Item -Recurse -Force $ddist }
$parts = @((Join-Path $dist "AimJuster.exe"), (Join-Path $dist "LICENSE.txt"), (Join-Path $dist "README.md"), (Join-Path $dist "CHANGELOG.md"), (Join-Path $dist "THIRD_PARTY_NOTICES.md"))
if ($args -contains "-WithDriver") {
    New-Item -ItemType Directory -Force $ddist | Out-Null
    Copy-Item (Join-Path $root "driver\build\ajdrv.sys") $ddist -Force
    foreach ($f in "install.ps1", "uninstall.ps1", "sign-test.ps1", "README.md") { Copy-Item (Join-Path $root "driver\$f") $ddist -Force }
    $parts += $ddist
}
$zip = Join-Path $dist "AimJuster-v1.0.0-windows-x64.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path $parts -DestinationPath $zip
$hash = (Get-FileHash (Join-Path $dist "AimJuster.exe") -Algorithm SHA256).Hash
"AimJuster.exe SHA-256: $hash"
Set-Content -Path (Join-Path $dist "SHA256.txt") -Value "$hash  AimJuster.exe"
"done: $dist"
