use std::process::Command;

use crate::control::ActionFeedback;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerAction {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub summary: &'static str,
    pub confirm: bool,
}

pub const POWER_ACTIONS: &[PowerAction] = &[
    PowerAction {
        id: "lock",
        name: "Lock Session",
        icon: "#",
        summary: "loginctl lock-session",
        confirm: false,
    },
    PowerAction {
        id: "suspend",
        name: "Suspend (Sleep)",
        icon: "-",
        summary: "systemctl suspend",
        confirm: true,
    },
    PowerAction {
        id: "reboot",
        name: "Reboot PC",
        icon: "~",
        summary: "systemctl reboot",
        confirm: true,
    },
    PowerAction {
        id: "bios",
        name: "Reboot to BIOS/UEFI",
        icon: "=",
        summary: "systemctl reboot --firmware-setup",
        confirm: true,
    },
    PowerAction {
        id: "poweroff",
        name: "Power Off",
        icon: "!",
        summary: "systemctl poweroff",
        confirm: true,
    },
];

pub fn run_power_action(action: &PowerAction) -> ActionFeedback {
    let res = match action.id {
        "lock" => Command::new("loginctl").arg("lock-session").output(),
        "suspend" => Command::new("systemctl").arg("suspend").output(),
        "reboot" => Command::new("systemctl").arg("reboot").output(),
        "bios" => Command::new("systemctl")
            .args(["reboot", "--firmware-setup"])
            .output(),
        "poweroff" => Command::new("systemctl").arg("poweroff").output(),
        other => return ActionFeedback::err(format!("Unknown power action: {other}")),
    };
    match res {
        Ok(o) if o.status.success() => ActionFeedback::ok(format!("Executed: {}.", action.name)),
        Ok(o) => ActionFeedback::err(format!(
            "{} failed: {}",
            action.name,
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => ActionFeedback::err(format!("{} error: {e}", action.name)),
    }
}
