# Helm (`cup`)

**Cockpit de terminal** para una estación de trabajo **NixOS + KDE Plasma 6 Wayland + ASUS ROG Strix G16**, escrito en **Rust** (`ratatui` + `crossterm`) con paleta **Rosé Pine**.

Helm es el sucesor enfocado de *Cúpula Central*: menos features, cada una con un propósito claro. Abre al instante, no deja procesos residentes al salir y no detiene ningún servicio al cerrarse.

---

## Dominios

### `[1]` Servicios & IA
- **Local AI:** arrancar/detener los servicios de IA local (ComfyUI, servidores `llama.cpp`, Ollama…), abrir su Web UI y ver logs cacheados.
- **DSH Suite** y **System Daemons:** control de los servicios de usuario del escritorio.
- **Systemd Explorer:** unidades fallidas (system + user), servicios activos, reinicio con confirmación y visor de `journalctl`.

### `[2]` Sistema & Hardware
- **CPU & Energía ROG:** perfil de energía, límite de carga, governor, sensores y ventiladores.
- **ROG Control (G614PR):** cliente nativo de [`rog-g614d`](https://github.com/shwk1/rog-strix-g16-control) vía `/run/rog-g614d.sock` (sin `sudo`).
- **System Radar:** discos, tráfico de red en vivo y procesos con mayor consumo de VRAM/RAM.
- **NixOS Manager:** acciones sobre tu flake (`nh os switch/test/boot`, `nix flake update`, limpieza) y generaciones.

### `[3]` Escenas & Acciones
- **Escenas (1 tecla):** presets configurables en TOML (Gaming, IA/Dev, Silencio…).
- **Herramientas & Backups:** *Stop All AI*, *Free VRAM*, *VRAM Context*, *Restic Backup* y herramientas propias.
- **Energía & Sesión:** bloquear, suspender, reiniciar y apagar (con confirmación `[y/N]`).

---

## Instalación y uso

```bash
cargo test
cargo build --release
ln -sf "$(pwd)/target/release/cup" ~/.local/bin/cup

cup               # Abrir el cockpit
cup --self-test   # Diagnóstico rápido (GPU, CPU/RAM, hardware, discos, servicios)
cup --init-config # Crear ~/.config/helm/config.toml de ejemplo
```

> Si vienes de Cúpula Central, Helm reutiliza `~/.config/cupula/config.toml` mientras no exista `~/.config/helm/config.toml`.

### Lanzarlo con una tecla (KDE Plasma 6)

```bash
kitty --class helm \
  -o remember_window_size=no \
  -o initial_window_width=132c \
  -o initial_window_height=38c \
  -o hide_window_decorations=yes \
  ~/.local/bin/cup
```

Asigna ese comando a un atajo global (por ejemplo la tecla ROG **M5**).

---

## Estructura

| Módulo | Qué hace |
| :--- | :--- |
| `catalog.rs` | Dominios, sub-temas, servicios y herramientas |
| `config.rs` | Carga y plantilla de la configuración TOML |
| `control.rs` | Control de servicios, procesos y acciones |
| `home_triage.rs` | Triage de la pantalla de inicio |
| `nixos.rs` | Integración con el flake de NixOS y `nh` |
| `power.rs` | Energía y sesión |
| `radar.rs` | Discos, red y procesos |
| `rog_g614.rs` | Cliente de `rog-g614d` |
| `scenes.rs` | Escenas configurables |
| `status.rs`, `telemetry.rs`, `worker.rs` | Telemetría asíncrona no bloqueante |
| `system.rs` | Hardware ASUS/AMD y escritorio |
| `systemd_explorer.rs` | Explorador de systemd y `journalctl` |
| `theme.rs`, `tui/` | Paleta Rosé Pine e interfaz `ratatui` |

---

## Licencia

[MIT](LICENSE) © 2026 shwk1
