PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS cpu_power_presets (
    profile_id TEXT PRIMARY KEY REFERENCES profiles(id) ON DELETE CASCADE,
    power_plan TEXT NOT NULL CHECK (power_plan IN ('power_saver', 'balanced', 'high_performance')),
    max_processor_pct INTEGER NOT NULL CHECK (max_processor_pct BETWEEN 20 AND 100),
    turbo_boost_enabled INTEGER NOT NULL CHECK (turbo_boost_enabled IN (0, 1)),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
