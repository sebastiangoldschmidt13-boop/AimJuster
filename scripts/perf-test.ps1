# Measures CPU and RAM of AimJuster: window open, hidden in the tray, game mode in the tray.
# Usage: powershell -File scripts\perf-test.ps1 [-Exe dist\AimJuster.exe]   (works in a temp folder)
param([string]$Exe = (Join-Path (Split-Path (Split-Path $PSCommandPath)) "dist\AimJuster.exe"))
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string n);
}
"@
$dir = Join-Path $env:TEMP "aimjuster-perf-test"
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
New-Item -ItemType Directory $dir | Out-Null
Copy-Item $Exe (Join-Path $dir "AimJuster.exe")
Set-Content (Join-Path $dir "portable.txt") "portable"
# Skip the setup screen and tutorial so the main window shows (like an installed copy).
New-Item -ItemType Directory (Join-Path $dir "data") -Force | Out-Null
Set-Content (Join-Path $dir "data\settings.json") '{"setup_done": true, "tutorial_done": true, "seen_intro": true}'
$exe = Join-Path $dir "AimJuster.exe"
function Sample($p, $secs) {
  $p.Refresh(); $c0 = $p.TotalProcessorTime.TotalMilliseconds; $t0 = Get-Date
  Start-Sleep -Seconds $secs
  $p.Refresh(); $c1 = $p.TotalProcessorTime.TotalMilliseconds; $t1 = Get-Date
  $cpuPct = ($c1 - $c0) / (($t1 - $t0).TotalMilliseconds * [Environment]::ProcessorCount) * 100
  "{0:N3}% of all cores ({1:N0} ms CPU in {2} s), RAM {3:N0} MB, threads {4}" -f $cpuPct, ($c1 - $c0), $secs, ($p.WorkingSet64 / 1MB), $p.Threads.Count
}
$p = Start-Process $exe -PassThru
Start-Sleep -Seconds 4
"window open, idle:   " + (Sample $p 10)
[W]::PostMessageW([W]::FindWindowW([NullString]::Value, "AimJuster"), 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
Start-Sleep -Seconds 2
"hidden in the tray:  " + (Sample $p 10)
$tray = [W]::FindWindowExW([IntPtr](-3), [IntPtr]::Zero, "AimJusterTray", [NullString]::Value)
[W]::PostMessageW($tray, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
Start-Sleep -Milliseconds 500
[W]::PostMessageW([W]::FindWindowW([NullString]::Value, "AimJuster"), 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
$p.WaitForExit(5000) | Out-Null
if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
# Game mode on (scratch Raw Accel folder with a stand-in writer), tray hidden.
$ra = Join-Path $dir "ra"; New-Item -ItemType Directory $ra | Out-Null
Copy-Item "$env:SystemRoot\System32\sort.exe" (Join-Path $ra "writer.exe")
Set-Content (Join-Path $ra "settings.json") (Get-Content (Join-Path $dir "data\settings.json") -Raw) # placeholder, replaced below
$raJson = '{"version":"1.7.1","defaultDeviceConfig":{"disable":false,"DPI (normalizes input speed unit: counts/ms -> in/s)":0,"Polling rate Hz (keep at 0 for automatic adjustment)":0,"Use constant time interval based on polling rate":false},"profiles":[{"name":"default","Output DPI":1000.0,"Y/X output DPI ratio (vertical sens multiplier)":1.0,"L/R output DPI ratio (left sens multiplier)":1.0,"U/D output DPI ratio (up sens multiplier)":1.0,"Degrees of rotation":0.0,"Degrees of angle snapping":0.0,"Input Speed Cap":0.0,"Whole or horizontal accel parameters":{"mode":"noaccel"}}],"devices":[]}'
Set-Content (Join-Path $ra "settings.json") $raJson
$s = '{"setup_done": true, "tutorial_done": true, "seen_intro": true, "live_enabled": true, "rawaccel_dir": "' + ($ra -replace '\\','\\') + '", "live_desktop_preset": "Neutral"}'
Set-Content (Join-Path $dir "data\settings.json") $s
$p = Start-Process $exe -ArgumentList "--background" -PassThru
Start-Sleep -Seconds 4
"game mode on, tray:  " + (Sample $p 10)
$tray = [W]::FindWindowExW([IntPtr](-3), [IntPtr]::Zero, "AimJusterTray", [NullString]::Value)
[W]::PostMessageW($tray, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
Start-Sleep -Milliseconds 500
[W]::PostMessageW([W]::FindWindowW([NullString]::Value, "AimJuster"), 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
$p.WaitForExit(5000) | Out-Null
if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
"exe size: {0:N1} MB" -f ((Get-Item $Exe).Length / 1MB)
