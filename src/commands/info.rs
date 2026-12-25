//! `revo info` — 机型库与能力查询。

use serde_json::json;

use crate::hal::{modeldb, registry, rgb, sysfs};
use crate::output::{emit, Out};
use crate::state::AppState;

pub fn run(state: &AppState, json: bool) -> i32 {
    let cpu_name = sysfs::cpu_model();
    let is_amd = sysfs::is_amd();
    let gpu = state.gpu_cached();
    let ec_ok = state.ec.lock().available();
    let ec_writable = state.ec.lock().writable();
    let ec_backend = state.ec.lock().backend_name();
    let hid = rgb::find_device().is_some();
    let battery_limit = sysfs::get_charge_threshold().is_some();
    let profile_opts = sysfs::platform_profile_options();
    let bank_configured = std::env::var("OPENREVO_EC_BANK_REG").is_ok();

    let payload = json!({
        "machine": {
            "product": sysfs::product_name(),
            "board": sysfs::board_name(),
            "vendor": sysfs::sys_vendor(),
            "board_vendor": sysfs::board_vendor(),
            "cpu": cpu_name,
            "cpu_vendor": if is_amd { "amd" } else { "intel" },
        },
        "model_db": {
            "matched": modeldb::model_name(),
            "entries": modeldb::count(),
            "keyboard_type": modeldb::keyboard_type(),
            "lighting_backend": modeldb::lighting_backend(),
            "power_mode_watts": modeldb::power_mode_watts(),
            "gpu_mux_modes": modeldb::gpu_mux_modes(),
            "fan_temp_levels": modeldb::temp_levels(),
            "fan_control_respective": modeldb::fan_control_respective(),
        },
        "channels": {
            "ec_available": ec_ok,
            "ec_writable": ec_writable,
            "ec_backend": ec_backend,
            "ec_bank_configured": bank_configured,
            "ec_registry_entries": registry::all().len(),
            "hid_rgb": hid,
            "battery_threshold": battery_limit,
            "platform_profile": profile_opts,
            "gpu": gpu.present,
        },
    });

    emit(Out::Json(payload), json);
    0
}
