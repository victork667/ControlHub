#Requires -RunAsAdministrator
param(
    [switch]$SkipPawnIO,
    [switch]$SkipEqualizerAPO,
    [switch]$SkipService
)

$ErrorActionPreference = "Continue"
$dataDir = Join-Path $env:ProgramData "ControlHub"
New-Item -ItemType Directory -Force -Path $dataDir | Out-Null

Write-Host "=== ControlHub PC :: Setup Completo do Ambiente ===" -ForegroundColor Cyan

# 1. PawnIO (CPU MSR / Temp / PL1-PL2 compativel com HVCI Windows 11)
if (-not $SkipPawnIO) {
    try {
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
            New-Item -ItemType Directory -Force -Path $modDir | Out-Null
            Write-Host "Baixando modulos oficiais PawnIO.Modules..." -ForegroundColor Yellow
            $rel = Invoke-RestMethod -Uri "https://api.github.com/repos/namazso/PawnIO.Modules/releases/latest" -UseBasicParsing
            $zipAsset = $rel.assets | Where-Object { $_.name -like "*.zip" } | Select-Object -First 1
            if ($zipAsset) {
                $zipTmp = Join-Path $env:TEMP "pawnio_modules.zip"
                curl.exe -L -f -s $zipAsset.browser_download_url -o $zipTmp
                Expand-Archive -Path $zipTmp -DestinationPath $modDir -Force
                Remove-Item $zipTmp -Force -ErrorAction SilentlyContinue
                Write-Host "Modulos PawnIO instalados em $modDir" -ForegroundColor Green
            }
        }
    } catch {
        Write-Warning "Aviso na etapa PawnIO: $_"
    }
}

# 2. Servico Windows privilegiado ControlHubService (LocalSystem -> libera NVML GPU OC e PawnIO)
if (-not $SkipService) {
    try {
        $candidates = @(
            (Join-Path $PSScriptRoot "..\target\release\controlhub-service.exe"),
            (Join-Path $PSScriptRoot "..\controlhub-service.exe")
        )
        $svcBin = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
        if ($svcBin) {
            Write-Host "[2/3] Registrando e iniciando ControlHubService (LocalSystem)..." -ForegroundColor Yellow
            & (Join-Path $PSScriptRoot "install-service.ps1") -BinPath $svcBin
        } else {
            Write-Warning "Binario controlhub-service.exe nao encontrado."
        }
    } catch {
        Write-Warning "Falha ao registrar ControlHubService: $_"
    }
}

# 3. EqualizerAPO + vinculo automatico em config.txt
if (-not $SkipEqualizerAPO) {
    try {
        $apoConfig = "C:\Program Files\EqualizerAPO\config\config.txt"
        $eqFile = Join-Path $dataDir "controlhub_eq.txt"
        if (-not (Test-Path $eqFile)) {
            Set-Content -Path $eqFile -Value "# ControlHub PC - Equalizador Parametrico 10 Bandas`nPreamp: 0 dB" -Encoding UTF8
        }

        if (-not (Test-Path $apoConfig)) {
            Write-Host "[3/3] Baixando instalador oficial EqualizerAPO 1.4.2 (~11.9 MB)..." -ForegroundColor Yellow
            $eqInstaller = Join-Path $env:TEMP "EqualizerAPO-x64-1.4.2.exe"
            if (Test-Path $eqInstaller) { Remove-Item $eqInstaller -Force -ErrorAction SilentlyContinue }

            $directUrl = "https://downloads.sourceforge.net/project/equalizerapo/1.4.2/EqualizerAPO-x64-1.4.2.exe"
            curl.exe -L -f -A "Wget/1.21.4" $directUrl -o $eqInstaller

            $validExe = $false
            if (Test-Path $eqInstaller) {
                $size = (Get-Item $eqInstaller).Length
                if ($size -gt 5000000) {
                    $hdr = [System.IO.File]::ReadAllBytes($eqInstaller)[0..1]
                    if ($hdr[0] -eq 0x4D -and $hdr[1] -eq 0x5A) { $validExe = $true }
                }
            }

            if ($validExe) {
                Write-Host "Executando instalador EqualizerAPO..." -ForegroundColor Yellow
                Write-Host "OBS: Na janela do Configurator que abrir, marque seu headset/alto-falante padrao e clique OK." -ForegroundColor Cyan
                Start-Process -FilePath $eqInstaller -ArgumentList "/S" -Wait
                Remove-Item $eqInstaller -Force -ErrorAction SilentlyContinue
            } else {
                Write-Warning "Download de EqualizerAPO retornou arquivo invalido; verifique sua conexao e tente novamente."
                Remove-Item $eqInstaller -Force -ErrorAction SilentlyContinue
            }
        } else {
            Write-Host "[3/3] EqualizerAPO ja instalado." -ForegroundColor Green
        }

        if (Test-Path $apoConfig) {
            $content = Get-Content -Path $apoConfig -Raw -ErrorAction SilentlyContinue
            if (-not ($content -match "controlhub_eq\.txt")) {
                Add-Content -Path $apoConfig -Value "`nInclude: $eqFile"
                Write-Host "Vinculado 'Include: $eqFile' em $apoConfig." -ForegroundColor Green
            }
        }
    } catch {
        Write-Warning "Aviso na etapa EqualizerAPO: $_"
    }
}

Write-Host "`n=== Resumo Final do Ambiente ===" -ForegroundColor Cyan
$svcState = (Get-Service ControlHubService -ErrorAction SilentlyContinue).Status
$pawnState = (Get-Service PawnIO -ErrorAction SilentlyContinue).Status
Write-Host (" - ControlHubService : " + ($(if ($svcState) { $svcState } else { "Nao instalado" })))
Write-Host (" - PawnIO Kernel     : " + ($(if ($pawnState) { $pawnState } else { "Nao instalado" })))
Write-Host (" - PawnIOLib.dll     : " + (Test-Path "C:\Program Files\PawnIO\PawnIOLib.dll"))
Write-Host (" - EqualizerAPO      : " + (Test-Path "C:\Program Files\EqualizerAPO\config\config.txt"))
Write-Host "`nO ControlHub UI reconectara automaticamente ao servico." -ForegroundColor Green
Read-Host "Pressione Enter para fechar esta janela"
