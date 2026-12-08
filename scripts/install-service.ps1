#Requires -RunAsAdministrator
param(
    [string]$BinPath = (Join-Path $PSScriptRoot "..\target\release\controlhub-service.exe")
)

$resolved = (Resolve-Path $BinPath -ErrorAction Stop).Path
$serviceName = "ControlHubService"

Stop-Process -Name "controlhub-service" -Force -ErrorAction SilentlyContinue

if (Get-Service -Name $serviceName -ErrorAction SilentlyContinue) {
    Write-Host "Parando servico existente $serviceName..."
    Stop-Service -Name $serviceName -Force -ErrorAction SilentlyContinue
    sc.exe delete $serviceName | Out-Null
    Start-Sleep -Seconds 1
}

Write-Host "Registrando $serviceName em $resolved (--service, LocalSystem)..."
sc.exe create $serviceName binPath= "`"$resolved`" --service" start= auto DisplayName= "ControlHub PC Hardware Service"
sc.exe description $serviceName "Servico local privilegiado do ControlHub PC para perifericos HID, Core Audio/EQ e overclocking seguro."
sc.exe failure $serviceName reset= 86400 actions= restart/5000/restart/5000/none/0 | Out-Null
Start-Service -Name $serviceName
Get-Service -Name $serviceName
