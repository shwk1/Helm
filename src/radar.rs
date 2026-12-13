use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use crate::control::ActionFeedback;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskUsage {
    pub mount: String,
    pub used_gb: u64,
    pub total_gb: u64,
    pub pct: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NetStats {
    pub rx_kbps: u64,
    pub tx_kbps: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub mem_mb: u64,
    pub is_vram: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortEntry {
    pub local_addr: String,
    pub port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RadarSnapshot {
    pub disks: Vec<DiskUsage>,
    pub net: NetStats,
    pub vram_procs: Vec<ProcessEntry>,
    pub ram_procs: Vec<ProcessEntry>,
    pub ports: Vec<PortEntry>,
}

pub struct NetMonitor {
    prev_rx: u64,
    prev_tx: u64,
    prev_at: Instant,
}

impl Default for NetMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl NetMonitor {
    pub fn new() -> Self {
        let (rx, tx) = fs::read_to_string("/proc/net/dev")
            .ok()
            .map(|s| parse_proc_net_dev(&s))
            .unwrap_or((0, 0));
        Self {
            prev_rx: rx,
            prev_tx: tx,
            prev_at: Instant::now(),
        }
    }

    pub fn sample(&mut self) -> NetStats {
        let (rx, tx) = fs::read_to_string("/proc/net/dev")
            .ok()
            .map(|s| parse_proc_net_dev(&s))
            .unwrap_or((self.prev_rx, self.prev_tx));
        let dt = self.prev_at.elapsed().as_secs_f64().max(0.1);
        let drx = rx.saturating_sub(self.prev_rx);
        let dtx = tx.saturating_sub(self.prev_tx);
        self.prev_rx = rx;
        self.prev_tx = tx;
        self.prev_at = Instant::now();
        NetStats {
            rx_kbps: ((drx as f64 / dt) / 1024.0).round() as u64,
            tx_kbps: ((dtx as f64 / dt) / 1024.0).round() as u64,
        }
    }
}

/// Sums RX and TX bytes across non-loopback network interfaces from `/proc/net/dev`.
pub fn parse_proc_net_dev(content: &str) -> (u64, u64) {
    let mut rx_total = 0u64;
    let mut tx_total = 0u64;
    for line in content.lines().skip(2) {
        let Some((iface, rest)) = line.split_once(':') else {
            continue;
        };
        let iface = iface.trim();
        if iface == "lo" || iface.starts_with("veth") || iface.starts_with("docker") {
            continue;
        }
        let cols: Vec<u64> = rest
            .split_whitespace()
            .filter_map(|s| s.parse::<u64>().ok())
            .collect();
        if cols.len() >= 9 {
            rx_total = rx_total.saturating_add(cols[0]);
            tx_total = tx_total.saturating_add(cols[8]);
        }
    }
    (rx_total, tx_total)
}

pub fn parse_df_pb1_line(line: &str) -> Option<DiskUsage> {
    // df -PB1 output: Filesystem 1B-blocks Used Available Capacity Mounted on
    let cols: Vec<&str> = line.split_whitespace().collect();
    if cols.len() < 6 {
        return None;
    }
    let total_b = cols[1].parse::<u64>().ok()?;
    let used_b = cols[2].parse::<u64>().ok()?;
    let pct = cols[4].trim_end_matches('%').parse::<u8>().unwrap_or(0);
    let mount = cols[5..].join(" ");
    let gib = 1024 * 1024 * 1024;
    Some(DiskUsage {
        mount,
        used_gb: used_b / gib,
        total_gb: (total_b / gib).max(1),
        pct,
    })
}

pub fn sample_disks() -> Vec<DiskUsage> {
    let mut targets = vec!["/"];
    if Path::new("/mnt/data").exists() {
        targets.push("/mnt/data");
    }
    let Ok(out) = Command::new("df").arg("-PB1").args(&targets).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    stdout
        .lines()
        .skip(1)
        .filter_map(parse_df_pb1_line)
        .collect()
}

pub fn parse_nvidia_compute_apps(output: &str) -> Vec<ProcessEntry> {
    let mut procs = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split(',').map(str::trim).collect();
        if parts.len() < 3 {
            continue;
        }
        let Ok(pid) = parts[0].parse::<u32>() else {
            continue;
        };
        let raw_name = parts[1];
        let short_name = raw_name.rsplit('/').next().unwrap_or(raw_name).to_string();
        let mem_mb = parts[2].parse::<f64>().unwrap_or(0.0).max(0.0) as u64;
        procs.push(ProcessEntry {
            pid,
            name: short_name,
            mem_mb,
            is_vram: true,
        });
    }
    procs.sort_by_key(|a| std::cmp::Reverse(a.mem_mb));
    procs.truncate(6);
    procs
}

pub fn sample_vram_procs() -> Vec<ProcessEntry> {
    let Ok(out) = Command::new("nvidia-smi")
        .args([
            "--query-compute-apps=pid,process_name,used_memory",
            "--format=csv,noheader,nounits",
        ])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    parse_nvidia_compute_apps(&String::from_utf8_lossy(&out.stdout))
}

pub fn sample_top_ram_procs(limit: usize) -> Vec<ProcessEntry> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut procs = Vec::new();
    let page_kb = 4u64; // standard 4 KiB page size on x86_64 Linux
    for entry in entries.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let dir = entry.path();
        let Ok(statm) = fs::read_to_string(dir.join("statm")) else {
            continue;
        };
        let rss_pages = statm
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let mem_mb = (rss_pages * page_kb) / 1024;
        if mem_mb < 32 {
            continue;
        }
        let name = fs::read_to_string(dir.join("comm"))
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| format!("pid-{pid}"));
        procs.push(ProcessEntry {
            pid,
            name,
            mem_mb,
            is_vram: false,
        });
    }
    procs.sort_by_key(|a| std::cmp::Reverse(a.mem_mb));
    procs.truncate(limit);
    procs
}

pub fn parse_ss_tln(output: &str) -> Vec<PortEntry> {
    let mut ports = Vec::new();
    for line in output.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 4 || cols[0] != "LISTEN" {
            continue;
        }
        let local = cols[3];
        if let Some((addr, port_str)) = local.rsplit_once(':')
            && let Ok(port) = port_str.parse::<u16>()
            && !ports.iter().any(|p: &PortEntry| p.port == port && p.local_addr == addr)
        {
            ports.push(PortEntry {
                local_addr: addr.to_string(),
                port,
            });
        }
    }
    ports.sort_by_key(|p| p.port);
    ports.truncate(16);
    ports
}

pub fn sample_ports() -> Vec<PortEntry> {
    Command::new("ss")
        .arg("-tln")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| parse_ss_tln(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

pub fn sample_radar(net_mon: &mut NetMonitor) -> RadarSnapshot {
    RadarSnapshot {
        disks: sample_disks(),
        net: net_mon.sample(),
        vram_procs: sample_vram_procs(),
        ram_procs: sample_top_ram_procs(6),
        ports: sample_ports(),
    }
}

pub fn kill_process(pid: u32, name: &str) -> ActionFeedback {
    if pid <= 1 {
        return ActionFeedback::err("Refusing to kill system PID.");
    }
    match Command::new("kill").args(["-TERM", &pid.to_string()]).output() {
        Ok(o) if o.status.success() => ActionFeedback::ok(format!("Sent SIGTERM to {name} (PID {pid}).")),
        Ok(o) => ActionFeedback::err(format!(
            "Failed to kill PID {pid}: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => ActionFeedback::err(format!("kill error: {e}")),
    }
}

pub fn format_rate_kbps(kbps: u64) -> String {
    if kbps >= 1024 {
        format!("{:.1}M/s", kbps as f64 / 1024.0)
    } else {
        format!("{kbps}K/s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_net_dev_skipping_loopback() {
        let sample = "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo: 100000 100 0 0 0 0 0 0 100000 100 0 0 0 0 0 0
veth1a: 200000 100 0 0 0 0 0 0 200000 100 0 0 0 0 0 0
docker0: 300000 100 0 0 0 0 0 0 300000 100 0 0 0 0 0 0
wlan0: 500000 100 0 0 0 0 0 0 250000 100 0 0 0 0 0 0
";
        assert_eq!(parse_proc_net_dev(sample), (500000, 250000));
    }

    #[test]
    fn parses_nvidia_compute_apps_and_df_line() {
        let apps = "1234, /usr/bin/llama-server, 6420\nbad,line\n5678, python3, 1024\n";
        let parsed = parse_nvidia_compute_apps(apps);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].name, "llama-server");
        assert_eq!(parsed[0].mem_mb, 6420);

        let df = "/dev/nvme0n1p1 2000000000000 1100000000000 900000000000 55% /mnt/data";
        let d = parse_df_pb1_line(df).expect("df parsed");
        assert_eq!(d.mount, "/mnt/data");
        assert_eq!(d.used_gb, 1024);
        assert_eq!(d.total_gb, 1862);
        assert_eq!(d.pct, 55);
        assert!(parse_df_pb1_line("/dev/sda1 100 50 50 50%").is_none());
        let spaced = parse_df_pb1_line("/dev/sda1 2147483648 1073741824 1073741824 50% /mnt/my drive")
            .expect("mount with space");
        assert_eq!(spaced.mount, "/mnt/my drive");
        assert_eq!(spaced.used_gb, 1);
        assert_eq!(spaced.total_gb, 2);

        let ss_out = "\
State Recv-Q Send-Q Local Address:Port Peer Address:Port
SHORT 0 1
ESTAB 0 0 127.0.0.1:9999 127.0.0.1:12345
LISTEN 0 512 127.0.0.1:8080
LISTEN 0 512 127.0.0.1:8080 0.0.0.0:*
LISTEN 0 512 [::1]:8080 0.0.0.0:*
LISTEN 0 128 0.0.0.0:631 0.0.0.0:*
";
        let ports = parse_ss_tln(ss_out);
        assert_eq!(ports.len(), 3);
        assert_eq!(ports[0].port, 631);
        assert_eq!(ports[1].port, 8080);
        assert_eq!(ports[1].local_addr, "127.0.0.1");
        assert_eq!(ports[2].port, 8080);
        assert_eq!(ports[2].local_addr, "[::1]");
    }

    #[test]
    fn formats_network_rates_across_kib_mib_boundary() {
        assert_eq!(format_rate_kbps(0), "0K/s");
        assert_eq!(format_rate_kbps(1023), "1023K/s");
        assert_eq!(format_rate_kbps(1024), "1.0M/s");
        assert_eq!(format_rate_kbps(1536), "1.5M/s");
    }
}
