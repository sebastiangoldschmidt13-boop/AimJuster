# Installs AimJuster Driver (ajdrv.sys). Run as administrator, then restart Windows.
#
#   - copies ajdrv.sys to %SystemRoot%\System32\drivers
#   - creates the kernel service "ajdrv" (display name "AimJuster Driver")
#   - puts "ajdrv" FIRST in the mouse class UpperFilters, i.e. below mouclass in every mouse
#     stack (the same place Raw Accel uses), keeping every other filter in its order
#
# The driver starts neutral (passes every count through) until AimJuster sends a profile.
# Don't install it next to Raw Accel unless you set one of them to neutral: both would apply.
#Requires -RunAsAdministrator
$ErrorActionPreference = "Stop"
$src = Join-Path $PSScriptRoot "build\ajdrv.sys"
if (-not (Test-Path $src)) { $src = Join-Path $PSScriptRoot "ajdrv.sys" }
if (-not (Test-Path $src)) { throw "ajdrv.sys not found (build it with driver\build.ps1)" }
$sig = Get-AuthenticodeSignature $src
if ($sig.Status -eq "NotSigned") { throw "ajdrv.sys is not signed. Windows won't load an unsigned driver (see sign-test.ps1)." }
# Safety: a mouse filter that Windows refuses to load stops EVERY mouse after the restart.
# A test signature only loads in test-signing mode, so insist on it.
if ($sig.SignerCertificate.Subject -eq "CN=AimJuster Driver Test") {
    $boot = (& bcdedit /enum "{current}") -join "`n"
    if ($boot -notmatch "testsigning\s+Yes") {
        throw "ajdrv.sys has a TEST signature but Windows test-signing mode is off. Installing now would leave your mouse dead after restart. Run 'bcdedit /set testsigning on', restart, then run this again."
    }
}

$dest = Join-Path $env:SystemRoot "System32\drivers\ajdrv.sys"
Copy-Item $src $dest -Force
"copied to $dest"

$svc = Get-Service -Name ajdrv -ErrorAction SilentlyContinue
if (-not $svc) {
    & sc.exe create ajdrv type= kernel start= demand error= normal binPath= "System32\drivers\ajdrv.sys" DisplayName= "AimJuster Driver" | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "sc create failed" }
    "service ajdrv created"
}
New-Item -Path "HKLM:\SYSTEM\CurrentControlSet\Services\ajdrv\Parameters" -Force | Out-Null

# Safety: load the driver once BEFORE it becomes a mouse filter. If Windows refuses it (signature,
# Memory Integrity / HVCI, Secure Boot policy...), stop here: the mouse stack is still untouched.
$svcNow = Get-Service -Name ajdrv
if ($svcNow.Status -ne "Running") {
    $out = & sc.exe start ajdrv 2>&1
    Start-Sleep -Milliseconds 500
    if ((Get-Service -Name ajdrv).Status -ne "Running") {
        & sc.exe delete ajdrv | Out-Null
        throw "Windows refused to load ajdrv.sys, so it was NOT added to your mouse stack (your mouse is safe). Details: $out"
    }
}
"driver loaded OK (control device ready - try: AimJuster.exe --driver-status | Out-String)"

$classKey = "HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e96f-e325-11ce-bfc1-08002be10318}"
$filters = @((Get-ItemProperty -Path $classKey -Name UpperFilters -ErrorAction SilentlyContinue).UpperFilters)
$filters = @($filters | Where-Object { $_ -and $_ -ne "ajdrv" })
if (-not ($filters -contains "mouclass")) { $filters += "mouclass" }
$new = @("ajdrv") + $filters
Set-ItemProperty -Path $classKey -Name UpperFilters -Value ([string[]]$new) -Type MultiString
"mouse class UpperFilters: $($new -join ', ')"
"done - restart Windows to load the driver under every mouse."
