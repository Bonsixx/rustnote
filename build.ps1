$ErrorActionPreference = "Stop"
$cargoBin = "$env:USERPROFILE\.cargo\bin"

# Auto-detect MinGW-w64 (WinLibs via winget or portable w64devkit)
$mingwBin = $null
$winLibsPkgs = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages" -Directory -Filter "BrechtSanders.WinLibs*" -ErrorAction SilentlyContinue
foreach ($pkg in $winLibsPkgs) {
    $cand = Join-Path $pkg.FullName "mingw64\bin"
    if ((Test-Path (Join-Path $cand "as.exe")) -and (Test-Path (Join-Path $cand "dlltool.exe"))) {
        $mingwBin = $cand
        break
    }
}
if (-not $mingwBin) {
    $cand = Join-Path $env:USERPROFILE "Tools\w64devkit\bin"
    if ((Test-Path (Join-Path $cand "as.exe")) -and (Test-Path (Join-Path $cand "dlltool.exe"))) {
        $mingwBin = $cand
    }
}
if (-not $mingwBin) {
    Write-Error "MinGW-w64 bin (as.exe, dlltool.exe) not found. Install BrechtSanders.WinLibs.POSIX.UCRT via winget or place w64devkit in %USERPROFILE%\Tools\w64devkit."
    exit 1
}

$env:PATH = "$cargoBin;$mingwBin;$env:PATH"
Set-Location $PSScriptRoot
& cargo @args
$code = $LASTEXITCODE

# Ensure pdfium.dll is present next to compiled binaries
$pdfiumSrc = Join-Path $PSScriptRoot "assets\pdfium.dll"
if ($code -eq 0 -and (Test-Path $pdfiumSrc)) {
    foreach ($dir in @("target\debug", "target\release")) {
        $fullDir = Join-Path $PSScriptRoot $dir
        if (Test-Path $fullDir) {
            $dst = Join-Path $fullDir "pdfium.dll"
            if (-not (Test-Path $dst)) {
                Copy-Item $pdfiumSrc $dst -Force
            }
        }
    }
}

exit $code
