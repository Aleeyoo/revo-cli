//! 应用全局状态与配置持久化（XDG）。
//!
//! 配置：`$XDG_CONFIG_HOME/revo-cli/config.json`（默认 `~/.config/revo-cli`）
//! 数据：`$XDG_DATA_HOME/revo-cli/`（日志等）

use parking_lot::Mutex;
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::hal::{ec::EcDev, gpu::GpuInfo, hwmon::CpuSampler, rgb::LightingState};

pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join(".config")))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("revo-cli")
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("revo-cli")
}

pub fn config_file() -> PathBuf {
    config_dir().join("config.json")
}

fn default_config() -> Map<String, Value> {
    let mut m = Map::new();
    let defaults = [
        ("power_mode", Value::from(2)),
        ("battery_limit", Value::from(100)),
        ("fan_boost", Value::from(false)),
        ("win_key_locked", Value::from(false)),
        ("autostart", Value::from(false)),
        ("unlock_battery_power_limit", Value::from(false)),
        ("auto_min_refresh_on_battery", Value::from(false)),
        ("active_profile_id", Value::from("builtin_balanced")),
        ("lighting", Value::Object(Map::new())),
    ];
    for (k, v) in defaults {
        m.insert(k.to_string(), v);
    }
    m
}

pub struct AppState {
    pub cfg: Mutex<Map<String, Value>>,
    pub ec: Mutex<EcDev>,
    pub lighting: Mutex<LightingState>,
    pub cpu: Mutex<CpuSampler>,
    pub gpu: Mutex<Option<(Instant, GpuInfo)>>,
    pub log_level: Mutex<u8>,
    pub boot: Instant,
}

impl AppState {
    pub fn new() -> Self {
        let cfg = load_config();
        let lighting = cfg
            .get("lighting")
            .and_then(|v| serde_json::from_value::<LightingState>(v.clone()).ok())
            .unwrap_or_default();
        Self {
            cfg: Mutex::new(cfg),
            ec: Mutex::new(EcDev::new()),
            lighting: Mutex::new(lighting),
            cpu: Mutex::new(CpuSampler::new()),
            gpu: Mutex::new(None),
            log_level: Mutex::new(3),
            boot: Instant::now(),
        }
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        self.cfg.lock().get(key).cloned()
    }

    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        self.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
    }

    pub fn get_u8(&self, key: &str, default: u8) -> u8 {
        self.get(key).and_then(|v| v.as_u64()).map(|v| v as u8).unwrap_or(default)
    }

    pub fn get_string(&self, key: &str, default: &str) -> String {
        self.get(key).and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_else(|| default.to_string())
    }

    pub fn set(&self, key: &str, value: Value) {
        self.cfg.lock().insert(key.to_string(), value);
        self.persist();
    }

    pub fn persist(&self) {
        let _ = std::fs::create_dir_all(config_dir());
        let snapshot = Value::Object(self.cfg.lock().clone());
        if let Ok(text) = serde_json::to_string_pretty(&snapshot) {
            let _ = std::fs::write(config_file(), text);
        }
    }

    /// 带 TTL 的 GPU 缓存，避免重复 fork nvidia-smi。
    pub fn gpu_cached(&self) -> GpuInfo {
        let mut guard = self.gpu.lock();
        if let Some((t, info)) = guard.as_ref() {
            if t.elapsed() < Duration::from_millis(3000) {
                return info.clone();
            }
        }
        let fresh = crate::hal::gpu::query();
        *guard = Some((Instant::now(), fresh.clone()));
        fresh
    }

    pub fn invalidate_gpu(&self) {
        *self.gpu.lock() = None;
    }
}

pub fn load_config() -> Map<String, Value> {
    if let Ok(text) = std::fs::read_to_string(config_file()) {
        if let Ok(Value::Object(m)) = serde_json::from_str::<Value>(&text) {
            let mut base = default_config();
            for (k, v) in m {
                base.insert(k, v);
            }
            return base;
        }
    }
    default_config()
}
