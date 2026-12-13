# Helm (`cup`)

Cockpit de terminal en Rust (`ratatui`) para operar una estación de trabajo con **NixOS**, **KDE Plasma 6** y un **ASUS ROG Strix G16**. Concentra en una sola ventana los servicios de IA local, la telemetría y el control de hardware, el mantenimiento del sistema NixOS y escenas de una tecla, sin dejar procesos residentes al cerrarse.

![Helm: menú principal](docs/img/helm-home.png)

## Qué incluye

La interfaz se divide en tres secciones:

1. **Servicios e IA**: iniciar y detener servidores locales (ComfyUI, `llama.cpp`, Ollama y similares), abrir sus interfaces web, seguir logs en vivo e inspeccionar unidades de `systemd` activas o fallidas.
2. **Sistema y hardware**: perfiles de energía, sensores y ventiladores mediante [`rog-g614d`](https://github.com/shwk1/rog-strix-g16-control), estado de discos y red, además de operaciones sobre el flake de NixOS (`nh os switch`, actualización y limpieza).
3. **Escenas y acciones**: presets compuestos de una tecla (por ejemplo, apagar servicios de IA y pasar a modo silencioso), utilidades operativas (liberar VRAM, lanzar respaldos con Restic) y controles de sesión (bloquear, suspender, apagar) protegidos con confirmación.

Al salir, Helm cierra su propia interfaz sin interrumpir los servicios en ejecución ni dejar daemons en segundo plano.

![Helm: sección Sistema y hardware](docs/img/helm-sistema.png)

## Requisitos y alcance

- **Configuración orientada a mi equipo:** los servicios precargados, rutas por defecto (`~/nixos-config`, `/mnt/data`) y el módulo ROG asumen esa disposición. Puedes declarar servicios, herramientas y escenas propias en TOML, aunque no todos los bloques son personalizables todavía.
- **Integraciones opcionales:** el panel ROG requiere [`rog-g614d`](https://github.com/shwk1/rog-strix-g16-control) activo; las acciones de NixOS dependen de `nh`.
- **Tema adaptable:** detecta automáticamente el modo claro u oscuro de KDE Plasma 6 para aplicar la paleta Neo-Win98 correspondiente.

## Instalación y uso

```bash
cargo build --release
ln -sf "$(pwd)/target/release/cup" ~/.local/bin/cup

cup               # abre el panel interactivo
cup --self-test   # diagnóstico rápido en texto (GPU, CPU/RAM, discos, servicios)
cup --init-config # genera ~/.config/helm/config.toml de ejemplo
```

> **Migración:** si ya tenías configuración previa en `~/.config/cupula/config.toml`, Helm la lee automáticamente mientras no exista `~/.config/helm/config.toml`.

Para abrirlo con un atajo global en Plasma 6 (por ejemplo con Kitty):

```bash
kitty --class helm -o initial_window_width=132c -o initial_window_height=38c ~/.local/bin/cup
```

## Atajos principales

| Tecla | Acción |
| :--- | :--- |
| `1`–`3` | Abrir una sección |
| Flechas, mouse, `Enter` | Navegar y ejecutar |
| `/` | Paleta de comandos |
| `?` | Ayuda |
| `Esc` | Volver |
| `q` | Salir |

## Estructura del código

| Módulo | Responsabilidad |
| :--- | :--- |
| `catalog.rs` | Catálogo de secciones, servicios y herramientas |
| `config.rs` | Carga y validación de configuración TOML |
| `control.rs` | Ciclo de vida de servicios, procesos y acciones |
| `nixos.rs` | Operaciones sobre el flake de NixOS y `nh` |
| `rog_g614.rs` | Cliente IPC de `rog-g614d` |
| `radar.rs` | Inspección de discos, red y procesos |
| `scenes.rs` | Ejecución de escenas configurables |
| `systemd_explorer.rs` | Consulta de unidades de `systemd` y `journalctl` |
| `status.rs`, `telemetry.rs`, `worker.rs` | Recolección de telemetría en segundo plano |
| `theme.rs`, `tui/` | Paleta Neo-Win98 y renderizado `ratatui` |

## Ecosistema relacionado

Forma parte de mi entorno en NixOS junto a [`nixos-config`](https://github.com/shwk1/nixos-config) y [`rog-strix-g16-control`](https://github.com/shwk1/rog-strix-g16-control).

---

## Licencia

[MIT](LICENSE) © 2026 shwk1
