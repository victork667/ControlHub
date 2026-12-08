param(
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$distDir = Join-Path $root "dist"
$stageDir = Join-Path $distDir "ControlHub-PC-win64"

if (-not $SkipBuild) {
    Push-Location $root
    try {
        Stop-Process -Name controlhub-service,controlhub-ui -Force -ErrorAction SilentlyContinue
        cargo build --release --workspace
        if ($LASTEXITCODE -ne 0) { throw "Falha no cargo build --release" }
    } finally {
        Pop-Location
    }
}

if (Test-Path $stageDir) { Remove-Item $stageDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path (Join-Path $stageDir "scripts") | Out-Null

Copy-Item (Join-Path $root "target\release\controlhub-ui.exe") $stageDir
Copy-Item (Join-Path $root "target\release\controlhub-service.exe") $stageDir
Copy-Item (Join-Path $root "README.md") $stageDir
Copy-Item (Join-Path $root "scripts\install-service.ps1") (Join-Path $stageDir "scripts")
Copy-Item (Join-Path $root "scripts\uninstall-service.ps1") (Join-Path $stageDir "scripts")
Copy-Item (Join-Path $root "scripts\setup-environment.ps1") (Join-Path $stageDir "scripts")

$zipPath = Join-Path $distDir "ControlHub-PC-win64.zip"
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Compress-Archive -Path "$stageDir\*" -DestinationPath $zipPath -CompressionLevel Optimal
Write-Host "Pacote portatil gerado em: $zipPath" -ForegroundColor Green

$iscc = Get-Command iscc -ErrorAction SilentlyContinue
if ($iscc) {
    $iss = Join-Path $root "scripts\installer.iss"
    & $iscc.Source $iss
} else {
    Write-Host "Inno Setup (iscc) nao encontrado; roteiro disponivel em scripts\installer.iss." -ForegroundColor Gray
}
