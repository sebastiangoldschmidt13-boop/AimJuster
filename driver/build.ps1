# Builds ajdrv.sys (AimJuster Driver) with MinGW-w64 and checks it.
# Usage: powershell -ExecutionPolicy Bypass -File driver\build.ps1
# Needs MSYS2 MinGW-w64 (gcc with the ddk headers), at C:\msys64\mingw64 or where AJ_MINGW points.
$ErrorActionPreference = "Stop"
$here = $PSScriptRoot
$mingw = if ($env:AJ_MINGW) { $env:AJ_MINGW } else { "C:\msys64\mingw64" }
$env:PATH = "$mingw\bin;$env:PATH"
$ddk = (Join-Path $mingw "include\ddk").Replace('\', '/')
New-Item -ItemType Directory -Force "$here\build" | Out-Null
Push-Location $here
try {
    $cflags = @("-O2", "-Wall", "-Wextra", "-Werror", "-Wno-unused-parameter", "-std=gnu11", "-ffreestanding", "-fno-stack-protector", "-fno-builtin", "-mno-stack-arg-probe", "-D_AMD64_", "-D_WIN64", "-DNTDDI_VERSION=0x0A000000", "-D_WIN32_WINNT=0x0A00", "-I", $ddk)
    & gcc @cflags -c src/ajdrv.c -o build/ajdrv.o
    if ($LASTEXITCODE -ne 0) { throw "compile failed" }
    & gcc -nostdlib -shared "-Wl,--subsystem,native" "-Wl,--entry,DriverEntry" "-Wl,--image-base,0x140000000" "-Wl,--dynamicbase" "-Wl,--nxcompat" "-Wl,--file-alignment,0x200" "-Wl,--section-alignment,0x1000" -o build/ajdrv.sys build/ajdrv.o -lntoskrnl -lhal
    if ($LASTEXITCODE -ne 0) { throw "link failed" }

    # The transform must be bit-identical to the Rust mirror (src/core/ajdriver.rs test).
    & gcc -O2 -Wall -Wextra -Werror -std=c99 -o build/transform_test.exe test/transform_test.c
    if ($LASTEXITCODE -ne 0) { throw "transform test build failed" }
    $digest = ((& "$here\build\transform_test.exe") -join " ").Trim()
    if ($digest -ne "-484786 301362 3116331436977970413 -674445 418192 1380761200817750580 -663297 396683 5462387834090279195") { throw "transform digest changed: $digest (update the Rust mirror and its test together)" }

    # The real driver code, compiled against fakes of its kernel imports, driven by test/harness.c.
    $um = @("-O1", "-std=gnu11", "-Wall", "-Werror", "-Wno-unused-parameter", "-D_AMD64_", "-D_WIN64", "-DNTDDI_VERSION=0x0A000000", "-D_WIN32_WINNT=0x0A00", "-D_NTOSKRNL_", "-D_NTHALDLL_", "-D_NTSYSTEM_", "-I", $ddk)
    & gcc @um -c src/ajdrv.c -o build/ajdrv_um.o
    if ($LASTEXITCODE -ne 0) { throw "harness: driver compile failed" }
    & gcc @um -c test/harness.c -o build/harness.o
    if ($LASTEXITCODE -ne 0) { throw "harness compile failed" }
    & gcc -o build/harness.exe build/harness.o build/ajdrv_um.o
    if ($LASTEXITCODE -ne 0) { throw "harness link failed" }
    $harness = (& "$here\build\harness.exe" | Out-String).Trim()
    if ($LASTEXITCODE -ne 0) { throw "driver harness failed: $harness" }

    # Imports must be ntoskrnl only.
    # Imports must be the kernel and HAL only (KeQueryPerformanceCounter lives in HAL.dll).
    $imports = @((& objdump -p build/ajdrv.sys | Select-String "DLL Name").Line | ForEach-Object { ($_ -split ":")[1].Trim() })
    $bad = @($imports | Where-Object { $_ -ne "ntoskrnl.exe" -and $_ -ne "HAL.dll" })
    if ($bad.Count -gt 0 -or -not ($imports -contains "ntoskrnl.exe")) { throw "unexpected imports: $($imports -join ', ')" }
    # Per-packet speed of the transform (user mode, informational).
    & gcc -O2 -std=c99 -o build/bench.exe test/bench.c
    if ($LASTEXITCODE -ne 0) { throw "bench build failed" }
    $bench = ((& "$here\build\bench.exe") | Select-Object -First 1).Trim()
    $size = (Get-Item build/ajdrv.sys).Length
    "built driver\build\ajdrv.sys ($size bytes), transform digests OK, $harness, imports: $($imports -join ', '), $bench"
} finally {
    Pop-Location
}
