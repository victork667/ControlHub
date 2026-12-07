PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS devices (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('keyboard', 'mouse', 'headset', 'gpu', 'cpu')),
    vendor_id TEXT NOT NULL CHECK (length(vendor_id) = 4),
    product_id TEXT NOT NULL CHECK (length(product_id) = 4),
    serial_number TEXT NULL,
    display_name TEXT NOT NULL CHECK (length(display_name) BETWEEN 1 AND 128),
    driver_backend TEXT NOT NULL CHECK (driver_backend IN (
        'hid_qmk', 'hid_generic', 'core_audio', 'nvapi', 'adlx', 'igcl', 'amd_smu', 'intel_msr'
    )),
    capabilities_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(capabilities_json)),
    last_seen_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE IF NOT EXISTS profiles (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE CHECK (length(name) BETWEEN 1 AND 64),
    description TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 256),
    is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    is_active INTEGER NOT NULL DEFAULT 0 CHECK (is_active IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_profiles_single_active
    ON profiles (is_active) WHERE is_active = 1;

CREATE UNIQUE INDEX IF NOT EXISTS idx_profiles_single_default
    ON profiles (is_default) WHERE is_default = 1;

CREATE TABLE IF NOT EXISTS peripheral_configs (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    device_id TEXT NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    config_kind TEXT NOT NULL CHECK (config_kind IN ('keyboard_keymap', 'keyboard_rgb', 'mouse_dpi', 'audio_eq')),
    payload_json TEXT NOT NULL CHECK (json_valid(payload_json)),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_peripheral_profile_device
    ON peripheral_configs (profile_id, device_id, config_kind);

CREATE TABLE IF NOT EXISTS gpu_oc_presets (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    device_id TEXT NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    core_clock_offset_mhz INTEGER NOT NULL DEFAULT 0 CHECK (core_clock_offset_mhz BETWEEN -500 AND 400),
    mem_clock_offset_mhz INTEGER NOT NULL DEFAULT 0 CHECK (mem_clock_offset_mhz BETWEEN -1000 AND 2000),
    power_limit_percent INTEGER NOT NULL DEFAULT 100 CHECK (power_limit_percent BETWEEN 50 AND 135),
    temp_limit_celsius INTEGER NOT NULL DEFAULT 83 CHECK (temp_limit_celsius BETWEEN 60 AND 95),
    voltage_offset_mv INTEGER NOT NULL DEFAULT 0 CHECK (voltage_offset_mv BETWEEN -150 AND 100),
    zero_rpm_enabled INTEGER NOT NULL DEFAULT 1 CHECK (zero_rpm_enabled IN (0, 1))
);

CREATE TABLE IF NOT EXISTS cpu_oc_presets (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    vendor TEXT NOT NULL CHECK (vendor IN ('amd', 'intel')),
    ppt_watts INTEGER NULL CHECK (ppt_watts IS NULL OR ppt_watts BETWEEN 35 AND 300),
    tdc_amps INTEGER NULL CHECK (tdc_amps IS NULL OR tdc_amps BETWEEN 30 AND 250),
    edc_amps INTEGER NULL CHECK (edc_amps IS NULL OR edc_amps BETWEEN 40 AND 300),
    boost_override_mhz INTEGER NULL CHECK (boost_override_mhz IS NULL OR boost_override_mhz BETWEEN -200 AND 200),
    pl1_watts INTEGER NULL CHECK (pl1_watts IS NULL OR pl1_watts BETWEEN 35 AND 350),
    pl2_watts INTEGER NULL CHECK (pl2_watts IS NULL OR pl2_watts BETWEEN 35 AND 400),
    core_voltage_offset_mv INTEGER NOT NULL DEFAULT 0 CHECK (core_voltage_offset_mv BETWEEN -150 AND 50),
    per_core_offsets_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(per_core_offsets_json))
);

CREATE TABLE IF NOT EXISTS fan_curves (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    device_id TEXT NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    fan_index INTEGER NOT NULL CHECK (fan_index >= 0),
    points_json TEXT NOT NULL CHECK (json_valid(points_json)),
    hysteresis_celsius INTEGER NOT NULL DEFAULT 3 CHECK (hysteresis_celsius BETWEEN 1 AND 10),
    step_delay_ms INTEGER NOT NULL DEFAULT 1000 CHECK (step_delay_ms BETWEEN 200 AND 5000)
);

CREATE TABLE IF NOT EXISTS macros (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    trigger_key TEXT NOT NULL,
    steps_json TEXT NOT NULL CHECK (json_valid(steps_json)),
    repeat_mode TEXT NOT NULL CHECK (repeat_mode IN ('once', 'while_held', 'toggle'))
);

CREATE TABLE IF NOT EXISTS app_profile_rules (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    executable_name TEXT NOT NULL,
    executable_path TEXT NULL,
    priority INTEGER NOT NULL DEFAULT 10,
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1))
);

CREATE INDEX IF NOT EXISTS idx_app_rules_exe
    ON app_profile_rules (executable_name, enabled, priority DESC);

CREATE TABLE IF NOT EXISTS watchdog_state (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    status TEXT NOT NULL CHECK (status IN ('idle', 'pending_verification', 'tripped')),
    pending_profile_id TEXT NULL,
    started_at TEXT NULL,
    last_safe_profile_id TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    actor TEXT NOT NULL CHECK (actor IN ('user_ui', 'auto_watcher', 'boot_watchdog', 'panic_hotkey')),
    action TEXT NOT NULL,
    target_id TEXT NOT NULL,
    previous_state_json TEXT NOT NULL,
    new_state_json TEXT NOT NULL,
    outcome TEXT NOT NULL CHECK (outcome IN ('success', 'rejected', 'rolled_back'))
);

CREATE INDEX IF NOT EXISTS idx_audit_timestamp
    ON audit_logs (timestamp DESC);

INSERT OR IGNORE INTO profiles (id, name, description, is_default, is_active)
VALUES (
    '00000000-0000-4000-8000-000000000001',
    'Stock',
    'Perfil seguro padrão de fábrica (sem overclock)',
    1,
    1
);

INSERT OR IGNORE INTO watchdog_state (id, status, pending_profile_id, started_at, last_safe_profile_id)
VALUES (
    1,
    'idle',
    NULL,
    NULL,
    '00000000-0000-4000-8000-000000000001'
);
