# TEST signing for ajdrv.sys on YOUR OWN PC. Run as administrator.
#
# What it does:
#   1. creates a self-signed code-signing certificate "AimJuster Driver Test" (CurrentUser\My),
#   2. trusts it on this PC (LocalMachine Root + TrustedPublisher),
#   3. signs build\ajdrv.sys with it (SHA-256).
#
# A test signature only loads when Windows test-signing mode is ON:
#     bcdedit /set testsigning on      (then restart)
# Test mode shows a "Test Mode" watermark, lowers driver security, and many anti-cheats
# (Vanguard, FACEIT, EasyAntiCheat...) refuse to run while it is on. Turn it off again with
#     bcdedit /set testsigning off
# For release, the driver must be attestation-signed by Microsoft instead (see docs/DRIVER-PLAN.md).
#Requires -RunAsAdministrator
$ErrorActionPreference = "Stop"
$sys = Join-Path $PSScriptRoot "build\ajdrv.sys"
if (-not (Test-Path $sys)) { throw "Build first: driver\build.ps1" }
$cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Subject -eq "CN=AimJuster Driver Test" } | Select-Object -First 1
if (-not $cert) {
    $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=AimJuster Driver Test" -CertStoreLocation Cert:\CurrentUser\My -KeyUsage DigitalSignature -HashAlgorithm SHA256 -NotAfter (Get-Date).AddYears(3)
    "created test certificate $($cert.Thumbprint)"
}
$cer = Join-Path $env:TEMP "aimjuster-driver-test.cer"
Export-Certificate -Cert $cert -FilePath $cer | Out-Null
Import-Certificate -FilePath $cer -CertStoreLocation Cert:\LocalMachine\Root | Out-Null
Import-Certificate -FilePath $cer -CertStoreLocation Cert:\LocalMachine\TrustedPublisher | Out-Null
$sig = Set-AuthenticodeSignature -FilePath $sys -Certificate $cert -HashAlgorithm SHA256
"signature: $($sig.Status) $($sig.StatusMessage)"
