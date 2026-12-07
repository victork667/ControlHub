# ControlHub PC

Hub unificado **100% em Rust nativo** para Windows 11 que centraliza a configuração de periféricos (**teclado, mouse e fone/áudio**), telemetria em tempo real, curvas de ventoinha e **overclocking seguro de GPU e CPU**, sem WebView2, Node.js ou Electron.

## Arquitetura

O workspace Cargo é dividido em três crates:

- **`shared-types`**: Contratos JSON-RPC 2.0 e DTOs compartilhados em tempo de compilação.
- **`controlhub-service` (`service/`)**: Serviço Windows local com persistência SQLite (WAL), servidor Named Pipe (`\\.\pipe\controlhub-ipc-v1`), drivers HAL (`hidapi`, Windows Core Audio, DXGI/NVAPI, CPUID/PawnIO), `HardwareClampValidator` e `OcBootWatchdog` (janela de confirmação de 30s com auto-rollback no boot).
- **`controlhub-ui` (`ui/`)**: Interface desktop nativa acelerada por GPU (`iced 0.13` + `wgpu`), com gráfico temporal e editor interativo de curva de ventoinha em `Canvas`, `ActiveWindowWatcher` (troca automática de perfil por `.exe`) e atalho global de pânico (`Ctrl+Shift+Alt+R`).

## Recursos Principais

- **Periféricos USB HID (`hidapi`)**: Detecção automática de teclados (genéricos e QMK/VIA), mouses e headsets; estágios de DPI (`100–32000`), polling rate (`125–8000 Hz`), debounce (`0–20 ms`) e iluminação RGB.
- **Áudio & Headset (Windows Core Audio)**: Controle real de volume master, mudo, ganho de microfone e geração de filtro paramétrico de 10 bandas (`controlhub_eq.txt` para EqualizerAPO).
- **Overclocking GPU & Curva de Fan**: Detecção via DXGI + carregamento dinâmico de `nvapi64.dll`, offsets de Core/Memory Clock, Power/Temp Limit, Zero RPM e curva interativa com proteção térmica (`RN-01`).
- **Overclocking CPU (AMD PBO2 / Intel PL1-PL2)**: Detecção via `CPUID` e verificação de `\\.\PawnIO` (compatível com HVCI/Core Isolation do Windows 11), com degradação graciosa em modo somente leitura caso `PawnIO` não esteja instalado.
- **Segurança & Auditoria**: Limites rígidos de hardware no serviço, `OcBootWatchdog` de 30s e trilha de auditoria imutável em SQLite (`audit_logs`).

## Documentação Técnica

- Blueprint completo de arquitetura e implementação: [2026-12-07-controlhub-pc-blueprint.md](docs/implementations/2026-12-07-controlhub-pc-blueprint.md)

## Como Compilar, Testar e Executar

### Pré-requisitos
- Windows 10/11 x64
- Toolchain Rust (`rustc` / `cargo`)
- *(Opcional para escrita de MSR/CPU OC)* Driver assinado **PawnIO** instalado

### Testes e Verificação Estática
```powershell
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
```

### Build de Produção
```powershell
cargo build --release --workspace
```

Os binários otimizados serão gerados em `target\release\`:
- `controlhub-service.exe` (~3,4 MB)
- `controlhub-ui.exe` (~10,5 MB)

### Execução Local (1 Clique / Modo Portátil)
Após o build, basta executar **`target\release\controlhub-ui.exe`** (duplo clique). Caso o `controlhub-service.exe` não esteja rodando como serviço do Windows, a própria UI inicia o `controlhub-service.exe` automaticamente em segundo plano sem abrir janela de terminal.

### Instalação como Serviço Windows (Opcional — sem UAC)
Para iniciar o `ControlHubService` automaticamente no boot do Windows (execute em PowerShell como Administrador):
```powershell
.\scripts\install-service.ps1
```
Para remover:
```powershell
.\scripts\uninstall-service.ps1
```
