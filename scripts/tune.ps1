# Tuning matrix for AimJuster's fitter. Each line runs the simulated-player benchmark.
# Usage: powershell -ExecutionPolicy Bypass -File scripts\tune.ps1 <round> [exe]
param([int]$Round = 1, [string]$Exe = (Join-Path (Split-Path -Parent $PSScriptRoot) "dist\AimJuster.exe"))

function Bench([string]$label, [string[]]$extra) {
    $out = & $Exe --bench --players 60 @extra | Out-String
    "### $label  ($($extra -join ' '))"
    $out.Trim()
    ""
}

switch ($Round) {
    1 { # Baseline across seeds and lengths.
        foreach ($s in 11, 12, 13) { Bench "standard seed $s" @("--seed", "$s") }
        Bench "quick seed 11" @("--seed", "11", "--mode", "quick")
        Bench "precision seed 11" @("--seed", "11", "--mode", "precision")
    }
    2 { # Confidence level and smallest effect worth applying.
        foreach ($ci in "0.80", "0.90", "0.95") { foreach ($s in 11, 12) { Bench "ci $ci seed $s" @("--seed", "$s", "--ci", $ci) } }
        foreach ($me in "0.005", "0.015", "0.02") { Bench "min effect $me seed 11" @("--seed", "11", "--mineff", $me) }
    }
    3 { # Prior width and outlier rejection.
        foreach ($tau in "0.05", "0.10", "0.15", "0.30") { Bench "tau $tau seed 12" @("--seed", "12", "--tau", $tau) }
        foreach ($c in "3.5", "4.685", "6.0") { Bench "biweight $c seed 12" @("--seed", "12", "--biweight", $c) }
    }
    4 { # Strength, and players with no bias at all.
        foreach ($st in "0.7", "0.85", "1.0") { Bench "strength $st seed 13" @("--seed", "13", "--strength", $st) }
        Bench "all unbiased seed 14" @("--seed", "14", "--unbiased", "1.0")
        Bench "all unbiased noisy seed 15" @("--seed", "15", "--unbiased", "1.0", "--noise", "1.6")
    }
    5 { # Final validation on fresh seeds: full correction, then the app default (balance only).
        foreach ($s in 61, 62, 63) { Bench "standard seed $s" @("--seed", "$s") }
        Bench "quick seed 61" @("--seed", "61", "--mode", "quick")
        Bench "precision seed 61" @("--seed", "61", "--mode", "precision")
        Bench "noisy x1.6 seed 62" @("--seed", "62", "--noise", "1.6")
        Bench "all unbiased seed 63" @("--seed", "63", "--unbiased", "1.0")
        foreach ($s in 64, 65) { Bench "app default seed $s" @("--seed", "$s", "--balanced") }
        Bench "app default 125 Hz seed 66" @("--seed", "66", "--balanced", "--hz", "125")
        Bench "app default all unbiased noisy seed 67" @("--seed", "67", "--balanced", "--unbiased", "1.0", "--noise", "1.6")
    }
    6 { # Held-out check: settings frozen, seeds never used while tuning. Publish these, tune nothing after.
        Bench "typical players seed 201" @("--seed", "201")
        Bench "typical players seed 202" @("--seed", "202")
        Bench "quick seed 203" @("--seed", "203", "--mode", "quick")
        Bench "precision seed 204" @("--seed", "204", "--mode", "precision")
        Bench "noisy x1.6 seed 205" @("--seed", "205", "--noise", "1.6")
        Bench "125 Hz mice seed 206" @("--seed", "206", "--hz", "125")
        Bench "all balanced players seed 207" @("--seed", "207", "--unbiased", "1.0")
        Bench "app default (direction only) seed 208" @("--seed", "208", "--balanced")
        foreach ($m in "robust", "medians", "harmonic", "matrix", "auto") {
            Bench "method $m seed 209" @("--seed", "209", "--method", $m)
            Bench "method $m balanced players seed 210" @("--seed", "210", "--method", $m, "--unbiased", "1.0")
        }
    }
}
