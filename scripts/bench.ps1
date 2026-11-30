# AimJuster benchmark and from-zero check. Uses a fresh scratch data folder each run, so nothing of
# yours is touched. Writes docs\benchmarks\results-<date>.txt.
# Usage: powershell -ExecutionPolicy Bypass -File scripts\bench.ps1 [-Exe <path to aimjuster.exe>]
param([string]$Exe = "$env:CARGO_TARGET_DIR\release\aimjuster.exe")

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
if (-not (Test-Path $Exe)) { $Exe = Join-Path $env:USERPROFILE "dev\adventrius-target\release\aimjuster.exe" }
$stamp = Get-Date -Format "yyyy-MM-dd_HHmm"
$scratch = Join-Path $env:TEMP "aimjuster-bench-$stamp"
New-Item -ItemType Directory -Force $scratch | Out-Null
$outDir = Join-Path $root "docs\benchmarks"
New-Item -ItemType Directory -Force $outDir | Out-Null
$out = Join-Path $outDir "results-$stamp.txt"
$lines = New-Object System.Collections.Generic.List[string]
function Note($s) { $lines.Add($s); Write-Host $s }

function Run-Check($name, $argList, [int]$timeoutSec = 300) {
    $home2 = Join-Path $scratch ("home-" + $name)
    New-Item -ItemType Directory -Force $home2 | Out-Null
    $env:AIMJUSTER_HOME = $home2
    $log = Join-Path $scratch "$name.txt"
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $Exe -ArgumentList $argList -PassThru -NoNewWindow -RedirectStandardOutput $log -RedirectStandardError "$log.err"
    $null = $p.Handle  # keeps the exit code readable after the process ends
    if (-not $p.WaitForExit($timeoutSec * 1000)) { $p.Kill(); Note ("{0,-16} TIMEOUT after {1}s" -f $name, $timeoutSec); return }
    $sw.Stop()
    $last = (Get-Content $log -Encoding UTF8 -ErrorAction SilentlyContinue | Where-Object { $_.Trim() } | Select-Object -Last 1)
    Note ("{0,-16} exit {1}  {2,6:N1}s  {3}" -f $name, $p.ExitCode, $sw.Elapsed.TotalSeconds, $last)
}

function Idle-Sample($name, $design, [switch]$animate) {
    $home2 = Join-Path $scratch ("home-idle-" + $name)
    New-Item -ItemType Directory -Force $home2 | Out-Null
    # A finished first start (guest, setup done), so the main window shows straight away.
    $settings = @{ account_mode = "Guest"; quick_setup_done = $true; tutorial_done = $true; setup_done = $true; seen_intro = $true; auto_update_check = $false; run_in_background = $false; design = @{ design = $design } } | ConvertTo-Json -Depth 4
    [IO.File]::WriteAllText((Join-Path $home2 "settings.json"), $settings, (New-Object Text.UTF8Encoding $false))
    $env:AIMJUSTER_HOME = $home2
    if ($animate) { $env:AIMJUSTER_MEASURE = "1" } else { Remove-Item Env:AIMJUSTER_MEASURE -ErrorAction SilentlyContinue }
    $env:AIMJUSTER_SECOND_COPY = "1"
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $Exe -PassThru
    while ($p.MainWindowHandle -eq 0 -and $sw.Elapsed.TotalSeconds -lt 20) { Start-Sleep -Milliseconds 25; $p.Refresh() }
    $startMs = $sw.Elapsed.TotalMilliseconds
    $cores = [Environment]::ProcessorCount
    # In use: the first seconds (moving designs move). Resting: after 12 s without input.
    Start-Sleep -Seconds 3
    $p.Refresh(); $cpu0 = $p.TotalProcessorTime.TotalSeconds; $t0 = Get-Date
    Start-Sleep -Seconds 8
    $p.Refresh(); $cpu1 = $p.TotalProcessorTime.TotalSeconds; $dt = ((Get-Date) - $t0).TotalSeconds
    $pct = ($cpu1 - $cpu0) / $dt * 100.0
    Start-Sleep -Seconds 5
    $p.Refresh(); $cpu2 = $p.TotalProcessorTime.TotalSeconds; $t2 = Get-Date
    Start-Sleep -Seconds 10
    $p.Refresh(); $cpu3 = $p.TotalProcessorTime.TotalSeconds; $dt2 = ((Get-Date) - $t2).TotalSeconds
    $rest = ($cpu3 - $cpu2) / $dt2 * 100.0
    Note ("{0,-16} window in {1,5:N0} ms   CPU in use {2,5:N1}% of one core ({3:N2}% of all {4}), resting {5,4:N1}%   RAM {6,5:N0} MB working set, {7,5:N0} MB private" -f $name, $startMs, $pct, ($pct / $cores), $cores, $rest, ($p.WorkingSet64 / 1MB), ($p.PrivateMemorySize64 / 1MB))
    $p.Kill()
    Remove-Item Env:AIMJUSTER_MEASURE -ErrorAction SilentlyContinue
    Remove-Item Env:AIMJUSTER_SECOND_COPY -ErrorAction SilentlyContinue
}

Note "AimJuster benchmark  $(Get-Date -Format 'yyyy-MM-dd HH:mm')"
Note "PC: $((Get-CimInstance Win32_Processor | Select-Object -First 1).Name.Trim()), $([Environment]::ProcessorCount) threads, $([math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)) GB RAM, $((Get-CimInstance Win32_VideoController | Select-Object -First 1).Name)"
Note "Windows: $((Get-CimInstance Win32_OperatingSystem).Caption) $((Get-CimInstance Win32_OperatingSystem).Version)"
Note ("App: {0}  ({1:N1} MB)" -f (Split-Path -Leaf $Exe), ((Get-Item $Exe).Length / 1MB))
Note ""
Note "== From zero (fresh data folder each) =="
Run-Check "selftest" @("--selftest")
Run-Check "setup-check" @("--setup-check", (Join-Path $scratch "install"))
Run-Check "save-check" @("--save-check", (Join-Path $scratch "save"))
Run-Check "online-check" @("--online-check") 60
Note ""
Note "== Accuracy benchmark (simulated players with known hidden biases) =="
Run-Check "bench" @("--bench", "--players", "40") 900
Get-Content (Join-Path $scratch "bench.txt") -Encoding UTF8 -ErrorAction SilentlyContinue | Select-Object -Last 14 | ForEach-Object { Note ("    " + $_) }
Note ""
Note "== Idle (window open, nothing touched) =="
Idle-Sample "classic-still" "Classic"
Idle-Sample "aurora-moving" "Aurora" -animate
Idle-Sample "hacker-moving" "Hacker" -animate
Note ""
Note ("Scratch folder: " + $scratch.Replace($env:TEMP, "%TEMP%"))
[IO.File]::WriteAllLines($out, $lines, (New-Object Text.UTF8Encoding $false))
Write-Host "Saved $out"
