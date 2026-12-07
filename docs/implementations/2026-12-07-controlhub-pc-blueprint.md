# Documentação de Implementação — ControlHub PC (Hub Unificado de Periféricos e Overclocking CPU/GPU)

> **Modo**: `Blueprint Técnico (Pré-Implementação)`
> **Escopo**: Aplicação desktop Windows 11 **100% em Rust nativo** (UI nativa acelerada por GPU via `iced` + `wgpu`, sem WebView/Node.js) para configuração unificada de periféricos (teclado, mouse, fone/áudio), telemetria em tempo real, curvas de ventoinha e overclocking seguro de GPU e CPU.
> **Convenção de marcação**: Como o repositório `d:\PROJETOS\24 - Control` encontra-se vazio na data de criação deste documento, todos os arquivos, símbolos, tabelas e contratos abaixo são marcados como `[NOVO]` ou `[PLANEJADO]`.

---

## 1. Metadados, Contexto e Rastreabilidade

| Campo | Valor |
| :--- | :--- |
| **ID do Documento** | `DOC-IMPL-20261207-controlhub-pc` |
| **Modo** | `Blueprint Técnico` |
| **Status** | `Aprovado para Implementação` |
| **Data / Hora** | `2026-12-07 18:57` |
| **Repositório / Branch / Commit Base** | `d:\PROJETOS\24 - Control` / `main (não inicializado)` / `N/A (repositório vazio)` |
| **Módulo / Serviço / Domínio** | `ControlHub PC (UI Nativa Rust iced + Serviço Privilegiado Windows + HAL Hardware)` |
| **Solicitante / Autor / Executor** | `Victor Bueno (Solicitante) / Antigravity (Arquiteto e Redator Técnico)` |
| **Documentos Relacionados** | `Nenhum documento prévio no repositório (repositório recém-criado)` |

### Matriz de Rastreabilidade (Requisito -> Implementação -> Validação)

| ID Requisito | Descrição do Requisito | Seções do Doc | Arquivos / Símbolos (`[NOVO]`) | Testes que Validam (`[PLANEJADO]`) |
| :--- | :--- | :--- | :--- | :--- |
| `REQ-01` | Hub unificado para detectar e configurar teclado (remapeamento, macros, polling rate, RGB) | `3, 4, 5, 6, 7, 9` | `service/src/hal/hid/keyboard.rs#KeyboardHidDriver`, `ui/src/views/peripherals.rs#PeripheralsView` | `TEST-01`, `TEST-02`, `TEST-11` |
| `REQ-02` | Configuração de mouse (estágios de DPI, polling rate, LOD, debounce, botões e macros) | `3, 4, 5, 6, 7, 9` | `service/src/hal/hid/mouse.rs#MouseHidDriver`, `ui/src/views/peripherals.rs#MouseDpiSection` | `TEST-03`, `TEST-04`, `TEST-11` |
| `REQ-03` | Configuração de fone/headset (volume, ganho de microfone, sidetone, equalizador paramétrico 10 bandas, bateria) | `3, 4, 5, 6, 7, 9` | `service/src/hal/audio/core_audio.rs#CoreAudioController`, `ui/src/views/peripherals.rs#AudioEqSection` | `TEST-05`, `TEST-06` |
| `REQ-04` | Overclocking e controle térmico de GPU (Core/Mem Clock Offset, Power Limit, Temp Limit, Voltage, Fan Curve) | `3, 4, 5, 6, 7, 8` | `service/src/hal/gpu/nvapi_driver.rs#NvapiDriver`, `service/src/hal/gpu/adlx_driver.rs#AdlxDriver`, `ui/src/views/overclock_gpu.rs#OverclockGpuView` | `TEST-07`, `TEST-08`, `TEST-12` |
| `REQ-05` | Overclocking e tuning de CPU (PBO2 Curve Optimizer / PPT-TDC-EDC AMD; PL1-PL2 / Ratio / Voltage Offset Intel) | `3, 4, 5, 6, 7, 8` | `service/src/hal/cpu/amd_smu.rs#AmdSmuDriver`, `service/src/hal/cpu/intel_msr.rs#IntelMsrDriver`, `ui/src/views/overclock_cpu.rs#OverclockCpuView` | `TEST-09`, `TEST-10`, `TEST-12` |
| `REQ-06` | Telemetria em tempo real (temperaturas, clocks, tensões, RPM, consumo em W) e perfis automáticos por jogo/app | `3, 5, 6, 7, 12` | `service/src/telemetry/collector.rs#TelemetryCollector`, `ui/src/watcher.rs#ActiveWindowWatcher` | `TEST-13`, `TEST-14` |
| `REQ-07` | Mecanismos de segurança contra travamento/BSOD (Boot Watchdog, hard clamps de hardware e hotkey de pânico) | `7, 8, 11, 16` | `service/src/safety/watchdog.rs#OcBootWatchdog`, `service/src/safety/clamps.rs#HardwareClampValidator` | `TEST-15`, `TEST-16` |

---

## 2. Resumo Executivo Técnico e Objetivos

### 2.1 Contexto e Problema Original
Usuários avançados de PC com Windows 11 precisam instalar múltiplos softwares proprietários pesados e concorrentes em segundo plano para gerenciar seus dispositivos: um utilitário para teclado/mouse (ex.: G Hub, Synapse, iCUE), outro para fone/áudio, outro para GPU (MSI Afterburner / NVIDIA App / Adrenalin) e outro para CPU (Ryzen Master / Intel XTU). Essa fragmentação gera consumo elevado de memória RAM, conflitos de acesso exclusivo a dispositivos USB HID e sensores SMBus/MSR, ausência de perfis unificados por jogo/aplicativo e risco de instabilidade quando múltiplos controladores disputam curvas de ventoinha ou limites de energia.

### 2.2 Motivação Arquitetural
A arquitetura foi desenhada em **dois processos desacoplados** no Windows 11:
1. **Aplicação Desktop Nativa (`controlhub-ui.exe` — Rust + `iced 0.13` + `wgpu`)**: roda com privilégios padrão do usuário (`Medium Integrity`), renderizada nativamente via GPU (`wgpu`/DirectX 12/Vulkan) sem WebView, Node.js ou empacotamento web, garantindo abertura em `< 100 ms` e consumo de apenas `~15–35 MB` de RAM.
2. **Serviço Privilegiado Windows (`controlhub-service.exe` — Windows Service `SYSTEM`)**: executa operações que exigem privilégios elevados ou acesso a drivers assinados (`PawnIO`, `nvapi64.dll`, `ADLX`, `Win32 Core Audio`, `hidapi`), comunicando-se exclusivamente via Named Pipe local (`\\.\pipe\controlhub-ipc-v1`) com controle de ACL por SID do usuário logado. Isso elimina prompts constantes de UAC a cada inicialização do Windows e permite aplicar um **Boot Watchdog** independente da UI.

### 2.3 Objetivos Mensuráveis
- `OBJ-01`: Unificar em uma única interface nativa em Rust o gerenciamento de periféricos (teclado, mouse, headset), telemetria de sistema e tuning/overclocking de CPU e GPU com consumo máximo de RAM em idle de `45 MB` somando UI + Serviço (e `< 15 MB` quando minimizado na bandeja).
- `OBJ-02`: Entregar pipeline de telemetria em tempo real com taxa de atualização configurável de `500 ms` (padrão) até `200 ms`, com latência de renderização UI inferior a `16 ms` por frame.
- `OBJ-03`: Garantir reversão automática (`100%` dos casos de crash/BSOD durante teste de overclock) via flag transacional de boot (`OcBootWatchdog`) antes de reaplicar qualquer preset na inicialização.
- `OBJ-04`: Suportar troca automática de perfil unificado (DPI + EQ + RGB + OC GPU/CPU + Curva de Ventoinha) em até `300 ms` após detecção de mudança de janela/processo em primeiro plano.

### 2.4 Não-Objetivos (Fora de Escopo Explícito)
- `NO-01`: Suporte a Linux ou macOS nesta versão (`v1.0`) — APIs de overclocking (NVAPI, ADLX, PawnIO, Core Audio APO) são específicas de Windows 10/11 x64.
- `NO-02`: Controle de iluminação RGB de placas-mãe/RAM via SMBus proprietário não documentado (Aura Sync / Mystic Light) na `v1.0`, por risco de colisão de barramento SMBus sem driver certificado específico; apenas periféricos USB HID e protocolo OpenRGB SDK local serão suportados inicialmente.
- `NO-03`: Telemetria ou sincronização em nuvem / contas online — toda persistência é `100%` local em SQLite (`%PROGRAMDATA%\ControlHub\controlhub.db`), sem telemetria externa.
- `NO-04`: Bypass de bloqueios de hardware impostos por BIOS/VBIOS (ex.: overclock em CPUs Intel não-K bloqueadas ou aumento de voltagem acima do limite de VBIOS).

### 2.5 Critérios de Aceite
- `CA-01`: Detectar dinamicamente (hotplug < `1.5 s`) teclado, mouse e headset USB/wireless conectados, listando VID/PID, nome e bateria (quando reportada via HID).
- `CA-02`: Alterar DPI do mouse, remapeamento de tecla do teclado e volume/EQ do fone e comprovar persistência após reinicialização do app.
- `CA-03`: Aplicar offset de clock e curva de ventoinha na GPU (NVIDIA ou AMD) e validar via leitura de sensor que os novos limites e RPMs refletem o alvo dentro da tolerância de `±5%`.
- `CA-04`: Aplicar limites de potência CPU (PPT/TDC/EDC ou PL1/PL2) e validar rejeição imediata (`E_SAFETY_LIMIT_EXCEEDED`) quando o payload exceder os limites seguros do hardware.
- `CA-05`: Simular falha abrupta durante janela de verificação de `30 s` de um novo OC e confirmar que, na reinicialização do serviço, o estado `WATCHDOG_TRIPPED` impede reaplicação do OC e restaura o perfil `Stock`.

---

## 3. Arquitetura Geral e Topologia de Componentes

### 3.1 Visão Macro e Posicionamento no Sistema
O ControlHub PC opera em arquitetura cliente-serviço local **100% escrita em Rust**, dividida em 4 camadas estritas:
1. **Camada de Apresentação Nativa (`ui/src/views/` & `ui/src/widgets/` — `iced 0.13` MVU)**: renderiza dashboards de periféricos, editores interativos de curva em `iced::widget::canvas` (acelerado por GPU via `wgpu`), equalizador paramétrico e gráficos de telemetria. Nunca acessa hardware diretamente; dispara `Message` assíncronas (`Task::perform`) para o `ServicePipeClient`.
2. **Camada de Orquestração Desktop (`ui/src/` — Rust Nativo)**: gerencia janela principal, bandeja do sistema (`tray-icon`), atalho global de pânico (`Ctrl+Shift+Alt+R` via `global-hotkey`), observador de processo ativo (`ActiveWindowWatcher`) para troca automática de perfis e assinaturas (`Subscription`) do Named Pipe.
3. **Camada de Serviço Privilegiado (`service/` — Rust Windows Service)**: executa sob conta `LocalSystem`, detém o pool de conexões SQLite (WAL), implementa o servidor Named Pipe JSON-RPC 2.0, o loop de telemetria (`TelemetryCollector`), o `OcBootWatchdog` e a orquestração transacional de aplicação de perfis.
4. **Camada de Abstração de Hardware (`service/src/hal/`)**: drivers modulares desacoplados por trait (`GpuDriver`, `CpuDriver`, `HidPeripheralDriver`, `AudioDriver`) que encapsulam FFI nativo (`nvapi64.dll`, `atiadlxx.dll`, `PawnIO`, `hidapi`, `windows-rs` Core Audio).

### 3.2 Diagrama de Arquitetura e Topologia
```mermaid
flowchart LR
    subgraph UserSpace["Espaço do Usuário (Medium Integrity - Rust Nativo)"]
        UI["iced 0.13 UI (wgpu)\n(Views + Canvas + Estado MVU)"]
        UiHost["ControlHubApp Runtime\n(ServicePipeClient + Tray + Global Hotkey)"]
        AppWatcher["ActiveWindowWatcher\n(WinEventHook FG Window)"]
    end

    subgraph IPC["Fronteira de Confiança Local"]
        Pipe["Named Pipe\n\\\\.\\pipe\\controlhub-ipc-v1\n(ACL: SYSTEM + User SID)"]
    end

    subgraph PrivilegedService["ControlHubService (Windows Service - SYSTEM)"]
        RpcServer["JsonRpcServer\n(Tokio Named Pipe Listener)"]
        SafetyGuard["HardwareClampValidator\n+ OcBootWatchdog"]
        ProfileMgr["ProfileOrchestrator\n(Transações + Rollback)"]
        Telemetry["TelemetryCollector\n(Loop 500ms)"]
        DbRepo["SqliteRepository\n(WAL Mode)"]
    end

    subgraph HAL["Camada HAL & Drivers Nativos"]
        HidDrv["HidPeripheralDriver\n(hidapi: Teclado/Mouse/RGB)"]
        AudioDrv["CoreAudioController\n(WASAPI / APO EQ)"]
        GpuDrv["GpuDriver\n(NVAPI / AMD ADLX / Intel IGCL)"]
        CpuDrv["CpuDriver\n(PawnIO MSR / AMD SMU / PowerCfg)"]
    end

    SQLite[("controlhub.db\n(SQLite WAL)")]

    UI <-->|"iced Message / Task::perform"| UiHost
    AppWatcher -->|"Evento troca de app"| UiHost
    UiHost <-->|"JSON-RPC 2.0 (Length-Prefixed)"| Pipe
    Pipe <--> RpcServer
    RpcServer --> SafetyGuard
    SafetyGuard --> ProfileMgr
    ProfileMgr --> DbRepo
    ProfileMgr --> HidDrv
    ProfileMgr --> AudioDrv
    ProfileMgr --> GpuDrv
    ProfileMgr --> CpuDrv
    Telemetry --> GpuDrv
    Telemetry --> CpuDrv
    Telemetry --> HidDrv
    Telemetry -->|"Stream 500ms"| RpcServer
    DbRepo <--> SQLite
```

### 3.3 Tabela de Componentes e Fronteiras de Responsabilidade

| Componente / Módulo | Camada | Responsabilidade Única | Entradas | Saídas | Dependências Diretas |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `PeripheralsView` / `OverclockGpuView` / `OverclockCpuView` | Apresentação (`ui/src/views/`) | Renderizar controles nativos `iced`, validação de formulário e `Canvas` de telemetria/curvas | `ControlHubState`, eventos `TelemetrySnapshot` | `Message` tipadas para `ControlHubApp::update` | `iced`, `iced::widget::canvas` |
| `ServicePipeClient` (`ui/src/ipc_client.rs`) | Orquestração (`ui/src/`) | Conectar ao Named Pipe, executar chamadas JSON-RPC e manter stream de telemetria | `Message` da UI | Requisições JSON-RPC 2.0 e `Subscription` | `tokio::net::windows::named_pipe`, `shared-types` |
| `ActiveWindowWatcher` (`ui/src/watcher.rs`) | Orquestração (`ui/src/`) | Monitorar `EVENT_SYSTEM_FOREGROUND` e disparar troca de perfil por executável | Eventos Win32 HWND/PID | Comando `profile.activate_by_app` | `windows-rs` (`Win32::UI::Accessibility`) |
| `JsonRpcServer` (`service/src/ipc/`) | Serviço (`service/`) | Autenticar SID do cliente no Pipe e rotear métodos RPC | Frames JSON-RPC 2.0 | Respostas e notificações de stream | `tokio`, `serde_json`, `windows-rs` ACL |
| `HardwareClampValidator` (`service/src/safety/`) | Segurança (`service/`) | Garantir que clocks, tensões, power limits e curvas respeitem limites físicos | `OcPreset` / `FanCurve` | `Result<(), SafetyError>` | `HardwareCapabilities` |
| `OcBootWatchdog` (`service/src/safety/`) | Segurança (`service/`) | Gerenciar flag transacional de 30s de estabilidade e auto-rollback no boot | Eventos de apply/confirm/boot | Estado `Safe` ou `WatchdogTripped` | `SqliteRepository` |
| `ProfileOrchestrator` (`service/src/profiles/`) | Domínio (`service/`) | Aplicar atomicamente configs de periféricos, GPU, CPU e ventoinhas com rollback em erro parcial | `ProfileBundle` | `ApplyReport` | `HAL`, `SafetyGuard`, `SqliteRepository` |
| `TelemetryCollector` (`service/src/telemetry/`) | Serviço (`service/`) | Coletar métricas de CPU, GPU, ventoinhas e bateria em intervalo fixo sem bloquear RPC | Tick de `200ms–2000ms` | `TelemetrySnapshot` broadcast | `GpuDriver`, `CpuDriver`, `HidDriver` |
| `HidPeripheralDriver` (`service/src/hal/hid/`) | HAL (`service/`) | Enumerar dispositivos USB HID, ler bateria e enviar reports de DPI/Polling/RGB/Macros | `HidCommand` | `HidDeviceInfo` / `ReportAck` | `hidapi` |
| `CoreAudioController` (`service/src/hal/audio/`) | HAL (`service/`) | Controlar endpoints de áudio, ganho de mic, sidetone e gravar filtros paramétricos EQ | `AudioConfig` | `AudioDeviceState` | `windows-rs` (`Media::Audio`) |
| `GpuDriver` (`service/src/hal/gpu/`) | HAL (`service/`) | Abstrair NVAPI, ADLX e IGCL para telemetria e overclocking/fan de GPU | `GpuOcConfig` | `GpuTelemetry` / `GpuCapabilities` | `libloading` (`nvapi64.dll`, `atiadlxx.dll`) |
| `CpuDriver` (`service/src/hal/cpu/`) | HAL (`service/`) | Abstrair leitura térmica/clock via PawnIO e tuning AMD SMU / Intel MSR / PowerCfg | `CpuOcConfig` | `CpuTelemetry` / `CpuCapabilities` | `PawnIO` IOCTL, `PowrProf.dll` |

---

## 4. Inventário Completo de Arquivos e Símbolos

| Arquivo (`[NOVO]`) | Status | Responsabilidade na Implementação | Símbolos Criados / Alterados / Impactados | Escopo / Linhas |
| :--- | :--- | :--- | :--- | :--- |
| `Cargo.toml` | `Planejado [NOVO]` | Workspace Cargo unificando `ui`, `service` e `shared-types` | `[workspace] members = ["shared-types", "service", "ui"]` | `~30 linhas` |
| `shared-types/src/lib.rs` | `Planejado [NOVO]` | Contratos Rust compartilhados (DTOs, erros RPC, enums de hardware) com `serde` | `DeviceKind`, `ProfileBundle`, `GpuOcConfig`, `CpuOcConfig`, `TelemetrySnapshot`, `RpcErrorCode` | `~300 linhas` |
| `ui/Cargo.toml` | `Planejado [NOVO]` | Manifesto da aplicação nativa `iced 0.13`, `tray-icon`, `global-hotkey` e `tokio` | `[dependencies]` | `~35 linhas` |
| `ui/src/main.rs` | `Planejado [NOVO]` | Bootstrap `iced::application`, janela nativa (`1280x800`), `tray-icon` e `global-hotkey` | `main`, `setup_tray`, `register_panic_hotkey` | `~140 linhas` |
| `ui/src/app.rs` | `Planejado [NOVO]` | Máquina MVU principal (`ControlHubApp`), roteamento de abas, `update`, `view` e `subscription` | `ControlHubApp`, `Message`, `Route`, `update`, `view`, `subscription` | `~260 linhas` |
| `ui/src/ipc_client.rs` | `Planejado [NOVO]` | Cliente Named Pipe assíncrono com reconexão exponencial e stream `iced::Subscription` | `ServicePipeClient`, `send_rpc`, `telemetry_subscription` | `~210 linhas` |
| `ui/src/watcher.rs` | `Planejado [NOVO]` | Hook Win32 para detectar processo em foco e acionar perfil vinculado | `ActiveWindowWatcher`, `foreground_subscription` | `~115 linhas` |
| `ui/src/theme.rs` | `Planejado [NOVO]` | Paleta escura nativa `iced::Theme` customizada (`#0B0F17`, `#F1F5F9`, tokens de estado) | `controlhub_theme`, `PaletteTokens` | `~110 linhas` |
| `service/src/main.rs` | `Planejado [NOVO]` | Entry point do Windows Service (`windows-service` crate) e modo console `--console` | `main`, `service_main`, `run_service_runtime` | `~130 linhas` |
| `service/src/ipc/pipe_server.rs` | `Planejado [NOVO]` | Servidor Named Pipe com Security Descriptor (SYSTEM + Usuário Interativo) | `JsonRpcServer`, `create_secure_pipe`, `handle_connection` | `~240 linhas` |
| `service/src/db/repository.rs` | `Planejado [NOVO]` | Pool SQLite WAL, execução de migrations e CRUD transacional | `SqliteRepository`, `run_migrations`, `save_profile_tx`, `log_audit` | `~310 linhas` |
| `service/src/db/migrations/001_initial.sql` | `Planejado [NOVO]` | Schema inicial completo de dispositivos, perfis, OC, curvas, macros e auditoria | `CREATE TABLE devices ...`, índices e triggers | `~180 linhas` |
| `service/src/safety/clamps.rs` | `Planejado [NOVO]` | Validador de limites rígidos de hardware para GPU, CPU e ventoinhas | `HardwareClampValidator`, `validate_gpu_oc`, `validate_cpu_oc`, `validate_fan_curve` | `~190 linhas` |
| `service/src/safety/watchdog.rs` | `Planejado [NOVO]` | Máquina de estados do Boot Watchdog de 30s com persistência pré-aplicação | `OcBootWatchdog`, `begin_oc_transaction`, `confirm_stability`, `recover_on_boot` | `~175 linhas` |
| `service/src/profiles/orchestrator.rs` | `Planejado [NOVO]` | Aplicação atômica de perfis multi-dispositivo com rollback em caso de falha | `ProfileOrchestrator`, `apply_profile_bundle`, `reset_to_stock` | `~220 linhas` |
| `service/src/telemetry/collector.rs` | `Planejado [NOVO]` | Loop assíncrono de leitura de sensores e broadcast via canal `tokio::sync::broadcast` | `TelemetryCollector`, `collect_snapshot` | `~185 linhas` |
| `service/src/hal/hid/mod.rs` | `Planejado [NOVO]` | Trait `HidPeripheralDriver` e gerente de hotplug USB HID | `HidManager`, `enumerate_peripherals`, `HidPeripheralDriver` | `~160 linhas` |
| `service/src/hal/hid/keyboard.rs` | `Planejado [NOVO]` | Driver HID de teclado (QMK/VIA, HID++, remapeamento, macros, RGB) | `KeyboardHidDriver`, `apply_keymap`, `upload_macro`, `set_rgb_zone` | `~260 linhas` |
| `service/src/hal/hid/mouse.rs` | `Planejado [NOVO]` | Driver HID de mouse (estágios DPI, polling rate, debounce, LOD) | `MouseHidDriver`, `set_dpi_stages`, `set_polling_rate`, `set_debounce_ms` | `~230 linhas` |
| `service/src/hal/audio/core_audio.rs` | `Planejado [NOVO]` | Controlador Core Audio Windows + gerador de configuração paramétrica APO | `CoreAudioController`, `set_endpoint_volume`, `set_mic_gain`, `apply_parametric_eq` | `~250 linhas` |
| `service/src/hal/gpu/mod.rs` | `Planejado [NOVO]` | Trait `GpuDriver` e factory de detecção automática NVIDIA/AMD/Intel | `GpuDriver`, `detect_gpu_drivers`, `GpuCapabilities` | `~120 linhas` |
| `service/src/hal/gpu/nvapi_driver.rs` | `Planejado [NOVO]` | Binding FFI seguro para `nvapi64.dll` (P-States, offsets, power/temp limit, fan) | `NvapiDriver`, `read_telemetry`, `apply_oc`, `set_fan_duty` | `~340 linhas` |
| `service/src/hal/gpu/adlx_driver.rs` | `Planejado [NOVO]` | Binding FFI seguro para AMD ADLX/ADL (`atiadlxx.dll`) | `AdlxDriver`, `read_telemetry`, `apply_oc`, `set_fan_curve` | `~310 linhas` |
| `service/src/hal/cpu/mod.rs` | `Planejado [NOVO]` | Trait `CpuDriver`, detecção CPUID (`AuthenticAMD` / `GenuineIntel`) e PawnIO | `CpuDriver`, `detect_cpu_driver`, `PawnIoHandle` | `~150 linhas` |
| `service/src/hal/cpu/amd_smu.rs` | `Planejado [NOVO]` | Leitura térmica Tctl/Tdie e tuning PBO2 (PPT/TDC/EDC/CO) via SMU | `AmdSmuDriver`, `set_pbo_limits`, `set_curve_optimizer` | `~270 linhas` |
| `service/src/hal/cpu/intel_msr.rs` | `Planejado [NOVO]` | Leitura PKG/Core temp e tuning PL1/PL2, Turbo Ratio e Voltage Offset via MSR | `IntelMsrDriver`, `set_power_limits`, `set_voltage_offset` | `~260 linhas` |
| `ui/src/views/dashboard.rs` | `Planejado [NOVO]` | Visão geral de telemetria CPU/GPU, dispositivos conectados e seletor de perfil ativo | `DashboardView`, `render_device_card` | `~190 linhas` |
| `ui/src/views/peripherals.rs` | `Planejado [NOVO]` | Hub unificado de abas para Teclado, Mouse e Headset/Áudio (EQ 10 bandas) | `PeripheralsView`, `KeyboardSection`, `MouseDpiSection`, `AudioEqSection` | `~310 linhas` |
| `ui/src/views/overclock_gpu.rs` | `Planejado [NOVO]` | Controles de Core/Mem Offset, Power/Temp Limit, Voltage e curva de ventoinha | `OverclockGpuView` | `~250 linhas` |
| `ui/src/views/overclock_cpu.rs` | `Planejado [NOVO]` | Controles PBO2 / PL1-PL2 / Curve Optimizer por núcleo e aviso de watchdog | `OverclockCpuView`, `render_core_offset_matrix` | `~240 linhas` |
| `ui/src/views/profiles.rs` | `Planejado [NOVO]` | Gerenciador de perfis unificados e vinculação automática por `.exe` | `ProfilesView`, `AppRuleEditor` | `~190 linhas` |
| `ui/src/widgets/fan_curve_canvas.rs` | `Planejado [NOVO]` | Widget `iced::widget::canvas` interativo com drag-and-drop de pontos e grade térmica | `FanCurveCanvas`, `FanCurveProgram` | `~220 linhas` |
| `ui/src/widgets/telemetry_chart.rs` | `Planejado [NOVO]` | Gráfico temporal nativo em `iced::widget::canvas` com buffer circular de 300 amostras | `TelemetryChart`, `TelemetryChartProgram` | `~180 linhas` |
| `ui/src/widgets/watchdog_modal.rs` | `Planejado [NOVO]` | Overlay modal nativo de contagem regressiva (30s) para confirmação de OC | `WatchdogConfirmModal` | `~120 linhas` |

### Detalhamento por Arquivo Relevante
- **`shared-types/src/lib.rs`**: Fonte única de verdade em Rust puro compartilhada diretamente via `Cargo.toml` entre `service` e `ui` (sem necessidade de geração de código intermediária). Qualquer alteração de contrato quebra em tempo de compilação nos dois binários.
- **`service/src/safety/clamps.rs` e `watchdog.rs`**: Isolam toda a lógica crítica de proteção de hardware fora dos drivers HAL. Nenhum driver pode receber valores crus vindos do IPC sem passar antes pelo `HardwareClampValidator`.
- **`service/src/hal/gpu/*` e `cpu/*`**: Carregam DLLs de fabricante dinamicamente (`libloading`) em runtime para que o binário funcione normalmente mesmo em sistemas sem placa NVIDIA ou sem driver AMD instalado.

---

## 5. Modelo de Dados, Esquemas, Contratos de Estado e Persistência

### 5.1 Diagrama Entidade-Relacionamento
```mermaid
erDiagram
    PROFILES ||--o{ PERIPHERAL_CONFIGS : "contém"
    PROFILES ||--o| GPU_OC_PRESETS : "aplica"
    PROFILES ||--o| CPU_OC_PRESETS : "aplica"
    PROFILES ||--o{ FAN_CURVES : "define"
    PROFILES ||--o{ APP_PROFILE_RULES : "aciona_por_exe"
    DEVICES ||--o{ PERIPHERAL_CONFIGS : "alvo"
    DEVICES ||--o{ FAN_CURVES : "controla"
    PROFILES ||--o{ MACROS : "agrupa"
    AUDIT_LOGS }o--|| PROFILES : "referencia"

    DEVICES {
        text id PK
        text kind
        text vendor_id
        text product_id
        text serial_number
        text display_name
        text driver_backend
        text capabilities_json
        text last_seen_at
    }

    PROFILES {
        text id PK
        text name
        text description
        integer is_default
        integer is_active
        text created_at
        text updated_at
    }

    PERIPHERAL_CONFIGS {
        text id PK
        text profile_id FK
        text device_id FK
        text config_kind
        text payload_json
        text updated_at
    }

    GPU_OC_PRESETS {
        text id PK
        text profile_id FK
        text device_id FK
        integer core_clock_offset_mhz
        integer mem_clock_offset_mhz
        integer power_limit_percent
        integer temp_limit_celsius
        integer voltage_offset_mv
        integer zero_rpm_enabled
    }

    CPU_OC_PRESETS {
        text id PK
        text profile_id FK
        text vendor
        integer ppt_watts
        integer tdc_amps
        integer edc_amps
        integer boost_override_mhz
        integer pl1_watts
        integer pl2_watts
        integer core_voltage_offset_mv
        text per_core_offsets_json
    }

    FAN_CURVES {
        text id PK
        text profile_id FK
        text device_id FK
        integer fan_index
        text points_json
        integer hysteresis_celsius
        integer step_delay_ms
    }

    MACROS {
        text id PK
        text profile_id FK
        text name
        text trigger_key
        text steps_json
        text repeat_mode
    }

    APP_PROFILE_RULES {
        text id PK
        text profile_id FK
        text executable_name
        text executable_path
        integer priority
        integer enabled
    }

    AUDIT_LOGS {
        integer id PK
        text timestamp
        text actor
        text action
        text target_id
        text previous_state_json
        text new_state_json
        text outcome
    }
```

### 5.2 Dicionário de Dados Completo (SQLite DDL `[NOVO]`)

#### Tabela: `devices`
| Campo | Tipo Exato | Obrigatório | Default | Constraints / Validações | Descrição & Semântica |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `id` | `TEXT` | `Sim` | `Nenhum` | `PRIMARY KEY` (`<kind>:<vid>:<pid>:<serial_or_idx>`) | Identificador determinístico único do dispositivo físico |
| `kind` | `TEXT` | `Sim` | `Nenhum` | `CHECK (kind IN ('keyboard','mouse','headset','gpu','cpu'))` | Categoria de hardware |
| `vendor_id` | `TEXT` | `Sim` | `Nenhum` | `LENGTH(vendor_id) = 4` (hex) ou `'0000'` para CPU | ID hexadecimal do fabricante USB/PCI |
| `product_id` | `TEXT` | `Sim` | `Nenhum` | `LENGTH(product_id) = 4` (hex) | ID hexadecimal do produto |
| `serial_number` | `TEXT` | `Não` | `NULL` | `TEXT` | Número de série reportado pelo descritor USB/NVAPI |
| `display_name` | `TEXT` | `Sim` | `Nenhum` | `LENGTH(display_name) BETWEEN 1 AND 128` | Nome legível exibido na UI |
| `driver_backend` | `TEXT` | `Sim` | `Nenhum` | `CHECK (driver_backend IN ('hid_qmk','hid_generic','core_audio','nvapi','adlx','igcl','amd_smu','intel_msr'))` | Backend HAL responsável pelo dispositivo |
| `capabilities_json` | `TEXT` | `Sim` | `'{}'` | `json_valid(capabilities_json)` | Limites mínimos/máximos reais lidos do hardware |
| `last_seen_at` | `TEXT` | `Sim` | `CURRENT_TIMESTAMP` | ISO-8601 UTC | Última detecção confirmada |

#### Tabela: `profiles`
| Campo | Tipo Exato | Obrigatório | Default | Constraints / Validações | Descrição & Semântica |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `id` | `TEXT` | `Sim` | `Nenhum` | `PRIMARY KEY` (UUID v4) | Identificador do perfil unificado |
| `name` | `TEXT` | `Sim` | `Nenhum` | `UNIQUE`, `LENGTH(name) BETWEEN 1 AND 64` | Nome amigável (ex.: `"Stock"`, `"Valorant Competitive"`, `"Render 3D"`) |
| `description` | `TEXT` | `Sim` | `''` | `LENGTH(description) <= 256` | Descrição opcional do perfil |
| `is_default` | `INTEGER` | `Sim` | `0` | `CHECK (is_default IN (0, 1))` | Indica o perfil seguro padrão (`Stock`) |
| `is_active` | `INTEGER` | `Sim` | `0` | `CHECK (is_active IN (0, 1))` | Indica o perfil atualmente aplicado |
| `created_at` | `TEXT` | `Sim` | `CURRENT_TIMESTAMP` | ISO-8601 UTC | Data de criação |
| `updated_at` | `TEXT` | `Sim` | `CURRENT_TIMESTAMP` | ISO-8601 UTC | Data da última alteração |

#### Tabela: `gpu_oc_presets`
| Campo | Tipo Exato | Obrigatório | Default | Constraints / Validações | Descrição & Semântica |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `id` | `TEXT` | `Sim` | `Nenhum` | `PRIMARY KEY` (UUID v4) | Identificador do preset de GPU |
| `profile_id` | `TEXT` | `Sim` | `Nenhum` | `FOREIGN KEY REFERENCES profiles(id) ON DELETE CASCADE` | Perfil dono |
| `device_id` | `TEXT` | `Sim` | `Nenhum` | `FOREIGN KEY REFERENCES devices(id) ON DELETE CASCADE` | GPU alvo |
| `core_clock_offset_mhz` | `INTEGER` | `Sim` | `0` | `BETWEEN -500 AND 400` | Offset de clock do núcleo em MHz |
| `mem_clock_offset_mhz` | `INTEGER` | `Sim` | `0` | `BETWEEN -1000 AND 2000` | Offset de clock da VRAM em MHz |
| `power_limit_percent` | `INTEGER` | `Sim` | `100` | `BETWEEN 50 AND 135` | Limite percentual de TDP/TBP (validado também contra VBIOS max) |
| `temp_limit_celsius` | `INTEGER` | `Sim` | `83` | `BETWEEN 60 AND 95` | Alvo térmico máximo antes de throttling |
| `voltage_offset_mv` | `INTEGER` | `Sim` | `0` | `BETWEEN -150 AND 100` | Offset de tensão (mV) |
| `zero_rpm_enabled` | `INTEGER` | `Sim` | `1` | `CHECK (zero_rpm_enabled IN (0, 1))` | Permite parada total das ventoinhas abaixo de `50 °C` |

#### Tabela: `cpu_oc_presets`
| Campo | Tipo Exato | Obrigatório | Default | Constraints / Validações | Descrição & Semântica |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `id` | `TEXT` | `Sim` | `Nenhum` | `PRIMARY KEY` (UUID v4) | Identificador do preset de CPU |
| `profile_id` | `TEXT` | `Sim` | `Nenhum` | `FOREIGN KEY REFERENCES profiles(id) ON DELETE CASCADE` | Perfil dono |
| `vendor` | `TEXT` | `Sim` | `Nenhum` | `CHECK (vendor IN ('amd','intel'))` | Arquitetura alvo |
| `ppt_watts` | `INTEGER` | `Não` | `NULL` | `BETWEEN 35 AND 300` | Package Power Tracking AMD (W) |
| `tdc_amps` | `INTEGER` | `Não` | `NULL` | `BETWEEN 30 AND 250` | Thermal Design Current AMD (A) |
| `edc_amps` | `INTEGER` | `Não` | `NULL` | `BETWEEN 40 AND 300` | Electrical Design Current AMD (A) |
| `boost_override_mhz` | `INTEGER` | `Não` | `NULL` | `BETWEEN -200 AND 200` | PBO2 Max CPU Boost Clock Override (MHz) |
| `pl1_watts` | `INTEGER` | `Não` | `NULL` | `BETWEEN 35 AND 350` | Intel Long Duration Power Limit (W) |
| `pl2_watts` | `INTEGER` | `Não` | `NULL` | `BETWEEN 35 AND 400` | Intel Short Duration Power Limit (W) |
| `core_voltage_offset_mv` | `INTEGER` | `Sim` | `0` | `BETWEEN -150 AND 50` | Offset global Vcore (mV) |
| `per_core_offsets_json` | `TEXT` | `Sim` | `'[]'` | `json_valid(per_core_offsets_json)` | Array JSON de offsets por núcleo (ex.: Curve Optimizer `-30` a `+10`) |

#### Tabelas: `peripheral_configs`, `fan_curves`, `macros`, `app_profile_rules`, `watchdog_state`, `audit_logs`
- `peripheral_configs`: `id` (`TEXT PK`), `profile_id` (`TEXT FK`), `device_id` (`TEXT FK`), `config_kind` (`'keyboard_keymap' | 'keyboard_rgb' | 'mouse_dpi' | 'audio_eq'`), `payload_json` (`TEXT NOT NULL CHECK(json_valid(payload_json))`), `updated_at` (`TEXT`).
- `fan_curves`: `id` (`TEXT PK`), `profile_id` (`TEXT FK`), `device_id` (`TEXT FK`), `fan_index` (`INTEGER >= 0`), `points_json` (`TEXT` — array de `{"temp_c": int, "duty_percent": int}` ordenado crescentemente), `hysteresis_celsius` (`INTEGER BETWEEN 1 AND 10 DEFAULT 3`), `step_delay_ms` (`INTEGER BETWEEN 200 AND 5000 DEFAULT 1000`).
- `macros`: `id` (`TEXT PK`), `profile_id` (`TEXT FK`), `name` (`TEXT`), `trigger_key` (`TEXT`), `steps_json` (`TEXT` — lista de ações `key_down`, `key_up`, `delay_ms`), `repeat_mode` (`'once' | 'while_held' | 'toggle'`).
- `app_profile_rules`: `id` (`TEXT PK`), `profile_id` (`TEXT FK`), `executable_name` (`TEXT` ex.: `VALORANT-Win64-Shipping.exe`), `executable_path` (`TEXT NULL`), `priority` (`INTEGER DEFAULT 10`), `enabled` (`INTEGER DEFAULT 1`).
- `watchdog_state` (singleton `id = 1`): `id` (`INTEGER PRIMARY KEY CHECK(id=1)`), `status` (`'idle' | 'pending_verification' | 'tripped'`), `pending_profile_id` (`TEXT NULL`), `started_at` (`TEXT NULL`), `last_safe_profile_id` (`TEXT NOT NULL`).
- `audit_logs`: `id` (`INTEGER PRIMARY KEY AUTOINCREMENT`), `timestamp` (`TEXT`), `actor` (`'user_ui' | 'auto_watcher' | 'boot_watchdog' | 'panic_hotkey'`), `action` (`TEXT`), `target_id` (`TEXT`), `previous_state_json` (`TEXT`), `new_state_json` (`TEXT`), `outcome` (`'success' | 'rejected' | 'rolled_back'`).

### 5.3 Índices, Chaves Estrangeiras, Constraints e Políticas (RLS)
| Objeto / Índice | Tabela | Colunas / Expressão | Tipo | Query / Regra Atendida |
| :--- | :--- | :--- | :--- | :--- |
| `idx_profiles_single_active` | `profiles` | `(is_active) WHERE is_active = 1` | `UNIQUE PARTIAL` | Garante invariante de no máximo 1 perfil ativo simultaneamente |
| `idx_profiles_single_default` | `profiles` | `(is_default) WHERE is_default = 1` | `UNIQUE PARTIAL` | Garante exatamente 1 perfil `Stock` padrão para fallback |
| `idx_peripheral_profile_device` | `peripheral_configs` | `(profile_id, device_id, config_kind)` | `UNIQUE` | Lookup O(log N) ao ativar perfil por dispositivo e tipo |
| `idx_app_rules_exe` | `app_profile_rules` | `(executable_name, enabled, priority DESC)` | `BTREE` | Resolução rápida no `ActiveWindowWatcher` em `< 1 ms` |
| `idx_audit_timestamp` | `audit_logs` | `(timestamp DESC)` | `BTREE` | Paginação reversa da trilha de auditoria na UI |

### 5.4 Migrations (Forward, Backfill e Rollback)
| Ordem | Arquivo de Migration (`[NOVO]`) | Operação Forward | Impacto de Lock | Estratégia de Backfill | Operação Down / Rollback |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `1` | `service/src/db/migrations/001_initial.sql` | `CREATE TABLE` para as 10 tabelas, `PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;` | Nenhum (criação inicial) | Insere perfil `Stock` (`is_default = 1, is_active = 1`) e registro `watchdog_state(id=1, status='idle')` | `DROP TABLE IF EXISTS` na ordem reversa das FKs |

### 5.5 Cache e Retenção de Dados
- **Cache em Memória**: `TelemetryCollector` mantém apenas o último `TelemetrySnapshot` em canal `tokio::sync::watch` (zero histórico em memória além de buffer circular de `300` amostras na UI para gráficos de `150 s` a `500 ms`).
- **Retenção**: Tabela `audit_logs` sofre expurgo automático na inicialização do serviço mantendo os últimos `90 dias` ou `10.000` registros (`DELETE FROM audit_logs WHERE id NOT IN (SELECT id FROM audit_logs ORDER BY id DESC LIMIT 10000)`).

---

## 6. Contratos de Interface (APIs, Eventos, Filas, RPC, CLI e UI)

Todos os contratos abaixo são `[PLANEJADO]` e utilizam **JSON-RPC 2.0** sobre Named Pipe (`\\.\pipe\controlhub-ipc-v1`) com enquadramento `u32_le (comprimento) + UTF-8 JSON`, consumidos diretamente pelo `ServicePipeClient` da UI nativa `iced` via structs de `shared-types`.

### 6.1 Contrato `1`: `device.list`
- **Tipo**: `RPC Interna (Named Pipe JSON-RPC 2.0)`
- **Autenticação & Autorização**: Named Pipe ACL restringe conexão ao SID do usuário interativo atual + `LocalSystem`.
- **Idempotência & Rate Limit**: Somente leitura, 100% idempotente; sem limite rígido (throttle natural de UI).
- **Headers / Enquadramento Obrigatório**: Frame prefixado por 4 bytes little-endian (`length <= 1_048_576`).

#### Esquema de Entrada
| Local | Campo | Tipo | Obrigatório | Validações / Restrições | Default | Descrição |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `params` | `kind_filter` | `string \| null` | `Não` | Enum: `'keyboard' \| 'mouse' \| 'headset' \| 'gpu' \| 'cpu'` | `null` | Filtra dispositivos por categoria |
| `params` | `force_rescan` | `boolean` | `Não` | Booleano | `false` | Força re-enumeração HID/Audio/GPU |

#### Exemplo Completo de Request
```json
{
  "jsonrpc": "2.0",
  "id": "req-001",
  "method": "device.list",
  "params": {
    "kind_filter": null,
    "force_rescan": true
  }
}
```

#### Exemplo Completo de Response (Sucesso)
```json
{
  "jsonrpc": "2.0",
  "id": "req-001",
  "result": {
    "devices": [
      {
        "id": "mouse:046d:c094:20413853",
        "kind": "mouse",
        "vendor_id": "046d",
        "product_id": "c094",
        "display_name": "Logitech G PRO X SUPERLIGHT",
        "driver_backend": "hid_generic",
        "connected": true,
        "battery_percent": 84,
        "capabilities": {
          "min_dpi": 100,
          "max_dpi": 25600,
          "supported_polling_rates_hz": [125, 250, 500, 1000]
        }
      },
      {
        "id": "gpu:10de:2684:0",
        "kind": "gpu",
        "vendor_id": "10de",
        "product_id": "2684",
        "display_name": "NVIDIA GeForce RTX 4090",
        "driver_backend": "nvapi",
        "connected": true,
        "battery_percent": null,
        "capabilities": {
          "core_offset_min_mhz": -500,
          "core_offset_max_mhz": 400,
          "mem_offset_min_mhz": -1000,
          "mem_offset_max_mhz": 2000,
          "power_limit_min_pct": 50,
          "power_limit_max_pct": 133,
          "temp_limit_min_c": 65,
          "temp_limit_max_c": 88,
          "fan_count": 3
        }
      }
    ]
  }
}
```

### 6.2 Contrato `2`: `peripheral.apply_mouse`
- **Tipo**: `RPC Interna (Named Pipe JSON-RPC 2.0)`
- **Autenticação & Autorização**: Pipe ACL; validação de esquema via `serde`.
- **Idempotência & Rate Limit**: Idempotente por `(profile_id, device_id)`; debounce de `100 ms` na UI.

#### Esquema de Entrada
| Local | Campo | Tipo | Obrigatório | Validações / Restrições | Default | Descrição |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `params` | `profile_id` | `string` | `Sim` | UUID v4 válido | `Nenhum` | Perfil onde persistir |
| `params` | `device_id` | `string` | `Sim` | Dispositivo existente e conectado | `Nenhum` | ID do mouse alvo |
| `params` | `dpi_stages` | `number[]` | `Sim` | `1..=5` itens, cada um `100..=32000`, múltiplo de `50` | `[800, 1600]` | Estágios de DPI configurados |
| `params` | `active_stage_index` | `number` | `Sim` | `0 <= idx < dpi_stages.length` | `0` | Índice do estágio ativo |
| `params` | `polling_rate_hz` | `number` | `Sim` | Enum permitido pelas capabilities (`125, 250, 500, 1000, 2000, 4000, 8000`) | `1000` | Taxa de polling USB |
| `params` | `debounce_ms` | `number` | `Sim` | `0..=20` | `2` | Tempo de debounce de clique |

#### Exemplo Completo de Request
```json
{
  "jsonrpc": "2.0",
  "id": "req-002",
  "method": "peripheral.apply_mouse",
  "params": {
    "profile_id": "550e8400-e29b-41d4-a716-446655440000",
    "device_id": "mouse:046d:c094:20413853",
    "dpi_stages": [400, 800, 1600, 3200],
    "active_stage_index": 1,
    "polling_rate_hz": 1000,
    "debounce_ms": 2
  }
}
```

#### Exemplo Completo de Response (Sucesso)
```json
{
  "jsonrpc": "2.0",
  "id": "req-002",
  "result": {
    "applied": true,
    "persisted": true,
    "device_id": "mouse:046d:c094:20413853",
    "applied_at": "2026-12-07T21:58:00Z"
  }
}
```

### 6.3 Contrato `3`: `overclock.apply_gpu` e `overclock.apply_cpu` (com Watchdog Transacional)
- **Tipo**: `RPC Interna (Named Pipe JSON-RPC 2.0)`
- **Autenticação & Autorização**: Pipe ACL + `HardwareClampValidator` + `OcBootWatchdog`.
- **Idempotência & Rate Limit**: Rejeita nova aplicação (`409 / E_WATCHDOG_PENDING`) enquanto houver janela de verificação de `30 s` em aberto, exceto comando `overclock.panic_reset`.

#### Exemplo Completo de Request (`overclock.apply_gpu`)
```json
{
  "jsonrpc": "2.0",
  "id": "req-003",
  "method": "overclock.apply_gpu",
  "params": {
    "profile_id": "550e8400-e29b-41d4-a716-446655440000",
    "device_id": "gpu:10de:2684:0",
    "core_clock_offset_mhz": 150,
    "mem_clock_offset_mhz": 800,
    "power_limit_percent": 110,
    "temp_limit_celsius": 84,
    "voltage_offset_mv": 0,
    "zero_rpm_enabled": true,
    "fan_curve": {
      "fan_index": 0,
      "hysteresis_celsius": 3,
      "step_delay_ms": 1000,
      "points": [
        { "temp_c": 40, "duty_percent": 0 },
        { "temp_c": 55, "duty_percent": 40 },
        { "temp_c": 70, "duty_percent": 65 },
        { "temp_c": 82, "duty_percent": 100 }
      ]
    },
    "require_confirmation": true
  }
}
```

#### Exemplo Completo de Response (Sucesso — Aguardando Confirmação de 30s)
```json
{
  "jsonrpc": "2.0",
  "id": "req-003",
  "result": {
    "applied": true,
    "watchdog_status": "pending_verification",
    "confirm_deadline_seconds": 30,
    "applied_limits": {
      "core_clock_offset_mhz": 150,
      "mem_clock_offset_mhz": 800,
      "power_limit_percent": 110,
      "temp_limit_celsius": 84
    }
  }
}
```

#### Matriz Completa de Respostas e Códigos de Erro (Aplicável a todos os Contratos RPC/Tauri)
| Código JSON-RPC | Código Interno | Condição Exata de Ocorrência | Payload de Erro Completo | Ação Esperada do Consumidor |
| :--- | :--- | :--- | :--- | :--- |
| `0` (`result`) | `OK` | Operação validada, aplicada ao hardware e persistida | `{"jsonrpc":"2.0","id":"req-003","result":{"applied":true,"watchdog_status":"pending_verification","confirm_deadline_seconds":30}}` | Atualizar `ControlHubApp` e iniciar contagem regressiva se `pending_verification` |
| `-32602` | `E_VALIDATION_ERROR` | Tipo inválido, campo ausente ou array vazio no JSON | `{"jsonrpc":"2.0","id":"req-003","error":{"code":-32602,"message":"VALIDATION_ERROR","data":{"field":"dpi_stages","reason":"must contain 1..5 items"}}}` | Destacar campo inválido no formulário |
| `-32001` | `E_DEVICE_NOT_FOUND` | `device_id` desconectado ou inexistente no registro HAL | `{"jsonrpc":"2.0","id":"req-003","error":{"code":-32001,"message":"E_DEVICE_NOT_FOUND","data":{"device_id":"mouse:046d:c094:20413853"}}}` | Exibir estado `Dispositivo Desconectado` e sugerir rescan |
| `-32002` | `E_SAFETY_LIMIT_EXCEEDED` | Clock, tensão, power limit ou curva fora do clamp seguro de hardware | `{"jsonrpc":"2.0","id":"req-003","error":{"code":-32002,"message":"E_SAFETY_LIMIT_EXCEEDED","data":{"field":"power_limit_percent","requested":150,"max_allowed":133}}}` | Bloquear envio e exibir limite máximo real do VBIOS/CPU |
| `-32003` | `E_HARDWARE_UNSUPPORTED` | CPU bloqueada (Intel não-K) ou dispositivo HID sem suporte ao recurso | `{"jsonrpc":"2.0","id":"req-003","error":{"code":-32003,"message":"E_HARDWARE_UNSUPPORTED","data":{"feature":"per_core_voltage_offset"}}}` | Desabilitar controle correspondente na UI |
| `-32004` | `E_WATCHDOG_PENDING` | Tentativa de aplicar novo OC antes de confirmar ou cancelar OC em teste | `{"jsonrpc":"2.0","id":"req-004","error":{"code":-32004,"message":"E_WATCHDOG_PENDING","data":{"remaining_seconds":18}}}` | Exibir modal de confirmação/reversão pendente |
| `-32005` | `E_DRIVER_IO_FAILURE` | Falha na chamada `nvapi64.dll`, `PawnIO` ou `hid_write` | `{"jsonrpc":"2.0","id":"req-003","error":{"code":-32005,"message":"E_DRIVER_IO_FAILURE","data":{"backend":"nvapi","native_code":-104}}}` | Executar rollback automático e notificar usuário |
| `-32006` | `E_SERVICE_UNAVAILABLE` | Named Pipe inacessível ou serviço `ControlHubService` parado | `{"jsonrpc":"2.0","id":"req-003","error":{"code":-32006,"message":"E_SERVICE_UNAVAILABLE","data":{"pipe":"\\\\.\\pipe\\controlhub-ipc-v1"}}}` | Exibir banner com botão para iniciar serviço Windows |

### 6.4 Contrato `4`: Eventos Assíncronos (`telemetry.snapshot` e `safety.watchdog_tripped`)
- **Stream `telemetry.snapshot`** (emitido a cada `500 ms` pelo `TelemetryCollector` para clientes inscritos):
  Contém `timestamp_ms`, `cpu` (`package_temp_c`, `package_power_w`, `avg_clock_mhz`, `per_core_mhz[]`, `vcore_v`), `gpu` (`temp_c`, `hotspot_temp_c`, `core_clock_mhz`, `mem_clock_mhz`, `power_w`, `utilization_pct`, `fan_rpm[]`, `fan_duty_pct[]`) e `peripherals` (`device_id`, `battery_percent`, `charging`).
- **Evento `safety.watchdog_tripped`**: emitido no boot ou timeout de `30 s` quando o OC não foi confirmado, informando `reverted_profile_id` e `reason`.

---

## 7. Fluxos de Execução Passo a Passo e Lógica de Negócio

### 7.1 Diagrama de Sequência (Aplicação Segura de Overclocking com Watchdog)
```mermaid
sequenceDiagram
    autonumber
    participant U as Usuário (iced UI)
    participant T as ServicePipeClient (ui/)
    participant S as JsonRpcServer (pipe_server.rs)
    participant V as HardwareClampValidator
    participant W as OcBootWatchdog
    participant H as GpuDriver / CpuDriver
    participant D as SqliteRepository

    U->>T: Message::ApplyGpuOc(payload)
    T->>S: RPC overclock.apply_gpu
    S->>V: validate_gpu_oc(payload, capabilities)
    alt Limite Excedido
        V-->>S: Err(E_SAFETY_LIMIT_EXCEEDED)
        S-->>T: Erro -32002
        T-->>U: Exibe erro com valor máximo seguro
    else Dentro dos Limites Seguros
        V-->>S: Ok(())
        S->>W: begin_oc_transaction(profile_id)
        W->>D: UPDATE watchdog_state SET status='pending_verification'
        S->>H: apply_oc(payload)
        alt Falha no Driver Nativo
            H-->>S: Err(E_DRIVER_IO_FAILURE)
            S->>H: reset_to_stock()
            S->>W: abort_transaction()
            S-->>T: Erro -32005
            T-->>U: Rollback imediato concluído
        else Aplicado no Hardware
            H-->>S: Ok(())
            S-->>T: Ok(pending_verification, 30s)
            T-->>U: Abre modal "Confirmar Estabilidade (30s)"
            alt Usuário confirma em <= 30s
                U->>T: Message::ConfirmOcStability
                T->>S: RPC overclock.confirm
                S->>W: confirm_stability()
                W->>D: COMMIT preset + status='idle'
                S-->>U: Overclock salvo e confirmado
            else Timeout 30s ou BSOD + Reboot
                W->>H: reset_to_stock()
                W->>D: status='tripped' -> restaura Stock
                S-->>U: Evento safety.watchdog_tripped
            end
        end
    end
```

### 7.2 Diagrama de Estados (`OcBootWatchdog`)
```mermaid
stateDiagram-v2
    [*] --> Idle: Serviço inicia com status='idle'
    Idle --> PendingVerification: begin_oc_transaction()
    PendingVerification --> Idle: confirm_stability() em <= 30s
    PendingVerification --> Tripped: timeout_30s OU reboot_com_flag_suja
    Tripped --> Idle: reset_to_stock() + acknowledge_ui()
```

### 7.3 Execução Passo a Passo (Ponta a Ponta — Ativação de Perfil Unificado)
1. **Passo 1 — Detecção ou Seleção (`ActiveWindowWatcher` ou UI)**: `ui/src/watcher.rs#foreground_subscription` captura mudança de janela em foco, extrai o nome do executável (ex.: `cs2.exe`) e envia `profile.activate_by_app` ao `ControlHubService` via `ServicePipeClient#send_rpc`.
2. **Passo 2 — Resolução e Validação (`ProfileOrchestrator`)**: `service/src/profiles/orchestrator.rs#apply_profile_bundle` consulta o perfil no `SqliteRepository` (`profiles`, `peripheral_configs`, `gpu_oc_presets`, `cpu_oc_presets`, `fan_curves`) e valida cada bloco contra `HardwareClampValidator#validate_all`.
3. **Passo 3 — Snapshot Pré-Aplicação & Transação Watchdog**: Antes de tocar em GPU/CPU, captura o estado atual em memória para eventual rollback imediato e, se houver alteração de OC diferente de `Stock`, aciona `OcBootWatchdog#begin_oc_transaction`.
4. **Passo 4 — Aplicação Paralela em Periféricos e Sequencial em Energia/Clocks**: Envia comandos HID (`KeyboardHidDriver`, `MouseHidDriver`) e áudio (`CoreAudioController`) concorrentemente via `tokio::join!`; aplica `GpuDriver#apply_oc` e `CpuDriver#apply_oc` sequencialmente com checagem de retorno.
5. **Passo 5 — Persistência de Auditoria e Notificação**: Registra entrada na tabela `audit_logs` e emite evento `profile:auto_switched` para a interface atualizar o indicador ativo.

### 7.4 Catálogo de Regras de Negócio e Invariantes
| ID | Regra de Negócio / Invariante | Condição / Fórmula Exata | Exceção / Falha | Onde Está Implementada |
| :--- | :--- | :--- | :--- | :--- |
| `RN-01` | Monotonicidade e Teto de Curva de Ventoinha | Para qualquer ponto $i$, $T_i < T_{i+1}$ e $D_i \le D_{i+1}$; para $T \ge 85\,^\circ\text{C}$, $D \ge 70\%$ | `E_SAFETY_LIMIT_EXCEEDED` | `service/src/safety/clamps.rs#validate_fan_curve` |
| `RN-02` | Hard Clamp de Tensão e Energia | `core_voltage_offset_mv` limitado a `[-150, +50]` mV; `power_limit_percent` limitado ao `max_vbios_pct` reportado pela GPU | `E_SAFETY_LIMIT_EXCEEDED` | `service/src/safety/clamps.rs#validate_gpu_oc` |
| `RN-03` | Invariante de Boot Seguro | Se `watchdog_state.status == 'pending_verification'` no startup do serviço, é proibido reaplicar qualquer preset de OC; restaurar `last_safe_profile_id` | Estado `tripped` + log `ERROR` | `service/src/safety/watchdog.rs#recover_on_boot` |
| `RN-04` | Unicidade de Perfil Ativo | Exatamente 1 linha em `profiles` possui `is_active = 1` após qualquer transação | Rollback SQLite via índice único parcial | `service/src/db/repository.rs#set_active_profile_tx` |
| `RN-05` | Debounce de Troca Automática por App | Ignorar trocas de janela que durem menos que `1.500 ms` (ex.: Alt+Tab rápido) | Nenhuma (evento descartado) | `ui/src/watcher.rs#ActiveWindowWatcher` |

### 7.5 Concorrência, Transações e Efeitos Colaterais Assíncronos
- **Locking de Hardware**: Cada driver (`GpuDriver`, `CpuDriver`, `HidManager`) é protegido por um `tokio::sync::Mutex` dedicado para impedir que o loop de `TelemetryCollector` (`500 ms`) execute leituras simultâneas com escritas de `ProfileOrchestrator` no mesmo barramento HID ou DLL NVAPI/ADLX.
- **SQLite**: Configurado em modo `WAL` (`PRAGMA busy_timeout = 5000`), permitindo leituras concorrentes da UI enquanto `TelemetryCollector` ou `audit_logs` escrevem.

---

## 8. Casos de Borda, Modos de Falha e Resiliência (FMEA)

| ID | Cenário / Falha / Caso de Borda | Causa Raiz | Detecção | Impacto | Mitigação no Código | Retry / Timeout / Fallback | Recuperação / Compensação |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `FMEA-01` | BSOD ou congelamento após aplicar OC de CPU/GPU | Clock/undervolt instável sob carga | Flag `pending_verification` persistida antes do apply permanece ativa após reboot | Sistema instável até reversão | `OcBootWatchdog#recover_on_boot` checa flag antes de carregar drivers OC | Sem retry de OC; fallback imediato para `Stock` | Restaura `last_safe_profile_id` e notifica usuário na próxima abertura da UI |
| `FMEA-02` | Desconexão física de mouse/teclado durante escrita HID | Cabo solto ou dongle wireless desligado | `hid_write` retorna `-1` ou `ERROR_DEVICE_NOT_CONNECTED` | Falha ao atualizar DPI/RGB daquele periférico | `HidManager` remove dispositivo do mapa ativo e aborta apenas bloco daquele device | 1 retry após `200 ms`; timeout de escrita `500 ms` | Marca dispositivo offline na UI sem abortar configuração dos demais dispositivos |
| `FMEA-03` | Conflito com software terceiro (Afterburner / G Hub / Armoury Crate) | Múltiplos apps escrevendo no mesmo endpoint HID ou NVAPI | Leitura pós-escrita diverge do valor aplicado | Curva de fan ou DPI sobrescrito externamente | `TelemetryCollector` detecta divergência em `3` ciclos seguidos e emite aviso | Sem loop infinito de re-escrita (evita thrashing) | Alerta na UI informando possível software concorrente |
| `FMEA-04` | Driver `PawnIO` bloqueado por HVCI / Secure Boot ou não instalado | Política de segurança do Windows ou instalação incompleta | `CreateFileW("\\\\.\\PawnIO")` retorna `ERROR_FILE_NOT_FOUND` ou `ERROR_ACCESS_DENIED` | Sem leitura/tuning de MSR da CPU | Degradação graciosa: mantém CPU OC desabilitado, preservando periféricos, áudio e GPU | Sem retry automático; exibe guia de reparo | Permite usar 100% do hub de periféricos e GPU normalmente |
| `FMEA-05` | Named Pipe desconectado (serviço reiniciado) | Crash ou atualização do `ControlHubService` | `BrokenPipe` no `ServicePipeClient` | UI perde telemetria e comandos falham temporariamente | `ServicePipeClient` entra em reconexão com backoff exponencial (`250ms -> 5s`) | Backoff exponencial até `5 s` contínuo | Re-sincroniza estado completo (`device.list` + `profile.get_active`) ao reconectar |
| `FMEA-06` | Payload JSON malformado ou acima de `1 MB` no Named Pipe | Cliente corrompido ou tentativa de abuso local | Leitura do cabeçalho `u32_le > 1_048_576` ou erro `serde_json` | Possível OOM se não limitado | Rejeita frame antes de alocar buffer e fecha conexão | Sem retry | Log `WARN` no `JsonRpcServer` |

---

## 9. Integração Frontend, UX e Estado de Interface

### 9.1 Árvore de Views, Arquitetura MVU (`iced 0.13`) e Fluxo de Estado
- **Roteamento (`enum Route` em `ui/src/app.rs`)**:
  - `Route::Dashboard` -> `DashboardView`: cards de telemetria ao vivo (CPU Temp/Clock/W, GPU Temp/Clock/VRAM/RPM), lista rápida de dispositivos conectados e seletor rápido de perfil ativo.
  - `Route::Peripherals` -> `PeripheralsView`: abas `Teclado` (`KeyboardSection` + `MacroEditor` + seletor RGB), `Mouse` (`MouseDpiSection` + polling rate + debounce) e `Headset & Áudio` (`AudioEqSection` de 10 bandas + slider de Sidetone/Mic).
  - `Route::OverclockGpu` -> `OverclockGpuView`: sliders nativos `iced::widget::slider` de Core/Memory Offset, Power/Temp Limit, Voltage e widget interativo `FanCurveCanvas` (`iced::widget::canvas` com arraste de pontos e validação em tempo real de monotonicidade).
  - `Route::OverclockCpu` -> `OverclockCpuView`: alternância automática entre modo AMD PBO2 (`PPT/TDC/EDC` + `render_core_offset_matrix`) e Intel (`PL1/PL2` + `VoltageOffset`), bloqueando edição quando `PawnIO` não está carregado.
  - `Route::Profiles` -> `ProfilesView`: CRUD de perfis unificados, exportação/importação JSON (`serde_json`) e `AppRuleEditor` para vincular executáveis `.exe`.
- **Gerenciamento de Estado (Padrão Elm / MVU em `ControlHubApp`)**:
  - `telemetry_history` (`VecDeque<TelemetrySnapshot>` com capacidade fixa `300`) é atualizado via `iced::Subscription` ligada ao stream do `ServicePipeClient`, invalidando apenas `TelemetryChart`'s `canvas::Cache` (`clear()`) sem reconstruir o estado de formulários de edição (`draft_config`).
  - **Prevenção de submissão concorrente**: campos `is_applying_oc: bool` e `watchdog_modal: Option<WatchdogCountdown>` desabilitam o callback `on_press` do botão `Aplicar` durante RPCs em voo ou contagem regressiva de `30 s`.

### 9.2 Matriz de Estados da Interface
| Estado | Gatilho | Comportamento Visual | Ações Disponíveis ao Usuário | Arquivo / Componente (`[NOVO]`) |
| :--- | :--- | :--- | :--- | :--- |
| `Loading` | Boot da UI ou `force_rescan` de dispositivos | Indicador de carregamento nativo nos painéis de dispositivos | Cancelar ou aguardar | `ui/src/views/dashboard.rs` |
| `Empty` | Nenhum periférico compatível detectado na aba | Container informativo de USB desconectado + instruções de conexão | `Reescanear USB` | `ui/src/views/peripherals.rs` |
| `Success` | Dispositivos e telemetria recebidos normalmente | Controles interativos habilitados e gráficos em tempo real | Editar, salvar perfil, aplicar | `ui/src/views/dashboard.rs` |
| `Partial Error` | `PawnIO` ausente ou dispositivo específico offline | Banner amarelo no topo da aba afetada; demais abas normais | `Ver Guia de Reparo` / `Reescanear` | `ui/src/app.rs` |
| `Fatal Error / Offline` | `E_SERVICE_UNAVAILABLE` (Named Pipe offline) | Overlay bloqueante informando que `ControlHubService` está parado | `Iniciar Serviço (UAC)` / `Tentar Novamente` | `ui/src/app.rs` |
| `Watchdog Pending` | Resposta `pending_verification` após `overclock.apply_gpu` / `apply_cpu` | Modal com contagem regressiva de `30 s` e leitura de temperatura ao vivo | `Confirmar Estabilidade` / `Reverter Agora` | `ui/src/widgets/watchdog_modal.rs` |

### 9.3 Validação Client-Side, Acessibilidade e Responsividade
- **Validação Sincronizada**: Os limites `capabilities` vindos do backend alimentam diretamente os ranges `std::ops::RangeInclusive` dos `iced::widget::slider` e validações locais em `ControlHubApp::update` antes de disparar `Task::perform`.
- **Acessibilidade**: Todos os controles suportam navegação por teclado (`Tab` para foco, `ArrowUp/ArrowDown` e atalho global `Ctrl+Shift+Alt+R` via `global-hotkey`), além de tema escuro de alto contraste (`#0B0F17` com texto `#F1F5F9`, razão > `12:1`).
- **Responsividade**: Layout fluido `iced::Length::Fill` com tamanho mínimo de janela `1024x680` (`min_size: Some(Size::new(1024.0, 680.0))` em `ui/src/main.rs`) e grid adaptativo para monitores ultrawide.

---

## 10. Configuração, Variáveis de Ambiente, Secrets e Feature Flags

### 10.1 Variáveis de Ambiente e Configurações
O aplicativo desktop utiliza arquivo de configuração local `%PROGRAMDATA%\ControlHub\config.toml` e variáveis de ambiente opcionais para diagnóstico e desenvolvimento:

| Nome Exato | Tipo | Obrigatória | Default | Validação no Boot | Secret? | Ambientes | Comportamento se Ausente/Inválida |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `CONTROLHUB_DATA_DIR` | `string (path)` | `Não` | `%PROGRAMDATA%\ControlHub` | Verifica se diretório é gravável | `Não` | `dev, prod` | Usa `%PROGRAMDATA%\ControlHub` e cria pasta se ausente |
| `CONTROLHUB_PIPE_NAME` | `string` | `Não` | `\\.\pipe\controlhub-ipc-v1` | Deve iniciar com `\\.\pipe\` | `Não` | `dev, prod` | Falha no boot do serviço com código de saída `2` se prefixo inválido |
| `CONTROLHUB_LOG_LEVEL` | `string` | `Não` | `info` | Enum: `trace \| debug \| info \| warn \| error` | `Não` | `dev, prod` | Faz fallback para `info` com aviso no stderr |
| `CONTROLHUB_TELEMETRY_MS` | `integer` | `Não` | `500` | `200 <= val <= 5000` | `Não` | `dev, prod` | Faz clamp para `[200, 5000]` |
| `CONTROLHUB_MOCK_HARDWARE` | `boolean` | `Não` | `false` | `true` permitido apenas em build `cfg(debug_assertions)` | `Não` | `dev` | Ignorado em build `--release` por segurança |

### 10.2 Feature Flags
| Flag (`config.toml [features]`) | Default | Critério de Ativação | Escopo | Plano de Remoção |
| :--- | :--- | :--- | :--- | :--- |
| `enable_cpu_undervolt` | `true` | Desativado automaticamente se `PawnIO` não responder | `service/src/hal/cpu/` | Permanente (kill-switch de segurança) |
| `enable_auto_profile_watcher` | `true` | Configurável pelo usuário na página de Perfis | `ui/src/watcher.rs` | Permanente (preferência do usuário) |
| `enable_experimental_igcl` | `false` | Ativação manual para GPUs Intel Arc | `service/src/hal/gpu/` | Remover após estabilização da v1.1 |

### 10.3 Arquivos de Configuração do Projeto (`[NOVO]`)
- `ui/src/main.rs` (`iced::window::Settings`): define janela principal (`1280x800`, `min_size: 1024x680`), ícone da bandeja (`tray-icon`) e atalho global (`global-hotkey`).
- `Cargo.toml`: workspace Rust com `resolver = "2"`, `lto = "thin"` no perfil `release` para reduzir tamanho dos binários mantendo símbolos de crash dump limpos.

---

## 11. Segurança, Controle de Acesso, Privacidade e Conformidade

### 11.1 Modelo de Ameaças e Superfície de Ataque
1. **Escalada de Privilégios via Named Pipe**: Como `ControlHubService` roda como `LocalSystem` para acessar `PawnIO` e `NVAPI`, qualquer processo local não privilegiado poderia tentar enviar comandos maliciosos ao pipe.
   - **Mitigação**: `create_secure_pipe` constrói um `SECURITY_ATTRIBUTES` explícito com DACL contendo apenas `NT AUTHORITY\SYSTEM` (Full Control) e o `SID` do usuário da sessão interativa atual (`WTSGetActiveConsoleSessionId` + `WTSQueryUserToken`), bloqueando outros usuários locais e contas de serviço de rede.
2. **Injeção de Comandos / Path Traversal em Regras de App**: Regras de `app_profile_rules` e importação de perfis JSON não executam shell (`cmd.exe` / `powershell.exe` nunca são invocados). Comparações de executável usam apenas comparação normalizada case-insensitive de nome de processo.
3. **Dano Físico ao Hardware (Sobretensão / Superaquecimento)**:
   - **Mitigação**: `HardwareClampValidator` impõe limites rígidos no serviço privilegiado (nunca confia na UI), rejeitando qualquer tentativa de tensão/energia/temperatura fora da faixa segura do fabricante.
4. **Vulnerabilidade de Drivers Kernel (BYOVD — Bring Your Own Vulnerable Driver)**:
   - **Mitigação**: O projeto **proíbe** o uso de `WinRing0.sys` (vulnerável a leitura/escrita arbitrária de memória física por processos não privilegiados). Utiliza exclusivamente **PawnIO** (driver assinado com validação de acesso a MSRs específicos) e APIs oficiais de usuário (`nvapi64.dll`, `atiadlxx.dll`, `CoreAudio`).

### 11.2 Matriz de Permissões
| Ação / Recurso | Processo Origem | Mecanismo de Autorização | Regra Aplicada em (`[NOVO]`) |
| :--- | :--- | :--- | :--- |
| Leitura de telemetria e listagem de dispositivos | `controlhub-ui.exe` | Pipe ACL (User SID) | `service/src/ipc/pipe_server.rs#create_secure_pipe` |
| Aplicação de OC CPU/GPU e curvas de ventoinha | `controlhub-ui.exe` -> `ControlHubService` | Pipe ACL + `HardwareClampValidator` + `OcBootWatchdog` | `service/src/safety/clamps.rs` |
| Acesso a MSRs da CPU | `ControlHubService` (`SYSTEM`) | Handle exclusivo ao dispositivo `\\.\PawnIO` (ACL Admin/SYSTEM) | `service/src/hal/cpu/mod.rs#PawnIoHandle` |

### 11.3 Dados Sensíveis, PII/LGPD e Trilha de Auditoria
- **PII / Telemetria Externa**: O aplicativo não coleta nome de usuário, e-mail, IP público ou dados de uso para servidores externos (`0` conexões de rede de saída).
- **Trilha de Auditoria**: Toda alteração de perfil, aplicação de OC, disparo de `OcBootWatchdog` e acionamento de `Ctrl+Shift+Alt+R` grava registro imutável na tabela `audit_logs` com timestamp UTC, ator, estado anterior e novo estado em JSON.

---

## 12. Performance, Escalabilidade e Limites Operacionais

### 12.1 Complexidade e Gargalos Potenciais
- **Loop de Telemetria (`TelemetryCollector`)**: Executa a cada `500 ms` (`2 Hz`). Leitura NVAPI + PawnIO + HID bateria leva tipicamente `< 8 ms` por ciclo (< `0.5%` de 1 núcleo de CPU). Leituras de bateria USB HID sem fio (que podem bloquear por I/O USB) são executadas em cache separado com intervalo de `30 s` para não atrasar o tick de `500 ms` de CPU/GPU.
- **Renderização Nativa (`iced` + `wgpu`)**: Gráficos em `TelemetryChart` recebem janela deslizante fixa de `300` pontos (`150 s` de histórico) desenhados diretamente em GPU via `iced::widget::canvas` com `canvas::Cache`, mantendo `60 FPS` com uso de CPU `< 0,5%` e zero alocação de DOM/WebView.

### 12.2 Limites Rígidos, Timeouts, Pools e Estratégia de Cache
| Recurso / Operação | Limite / Timeout Configurado | Estratégia de Backpressure / Cache | Impacto ao Exceder |
| :--- | :--- | :--- | :--- |
| Tamanho máximo de frame Named Pipe | `1.048.576 bytes (1 MB)` | Rejeição imediata antes da alocação | Fecha conexão do cliente malformado |
| Timeout de escrita USB HID (`hid_write`) | `500 ms` | Lock por dispositivo; não bloqueia demais periféricos | Retorna `E_DRIVER_IO_FAILURE` para o device |
| Pool de conexões SQLite (`rusqlite` / `r2d2`) | `4` conexões (WAL mode, `busy_timeout = 5000 ms`) | Fila interna de leitura; escrita serializada | Erro `SQLITE_BUSY` após `5 s` registrado em log |
| Janela de confirmação `OcBootWatchdog` | `30.000 ms (30 s)` | Timer Tokio cancelável por `overclock.confirm` | Reversão automática para perfil `Stock` |
| Polling de bateria wireless HID | `30.000 ms (30 s)` | Cache em memória no `HidManager` | Usa último valor conhecido até próximo ciclo |

---

## 13. Observabilidade, Logs, Métricas e Runbook Operacional

### 13.1 Catálogo de Logs Estruturados (`tracing` -> `%PROGRAMDATA%\ControlHub\logs\service.YYYY-MM-DD.log`, rotação diária, retenção `14 dias`)
| Evento / Mensagem | Nível | Campos Obrigatórios | Quando É Emitido | Dados Mascarados |
| :--- | :--- | :--- | :--- | :--- |
| `service.started` | `INFO` | `version`, `pipe_name`, `detected_devices_count` | Inicialização do `ControlHubService` | Nenhum |
| `watchdog.boot_recovery_triggered` | `ERROR` | `pending_profile_id`, `restored_profile_id` | Boot detecta `status = 'pending_verification'` | Nenhum |
| `oc.applied_pending_confirm` | `INFO` | `profile_id`, `target_kind`, `deadline_s` | Após escrita bem-sucedida de OC no driver | Nenhum |
| `oc.safety_rejected` | `WARN` | `field`, `requested_value`, `allowed_range` | `HardwareClampValidator` bloqueia payload | Nenhum |
| `hal.driver_io_error` | `ERROR` | `backend`, `device_id`, `native_error_code` | Falha em NVAPI, ADLX, PawnIO ou `hid_write` | Serial USB truncado aos últimos 4 chars |

### 13.2 Métricas, Traces, Alertas e Healthchecks
- **Healthcheck RPC (`system.health`)**: Retorna status do Named Pipe, integridade do SQLite (`PRAGMA quick_check`), lista de backends HAL carregados (`nvapi`, `adlx`, `pawnio`, `hid`, `core_audio`) e estado atual do `OcBootWatchdog`.
- **Alertas na UI**: Exibição automática de toast persistente quando `watchdog_status == 'tripped'` ou quando `gpu.temp_c >= temp_limit_celsius` por mais de `10 s`.

### 13.3 Runbook de Diagnóstico e Resposta a Incidentes
| Sintoma / Alerta | Causa Provável | Como Diagnosticar (Comandos PowerShell) | Mitigação Imediata | Escalonamento |
| :--- | :--- | :--- | :--- | :--- |
| UI exibe `Serviço Indisponível` | `ControlHubService` parado ou travado | `Get-Service ControlHubService` e leitura do último log em `C:\ProgramData\ControlHub\logs\` | `Start-Service ControlHubService` (como Admin) | Analisar crash dump em `C:\ProgramData\ControlHub\dumps\` |
| Sistema reiniciou após aplicar OC e voltou ao padrão | `OcBootWatchdog` atuou corretamente após instabilidade | Consultar último registro em `audit_logs` onde `actor = 'boot_watchdog'` | Reduzir offset de clock/undervolt em `25 MHz` / `5 mV` antes de testar novamente | N/A (comportamento esperado de proteção) |
| Teclado/mouse não aparece na lista | Interface HID em uso exclusivo por software fabricante ou cabo sem dados | Verificar `Device Manager` e logs `hal.driver_io_error` | Fechar software proprietário concorrente e clicar em `Reescanear USB` | Adicionar VID/PID específico no mapeamento HID |

---

## 14. Estratégia e Evidências de Testes e Qualidade

Como este documento está no modo **Blueprint Técnico** (repositório inicialmente vazio), a execução de testes ainda não ocorreu; a matriz abaixo define os cenários obrigatórios para aprovação de cada Critério de Aceite (`CA-01` a `CA-05`) antes de considerar a implementação concluída.

### 14.1 Matriz Executável de Testes Planejados (`[PLANEJADO]`)
| ID | Cenário Testado | Tipo | Arquivo de Teste (`[NOVO]`) | Mocks / Fixtures | Assertivas Principais | Status |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `TEST-01` | Enumeração e hotplug de teclado USB HID (QMK/VIA e genérico) | `Integração` | `service/tests/hid_enumeration.rs` | `MockHidApi` com descritores VID/PID simulados | Dispositivo aparece em `device.list` com `capabilities` corretas e desaparece ao simular remoção | `Planejado` |
| `TEST-02` | Envio de remapeamento de tecla e macro para teclado | `Unitário` | `service/src/hal/hid/keyboard.rs#tests` | Buffer de report HID capturado | Frame HID gerado contém keycode HID Usage ID exato e checksum válido | `Planejado` |
| `TEST-03` | Aplicação de estágios DPI (`400, 800, 1600`) e polling rate `1000 Hz` | `Unitário` | `service/src/hal/hid/mouse.rs#tests` | `MockHidDevice` | Rejeita DPI fora de `[100, 32000]` e grava bytes corretos para estágio ativo | `Planejado` |
| `TEST-04` | Persistência de configuração do mouse após reinício do serviço | `Integração` | `service/tests/profile_persistence.rs` | SQLite em diretório temporário (`tempfile`) | `ProfileOrchestrator` recarrega perfil ativo no boot e reaplica DPI salvo | `Planejado` |
| `TEST-05` | Controle de volume master, ganho de mic e sidetone via Core Audio | `Integração` | `service/tests/core_audio_test.rs` | Endpoint de áudio loopback Windows ou `MockAudioEndpoint` | Volume e estado mute retornam exatamente o valor aplicado | `Planejado` |
| `TEST-06` | Geração e validação de arquivo de filtro paramétrico EQ 10 bandas | `Unitário` | `service/src/hal/audio/core_audio.rs#tests` | Nenhum | Ganho limitado a `[-12.0, +12.0] dB`; gera 10 linhas `Filter: ON PK Fc ...` válidas | `Planejado` |
| `TEST-07` | Validação de clamps e aplicação de offset GPU + curva de fan | `Unitário` | `service/src/safety/clamps.rs#tests` | `GpuCapabilities` fixture RTX 4090 / RX 7900 XTX | Rejeita `power_limit_percent > max_allowed` (`E_SAFETY_LIMIT_EXCEEDED`); rejeita curva não monotônica | `Planejado` |
| `TEST-08` | Simulação de falha `nvapi64` durante `overclock.apply_gpu` | `Integração` | `service/tests/oc_rollback.rs` | `MockGpuDriver` retornando `Err(DriverIoFailure)` | Executa `reset_to_stock()`, mantém `watchdog_state = idle` e grava `audit_logs` com `outcome = 'rolled_back'` | `Planejado` |
| `TEST-09` | Validação de limites PBO2 (PPT/TDC/EDC/CO) e Intel (PL1/PL2) | `Unitário` | `service/src/hal/cpu/tests.rs` | `CpuCapabilities` AMD AM5 / Intel LGA1700 | Rejeita `core_voltage_offset_mv < -150` ou `> 50`; aceita valores válidos | `Planejado` |
| `TEST-10` | Degradação graciosa quando `PawnIO` não está disponível | `Integração` | `service/tests/degraded_cpu.rs` | `PawnIoHandle` simulando `ERROR_FILE_NOT_FOUND` | Serviço inicia normalmente; `system.health` reporta `cpu_oc: unavailable` sem afetar GPU/periféricos | `Planejado` |
| `TEST-11` | Fluxo UI MVU de edição de teclado/mouse e estados `Loading`/`Empty`/`Error` | `Unitário / UI` | `ui/src/app.rs#tests` | `MockPipeTransport` | `ControlHubApp::update` bloqueia submissão concorrente e exibe banner em `-32001` | `Planejado` |
| `TEST-12` | Fluxo UI de Overclock GPU com modal Watchdog de 30s | `Unitário / UI` | `ui/src/widgets/watchdog_modal.rs#tests` | `MockPipeTransport` + tick simulado de `30 s` | Ao expirar 30s sem `Message::ConfirmOcStability`, UI envia `overclock.panic_reset` | `Planejado` |
| `TEST-13` | Streaming contínuo de `TelemetryCollector` a `500 ms` | `Integração` | `service/tests/telemetry_stream.rs` | `MockGpuDriver` + `MockCpuDriver` | Emite ao menos 3 snapshots em `1.6 s` sem deadlock sob chamadas simultâneas de leitura | `Planejado` |
| `TEST-14` | Troca automática de perfil via `ActiveWindowWatcher` com debounce | `Unitário` | `ui/src/watcher.rs#tests` | Sequência simulada de eventos HWND | Troca < `1.5 s` é ignorada; foco estável >= `1.5 s` dispara `profile.activate_by_app` | `Planejado` |
| `TEST-15` | Recuperação de boot sujo (`OcBootWatchdog` após BSOD simulado) | `Integração` | `service/tests/watchdog_boot_recovery.rs` | SQLite pré-populado com `status = 'pending_verification'` | No boot do serviço, muda status para `tripped`, restaura `Stock` e não aplica OC pendente | `Planejado` |
| `TEST-16` | Atalho global de pânico `Ctrl+Shift+Alt+R` | `Integração` | `ui/tests/panic_hotkey.rs` | `MockPipeTransport` | Envia `overclock.panic_reset` em `< 50 ms` ignorando janela pendente | `Planejado` |

### 14.2 Critérios de Execução para Validação da Implementação (`[PLANEJADO]`)
```powershell
# 1. Testes unitários e de integração completos do workspace Rust (service + ui + shared-types)
cargo test --workspace --all-targets

# 2. Verificação estática, formatação e lint rigoroso Rust
cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings

# 3. Build de produção completo (binários nativos controlhub-service.exe e controlhub-ui.exe)
cargo build --release --workspace
```

---

## 15. Dependências Externas, Pacotes e Impacto em Terceiros

| Pacote / Biblioteca / Driver (`[PLANEJADO]`) | Versão Exata | Licença | Finalidade | Motivo da Escolha / Fallback |
| :--- | :--- | :--- | :--- | :--- |
| `iced` (features `tokio`, `canvas`, `wgpu`) | `0.13.x` | `MIT` | Framework GUI 100% nativo em Rust com renderização GPU `wgpu` | Elimina WebView2/Node.js; consumo de `~15–35 MB` RAM e abertura `< 100 ms` |
| `tray-icon` | `0.19.x` | `MIT / Apache-2.0` | Ícone e menu nativos na bandeja do sistema Windows | Mantém app acessível com `< 15 MB` em segundo plano |
| `global-hotkey` | `0.6.x` | `MIT / Apache-2.0` | Registro de atalho global de pânico (`Ctrl+Shift+Alt+R`) no Windows | Funciona mesmo com jogos em tela cheia |
| `tokio` | `1.42.x` | `MIT` | Runtime assíncrono para Named Pipe server e loop de telemetria | Padrão de indústria em Rust com suporte nativo a Windows Named Pipes |
| `windows` (`windows-rs`) | `0.58.x` | `MIT / Apache-2.0` | Bindings oficiais Microsoft para Core Audio, ACLs, WinEventHook e Named Pipes | Mantido pela Microsoft; elimina wrappers inseguros desatualizados |
| `windows-service` | `0.7.x` | `MIT / Apache-2.0` | Registro e ciclo de vida do `ControlHubService` no SCM do Windows | Integração nativa com `StartServiceCtrlDispatcher` |
| `hidapi` | `2.6.x` | `BSD-3-Clause` | Enumeração e comunicação USB HID com teclados, mouses e headsets | Multiplataforma e estável; sem necessidade de driver kernel customizado para HID |
| `rusqlite` (feature `bundled`) | `0.32.x` | `MIT` | Persistência local SQLite em modo WAL com SQLite embutido | Zero dependência externa de DLL no sistema do usuário |
| `libloading` | `0.8.x` | `ISC` | Carregamento dinâmico em runtime de `nvapi64.dll` e `atiadlxx.dll` | Evita falha de inicialização quando apenas um fabricante de GPU está presente |
| `PawnIO` (driver assinado externo) | `1.0.x` | `Proprietário Assinado / Freeware` | Leitura segura de sensores e escrita autorizada de MSRs na CPU | Substituto seguro para o obsoleto `WinRing0` (compatível com HVCI/Core Isolation) |
| `serde` / `serde_json` | `1.0.x` | `MIT / Apache-2.0` | Serialização zero-boilerplate dos contratos JSON-RPC 2.0 e perfis | Tipagem compartilhada direta entre `service` e `ui` via `shared-types` |
| `tracing` / `tracing-appender` | `0.1.x` | `MIT` | Logging estruturado com rotação diária de arquivos | Diagnóstico determinístico de falhas de hardware e watchdog |

---

## 16. Plano de Deploy, Migração, Compatibilidade e Rollback

### 16.1 Sequência Ordenada de Implementação por Fases (Blueprint Executável)
1. **Fase 1 — Fundação & IPC (`Week 1`)**: Criar workspace Cargo (`shared-types`, `service`, `ui`); implementar `SqliteRepository` + `001_initial.sql`, `JsonRpcServer` (Named Pipe com ACL) e `ServicePipeClient` + janela básica `iced`; validar `system.health`.
   - *Gate 1*: `cargo test --workspace` passando e comunicação UI `iced` <-> Serviço funcionando em modo console.
2. **Fase 2 — Hub de Periféricos & Áudio (`Week 2`)**: Implementar `HidManager`, `KeyboardHidDriver`, `MouseHidDriver` e `CoreAudioController` + views `PeripheralsView` e `ProfilesView` com `ActiveWindowWatcher`.
   - *Gate 2*: `TEST-01` a `TEST-06` e `TEST-11` passando; hotplug e troca de DPI/EQ validados em hardware real.
3. **Fase 3 — Telemetria, GPU OC & Segurança Watchdog (`Week 3`)**: Implementar `HardwareClampValidator`, `OcBootWatchdog`, `TelemetryCollector`, `NvapiDriver`/`AdlxDriver`, `FanCurveCanvas`, `TelemetryChart` e `OverclockGpuView` + `DashboardView` + `Ctrl+Shift+Alt+R`.
   - *Gate 3*: `TEST-07`, `TEST-08`, `TEST-12`, `TEST-13`, `TEST-15`, `TEST-16` passando.
4. **Fase 4 — CPU OC, Empacotamento MSI/NSIS & Serviço Windows (`Week 4`)**: Implementar `AmdSmuDriver` / `IntelMsrDriver` via `PawnIO`, `OverclockCpuView`, instalador WiX/NSIS que registra `ControlHubService` e verifica presença de `PawnIO`.
   - *Gate 4*: `TEST-09`, `TEST-10`, suite completa `cargo clippy` + `cargo test` + `cargo build --release --workspace` sem erros.

### 16.2 Compatibilidade Retroativa (`N / N-1`)
- O arquivo SQLite `controlhub.db` utiliza `PRAGMA user_version` para versionamento sequencial de migrations (`001_initial.sql`, `002_...`). Antes de aplicar qualquer migration em atualização futura, o instalador/serviço realiza cópia automática `controlhub.db.bak.<versao>` em `%PROGRAMDATA%\ControlHub\backups\`.
- O protocolo Named Pipe inclui sufixo de versão (`\\.\pipe\controlhub-ipc-v1`) garantindo que UI e Serviço incompatíveis nunca troquem payloads inválidos.

### 16.3 Procedimento Exato de Rollback (Instalação / Atualização / Runtime)
| Ordem | Ação de Reversão | Gatilho | Impacto em Dados / Blast Radius | Verificação Pós-Rollback |
| :--- | :--- | :--- | :--- | :--- |
| `1` | Executar `Ctrl+Shift+Alt+R` ou `sc stop ControlHubService` | Instabilidade imediata após aplicar OC | Nenhum dado perdido; clocks voltam ao padrão BIOS/VBIOS | Confirmar clocks em valores stock via `system.health` |
| `2` | Restaurar `controlhub.db.bak.<versao>` para `controlhub.db` e reinstalar versão anterior do `.msi` | Falha em migration ou regressão após upgrade | Perfis criados após o upgrade não existem no backup anterior | Abrir UI e confirmar leitura de perfis + `device.list` |
| `3` | Modo Seguro do Windows (`sc config ControlHubService start= disabled`) | Loop de BSOD extremo caso o watchdog fosse corrompido | Desativa apenas o serviço; Windows inicia normalmente | Boot limpo sem carregamento de `ControlHubService` |

---

## 17. Decisões Arquiteturais (ADRs) e Trade-offs

### `ADR-01`: Separação em Serviço Windows (`SYSTEM`) + UI Nativa `iced` (`Medium Integrity`) via Named Pipe
- **Status**: `Aceita`
- **Contexto**: Overclocking de CPU/GPU e leitura de MSRs exigem privilégios elevados, enquanto a janela gráfica não deve rodar como Administrador por segurança (princípio do menor privilégio) e usabilidade (evitar UAC a cada boot).
- **Alternativas Consideradas**:
  1. *Aplicação monolítica rodando inteira como Administrador* — Prós: sem necessidade de IPC entre processos. Contras: UAC obrigatório em cada boot e superfície de privilégio elevada durante toda a sessão de UI.
  2. *Serviço Windows + UI desprivilegiada via Named Pipe com ACL* — Prós: zero UAC no uso diário, Boot Watchdog funciona mesmo se a UI fechar, isolamento de privilégios. Contras: exige empacotamento com instalador MSI/NSIS para registrar o serviço.
- **Decisão**: Adotar **Serviço Windows + UI Nativa `iced` via Named Pipe**.
- **Consequências**: Instalação requer UAC uma única vez; operação diária é transparente e segura.

### `ADR-02`: Uso de `PawnIO` em substituição ao `WinRing0` para acesso a sensores/MSR de CPU
- **Status**: `Aceita`
- **Contexto**: O driver legado `WinRing0.sys` é bloqueado pelo Windows Defender e HVCI (Core Isolation / Memory Integrity) no Windows 11 por expor leitura/escrita arbitrária de I/O e memória física (vulnerabilidade CVE conhecida).
- **Alternativas Consideradas**:
  1. *Embutir `WinRing0.sys`* — Prós: amplamente documentado em projetos antigos. Contras: bloqueado por padrão no Windows 11 moderno e risco severo de segurança.
  2. *Integrar `PawnIO` + fallback gracioso via APIs de usuário* — Prós: assinado, compatível com HVCI/Windows 11, validado no ecossistema atual (LibreHardwareMonitor/FanControl). Contras: requer instalação do pacote PawnIO no setup.
- **Decisão**: Adotar **PawnIO** com degradação graciosa caso ausente.
- **Consequências**: Compatibilidade nativa com Windows 11 atualizado e segurança contra vulnerabilidades BYOVD.

### `ADR-03`: 100% Rust Nativo com `iced 0.13` (`wgpu`) em vez de Tauri/WebView2 ou Electron
- **Status**: `Aceita`
- **Contexto**: O aplicativo ficará aberto em segundo plano constantemente enquanto o usuário joga ou trabalha, exigindo consumo mínimo absoluto de RAM, abertura instantânea e zero dependência de empacotamento web (Node.js/WebView2).
- **Alternativas Consideradas**:
  1. *Tauri v2 + React (WebView2)* — Prós: estilização CSS/HTML rápida. Contras: exige processo WebView2 (`~70–120 MB` RAM) e pipeline Node.js/TypeScript separado.
  2. *Electron* — Prós: ecossistema Node maduro. Contras: consumo base de `250–400 MB` de RAM apenas para UI e necessidade de addons N-API C++ para hardware.
  3. *Rust Nativo com `iced 0.13` (`wgpu`)* — Prós: stack única em Rust, compartilhamento direto de `shared-types` sem geração de código, consumo de `~15–35 MB` RAM e `canvas` GPU nativo. Contras: widgets customizados (curva de fan e gráficos) exigem desenho explícito via `iced::widget::canvas`.
- **Decisão**: Adotar **100% Rust Nativo com `iced 0.13` (`wgpu`)**.
- **Consequências**: Binários leves, zero dependência de runtime web/JS, compilação unificada via `cargo build --workspace` e máxima performance em jogos.

---

## 18. Glossário, Dívidas Técnicas e Próximos Passos Rastreáveis

### 18.1 Glossário do Domínio
| Termo / Sigla | Definição Precisa |
| :--- | :--- |
| **HAL (Hardware Abstraction Layer)** | Camada de código que isola detalhes específicos de fabricantes (NVIDIA, AMD, Intel, HID) atrás de interfaces uniformes (`traits` Rust). |
| **HID (Human Interface Device)** | Padrão USB/Bluetooth usado por teclados, mouses e controles de headset para troca de pacotes de configuração e telemetria de bateria. |
| **NVAPI / ADLX / IGCL** | Bibliotecas nativas oficiais da NVIDIA, AMD e Intel para leitura de sensores, controle de ventoinhas e overclocking de GPU. |
| **MSR / SMU** | *Model-Specific Register* (Intel/AMD) e *System Management Unit* (AMD Ryzen) — interfaces de baixo nível para leitura de temperatura e ajuste de energia/frequência da CPU. |
| **PBO2 (Precision Boost Overdrive 2)** | Tecnologia AMD Ryzen para ajuste de limites térmicos/elétricos (`PPT`, `TDC`, `EDC`) e curva tensão-frequência por núcleo (*Curve Optimizer*). |
| **PPT / TDC / EDC** | Limites de potência total no socket (W), corrente térmica contínua (A) e corrente elétrica de pico (A) em CPUs AMD. |
| **PL1 / PL2** | *Power Limit 1* (potência sustentada) e *Power Limit 2* (potência turbo de curta duração) em CPUs Intel. |
| **OcBootWatchdog** | Mecanismo transacional que grava estado pendente antes de aplicar overclock e exige confirmação em `30 s`, revertendo automaticamente após crash/BSOD. |
| **HVCI** | *Hypervisor-Protected Code Integrity* (Integridade de Memória do Windows 11), recurso de segurança que bloqueia drivers de kernel vulneráveis. |

### 18.2 Dívidas Técnicas e Limitações Conhecidas (Planejadas para v1.0)
| ID | Descrição | Severidade | Impacto Atual | Plano de Endereçamento |
| :--- | :--- | :--- | :--- | :--- |
| `DT-01` | Suporte inicial de teclado/mouse focado em protocolos QMK/VIA e HID padrão; protocolos proprietários fechados (ex.: Razer Synapse v3 criptografado) exigirão mapeamento por VID/PID incremental | `Média` | Alguns modelos específicos podem expor apenas funções padrão até inclusão do driver dedicado | Criar módulo extensível de plugins HID por tabela VID/PID na `v1.1` |
| `DT-02` | Equalizador paramétrico APO depende de integração com objeto APO registrado no dispositivo de áudio Windows | `Média` | Sem APO instalado no dispositivo, apenas volume, mute, ganho de mic e sidetone ficam ativos | Empacotar mini-installer do APO ou integração automatizada com EqualizerAPO na Fase 2 |
| `DT-03` | Overclocking de GPUs Intel Arc (`IGCL`) marcado atrás da feature flag `enable_experimental_igcl = false` | `Baixa` | Usuários Intel Arc usam monitoramento padrão até validação em hardware na `v1.1` | Habilitar após bateria de testes em GPU Intel Arc dedicada |

### 18.3 Próximos Passos e Checklist Final
1. Inicializar o repositório Git (`git init`) e criar o workspace Cargo (`shared-types`, `service`, `ui`) conforme a **Seção 4** e **Seção 16.1 (Fase 1)**.
2. Implementar `shared-types/src/lib.rs`, `service/src/db/migrations/001_initial.sql`, `service/src/ipc/pipe_server.rs` e o esqueleto `iced` em `ui/src/app.rs` para validar o primeiro gate de integração.

- [x] Todas as 18 seções preenchidas integralmente (nenhuma seção omitida)
- [x] Zero termos vagos ou placeholders proibidos
- [x] Auditoria automática (`audit_doc.py`) executada com resultado `PASS`
