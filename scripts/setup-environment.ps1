#Requires -RunAsAdministrator
param(
    [switch]$SkipPawnIO,
    [switch]$SkipEqualizerAPO,
    [switch]$SkipService
)

$ErrorActionPreference = "Stop"
$dataDir = Join-Path $env:ProgramData "ControlHub"
New-Item -ItemType Directory -Force -Path $dataDir | Out-Null

Write-Host "=== ControlHub PC :: Setup Completo do Ambiente ===" -ForegroundColor Cyan

# 1. PawnIO (CPU MSR / Temp / PL1-PL2 compativel com HVCI Windows 11)
if (-not $SkipPawnIO) {
    $pawnDll = "C:\Program Files\PawnIO\PawnIOLib.dll"
    if (-not (Test-Path $pawnDll)) {
        Write-Host "[1/3] Instalando driver assinado PawnIO via winget..." -ForegroundColor Yellow
        if (Get-Command winget -ErrorAction SilentlyContinue) {
            winget install -e --id namazso.PawnIO --accept-package-agreements --accept-source-agreements --silent
        } else {
            Write-Warning "winget nao encontrado. Instale manualmente: https://pawnio.eu"
        }
    } else {
        Write-Host "[1/3] PawnIO ja instalado em C:\Program Files\PawnIO." -ForegroundColor Green
    }

    $modDir = "C:\Program Files\PawnIO\modules"
    $intelMod = Join-Path $modDir "IntelMSR.bin"
    if ((Test-Path $pawnDll) -and (-not (Test-Path $intelMod))) {
        try {
            New-Item -ItemType Directory -Force -Path $modDir | Out-Null
            Write-Host "Baixando modulos oficiais PawnIO.Modules..." -ForegroundColor Yellow
            $rel = Invoke-RestMethod -Uri "https://api.github.com/repos/namazso/PawnIO.Modules/releases/latest" -UseBasicParsing
            $zipAsset = $rel.assets | Where-Object { $_.name -like "*.zip" } | Select-Object -First 1
            if ($zipAsset) {
                $zipTmp = Join-Path $env:TEMP "pawnio_modules.zip"
                Invoke-WebRequest -Uri $zipAsset.browser_download_url -OutFile $zipTmp -UseBasicParsing
                Expand-Archive -Path $zipTmp -DestinationPath $modDir -Force
                Remove-Item $zipTmp -Force -ErrorAction SilentlyContinue
                Write-Host "Modulos PawnIO instalados em $modDir" -ForegroundColor Green
            }
        } catch {
            Write-Warning "Nao foi possivel baixar PawnIO.Modules automaticamente: $_"
        }
    }
}

# 2. EqualizerAPO + vinculo automatico em config.txt
if (-not $SkipEqualizerAPO) {
    $apoConfig = "C:\Program Files\EqualizerAPO\config\config.txt"
    $eqFile = Join-Path $dataDir "controlhub_eq.txt"
    if (-not (Test-Path $eqFile)) {
        Set-Content -Path $eqFile -Value "# ControlHub PC - Equalizador Parametrico 10 Bandas`nPreamp: 0 dB" -Encoding UTF8
    }

    if (-not (Test-Path $apoConfig)) {
        Write-Host "[2/3] Baixando e instalando EqualizerAPO 1.4.2..." -ForegroundColor Yellow
        $eqInstaller = Join-Path $env:TEMP "EqualizerAPO-x64-1.4.2.exe"
        try {
            $url = "https://sourceforge.net/projects/equalizerapo/files/1.4.2/EqualizerAPO-x64-1.4.2.exe/download"
            Invoke-WebRequest -Uri $url -OutFile $eqInstaller -UseBasicParsing
            Start-Process -FilePath $eqInstaller -ArgumentList "/S" -Wait
            Remove-Item $eqInstaller -Force -ErrorAction SilentlyContinue
            Write-Host "Nota: Se o Configurator abrir, marque seu headset/alto-falante padrao e clique OK." -ForegroundColor Cyan
        } catch {
            Write-Warning "Falha ao instalar EqualizerAPO automaticamente: $_"
        }
    } else {
        Write-Host "[2/3] EqualizerAPO ja instalado." -ForegroundColor Green
    }

    if (Test-Path $apoConfig) {
        $content = Get-Content -Path $apoConfig -Raw -ErrorAction SilentlyContinue
        if (-not ($content -match "controlhub_eq\.txt")) {
            Add-Content -Path $apoConfig -Value "`nInclude: $eqFile"
            Write-Host "Vinculado 'Include: $eqFile' em $apoConfig." -ForegroundColor Green
        }
    }
}

# 3. Servico Windows privilegiado ControlHubService (LocalSystem -> libera NVML GPU OC)
if (-not $SkipService) {
    $svcBin = Join-Path $PSScriptRoot "..\target\release\controlhub-service.exe"
    if (Test-Path $svcBin) {
        Write-Host "[3/3] Instalando e iniciando ControlHubService..." -ForegroundColor Yellow
        & (Join-Path $PSScriptRoot "install-service.ps1") -BinPath $svcBin
    } else {
        Write-Warning "Binario $svcBin nao encontrado. Rode 'cargo build --release --workspace' antes."
    }
}

Write-Host "`nResumo final:" -ForegroundColor Cyan
Write-Host (" - ControlHubService : " + ((Get-Service ControlHubService -ErrorAction SilentlyContinue).Status))
Write-Host (" - PawnIOLib.dll     : " + (Test-Path "C:\Program Files\PawnIO\PawnIOLib.dll"))
Write-Host (" - EqualizerAPO      : " + (Test-Path "C:\Program Files\EqualizerAPO\config\config.txt"))
Pause
