# Helm (`cup`)

Panel de control de terminal para mi estación de trabajo: NixOS, KDE Plasma 6 y un ASUS ROG Strix G16. Reúne en un solo lugar los servicios de IA local, el estado del hardware, el sistema NixOS y algunas acciones frecuentes. Está escrito en Rust con `ratatui`.

Es el sucesor de *Cúpula Central*, con menos funciones y más enfocado.

![Helm: menú principal](docs/img/helm-home.png)

## Qué hace

Se organiza en tres secciones:

1. **Servicios e IA**: arrancar y detener servicios de IA local (ComfyUI, servidores `llama.cpp`, Ollama…), abrir su interfaz web, ver logs y revisar unidades de systemd fallidas o activas.
2. **Sistema y hardware**: perfil de energía, sensores y ventiladores, control del portátil a través de [`rog-g614d`](https://github.com/shwk1/rog-strix-g16-control), uso de discos y red, y acciones sobre el flake de NixOS (`nh os switch`, actualizar, limpiar).
3. **Escenas y acciones**: presets de una tecla (por ejemplo, detener la IA y pasar a modo silencio), herramientas como liberar VRAM o lanzar un backup de Restic, y opciones de sesión (bloquear, suspender, apagar), todas con confirmación.

Al salir no deja procesos en segundo plano ni detiene los servicios que estén corriendo.

![Helm: sección Sistema y hardware](docs/img/helm-sistema.png)

## Requisitos y limitaciones

- Está pensado para mi equipo: los servicios incluidos por defecto, las rutas (`~/nixos-config`, `/mnt/data`) y el panel ROG asumen esa configuración. Se pueden agregar servicios, herramientas y escenas propias en el archivo de configuración, pero no todo es configurable todavía.
- El panel ROG necesita `rog-g614d` corriendo. El gestor de NixOS necesita `nh`.
- Los colores siguen el tema Neo-Win98 claro u oscuro, según el tema activo de Plasma.

## Instalación y uso

```bash
cargo build --release
ln -sf "$(pwd)/target/release/cup" ~/.local/bin/cup

cup               # abrir el panel
cup --self-test   # diagnóstico rápido en texto (GPU, CPU/RAM, discos, servicios)
cup --init-config # crear ~/.config/helm/config.toml de ejemplo
```

Si vienes de Cúpula Central, Helm usa `~/.config/cupula/config.toml` mientras no exista `~/.config/helm/config.toml`.

Para abrirlo con una tecla en Plasma, asigna un atajo global a algo como:

```bash
kitty --class helm -o initial_window_width=132c -o initial_window_height=38c ~/.local/bin/cup
```

## Atajos principales

| Tecla | Acción |
| :--- | :--- |
| `1`–`3` | Abrir una sección |
| Flechas, mouse, `Enter` | Navegar y abrir |
| `/` | Paleta de comandos |
| `?` | Ayuda |
| `Esc` | Volver |
| `q` | Salir |

## Estructura del código

| Módulo | Contenido |
| :--- | :--- |
| `catalog.rs` | Secciones, servicios y herramientas |
| `config.rs` | Configuración TOML |
| `control.rs` | Control de servicios, procesos y acciones |
| `nixos.rs` | Integración con el flake de NixOS y `nh` |
| `rog_g614.rs` | Cliente de `rog-g614d` |
| `radar.rs` | Discos, red y procesos |
| `scenes.rs` | Escenas configurables |
| `systemd_explorer.rs` | Unidades de systemd y `journalctl` |
| `status.rs`, `telemetry.rs`, `worker.rs` | Telemetría en segundo plano |
| `theme.rs`, `tui/` | Tema e interfaz |

---

## Licencia

[MIT](LICENSE) © 2026 shwk1
