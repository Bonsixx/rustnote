param(
    [string]$OutPath = (Join-Path $PSScriptRoot "..\assets\pdfium.dll")
)

$ErrorActionPreference = "Stop"
$url = "https://github.com/bblanchon/pdfium-binaries/releases/latest/download/pdfium-win-x64.tgz"

$tmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("pdfium-" + [System.Guid]::NewGuid().ToString("N"))
$tgzPath = Join-Path $tmpDir "pdfium-win-x64.tgz"

try {
    New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null
    Write-Host "Downloading PDFium binary from $url ..."
    Invoke-WebRequest -Uri $url -OutFile $tgzPath -UseBasicParsing

    Write-Host "Extracting bin/pdfium.dll ..."
    & tar -xzf $tgzPath -C $tmpDir bin/pdfium.dll
    if ($LASTEXITCODE -ne 0) {
        throw "tar extraction failed with exit code $LASTEXITCODE"
    }

    $extracted = Join-Path $tmpDir "bin\pdfium.dll"
    if (-not (Test-Path $extracted)) {
        throw "Extracted pdfium.dll not found at $extracted"
    }

    $targetDir = Split-Path -Parent $OutPath
    New-Item -ItemType Directory -Force -Path $targetDir | Out-Null
    Copy-Item $extracted $OutPath -Force
    $size = (Get-Item $OutPath).Length
    Write-Host "Saved pdfium.dll ($size bytes) to $OutPath"
}
finally {
    if (Test-Path $tmpDir) {
        Remove-Item $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
