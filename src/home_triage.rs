use std::fs;
use std::path::Path;
use std::process::Command;

use crate::control::ActionFeedback;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HomeTriageSnapshot {
    pub tailscale_up: bool,
    pub tunnels: Vec<String>,
    pub audio_sink: Option<String>,
    pub boot_err_count: Option<u32>,
}

/// Parses `/sys/class/net/<iface>/flags` (hex string like `0x1091`) and checks `IFF_UP` (`0x1`).
pub fn parse_net_flags_up(raw: &str) -> bool {
    let s = raw.trim();
    let hex = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
    u32::from_str_radix(hex, 16).is_ok_and(|flags| (flags & 0x1) != 0)
}

/// Matches known tunnel process names from `/proc/<pid>/comm` (15-char kernel limit).
pub fn match_tunnel_comm(comm: &str) -> Option<&'static str> {
    match comm.trim() {
        "cloudflared" => Some("cloudflared"),
        "playit" | "playit-cli" => Some("playit"),
        _ => None,
    }
}

/// Passive sysfs/procfs check for `tailscale0` (`IFF_UP`) and active tunnel processes.
pub fn sample_tunnels() -> (bool, Vec<String>) {
    let tailscale_up = fs::read_to_string("/sys/class/net/tailscale0/flags")
        .ok()
        .is_some_and(|raw| parse_net_flags_up(&raw));

    let mut tunnels = Vec::new();
    if let Ok(entries) = fs::read_dir(Path::new("/proc")) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid_str) = name.to_str() else { continue };
            if !pid_str.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            if let Ok(comm) = fs::read_to_string(entry.path().join("comm"))
                && let Some(label) = match_tunnel_comm(&comm)
                && !tunnels.iter().any(|t| t == label)
            {
                tunnels.push(label.to_string());
            }
        }
    }
    tunnels.sort();
    (tailscale_up, tunnels)
}

/// Parses `wpctl status` output to extract Audio Sinks `(id, name)` and the default sink index.
pub fn parse_wpctl_sinks(output: &str) -> (Vec<(u32, String)>, Option<usize>) {
    let mut in_audio = false;
    let mut in_sinks = false;
    let mut sinks = Vec::new();
    let mut default_idx = None;

    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed == "Audio" {
            in_audio = true;
            in_sinks = false;
            continue;
        }
        if in_audio && (trimmed == "Video" || trimmed == "Settings") {
            break;
        }
        if !in_audio {
            continue;
        }
        if trimmed.contains("Sinks:") {
            in_sinks = true;
            continue;
        }
        if in_sinks {
            if trimmed.ends_with(':') || trimmed == "│" || trimmed.is_empty() {
                if !sinks.is_empty() || trimmed.ends_with(':') {
                    in_sinks = false;
                }
                continue;
            }
            // Strip tree-drawing chars (`│`, `├`, `└`, `─`) and whitespace
            let cleaned = trimmed.trim_start_matches(|c: char| {
                matches!(c, '│' | '├' | '└' | '─' | ' ')
            });
            let is_default = cleaned.starts_with('*');
            let rest = cleaned.trim_start_matches('*').trim_start();
            let Some((id_str, name_part)) = rest.split_once('.') else {
                continue;
            };
            let Ok(id) = id_str.trim().parse::<u32>() else {
                continue;
            };
            let name = name_part
                .split('[')
                .next()
                .unwrap_or(name_part)
                .trim()
                .to_string();
            if name.is_empty() {
                continue;
            }
            if is_default {
                default_idx = Some(sinks.len());
            }
            sinks.push((id, name));
        }
    }
    (sinks, default_idx)
}

pub fn next_audio_sink(sinks: &[(u32, String)], current_idx: Option<usize>) -> Option<(u32, &str)> {
    if sinks.is_empty() {
        return None;
    }
    let next = match current_idx {
        Some(i) => (i + 1) % sinks.len(),
        None => 0,
    };
    Some((sinks[next].0, sinks[next].1.as_str()))
}

pub fn sample_audio_sink() -> Option<String> {
    let out = Command::new("wpctl").arg("status").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let (sinks, default_idx) = parse_wpctl_sinks(&stdout);
    default_idx
        .and_then(|i| sinks.get(i))
        .or_else(|| sinks.first())
        .map(|(_, name)| name.clone())
}

pub fn cycle_audio_sink() -> ActionFeedback {
    let Ok(out) = Command::new("wpctl").arg("status").output() else {
        return ActionFeedback::err("wpctl not found.");
    };
    if !out.status.success() {
        return ActionFeedback::err("wpctl status failed.");
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let (sinks, current_idx) = parse_wpctl_sinks(&stdout);
    if sinks.len() < 2 {
        return ActionFeedback::info("Only one audio sink available.");
    }
    let Some((next_id, next_name)) = next_audio_sink(&sinks, current_idx) else {
        return ActionFeedback::err("No audio sinks found.");
    };
    let status = Command::new("wpctl")
        .args(["set-default", &next_id.to_string()])
        .status();
    match status {
        Ok(s) if s.success() => ActionFeedback::ok(format!("Audio → {next_name}")),
        _ => ActionFeedback::err(format!("Failed to switch audio to {next_name}.")),
    }
}

pub fn count_nonempty_lines(output: &str) -> u32 {
    output.lines().filter(|l| !l.trim().is_empty()).count() as u32
}

/// Counts recent error lines (last hour, current boot) using lightweight `journalctl` flags.
pub fn sample_boot_error_count() -> Option<u32> {
    let out = Command::new("journalctl")
        .args([
            "-b",
            "-p",
            "err",
            "--since",
            "1 hour ago",
            "--no-pager",
            "-q",
            "-o",
            "cat",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    Some(count_nonempty_lines(&stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_iff_up_from_sysfs_flags() {
        assert!(parse_net_flags_up("0x1091\n"));
        assert!(parse_net_flags_up("0x1"));
        assert!(!parse_net_flags_up("0x1090\n"));
        assert!(!parse_net_flags_up("0x0"));
        assert!(!parse_net_flags_up("invalid"));
    }

    #[test]
    fn matches_tunnel_comms() {
        assert_eq!(match_tunnel_comm("cloudflared\n"), Some("cloudflared"));
        assert_eq!(match_tunnel_comm("playit"), Some("playit"));
        assert_eq!(match_tunnel_comm("playit-cli\n"), Some("playit"));
        assert_eq!(match_tunnel_comm("sshd"), None);
    }

    #[test]
    fn parses_wpctl_sinks_and_cycles() {
        let sample = "\
PipeWire 'pipewire-0' [1.2.0]
Audio
 ├─ Devices:
 │      42. Built-in Audio
 ├─ Sinks:
 │  *   48. Family 17h/19h Analog Stereo          [vol: 0.75]
 │      51. HDMI / DisplayPort                    [vol: 1.00]
 │      63. USB Headphones                        [vol: 0.60]
 ├─ Sources:
 │  *   49. Built-in Mic                          [vol: 1.00]
Video
";
        let (sinks, def) = parse_wpctl_sinks(sample);
        assert_eq!(sinks.len(), 3);
        assert_eq!(def, Some(0));
        assert_eq!(sinks[0], (48, "Family 17h/19h Analog Stereo".to_string()));
        assert_eq!(sinks[1], (51, "HDMI / DisplayPort".to_string()));
        assert_eq!(next_audio_sink(&sinks, def), Some((51, "HDMI / DisplayPort")));
        assert_eq!(
            next_audio_sink(&sinks, Some(2)),
            Some((48, "Family 17h/19h Analog Stereo"))
        );
    }

    #[test]
    fn counts_nonempty_journal_lines() {
        assert_eq!(count_nonempty_lines(""), 0);
        assert_eq!(count_nonempty_lines("err1\n\nerr2\n  \nerr3\n"), 3);
    }
}
