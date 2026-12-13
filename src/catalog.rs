use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Arc;

use crate::config::HelmConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DomainId {
    Services,
    System,
    Actions,
}

impl DomainId {
    pub fn as_str(self) -> &'static str {
        match self {
            DomainId::Services => "SERVICIOS & IA",
            DomainId::System => "SISTEMA & HARDWARE",
            DomainId::Actions => "ESCENAS & ACCIONES",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SectionId {
    Ai,
    Dsh,
    Sys,
}

impl SectionId {
    pub fn as_str(self) -> &'static str {
        match self {
            SectionId::Ai => "LOCAL AI",
            SectionId::Dsh => "DSH SUITE",
            SectionId::Sys => "SYSTEM DAEMONS",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubTopicId {
    ServicesAi,
    ServicesDsh,
    ServicesSys,
    SystemdExplorer,
    Hardware,
    Radar,
    NixOs,
    Scenes,
    Tools,
    Power,
}

impl SubTopicId {
    pub fn domain(self) -> DomainId {
        match self {
            SubTopicId::ServicesAi
            | SubTopicId::ServicesDsh
            | SubTopicId::ServicesSys
            | SubTopicId::SystemdExplorer => DomainId::Services,
            SubTopicId::Hardware | SubTopicId::Radar | SubTopicId::NixOs => DomainId::System,
            SubTopicId::Scenes | SubTopicId::Tools | SubTopicId::Power => DomainId::Actions,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            SubTopicId::ServicesAi => "LOCAL AI",
            SubTopicId::ServicesDsh => "DSH SUITE",
            SubTopicId::ServicesSys => "SYSTEM DAEMONS",
            SubTopicId::SystemdExplorer => "SYSTEMD EXPLORER",
            SubTopicId::Hardware => "CPU & ENERGÍA ROG",
            SubTopicId::Radar => "SYSTEM RADAR",
            SubTopicId::NixOs => "NIXOS MANAGER",
            SubTopicId::Scenes => "ESCENAS (1 TECLA)",
            SubTopicId::Tools => "HERRAMIENTAS & BACKUPS",
            SubTopicId::Power => "ENERGÍA & SESIÓN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DomainDef {
    pub id: DomainId,
    pub key: char,
    pub icon: &'static str,
    pub title: &'static str,
    pub line1: &'static str,
    pub line2: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubTopicDef {
    pub id: SubTopicId,
    pub domain: DomainId,
    pub icon: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
}

pub const DOMAINS: &[DomainDef] = &[
    DomainDef {
        id: DomainId::Services,
        key: '1',
        icon: "*",
        title: "SERVICIOS & IA",
        line1: "Local AI · DSH Suite · Daemons",
        line2: "Systemd Explorer & Logs",
    },
    DomainDef {
        id: DomainId::System,
        key: '2',
        icon: "#",
        title: "SISTEMA & HARDWARE",
        line1: "CPU & Energía ROG · Radar VRAM",
        line2: "NixOS Manager & Puertos",
    },
    DomainDef {
        id: DomainId::Actions,
        key: '3',
        icon: ">",
        title: "ESCENAS & ACCIONES",
        line1: "Escenas (1 Tecla) · Tools & Backups",
        line2: "Energía & Sesión · rog-tui",
    },
];

pub const SUBTOPICS: &[SubTopicDef] = &[
    SubTopicDef {
        id: SubTopicId::ServicesAi,
        domain: DomainId::Services,
        icon: "*",
        name: "Local AI",
        summary: "ComfyUI, Gemma 4, Qwen 3.8, Ollama & OC Gateway",
    },
    SubTopicDef {
        id: SubTopicId::ServicesDsh,
        domain: DomainId::Services,
        icon: "#",
        name: "DSH Suite",
        summary: "DSH (au), DSH (main) & DSH Pet (GTK4)",
    },
    SubTopicDef {
        id: SubTopicId::ServicesSys,
        domain: DomainId::Services,
        icon: "@",
        name: "System Daemons",
        summary: "EC Telemetry, GPU Screen Recorder, Tablet & ROG G614d",
    },
    SubTopicDef {
        id: SubTopicId::SystemdExplorer,
        domain: DomainId::Services,
        icon: "%",
        name: "Systemd Explorer",
        summary: "Failed units & running services (restart / journalctl)",
    },
    SubTopicDef {
        id: SubTopicId::Hardware,
        domain: DomainId::System,
        icon: "#",
        name: "CPU & Energía ROG",
        summary: "ASUS profile (rog-g614d), CPU GHz/Boost/Governor, battery & thermals",
    },
    SubTopicDef {
        id: SubTopicId::Radar,
        domain: DomainId::System,
        icon: "+",
        name: "System Radar",
        summary: "Disks (/mnt/data), live net, top VRAM & RAM kill, TCP ports",
    },
    SubTopicDef {
        id: SubTopicId::NixOs,
        domain: DomainId::System,
        icon: "*",
        name: "NixOS Manager",
        summary: "~/nixos-config rebuilds (nh), flake update, clean & generations",
    },
    SubTopicDef {
        id: SubTopicId::Scenes,
        domain: DomainId::Actions,
        icon: "*",
        name: "Escenas (1 Tecla)",
        summary: "Modo Gaming, Modo IA / Dev, Modo Silencio & custom TOML scenes",
    },
    SubTopicDef {
        id: SubTopicId::Tools,
        domain: DomainId::Actions,
        icon: "!",
        name: "Herramientas & Backups",
        summary: "Stop All AI, Free VRAM, VRAM Context, Restic Backup, rog-tui & user tools",
    },
    SubTopicDef {
        id: SubTopicId::Power,
        domain: DomainId::Actions,
        icon: "!",
        name: "Energía & Sesión",
        summary: "Lock, Suspend, Reboot, Reboot to BIOS/UEFI & Power Off",
    },
];

pub fn subtopics_in_domain(domain: DomainId) -> Vec<&'static SubTopicDef> {
    SUBTOPICS.iter().filter(|s| s.domain == domain).collect()
}

pub fn domain_by_id(id: DomainId) -> Option<&'static DomainDef> {
    DOMAINS.iter().find(|d| d.id == id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceKind {
    Daemon,
    SystemdUser,
    SystemdSystem,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceDef {
    pub id: Cow<'static, str>,
    pub name: Cow<'static, str>,
    pub category: SectionId,
    pub icon: Cow<'static, str>,
    pub kind: ServiceKind,
    /// For Daemon: binary name under ~/.local/bin; for systemd: unit name.
    pub unit_or_bin: Cow<'static, str>,
    pub port: u16,
    pub url: Cow<'static, str>,
    pub web_url: Cow<'static, str>,
    pub note: Cow<'static, str>,
    pub pkill_pattern: Cow<'static, str>,
    pub exclusive_with: Option<Cow<'static, str>>,
}

impl ServiceDef {
    pub fn resolved_bin_path(&self) -> PathBuf {
        bin_dir().join(self.unit_or_bin.as_ref())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolAction {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub summary: &'static str,
    pub note: &'static str,
    pub confirm: bool,
}

pub const SERVICES: &[ServiceDef] = &[
    ServiceDef {
        id: Cow::Borrowed("comfyui"),
        name: Cow::Borrowed("ComfyUI"),
        category: SectionId::Ai,
        icon: Cow::Borrowed("*"),
        kind: ServiceKind::Daemon,
        unit_or_bin: Cow::Borrowed("comfy"),
        port: 8188,
        url: Cow::Borrowed("http://127.0.0.1:8188"),
        web_url: Cow::Borrowed("http://127.0.0.1:8188"),
        note: Cow::Borrowed("Image/Video generation (background)"),
        pkill_pattern: Cow::Borrowed("/mnt/data/ai/comfyui.*main.py"),
        exclusive_with: None,
    },
    ServiceDef {
        id: Cow::Borrowed("gemma"),
        name: Cow::Borrowed("Gemma 4"),
        category: SectionId::Ai,
        icon: Cow::Borrowed("*"),
        kind: ServiceKind::SystemdUser,
        unit_or_bin: Cow::Borrowed("gemma.service"),
        port: 8080,
        url: Cow::Borrowed("http://127.0.0.1:8080/v1"),
        web_url: Cow::Borrowed("http://127.0.0.1:8080"),
        note: Cow::Borrowed("Local LLM (shares :8080 with Qwen)"),
        pkill_pattern: Cow::Borrowed(""),
        exclusive_with: Some(Cow::Borrowed("qwen")),
    },
    ServiceDef {
        id: Cow::Borrowed("qwen"),
        name: Cow::Borrowed("Qwen 3.8"),
        category: SectionId::Ai,
        icon: Cow::Borrowed("*"),
        kind: ServiceKind::SystemdSystem,
        unit_or_bin: Cow::Borrowed("llm-server"),
        port: 8080,
        url: Cow::Borrowed("http://127.0.0.1:8080/v1"),
        web_url: Cow::Borrowed("http://127.0.0.1:8080"),
        note: Cow::Borrowed("Local LLM (sudo; shares :8080)"),
        pkill_pattern: Cow::Borrowed(""),
        exclusive_with: Some(Cow::Borrowed("gemma")),
    },
    ServiceDef {
        id: Cow::Borrowed("ollama"),
        name: Cow::Borrowed("Ollama"),
        category: SectionId::Ai,
        icon: Cow::Borrowed("*"),
        kind: ServiceKind::SystemdUser,
        unit_or_bin: Cow::Borrowed("ollama.service"),
        port: 11434,
        url: Cow::Borrowed("http://127.0.0.1:11434"),
        web_url: Cow::Borrowed(""),
        note: Cow::Borrowed("Local Ollama model server"),
        pkill_pattern: Cow::Borrowed(""),
        exclusive_with: None,
    },
    ServiceDef {
        id: Cow::Borrowed("oc-gateway"),
        name: Cow::Borrowed("OC Gateway"),
        category: SectionId::Ai,
        icon: Cow::Borrowed(":"),
        kind: ServiceKind::SystemdUser,
        unit_or_bin: Cow::Borrowed("oc-gateway.service"),
        port: 6446,
        url: Cow::Borrowed("http://127.0.0.1:6446"),
        web_url: Cow::Borrowed(""),
        note: Cow::Borrowed("OpenCode Zen TLS gateway"),
        pkill_pattern: Cow::Borrowed(""),
        exclusive_with: None,
    },
    ServiceDef {
        id: Cow::Borrowed("dsh-au"),
        name: Cow::Borrowed("DSH (au)"),
        category: SectionId::Dsh,
        icon: Cow::Borrowed("#"),
        kind: ServiceKind::Daemon,
        unit_or_bin: Cow::Borrowed("dsh-au"),
        port: 3080,
        url: Cow::Borrowed("http://127.0.0.1:3080"),
        web_url: Cow::Borrowed("http://127.0.0.1:3080"),
        note: Cow::Borrowed("Autoupgrade profile (dsh-au)"),
        pkill_pattern: Cow::Borrowed("bin/dsh --profile autoupgrade"),
        exclusive_with: Some(Cow::Borrowed("dsh-main")),
    },
    ServiceDef {
        id: Cow::Borrowed("dsh-main"),
        name: Cow::Borrowed("DSH (main)"),
        category: SectionId::Dsh,
        icon: Cow::Borrowed("#"),
        kind: ServiceKind::Daemon,
        unit_or_bin: Cow::Borrowed("dsh-main"),
        port: 3080,
        url: Cow::Borrowed("http://127.0.0.1:3080"),
        web_url: Cow::Borrowed("http://127.0.0.1:3080"),
        note: Cow::Borrowed("Main profile (dsh-main; shares :3080)"),
        pkill_pattern: Cow::Borrowed("bin/dsh --profile main"),
        exclusive_with: Some(Cow::Borrowed("dsh-au")),
    },
    ServiceDef {
        id: Cow::Borrowed("dshpet"),
        name: Cow::Borrowed("DSH Pet"),
        category: SectionId::Dsh,
        icon: Cow::Borrowed("+"),
        kind: ServiceKind::Daemon,
        unit_or_bin: Cow::Borrowed("dshpet"),
        port: 0,
        url: Cow::Borrowed(""),
        web_url: Cow::Borrowed(""),
        note: Cow::Borrowed("Desktop pet (GTK4)"),
        pkill_pattern: Cow::Borrowed("dshpet_app.py"),
        exclusive_with: None,
    },
    ServiceDef {
        id: Cow::Borrowed("ec-telemetry"),
        name: Cow::Borrowed("EC Telem."),
        category: SectionId::Sys,
        icon: Cow::Borrowed("@"),
        kind: ServiceKind::SystemdUser,
        unit_or_bin: Cow::Borrowed("ec-telemetry.service"),
        port: 0,
        url: Cow::Borrowed(""),
        web_url: Cow::Borrowed(""),
        note: Cow::Borrowed("ROG board & EC telemetry sampler"),
        pkill_pattern: Cow::Borrowed(""),
        exclusive_with: None,
    },
    ServiceDef {
        id: Cow::Borrowed("gpu-recorder"),
        name: Cow::Borrowed("GPU Rec."),
        category: SectionId::Sys,
        icon: Cow::Borrowed("@"),
        kind: ServiceKind::SystemdUser,
        unit_or_bin: Cow::Borrowed("gpu-screen-recorder.service"),
        port: 0,
        url: Cow::Borrowed(""),
        web_url: Cow::Borrowed(""),
        note: Cow::Borrowed("GPU screen recorder (NVENC/VRAM)"),
        pkill_pattern: Cow::Borrowed(""),
        exclusive_with: None,
    },
    ServiceDef {
        id: Cow::Borrowed("tablet"),
        name: Cow::Borrowed("Tablet"),
        category: SectionId::Sys,
        icon: Cow::Borrowed("-"),
        kind: ServiceKind::SystemdUser,
        unit_or_bin: Cow::Borrowed("opentabletdriver.service"),
        port: 0,
        url: Cow::Borrowed(""),
        web_url: Cow::Borrowed(""),
        note: Cow::Borrowed("OpenTabletDriver daemon"),
        pkill_pattern: Cow::Borrowed(""),
        exclusive_with: None,
    },
    ServiceDef {
        id: Cow::Borrowed("rog-g614d"),
        name: Cow::Borrowed("ROG G614d"),
        category: SectionId::Sys,
        icon: Cow::Borrowed("#"),
        kind: ServiceKind::SystemdSystem,
        unit_or_bin: Cow::Borrowed("rog-g614d.service"),
        port: 0,
        url: Cow::Borrowed(""),
        web_url: Cow::Borrowed(""),
        note: Cow::Borrowed("ASUS ROG Strix G16 (G614PR) Control Daemon"),
        pkill_pattern: Cow::Borrowed(""),
        exclusive_with: None,
    },
];

pub const TOOLS: &[ToolAction] = &[
    ToolAction {
        id: "stop-ai",
        name: "Stop All AI",
        icon: "x",
        summary: "Stop ComfyUI, Gemma 4, Qwen 3.8 & Ollama",
        note: "Stops all AI models + frees VRAM",
        confirm: true,
    },
    ToolAction {
        id: "vram",
        name: "Free VRAM",
        icon: "~",
        summary: "Run ~/.local/bin/liberar_vram",
        note: "Reclaims GPU memory",
        confirm: false,
    },
    ToolAction {
        id: "ctx",
        name: "VRAM Context",
        icon: "#",
        summary: "Run ~/.local/bin/vram_context_manager",
        note: "Calculates safe LLM context from live VRAM",
        confirm: false,
    },
    ToolAction {
        id: "backup",
        name: "Restic Backup",
        icon: "/",
        summary: "Run ~/.local/bin/restic-home-backup.sh",
        note: "Encrypted home backup to /mnt/data & USB",
        confirm: true,
    },
    ToolAction {
        id: "rog-tui",
        name: "ROG Control (G614PR)",
        icon: "=",
        summary: "Launch rog-tui (Aura 8 LEDs, Fan Curves, Power & MUX)",
        note: "Custom Rust TUI for G614PR · q returns to CC",
        confirm: false,
    },
];

pub const AI_STOP_ALL_IDS: &[&str] = &["comfyui", "gemma", "qwen", "ollama"];

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn bin_dir() -> PathBuf {
    home_dir().join(".local").join("bin")
}

pub fn state_dir() -> PathBuf {
    home_dir().join(".local").join("state").join("ai-tui")
}

pub fn get_service(id: &str) -> Option<&'static ServiceDef> {
    SERVICES.iter().find(|s| s.id == id)
}

pub fn services_in_section(section: SectionId) -> Vec<&'static ServiceDef> {
    SERVICES.iter().filter(|s| s.category == section).collect()
}

/// Builds the full service list merging built-in services with user TOML extras (zero Box::leak).
pub fn build_services_with_config(cfg: &HelmConfig) -> Vec<Arc<ServiceDef>> {
    let mut all: Vec<Arc<ServiceDef>> = SERVICES.iter().cloned().map(Arc::new).collect();
    for extra in &cfg.extra_services {
        if all.iter().any(|s| s.id.as_ref() == extra.id.as_str()) {
            continue;
        }
        let category = match extra.section.to_ascii_lowercase().as_str() {
            "ai" => SectionId::Ai,
            "sys" => SectionId::Sys,
            _ => SectionId::Dsh,
        };
        let kind = match extra.kind.to_ascii_lowercase().as_str() {
            "daemon" => ServiceKind::Daemon,
            "systemd_system" => ServiceKind::SystemdSystem,
            _ => ServiceKind::SystemdUser,
        };
        all.push(Arc::new(ServiceDef {
            id: Cow::Owned(extra.id.clone()),
            name: Cow::Owned(extra.name.clone()),
            category,
            icon: Cow::Owned(extra.icon.clone()),
            kind,
            unit_or_bin: Cow::Owned(extra.unit_or_bin.clone()),
            port: extra.port,
            url: Cow::Owned(extra.url.clone()),
            web_url: Cow::Owned(extra.web_url.clone()),
            note: Cow::Owned(extra.note.clone()),
            pkill_pattern: Cow::Owned(extra.pkill_pattern.clone()),
            exclusive_with: None,
        }));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_exclusivity_is_symmetric_and_valid() {
        let gemma = get_service("gemma").expect("gemma present");
        let qwen = get_service("qwen").expect("qwen present");
        assert_eq!(gemma.port, 8080);
        assert_eq!(qwen.port, 8080);
        assert_eq!(gemma.exclusive_with.as_deref(), Some("qwen"));
        assert_eq!(qwen.exclusive_with.as_deref(), Some("gemma"));

        let dsh_au = get_service("dsh-au").expect("dsh-au present");
        let dsh_main = get_service("dsh-main").expect("dsh-main present");
        assert_eq!(dsh_au.port, 3080);
        assert_eq!(dsh_main.port, 3080);
        assert_eq!(dsh_au.exclusive_with.as_deref(), Some("dsh-main"));
        assert_eq!(dsh_main.exclusive_with.as_deref(), Some("dsh-au"));

        for svc in SERVICES {
            if let Some(other_id) = svc.exclusive_with.as_deref() {
                let other = get_service(other_id).expect("exclusive target exists");
                assert_eq!(other.exclusive_with.as_deref(), Some(svc.id.as_ref()));
            }
        }
    }

    #[test]
    fn domains_and_subtopics_match_core_hierarchy() {
        assert_eq!(DOMAINS.len(), 3);
        assert_eq!(SUBTOPICS.len(), 10);
        assert_eq!(subtopics_in_domain(DomainId::Services).len(), 4);
        assert_eq!(subtopics_in_domain(DomainId::System).len(), 3);
        assert_eq!(subtopics_in_domain(DomainId::Actions).len(), 3);
        assert_eq!(services_in_section(SectionId::Ai).len(), 5);
        assert_eq!(services_in_section(SectionId::Dsh).len(), 3);
        assert_eq!(services_in_section(SectionId::Sys).len(), 4);
        assert_eq!(TOOLS.len(), 5);
    }

    #[test]
    fn heavy_tools_require_confirmation() {
        let stop_ai = TOOLS.iter().find(|t| t.id == "stop-ai").unwrap();
        let backup = TOOLS.iter().find(|t| t.id == "backup").unwrap();
        let vram = TOOLS.iter().find(|t| t.id == "vram").unwrap();
        assert!(stop_ai.confirm);
        assert!(backup.confirm);
        assert!(!vram.confirm);
    }

    #[test]
    fn domain_section_and_subtopic_labels_and_lookups() {
        assert_eq!(DomainId::Services.as_str(), "SERVICIOS & IA");
        assert_eq!(DomainId::System.as_str(), "SISTEMA & HARDWARE");
        assert_eq!(DomainId::Actions.as_str(), "ESCENAS & ACCIONES");

        assert_eq!(SectionId::Ai.as_str(), "LOCAL AI");
        assert_eq!(SectionId::Dsh.as_str(), "DSH SUITE");
        assert_eq!(SectionId::Sys.as_str(), "SYSTEM DAEMONS");

        assert_eq!(SubTopicId::ServicesAi.title(), "LOCAL AI");
        assert_eq!(SubTopicId::Radar.title(), "SYSTEM RADAR");
        assert_eq!(SubTopicId::Power.title(), "ENERGÍA & SESIÓN");

        for domain in [DomainId::Services, DomainId::System, DomainId::Actions] {
            let def = domain_by_id(domain).expect("domain exists");
            assert_eq!(def.id, domain);
        }
    }

    #[test]
    fn paths_resolve_under_home_dir() {
        let home = home_dir();
        assert!(!home.as_os_str().is_empty());
        assert_eq!(bin_dir(), home.join(".local").join("bin"));
        assert_eq!(state_dir(), home.join(".local").join("state").join("ai-tui"));

        let gemma = get_service("gemma").expect("gemma present");
        assert_eq!(
            gemma.resolved_bin_path(),
            bin_dir().join(gemma.unit_or_bin.as_ref())
        );
    }

    #[test]
    fn build_services_with_config_merges_and_deduplicates() {
        use crate::config::CustomServiceConfig;

        let mk = |id: &str, section: &str, kind: &str| CustomServiceConfig {
            id: id.into(),
            name: id.into(),
            section: section.into(),
            icon: "*".into(),
            kind: kind.into(),
            unit_or_bin: format!("{id}.service"),
            port: 9000,
            url: String::new(),
            web_url: String::new(),
            note: String::new(),
            pkill_pattern: String::new(),
        };

        let cfg = HelmConfig {
            extra_services: vec![
                mk("gemma", "ai", "daemon"),
                mk("custom-ai", "AI", "daemon"),
                mk("custom-sys", "sys", "systemd_system"),
                mk("custom-dsh", "other", "systemd_user"),
            ],
            ..HelmConfig::default()
        };

        let merged = build_services_with_config(&cfg);
        assert_eq!(merged.len(), SERVICES.len() + 3);
        assert_eq!(merged.iter().filter(|s| s.id.as_ref() == "gemma").count(), 1);

        let ai = merged.iter().find(|s| s.id.as_ref() == "custom-ai").unwrap();
        assert_eq!(ai.category, SectionId::Ai);
        assert_eq!(ai.kind, ServiceKind::Daemon);

        let sys = merged.iter().find(|s| s.id.as_ref() == "custom-sys").unwrap();
        assert_eq!(sys.category, SectionId::Sys);
        assert_eq!(sys.kind, ServiceKind::SystemdSystem);

        let dsh = merged.iter().find(|s| s.id.as_ref() == "custom-dsh").unwrap();
        assert_eq!(dsh.category, SectionId::Dsh);
        assert_eq!(dsh.kind, ServiceKind::SystemdUser);
    }
}
