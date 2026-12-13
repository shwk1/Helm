use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::control::{ActionFeedback, InteractiveRunner};
use crate::rog_g614::{read_platform_profile_pretty, send_daemon_cmd};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThermalReading {
    pub label: String,
    pub temp_c: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FanReading {
    pub label: String,
    pub rpm: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HardwareSnapshot {
    pub asus_profile: Option<String>,
    pub battery_pct: Option<u8>,
    pub battery_status: Option<String>,
    pub charge_limit_pct: Option<u8>,
    pub ac_online: Option<bool>,
    pub cpu_cur_max_mhz: Option<u32>,
    pub cpu_hw_min_mhz: Option<u32>,
    pub cpu_hw_max_mhz: Option<u32>,
    pub cpu_boost: Option<bool>,
    pub cpu_governor: Option<String>,
    pub thermals: Vec<ThermalReading>,
    pub fans: Vec<FanReading>,
}

pub const ASUS_PROFILES: &[&str] = &["Quiet", "Balanced", "Performance"];
pub const CHARGE_LIMITS: &[u8] = &[60, 80, 100];

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn find_backlight_dir() -> Option<PathBuf> {
    let entries = fs::read_dir("/sys/class/backlight").ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.join("brightness").exists() && p.join("max_brightness").exists() {
            return Some(p);
        }
    }
    None
}

fn read_hwmon_fans() -> Vec<FanReading> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/hwmon") else {
        return out;
    };
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    dirs.sort();
    for dir in dirs {
        for idx in 1..=4 {
            let path = dir.join(format!("fan{idx}_input"));
            if let Some(raw) = read_trimmed(&path)
                && let Ok(rpm) = raw.parse::<u32>()
            {
                let default_lbl = match idx {
                    1 => "CPU Fan",
                    2 => "GPU Fan",
                    3 => "Mid Fan",
                    _ => "Aux Fan",
                };
                let label = read_trimmed(&dir.join(format!("fan{idx}_label")))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| default_lbl.to_string());
                if !out.iter().any(|f: &FanReading| f.label == label) {
                    out.push(FanReading { label, rpm });
                }
            }
        }
    }
    out
}

fn read_hwmon_thermals() -> Vec<ThermalReading> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/hwmon") else {
        return out;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = read_trimmed(&p.join("name")).unwrap_or_default();
        let label = match name.as_str() {
            "k10temp" | "coretemp" | "zenpower" => "CPU",
            "nvme" => "NVMe",
            "acpitz" => "Board",
            "asus" | "asus-ec-sensors" => "ASUS EC",
            _ => continue,
        };
        if let Some(raw) = read_trimmed(&p.join("temp1_input"))
            && let Ok(milli) = raw.parse::<i64>()
        {
            let c = (milli / 1000) as i32;
            if (5..=125).contains(&c) && !out.iter().any(|r: &ThermalReading| r.label == label) {
                out.push(ThermalReading {
                    label: label.to_string(),
                    temp_c: c,
                });
            }
        }
    }
    out.sort_by(|a, b| a.label.cmp(&b.label));
    out
}

/// Pure sysfs hardware sampling (zero subprocesses).
pub fn sample_hardware() -> HardwareSnapshot {
    let asus_profile = read_platform_profile_pretty();

    let bat_dir = Path::new("/sys/class/power_supply/BAT0");
    let battery_pct = read_trimmed(&bat_dir.join("capacity")).and_then(|s| s.parse::<u8>().ok());
    let battery_status = read_trimmed(&bat_dir.join("status"));
    let charge_limit_pct = read_trimmed(&bat_dir.join("charge_control_end_threshold"))
        .and_then(|s| s.parse::<u8>().ok());

    let ac_online = read_trimmed(Path::new("/sys/class/power_supply/ADP0/online"))
        .or_else(|| read_trimmed(Path::new("/sys/class/power_supply/AC/online")))
        .map(|s| s == "1");

    let cpu0 = Path::new("/sys/devices/system/cpu/cpu0/cpufreq");
    let cpu_cur_max_mhz = read_trimmed(&cpu0.join("scaling_max_freq"))
        .and_then(|s| s.parse::<u64>().ok())
        .map(|khz| (khz / 1000) as u32);
    let cpu_hw_min_mhz = read_trimmed(&cpu0.join("cpuinfo_min_freq"))
        .and_then(|s| s.parse::<u64>().ok())
        .map(|khz| (khz / 1000) as u32);
    let cpu_hw_max_mhz = read_trimmed(&cpu0.join("cpuinfo_max_freq"))
        .and_then(|s| s.parse::<u64>().ok())
        .map(|khz| (khz / 1000) as u32);
    let cpu_boost = read_trimmed(Path::new("/sys/devices/system/cpu/cpufreq/boost"))
        .or_else(|| read_trimmed(&cpu0.join("boost")))
        .map(|s| s == "1")
        .or_else(|| {
            read_trimmed(Path::new("/sys/devices/system/cpu/intel_pstate/no_turbo"))
                .map(|s| s == "0")
        });
    let cpu_governor = read_trimmed(&cpu0.join("scaling_governor"));

    let thermals = read_hwmon_thermals();
    let fans = read_hwmon_fans();

    HardwareSnapshot {
        asus_profile,
        battery_pct,
        battery_status,
        charge_limit_pct,
        ac_online,
        cpu_cur_max_mhz,
        cpu_hw_min_mhz,
        cpu_hw_max_mhz,
        cpu_boost,
        cpu_governor,
        thermals,
        fans,
    }
}

pub fn set_asus_profile(profile: &str) -> ActionFeedback {
    let arg = profile.trim().to_ascii_lowercase();
    match send_daemon_cmd(&format!("profile set {arg}")) {
        Ok(msg) => ActionFeedback::ok(if msg.is_empty() {
            format!("ROG profile set to {profile}.")
        } else {
            msg
        }),
        Err(e) => ActionFeedback::err(format!("rog-g614d profile failed: {e}")),
    }
}

pub fn cycle_asus_profile(current: Option<&str>) -> ActionFeedback {
    let idx = current
        .and_then(|c| ASUS_PROFILES.iter().position(|p| p.eq_ignore_ascii_case(c)))
        .map(|i| (i + 1) % ASUS_PROFILES.len())
        .unwrap_or(1);
    set_asus_profile(ASUS_PROFILES[idx])
}

pub fn set_charge_limit(limit: u8) -> ActionFeedback {
    let clamped = limit.clamp(40, 100);
    match send_daemon_cmd(&format!("battery limit {clamped}")) {
        Ok(msg) => ActionFeedback::ok(if msg.is_empty() {
            format!("Battery charge limit set to {clamped}%.")
        } else {
            msg
        }),
        Err(e) => ActionFeedback::err(format!("rog-g614d battery limit failed: {e}")),
    }
}

pub fn cycle_charge_limit(current: Option<u8>) -> ActionFeedback {
    let idx = current
        .and_then(|c| CHARGE_LIMITS.iter().position(|&v| v == c))
        .map(|i| (i + 1) % CHARGE_LIMITS.len())
        .unwrap_or(1);
    set_charge_limit(CHARGE_LIMITS[idx])
}

/// Runs a privileged shell snippet via `sudo -n` first (instant if cached/NOPASSWD),
/// falling back to interactive `sudo` prompt only when authentication is required.
fn run_privileged_sh(
    script: &str,
    banner: &str,
    run_interactive: InteractiveRunner<'_>,
) -> Result<(), String> {
    if let Ok(out) = Command::new("sudo")
        .args(["-n", "sh", "-c", script])
        .output()
        && out.status.success()
    {
        return Ok(());
    }
    let rc = run_interactive(&["sudo", "sh", "-c", script], false, banner);
    if rc == 0 {
        Ok(())
    } else {
        Err(format!("sudo command failed (rc={rc})"))
    }
}

pub fn set_cpu_max_freq_mhz(
    target_mhz: u32,
    hw_min_mhz: u32,
    hw_max_mhz: u32,
    run_interactive: InteractiveRunner<'_>,
) -> ActionFeedback {
    let clamped = target_mhz.clamp(hw_min_mhz.max(800), hw_max_mhz.max(800));
    let khz = (clamped as u64) * 1000;
    let script = format!(
        "for f in /sys/devices/system/cpu/cpu*/cpufreq/scaling_max_freq; do echo {khz} > \"$f\"; done"
    );
    let banner = format!("Setting CPU max frequency to {:.2} GHz (sudo):", clamped as f64 / 1000.0);
    match run_privileged_sh(&script, &banner, run_interactive) {
        Ok(()) => ActionFeedback::ok(format!("CPU max frequency set to {:.2} GHz.", clamped as f64 / 1000.0)),
        Err(e) => ActionFeedback::err(format!("CPU freq error: {e}")),
    }
}

pub fn set_cpu_boost(enabled: bool, run_interactive: InteractiveRunner<'_>) -> ActionFeedback {
    let val = if enabled { "1" } else { "0" };
    let intel_val = if enabled { "0" } else { "1" };
    let script = format!(
        "if [ -w /sys/devices/system/cpu/cpufreq/boost ]; then echo {val} > /sys/devices/system/cpu/cpufreq/boost; \
         elif [ -w /sys/devices/system/cpu/intel_pstate/no_turbo ]; then echo {intel_val} > /sys/devices/system/cpu/intel_pstate/no_turbo; \
         else for f in /sys/devices/system/cpu/cpu*/cpufreq/boost; do echo {val} > \"$f\"; done; fi"
    );
    let state = if enabled { "ON" } else { "OFF" };
    let banner = format!("Setting CPU Boost {state} (sudo):");
    match run_privileged_sh(&script, &banner, run_interactive) {
        Ok(()) => ActionFeedback::ok(format!("CPU Boost turned {state}.")),
        Err(e) => ActionFeedback::err(format!("CPU Boost error: {e}")),
    }
}

pub fn set_cpu_governor(gov: &str, run_interactive: InteractiveRunner<'_>) -> ActionFeedback {
    if !matches!(gov, "performance" | "powersave" | "schedutil" | "ondemand") {
        return ActionFeedback::err(format!("Unsupported governor: {gov}"));
    }
    let script = format!(
        "for f in /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor; do echo {gov} > \"$f\"; done"
    );
    let banner = format!("Setting CPU governor to {gov} (sudo):");
    match run_privileged_sh(&script, &banner, run_interactive) {
        Ok(()) => ActionFeedback::ok(format!("CPU governor set to {gov}.")),
        Err(e) => ActionFeedback::err(format!("CPU governor error: {e}")),
    }
}

pub fn reset_cpu_defaults(
    hw_max_mhz: Option<u32>,
    run_interactive: InteractiveRunner<'_>,
) -> ActionFeedback {
    let max_khz = hw_max_mhz.map(|m| (m as u64) * 1000);
    let freq_part = match max_khz {
        Some(khz) => format!(
            "for f in /sys/devices/system/cpu/cpu*/cpufreq/scaling_max_freq; do echo {khz} > \"$f\"; done; "
        ),
        None => String::new(),
    };
    let script = format!(
        "{freq_part}if [ -e /sys/devices/system/cpu/cpufreq/boost ]; then echo 1 > /sys/devices/system/cpu/cpufreq/boost; fi"
    );
    let banner = "Restoring CPU max frequency & Boost ON (sudo):";
    match run_privileged_sh(&script, banner, run_interactive) {
        Ok(()) => ActionFeedback::ok("CPU restored to hardware default (max GHz + Boost ON)."),
        Err(e) => ActionFeedback::err(format!("CPU reset error: {e}")),
    }
}

/// Retained exclusively for 1-key Scenes (e.g. Modo Silencio -> 40% brightness).
pub fn set_brightness_pct(target_pct: u8) -> ActionFeedback {
    let clamped = target_pct.clamp(5, 100);
    if let Ok(o) = Command::new("brightnessctl")
        .args(["set", &format!("{clamped}%")])
        .output()
        && o.status.success()
    {
        return ActionFeedback::ok(format!("Brightness set to {clamped}%."));
    }
    if let Some(dir) = find_backlight_dir()
        && let Some(max) = read_trimmed(&dir.join("max_brightness")).and_then(|s| s.parse::<f64>().ok())
    {
        let raw = ((clamped as f64 / 100.0) * max).round().max(1.0) as u64;
        if fs::write(dir.join("brightness"), raw.to_string()).is_ok() {
            return ActionFeedback::ok(format!("Brightness set to {clamped}%."));
        }
    }
    ActionFeedback::err("Could not change brightness (brightnessctl/sysfs permission needed).")
}
