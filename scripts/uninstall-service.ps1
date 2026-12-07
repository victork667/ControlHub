#Requires -RunAsAdministrator
$serviceName = "ControlHubService"

if (Get-Service -Name $serviceName -ErrorAction SilentlyContinue) {
    Write-Host "Parando e removendo $serviceName..."
    Stop-Service -Name $serviceName -Force -ErrorAction SilentlyContinue
    sc.exe delete $serviceName
} else {
    Write-Host "Servico $serviceName nao esta instalado."
}
