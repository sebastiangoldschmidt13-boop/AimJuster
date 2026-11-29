# Removes AimJuster Driver. Run as administrator, then restart Windows.
#Requires -RunAsAdministrator
$ErrorActionPreference = "Stop"
$classKey = "HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e96f-e325-11ce-bfc1-08002be10318}"
$filters = @((Get-ItemProperty -Path $classKey -Name UpperFilters -ErrorAction SilentlyContinue).UpperFilters)
$kept = @($filters | Where-Object { $_ -and $_ -ne "ajdrv" })
if (-not ($kept -contains "mouclass")) { $kept += "mouclass" }
Set-ItemProperty -Path $classKey -Name UpperFilters -Value ([string[]]$kept) -Type MultiString
"mouse class UpperFilters: $($kept -join ', ')"
& sc.exe delete ajdrv | Out-Null
"service ajdrv marked for deletion"
"restart Windows; then delete %SystemRoot%\System32\drivers\ajdrv.sys if you like."
