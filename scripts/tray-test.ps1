# Checks background mode: start, second start opens the first, close hides to tray, reopen, quit.
# Usage: powershell -File scripts\tray-test.ps1 [-Exe dist\AimJuster.exe]   (works in a temp folder)
param([string]$Exe = (Join-Path (Split-Path (Split-Path $PSCommandPath)) "dist\AimJuster.exe"))
$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string c, string n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int cb);
  public static bool Shown(IntPtr h) { int c; DwmGetWindowAttribute(h, 14, out c, 4); return IsWindowVisible(h) && c == 0; }
}
"@
$dir = Join-Path $env:TEMP "aimjuster-tray-test"
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
New-Item -ItemType Directory $dir | Out-Null
Copy-Item $Exe (Join-Path $dir "AimJuster.exe")
Set-Content (Join-Path $dir "portable.txt") "portable"
$exe = Join-Path $dir "AimJuster.exe"
$HWND_MESSAGE = [IntPtr](-3)
function Main { [W]::FindWindowW([NullString]::Value, "AimJuster") }
function Tray { [W]::FindWindowExW($HWND_MESSAGE, [IntPtr]::Zero, "AimJusterTray", [NullString]::Value) }
$results = @()
Get-Process AimJuster -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | Stop-Process -Force
$p = Start-Process $exe -PassThru
$sw = [Diagnostics.Stopwatch]::StartNew()
while (((Main) -eq [IntPtr]::Zero -or (Tray) -eq [IntPtr]::Zero) -and $sw.ElapsedMilliseconds -lt 20000) { Start-Sleep -Milliseconds 50 }
$results += "0. window and tray up after $($sw.ElapsedMilliseconds) ms"
Start-Sleep -Milliseconds 500
$results += "1. started: process alive $(-not $p.HasExited), window visible $([W]::Shown((Main))), tray icon window $((Tray) -ne [IntPtr]::Zero)"
$p2 = Start-Process $exe -PassThru
$exited = $p2.WaitForExit(5000)
$count = @(Get-Process AimJuster -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }).Count
$results += "2. second start: exited by itself $exited (code $($p2.ExitCode)), copies running $count, first window visible $([W]::Shown((Main)))"
[W]::PostMessageW((Main), 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
Start-Sleep -Seconds 2
$results += "3. close button: process still running $(-not $p.HasExited), window visible $([W]::Shown((Main))) (should be False: hidden to tray)"
# Open again the way the tray does it: a second start brings it back.
$p3 = Start-Process $exe -PassThru
$p3.WaitForExit(5000) | Out-Null
Start-Sleep -Seconds 1
$results += "4. reopen: window visible again $([W]::Shown((Main)))"
# Quit: remove the tray (as Quit does), then close the window for real.
[W]::PostMessageW((Tray), 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
Start-Sleep -Milliseconds 800
[W]::PostMessageW((Main), 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
$gone = $p.WaitForExit(6000)
$results += "5. quit: process exited $gone, tray icon window gone $((Tray) -eq [IntPtr]::Zero)"
if (-not $gone) { Stop-Process -Id $p.Id -Force }
$results


