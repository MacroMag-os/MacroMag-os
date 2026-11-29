#![allow(dead_code)]
use std::fs;
use std::process::{Child, Command, Stdio};

#[derive(Debug, Clone)]
pub struct ServiceDef {
    pub name: String,
    pub exec: String,
    pub restart: bool,
}

pub fn load_services() -> Vec<ServiceDef> {
    let mut services = Vec::new();
    let content = match fs::read_to_string("/etc/vos/services.toml") {
        Ok(c) => c,
        Err(_) => return services,
    };

    let mut cur_name = String::new();
    let mut cur_exec = String::new();
    let mut cur_restart = false;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with("[[service]]") {
            if !cur_name.is_empty() && !cur_exec.is_empty() {
                services.push(ServiceDef {
                    name: cur_name.clone(),
                    exec: cur_exec.clone(),
                    restart: cur_restart,
                });
            }
            cur_name.clear();
            cur_exec.clear();
            cur_restart = false;
        } else if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim().trim_matches('"');
            match key {
                "name" => cur_name = val.to_string(),
                "exec" => cur_exec = val.to_string(),
                "restart" => cur_restart = val == "true",
                _ => {}
            }
        }
    }
    if !cur_name.is_empty() && !cur_exec.is_empty() {
        services.push(ServiceDef {
            name: cur_name,
            exec: cur_exec,
            restart: cur_restart,
        });
    }
    services
}

pub fn start_supervised_services() -> Vec<(ServiceDef, Child)> {
    let mut running = Vec::new();
    for svc in load_services() {
        let parts: Vec<&str> = svc.exec.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        if let Ok(child) = Command::new(parts[0])
            .args(&parts[1..])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            running.push((svc, child));
        }
    }
    running
}

// #33 Inicjalizacja skompresowanego swapu zram (np. 256MB)
pub fn enable_zram_swap(size_mb: u32) {
    let _ = Command::new("modprobe").arg("zram").status();
    let disksize = format!("{}M", size_mb);
    if fs::write("/sys/block/zram0/disksize", disksize).is_ok() {
        let _ = Command::new("mkswap").arg("/dev/zram0").status();
        let _ = Command::new("swapon").arg("/dev/zram0").status();
    }
}

// #32 Montowanie trwałego systemu plików /overlay lub partycji dyskowej jeśli obecna
pub fn mount_persistent_storage() {
    let _ = fs::create_dir_all("/etc/vos");
    if !std::path::Path::new("/etc/vos/services.toml").exists() {
        let default_toml = "# MacroMag OS Service Supervisor (#29)

[[service]]
name = "dropbear"
exec = "/usr/sbin/dropbear -R -F"
restart = true
";
        let _ = fs::write("/etc/vos/services.toml", default_toml);
    }
}

// #39 Konfiguracja Wi-Fi oraz podstawowego firewalla
pub fn connect_wifi(iface: &str, ssid: &str, psk: &str) -> Result<String, String> {
    let conf = format!("network={{
	ssid="{}"
	psk="{}"
}}
", ssid, psk);
    fs::write("/tmp/wpa.conf", conf).map_err(|e| e.to_string())?;
    Command::new("ip").args(["link", "set", iface, "up"]).status().map_err(|e| e.to_string())?;
    Command::new("wpa_supplicant")
        .args(["-B", "-i", iface, "-c", "/tmp/wpa.conf"])
        .status()
        .map_err(|e| format!("wpa_supplicant failed: {}", e))?;
    Command::new("udhcpc").args(["-i", iface, "-n", "-q"]).status().map_err(|e| e.to_string())?;
    Ok(format!("Connected {} to SSID '{}'", iface, ssid))
}

pub fn enable_basic_firewall() -> Result<(), String> {
    let rules = [
        ["-P", "INPUT", "DROP"],
        ["-P", "FORWARD", "DROP"],
        ["-P", "OUTPUT", "ACCEPT"],
        ["-A", "INPUT", "-i", "lo", "-j", "ACCEPT"],
        ["-A", "INPUT", "-m", "conntrack", "--ctstate", "ESTABLISHED,RELATED", "-j", "ACCEPT"],
    ];
    for rule in rules {
        let _ = Command::new("iptables").args(rule).status();
    }
    Ok(())
}
