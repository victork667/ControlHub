#Requires -RunAsAdministrator
param(
    [string]$BinPath = (Join-Path $PSScriptRoot "..\target\release\controlhub-service.exe")
)

$resolved = (Resolve-Path $BinPath -ErrorAction Stop).Path
$serviceName = "ControlHubService"

if (Get-Service -Name $serviceName -ErrorAction SilentlyContinue) {
    Write-Host "Parando servico existente $serviceName..."
    Stop-Service -Name $serviceName -Force -ErrorAction SilentlyContinue
    sc.exe delete $serviceName | Out-Null
    Start-Sleep -Seconds 1
}

Write-Host "Registrando $serviceName em $resolved..."
sc.exe create $serviceName binPath= "`"$resolved`"" start= auto DisplayName= "ControlHub PC Hardware Service"
sc.exe description $serviceName "Servico local do ControlHub PC para perifericos HID, Core Audio e overclocking seguro."
Start-Service -Name $serviceName
Get-Service -Name $serviceName
