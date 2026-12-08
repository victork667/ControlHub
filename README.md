# ControlHub PC

Hub unificado **100% em Rust nativo** para Windows 11 que centraliza a configuração de periféricos (**teclado, mouse, monitores Hz e áudio**), telemetria em tempo real, curvas de ventoinha e **overclocking seguro de GPU e CPU**, sem WebView2, Node.js ou Electron.

## Arquitetura

O workspace Cargo é dividido em três crates:

- **`shared-types`**: Contratos JSON-RPC 2.0 e DTOs compartilhados em tempo de compilação.
- **`controlhub-service` (`service/`)**: Serviço Windows nativo (suporta execução via SCM `--service` em `LocalSystem`, modo portátil e substituição elevada `--replace`), persistência SQLite (WAL + migrations + backup automático), servidor Named Pipe com DACL (`SY`/`BA`/`IU`), drivers HAL (`hidapi`, Win32 `SystemParametersInfoW`, `EnumDisplaySettingsW`/`ChangeDisplaySettingsExW`, Core Audio + vínculo automático `EqualizerAPO`, DXGI/NVAPI/NVML, `PowrProf.dll`, CPUID + `PawnIOLib.dll`), `HardwareClampValidator`, `OcBootWatchdog` (janela de 30s com auto-rollback no boot) e logs rotativos em `%PROGRAMDATA%\ControlHub\logs\`.
- **`controlhub-ui` (`ui/`)**: Interface desktop nativa acelerada por GPU (`iced 0.13` + `wgpu`) em estilo Linux Monochrome (Claro/Escuro), bandeja nativa do sistema (`Shell_NotifyIconW`), gráfico temporal e editor interativo de curva de ventoinha em `Canvas`, engine real de macros (`SendInput`), `ActiveWindowWatcher` (troca automática de perfil por `.exe`), importação/exportação `.controlhub.json`, trilha de auditoria e atalho global de pânico (`Ctrl+Shift+Alt+R`).

## Recursos Principais

- **Mouse & Teclado Reais (Windows + HID)**: Velocidade do ponteiro (`1–20`), desativação de aceleração ("Aprimorar precisão do ponteiro"), linhas de scroll (`1–12`), inversão de botões, atraso/velocidade de repetição de teclas via `SystemParametersInfoW`, iluminação QMK/VIA e HID++ Logitech quando compatível.
- **Monitores (Hz)**: Detecção automática dos displays ativos no Windows com troca real de taxa de atualização (`60 Hz`, `75 Hz`, `120 Hz`, `144 Hz`, etc.).
- **Macros Globais (`SendInput`)**: Gravação e disparo de combinações de teclas funcionando globalmente ou via botão de teste.
- **Áudio & Headset (Windows Core Audio + EqualizerAPO)**: Controle real de volume master, mudo, microfone, geração de filtro paramétrico de 10 bandas (`%PROGRAMDATA%\ControlHub\controlhub_eq.txt`) e vínculo automático `Include:` em `C:\Program Files\EqualizerAPO\config\config.txt`.
- **Overclocking GPU (NVAPI + NVML)**: Leitura real de temperatura, clocks e consumo em Watts (`nvmlDeviceGetPowerUsage`), limites reais de Power Limit do VBIOS, escrita de Core/Memory Offset e Power Limit via `nvml.dll` e detecção honesta de ventoinhas BIOS/EC em notebooks.
- **Energia & Overclocking CPU**: Plano de Energia do Windows (`Economia` / `Equilibrado` / `Alto Desempenho`), Estado Máximo do Processador (`20%–100%`) e **Turbo Boost** nativos via `PowrProf.dll`, além de limites PL1/PL2 e temperatura via `PawnIOLib.dll` + `IntelMSR.bin`.
- **Perfis Unificados & Auditoria**: Criação, importação/exportação `.controlhub.json`, reaplicação automática ao ativar perfil manual ou por executável em foco e visualização da trilha `audit_logs`.

## Documentação Técnica

- Blueprint de arquitetura e implementação: [2026-12-07-controlhub-pc-blueprint.md](docs/implementations/2026-12-07-controlhub-pc-blueprint.md)

## Como Compilar, Testar e Configurar o Ambiente

### Verificação Estática e Testes
```powershell
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
```

### Build de Produção e Empacotamento
```powershell
cargo build --release --workspace
.\scripts\package-release.ps1
```
Os binários otimizados serão gerados em `target\release\` e o pacote portátil em `dist\ControlHub-PC-win64.zip` (além do roteiro Inno Setup em `scripts\installer.iss`).

### Setup Completo do Ambiente (Admin — Recomendado)
Para habilitar escrita NVML de overclock de GPU, instalar `PawnIO` + módulos MSR e configurar `EqualizerAPO` em uma única etapa (ou pelo botão **"Configurar Ambiente (Admin)"** dentro do próprio ControlHub):
```powershell
.\scripts\setup-environment.ps1
```
Comandos individuais de serviço Windows (`--service` via SCM):
```powershell
.\scripts\install-service.ps1
.\scripts\uninstall-service.ps1
```
