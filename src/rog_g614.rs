use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

pub const ROG_SOCKET: &str = "/run/rog-g614d.sock";
const PROFILE_PATH: &str = "/sys/firmware/acpi/platform_profile";

pub fn is_daemon_online() -> bool {
    Path::new(ROG_SOCKET).exists()
}

pub fn send_daemon_cmd(cmd: &str) -> Result<String, String> {
    let mut stream = UnixStream::connect(ROG_SOCKET)
        .map_err(|e| format!("rog-g614d no disponible ({e})"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(600)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(600)));
    stream
        .write_all(format!("{}\n", cmd.trim()).as_bytes())
        .map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(stream);
    let mut resp = String::new();
    reader.read_line(&mut resp).map_err(|e| e.to_string())?;
    parse_daemon_response(&resp)
}

pub fn parse_daemon_response(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if let Some(body) = trimmed.strip_prefix("OK") {
        Ok(body.trim().to_string())
    } else if let Some(body) = trimmed.strip_prefix("ERR") {
        Err(body.trim().to_string())
    } else {
        Ok(trimmed.to_string())
    }
}

/// Reads the live ACPI platform profile (`Quiet` / `Balanced` / `Performance`) directly from sysfs.
pub fn read_platform_profile_pretty() -> Option<String> {
    let raw = fs::read_to_string(PROFILE_PATH).ok()?;
    match raw.trim().to_ascii_lowercase().as_str() {
        "quiet" | "low-power" => Some("Quiet".to_string()),
        "balanced" => Some("Balanced".to_string()),
        "performance" => Some("Performance".to_string()),
        other if !other.is_empty() => Some(other.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rog_daemon_responses() {
        assert_eq!(
            parse_daemon_response("OK Perfil aplicado: quiet"),
            Ok("Perfil aplicado: quiet".into())
        );
        assert_eq!(
            parse_daemon_response("ERR Comando vacío"),
            Err("Comando vacío".into())
        );
    }
}
