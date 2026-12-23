//! Windows blocks a DS from reaching this app until a firewall rule allows it, and often without asking.

use serde::Serialize;

#[derive(Debug, PartialEq, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Firewall {
    /// This system isn't Windows, or its rules can't be read: nothing useful to show.
    Unknown,
    /// No rule for this app, so Windows keeps the DS out.
    Missing,
    /// A rule keeps the DS out, for example after clicking Cancel when Windows asked.
    Blocked,
    /// Rules from an earlier version: gifts work, but not the online login that trading and Gen 5 need.
    Outdated,
    Allowed,
}

/// What a DS connects to: protocol number (6 is TCP, 17 is UDP) and port.
#[cfg_attr(not(windows), allow(dead_code))]
const NEEDED: [(&str, &str); 7] = [("6", "53"), ("6", "80"), ("6", "443"), ("6", "29900"), ("6", "29901"), ("17", "53"), ("17", "27900")];

/// Reads rules as Windows stores them: `v2.33|Action=Allow|Active=TRUE|Dir=In|App=C:\...|Name=...|`.
#[cfg_attr(not(windows), allow(dead_code))]
fn judge(rules: impl Iterator<Item = String>, app: &str) -> Firewall {
    let app = format!("app={}", app.to_lowercase());
    let (mut found, mut open) = (false, [false; NEEDED.len()]);
    for rule in rules {
        let rule = rule.to_lowercase();
        let has = |wanted: &str| rule.split('|').any(|field| field == wanted);
        if !(has(&app) && has("dir=in") && has("active=true")) {
            continue;
        }
        // Windows lets a block win over any number of allows.
        if has("action=block") {
            return Firewall::Blocked;
        }
        found = true;
        let values = |name: &str| -> Vec<String> { rule.split('|').filter_map(|f| Some(f.strip_prefix(name)?.to_string())).collect() };
        // A rule that doesn't mention a protocol or port is for all of them.
        let covers = |name: &str, wanted: &str| values(name).is_empty() || values(name).iter().any(|v| v == wanted);
        for ((protocol, port), open) in NEEDED.iter().zip(&mut open) {
            *open |= covers("protocol=", protocol) && covers("lport=", port);
        }
    }
    match (found, open.iter().all(|o| *o)) {
        (_, true) => Firewall::Allowed,
        (true, false) => Firewall::Outdated,
        (false, false) => Firewall::Missing,
    }
}

#[cfg(windows)]
mod system {
    use super::{judge, Firewall};
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

    const RULES: &str = r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules";
    const NO_WINDOW: u32 = 0x0800_0000;

    fn this_app() -> Option<String> {
        Some(std::env::current_exe().ok()?.to_str()?.to_string())
    }

    pub fn status() -> Firewall {
        let (Some(app), Ok(key)) = (this_app(), RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(RULES)) else {
            return Firewall::Unknown;
        };
        judge(key.enum_values().flatten().map(|(_, value)| value.to_string()), &app)
    }

    /// Replaces this app's own rules with ones that let the local network in. Windows asks the user first.
    pub fn allow() -> Result<(), String> {
        let app = this_app().filter(|a| !a.contains('%')).ok_or("This app's location has a name Windows can't use here.")?;
        let rule = "netsh advfirewall firewall";
        let add = format!(r#"{rule} add rule name="Giftling" dir=in action=allow program="{app}" remoteip=localsubnet"#);
        let command = format!(
            r#"/S /C "{rule} delete rule name=all dir=in program="{app}" & {add} protocol=TCP localport=53,80,443,29900,29901 & {add} protocol=UDP localport=53,27900""#
        );
        // The command travels in a variable, so nothing in the path can be mistaken for PowerShell.
        Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg("Start-Process cmd.exe -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList $env:GIFTLING_RULES")
            .env("GIFTLING_RULES", command)
            .creation_flags(NO_WINDOW)
            .output()
            .map_err(|e| format!("Can't ask Windows: {e}"))?;
        match status() {
            Firewall::Allowed => Ok(()),
            _ => Err("Windows Firewall wasn't changed. When Windows asks for permission, choose Yes.".into()),
        }
    }
}

#[cfg(not(windows))]
mod system {
    pub fn status() -> super::Firewall {
        super::Firewall::Unknown
    }
    pub fn allow() -> Result<(), String> {
        Err("Allow this app in your system's own firewall settings.".into())
    }
}

pub use system::{allow, status};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn judges_only_this_apps_active_incoming_rules() {
        let app = r"D:\My Apps\giftling.exe";
        let rule = |action: &str, active: &str, dir: &str, app: &str| {
            format!("v2.33|Action={action}|Active={active}|Dir={dir}|App={app}|Name=Giftling|")
        };
        let judge = |rules: Vec<String>| super::judge(rules.into_iter(), app);
        assert_eq!(judge(vec![]), Firewall::Missing);
        assert_eq!(judge(vec![rule("Allow", "TRUE", "In", r"d:\my apps\Giftling.exe")]), Firewall::Allowed);
        assert_eq!(judge(vec![rule("Allow", "TRUE", "In", r"D:\My Apps\giftling.exe.old")]), Firewall::Missing);
        assert_eq!(judge(vec![rule("Allow", "FALSE", "In", app), rule("Allow", "TRUE", "Out", app)]), Firewall::Missing);
        let ports = |protocol: u8, ports: &str| {
            let ports: String = ports.split(' ').map(|p| format!("LPort={p}|")).collect();
            format!("v2.33|Action=Allow|Active=TRUE|Dir=In|Protocol={protocol}|{ports}RA4=LocalSubnet|App={app}|Name=Giftling|")
        };
        assert_eq!(judge(vec![ports(6, "53 80 443"), ports(17, "53")]), Firewall::Outdated, "the first version's rules");
        assert_eq!(judge(vec![ports(6, "53 80 443 29900"), ports(17, "53 27900")]), Firewall::Outdated, "without the friend search");
        assert_eq!(judge(vec![ports(6, "53 80 443 29900 29901"), ports(17, "53 27900")]), Firewall::Allowed);
        assert_eq!(judge(vec![rule("Block", "TRUE", "In", app), rule("Allow", "TRUE", "In", app)]), Firewall::Blocked);
    }

    /// The test program has no rules of its own; reading the list must work without special rights.
    #[cfg(windows)]
    #[test]
    fn reads_the_real_rules() {
        assert_eq!(status(), Firewall::Missing);
    }
}
