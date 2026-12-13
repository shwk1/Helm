use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

pub const ROG_SOCKET: &str = "/run/rogd.sock";
/// Socket before the daemon was renamed to `rogd`; still tried while an old daemon may be running.
pub const LEGACY_ROG_SOCKET: &str = "/run/rog-g614d.sock";
/// Replies are a few lines; the cap keeps a misbehaving peer from growing the buffer without bound.
const MAX_REPLY: u64 = 64 * 1024;
const PROFILE_PATH: &str = "/sys/firmware/acpi/platform_profile";

pub fn is_daemon_online() -> bool {
    Path::new(ROG_SOCKET).exists() || Path::new(LEGACY_ROG_SOCKET).exists()
}

pub fn send_daemon_cmd(cmd: &str) -> Result<String, String> {
    let path = if Path::new(ROG_SOCKET).exists() { ROG_SOCKET } else { LEGACY_ROG_SOCKET };
    send_daemon_cmd_at(Path::new(path), cmd)
}

/// The daemon answers `OK`/`ERR`, a body over several lines, then closes: read until EOF, not one line.
fn send_daemon_cmd_at(path: &Path, cmd: &str) -> Result<String, String> {
    let mut stream =
        UnixStream::connect(path).map_err(|e| format!("rogd no disponible ({e})"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(600)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(600)));
    stream
        .write_all(format!("{}\n", cmd.trim()).as_bytes())
        .map_err(|e| e.to_string())?;
    let mut resp = String::new();
    stream
        .take(MAX_REPLY)
        .read_to_string(&mut resp)
        .map_err(|e| e.to_string())?;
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

    #[test]
    fn keeps_the_whole_multi_line_reply_body() {
        use std::io::{BufRead, BufReader};
        use std::os::unix::net::UnixListener;
        let dir = std::env::temp_dir().join(format!("helm_rogd_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("rogd.sock");
        let listener = UnixListener::bind(&sock).unwrap();
        let srv = std::thread::spawn(move || {
            let (s, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&s).read_line(&mut line).unwrap();
            (&s).write_all(b"OK\nactiva: ninguna\ntibio: cpu>70 -> profile set quiet\n").unwrap();
            line
        });
        assert_eq!(
            send_daemon_cmd_at(&sock, "rules"),
            Ok("activa: ninguna\ntibio: cpu>70 -> profile set quiet".into())
        );
        assert_eq!(srv.join().unwrap(), "rules\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
