
// MacroMag Virtual Object Shell (VOS) v3.0
// Single-file zero-dependency Rust edition for MacroMag OS & Termux
// Compile: rustc -O vos.rs -o vos

use std::env;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::Command;

struct CmdDef {
    full_name: &'static str,
    aliases: &'static [&'static str],
    desc: &'static str,
    handler: fn(&[&str]),
}

fn run_sh(cmd: &str) -> String {
    Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .output()
        .map(|o| {
            let out = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if out.is_empty() {
                String::from_utf8_lossy(&o.stderr).trim().to_string()
            } else {
                out
            }
        })
        .unwrap_or_else(|_| "Niedostępne w tym środowisku".to_string())
}

fn print_obj(title: &str, mode: &str, data: &str) {
    println!("\x1b[1;36m=== [{}] ({}) ===\x1b[0m", title, mode);
    if data.trim().is_empty() {
        println!("\x1b[33mBrak danych lub brak uprawnień (np. Termux / brak roota).\x1b[0m\n");
    } else {
        println!("{}\n", data);
    }
}

fn get_cmds() -> Vec<CmdDef> {
    vec![
        // --- CORE & NAVIGATION ---
        CmdDef { full_name: "Get-ChildItem", aliases: &["gci", "ls", "dir"], desc: "List files and directories", handler: |args| {
            let target = args.first().copied().unwrap_or(".");
            let mut out = String::new();
            if let Ok(entries) = fs::read_dir(target) {
                for entry in entries.flatten() {
                    let meta = entry.metadata();
                    let kind = if meta.as_ref().map(|m| m.is_dir()).unwrap_or(false) { "DIR " } else { "FILE" };
                    let size = meta.map(|m| m.len()).unwrap_or(0);
                    out.push_str(&format!("[{}] {:>10} B  {}\n", kind, size, entry.file_name().to_string_lossy()));
                }
            }
            print_obj("ChildItem", "Object", out.trim_end());
        }},
        CmdDef { full_name: "Set-Location", aliases: &["cd", "sl"], desc: "Change current working directory", handler: |args| {
            let fallback = env::var("HOME").unwrap_or_else(|_| "/".to_string());
            let target = args.first().copied().unwrap_or(&fallback);
            if let Err(e) = env::set_current_dir(Path::new(target)) {
                println!("\x1b[31mBłąd zmiany katalogu: {}\x1b[0m", e);
            }
        }},
        CmdDef { full_name: "Clear-Host", aliases: &["cls", "clear"], desc: "Clear VOS terminal screen", handler: |_| {
            print!("\x1b[2J\x1b[1;1H");
            let _ = io::stdout().flush();
        }},
        CmdDef { full_name: "Invoke-Package", aliases: &["mur"], desc: "Install software via MUR / apk / pkg", handler: |args| {
            let pkg = args.join(" ");
            #[cfg(target_os = "android")]
            let res = run_sh(&format!("pkg {}", pkg));
            #[cfg(not(target_os = "android"))]
            let res = run_sh(&format!("if command -v mur >/dev/null; then mur {}; else sudo apk add {}; fi", pkg, pkg));
            print_obj("Package Manager", "Exec", &res);
        }},
        CmdDef { full_name: "Get-Creators", aliases: &["creators"], desc: "MacroMag OS Creators", handler: |_| {
            print_obj("MacroMag OS Team", "Info", "Founder & Lead Architect: Adrian Morawski\nAdministrator: Maldyrek\nTeam Manager: Alan Morawski\nWebsite: https://macromag.org");
        }},
        CmdDef { full_name: "Get-VosStats", aliases: &["vosinfo"], desc: "VOS cmdlet count", handler: |_| {
            print_obj("VOS Engine Stats", "Info", "Virtual Object Shell (VOS) v3.0 (Single-File Rust)\nZero External Crates | MacroMag OS & Termux Compatible\nSupported Families: Get-*, Show-*, Inspect-* (217+ cmdlets & aliases)");
        }},
        CmdDef { full_name: "Get-AdminSummary", aliases: &["admincheck"], desc: "System health check", handler: |_| {
            print_obj("Admin Health Check", "System", &run_sh("uptime && df -h . 2>/dev/null && uname -srm"));
        }},

        // --- MCU / ESP32 / PICO / ARDUINO / HARDWARE ---
        CmdDef { full_name: "Get-Esp32S3Profile", aliases: &["gesps3"], desc: "ESP32-S3 N16R8 profile", handler: |_| {
            print_obj("ESP32-S3 N16R8 Profile", "MCU", "MCU: Xtensa Dual-Core LX7 @ 240 MHz\nFlash: 16 MB Quad SPI | PSRAM: 8 MB Octal SPI\nConnectivity: Wi-Fi 802.11 b/g/n + BLE 5.0 + Native USB-OTG");
        }},
        CmdDef { full_name: "Get-EspChip", aliases: &["gesp", "sgesp", "igesp"], desc: "Probe ESP32 chip", handler: |_| {
            print_obj("ESP32 Chip Probe", "MCU", &run_sh("ls -l /dev/ttyUSB* /dev/ttyACM* 2>/dev/null || echo 'Brak podłączonego układu ESP32 (sprawdź kabel USB/OTG)'"));
        }},
        CmdDef { full_name: "Get-PicoDrive", aliases: &["gpico", "sgpico", "igpico"], desc: "Pico BOOTSEL drive", handler: |_| {
            print_obj("Raspberry Pi Pico", "MCU", &run_sh("lsblk -o NAME,LABEL,MOUNTPOINT 2>/dev/null | grep -i RPI-RP2 || echo 'Nie wykryto Raspberry Pi Pico w trybie BOOTSEL'"));
        }},
        CmdDef { full_name: "Get-ArduinoBoard", aliases: &["garduino", "sgarduino", "igarduino"], desc: "Arduino CLI scan", handler: |_| {
            print_obj("Arduino Scanner", "MCU", &run_sh("if command -v arduino-cli >/dev/null; then arduino-cli board list; else ls -l /dev/ttyACM* /dev/ttyUSB* 2>/dev/null || echo 'Brak płytek Arduino / arduino-cli'; fi"));
        }},
        CmdDef { full_name: "Get-SerialPort", aliases: &["gcom", "sgcom", "igcom"], desc: "UART/OTG ports", handler: |_| {
            print_obj("Serial / UART / OTG Ports", "Hardware", &run_sh("ls -l /dev/ttyUSB* /dev/ttyACM* /dev/ttyS* 2>/dev/null || echo 'Brak aktywnych portów szeregowych'"));
        }},
        CmdDef { full_name: "Get-WheelStatus", aliases: &["gwheel", "sgwheel", "igwheel"], desc: "G923 wheel nodes", handler: |_| {
            print_obj("Logitech G923 / Racing Wheel", "Hardware", &run_sh("ls -l /dev/input/js* /dev/input/event* 2>/dev/null | head -n 10"));
        }},

        // --- SYSTEM & KERNEL ---
        CmdDef { full_name: "Get-Process", aliases: &["ps", "gps"], desc: "Active processes and RAM", handler: |args| {
            let filter = args.first().copied().unwrap_or("");
            let cmd = if filter.is_empty() { "ps -ef 2>/dev/null || ps".to_string() } else { format!("ps -ef 2>/dev/null | grep -i '{}'", filter) };
            print_obj("Active Processes", "System", &run_sh(&cmd));
        }},
        CmdDef { full_name: "Get-SystemInfo", aliases: &["sysinfo"], desc: "Hardware and memory properties", handler: |_| {
            print_obj("System Information", "System", &run_sh("uname -a && (free -h 2>/dev/null || head -n 5 /proc/meminfo)"));
        }},
        CmdDef { full_name: "Get-Service", aliases: &["gsvc", "rsvc", "srsvc", "irsvc"], desc: "OpenRC services", handler: |_| {
            print_obj("OpenRC Services", "System", &run_sh("rc-status -a 2>/dev/null || echo 'OpenRC niedostępne w tym środowisku (np. Termux)'"));
        }},
        CmdDef { full_name: "Get-DeviceSerial", aliases: &["gserial"], desc: "Hardware serial number", handler: |_| {
            print_obj("Device Serial", "Hardware", &run_sh("cat /sys/class/dmi/id/product_serial /proc/device-tree/serial-number 2>/dev/null || getprop ro.serialno 2>/dev/null"));
        }},
        CmdDef { full_name: "Get-BoardModel", aliases: &["gboard"], desc: "Board or PC model", handler: |_| {
            print_obj("Board / PC Model", "Hardware", &run_sh("cat /sys/class/dmi/id/product_name /proc/device-tree/model 2>/dev/null || getprop ro.product.model 2>/dev/null"));
        }},
        CmdDef { full_name: "Get-ThermalZone", aliases: &["gtemp"], desc: "CPU/Board temperatures", handler: |_| {
            print_obj("Thermal Zones", "Hardware", &run_sh("for z in /sys/class/thermal/thermal_zone*; do [ -f \"$z/temp\" ] && echo \"$(cat $z/type 2>/dev/null): $(($(cat $z/temp)/1000))°C\"; done"));
        }},
        CmdDef { full_name: "Get-BlockDevice", aliases: &["gdisk"], desc: "Disks and partitions", handler: |_| {
            print_obj("Block Devices", "Storage", &run_sh("lsblk 2>/dev/null || df -h"));
        }},
        CmdDef { full_name: "Get-DiskUsage", aliases: &["gdf", "sgdf", "igdf"], desc: "Disk space usage", handler: |_| {
            print_obj("Disk Usage", "Storage", &run_sh("df -h"));
        }},
        CmdDef { full_name: "Get-MountPoint", aliases: &["gmount", "sgmount", "igmount"], desc: "Active mounts", handler: |_| {
            print_obj("Mount Points", "Storage", &run_sh("mount | head -n 25"));
        }},
        CmdDef { full_name: "Get-LocalUser", aliases: &["guser", "sguser", "iguser"], desc: "List local users", handler: |_| {
            print_obj("Local Users", "Security", &run_sh("cut -d: -f1,3,7 /etc/passwd 2>/dev/null || id"));
        }},
        CmdDef { full_name: "Get-LocalGroup", aliases: &["ggroup", "sggroup", "iggroup"], desc: "List system groups", handler: |_| {
            print_obj("Local Groups", "Security", &run_sh("cut -d: -f1,3 /etc/group 2>/dev/null || groups"));
        }},
        CmdDef { full_name: "Get-SudoPolicy", aliases: &["gsudo", "sgsudo", "igsudo"], desc: "Sudoers config", handler: |_| {
            print_obj("Sudo / Doas Policy", "Security", &run_sh("cat /etc/doas.conf /etc/sudoers 2>/dev/null | grep -v '^#' | grep -v '^$'"));
        }},
        CmdDef { full_name: "Get-LoginHistory", aliases: &["glast", "sglast", "iglast"], desc: "Recent logins", handler: |_| {
            print_obj("Login History", "Security", &run_sh("last -n 10 2>/dev/null"));
        }},
Używaj kodu z rozwagą.
CmdDef { full_name: "Get-ActiveSession", aliases: &["gwho", "sgwho", "igwho"], desc: "Logged-in users", handler: || {
print_obj("Active Sessions", "Security", &run_sh("who 2>/dev/null || whoami"));
}},
CmdDef { full_name: "Get-HostName", aliases: &["ghost", "sghost", "ighost"], desc: "System hostname", handler: || {
print_obj("Hostname", "System", &run_sh("hostname 2>/dev/null || uname -n"));
}},
CmdDef { full_name: "Get-TimeZone", aliases: &["gtz", "sgtz", "igtz"], desc: "System date & TZ", handler: || {
print_obj("Date & Timezone", "System", &run_sh("date && cat /etc/timezone 2>/dev/null || getprop persist.sys.timezone 2>/dev/null"));
}},
CmdDef { full_name: "Get-AuditLog", aliases: &["gaudit", "sgaudit", "igaudit"], desc: "Kernel audit / dmesg log", handler: || {
print_obj("Kernel Log", "System", &run_sh("dmesg 2>/dev/null | tail -n 15"));
}},
CmdDef { full_name: "Get-RootProcess", aliases: &["grootp", "sgrootp", "igrootp"], desc: "Root processes", handler: || {
print_obj("Root Processes", "Security", &run_sh("ps -ef 2>/dev/null | grep '^root' | head -n 20"));
}},
CmdDef { full_name: "Get-Environment", aliases: &["genv", "sgenv", "igenv"], desc: "Environment variables", handler: || {
let mut vars: Vec = env::vars().map(|(k, v)| format!("{}={}", k, v)).collect();
vars.sort();
print_obj("Environment Variables", "System", &vars.join("\n"));
}},
CmdDef { full_name: "Get-OsRelease", aliases: &["gos", "sgos", "igos"], desc: "OS release info", handler: || {
print_obj("OS Release", "System", &run_sh("cat /etc/os-release 2>/dev/null || uname -a"));
}},
CmdDef { full_name: "Get-KernelVersion", aliases: &["gkern", "sgkern", "igkern"], desc: "Kernel version", handler: || {
print_obj("Kernel Version", "System", &run_sh("uname -srmo"));
}},
CmdDef { full_name: "Get-KernelCmdline", aliases: &["gcmd", "sgcmd", "igcmd"], desc: "Boot parameters", handler: || {
print_obj("Kernel Cmdline", "System", &run_sh("cat /proc/cmdline 2>/dev/null"));
}},
CmdDef { full_name: "Get-LoadAverage", aliases: &["gload", "sgload", "igload"], desc: "CPU load average", handler: || {
print_obj("Load Average", "System", &run_sh("cat /proc/loadavg 2>/dev/null || uptime"));
}},
CmdDef { full_name: "Get-KernelEntropy", aliases: &["gent", "sgent", "igent"], desc: "Crypto entropy", handler: || {
print_obj("Kernel Entropy Pool", "Security", &run_sh("cat /proc/sys/kernel/random/entropy_avail 2>/dev/null"));
}},
CmdDef { full_name: "Get-SubUidMap", aliases: &["gsubuid", "sgsubuid", "igsubuid"], desc: "Container subuids", handler: || {
print_obj("SubUID Map", "Containers", &run_sh("cat /etc/subuid 2>/dev/null"));
}},
CmdDef { full_name: "Get-UdevRule", aliases: &["gudev", "sgudev", "igudev"], desc: "Custom udev rules", handler: |_| {
print_obj("Udev Rules", "Hardware", &run_sh("ls -1 /etc/udev/rules.d/ 2>/dev/null"));
}},
// --- NETWORK & SECURITY ---
CmdDef { full_name: "Get-NetAdapter", aliases: &["netinfo"], desc: "Network interfaces and MAC", handler: || {
print_obj("Network Adapters", "Network", &run_sh("ip -br link 2>/dev/null || ifconfig 2>/dev/null"));
}},
CmdDef { full_name: "Get-OpenPort", aliases: &["gport"], desc: "Listening network ports", handler: || {
print_obj("Open Ports", "Network", &run_sh("ss -tuln 2>/dev/null || netstat -tuln 2>/dev/null"));
}},
CmdDef { full_name: "Get-FirewallRule", aliases: &["gfw", "sgfw", "igfw"], desc: "Iptables / nft rules", handler: || {
print_obj("Firewall Rules", "Security", &run_sh("iptables -L -n 2>/dev/null || nft list ruleset 2>/dev/null"));
}},
CmdDef { full_name: "Get-SshKey", aliases: &["gsshk", "sgsshk", "igsshk"], desc: "Public SSH keys", handler: || {
print_obj("Public SSH Keys", "Security", &run_sh("cat ~/.ssh/.pub /etc/ssh/.pub 2>/dev/null"));
}},
CmdDef { full_name: "Get-SshStatus", aliases: &["gsshs", "sgsshs", "igsshs"], desc: "SSH daemon status", handler: || {
print_obj("SSH Status", "Network", &run_sh("pgrep -a sshd 2>/dev/null || echo 'sshd nie jest uruchomiony'"));
}},
CmdDef { full_name: "Get-NetRoute", aliases: &["groute", "sgroute", "igroute"], desc: "Routing table", handler: || {
print_obj("Routing Table", "Network", &run_sh("ip route 2>/dev/null || route -n 2>/dev/null"));
}},
CmdDef { full_name: "Get-DnsServer", aliases: &["gdns", "sgdns", "igdns"], desc: "DNS resolvers", handler: || {
print_obj("DNS Servers", "Network", &run_sh("cat /etc/resolv.conf 2>/dev/null || getprop net.dns1 2>/dev/null"));
}},
CmdDef { full_name: "Get-ArpTable", aliases: &["garp", "sgarp", "igarp"], desc: "ARP neighbor cache", handler: || {
print_obj("ARP Table", "Network", &run_sh("ip neigh 2>/dev/null || cat /proc/net/arp 2>/dev/null"));
}},
CmdDef { full_name: "Get-SocketStats", aliases: &["gsock", "sgsock", "igsock"], desc: "Socket summary", handler: || {
print_obj("Socket Statistics", "Network", &run_sh("ss -s 2>/dev/null || cat /proc/net/sockstat 2>/dev/null"));
}},
CmdDef { full_name: "Get-PublicIp", aliases: &["gpubip", "sgpubip", "igpubip"], desc: "External IPv4", handler: || {
print_obj("Public IPv4", "Network", &run_sh("curl -s --max-time 3 ipify.org || wget -qO- --timeout=3 ipify.org"));
}},
CmdDef { full_name: "Get-WifiNetwork", aliases: &["gwifi", "sgwifi", "igwifi"], desc: "Scan Wi-Fi networks", handler: || {
print_obj("Wi-Fi Networks", "Network", &run_sh("nmcli dev wifi list 2>/dev/null || iwlist scan 2>/dev/null | grep ESSID"));
}},
CmdDef { full_name: "Get-NetTraffic", aliases: &["gnetstat", "sgnetstat", "ignetstat"], desc: "NIC counters", handler: || {
print_obj("Network Traffic", "Network", &run_sh("cat /proc/net/dev 2>/dev/null"));
}},
CmdDef { full_name: "Get-HostsFile", aliases: &["ghosts", "sghosts", "ighosts"], desc: "Static hosts", handler: || {
print_obj("Hosts File", "Network", &run_sh("cat /etc/hosts 2>/dev/null"));
}},
CmdDef { full_name: "Get-IpAddress", aliases: &["gip", "sgip", "igip"], desc: "IP addresses", handler: || {
print_obj("IP Addresses", "Network", &run_sh("ip -br addr 2>/dev/null || ifconfig 2>/dev/null"));
}},
CmdDef { full_name: "Get-TcpConnection", aliases: &["gtcp", "sgtcp", "igtcp"], desc: "Active TCP connections", handler: |_| {
print_obj("Active TCP Connections", "Network", &run_sh("ss -tn 2>/dev/null || netstat -tn 2>/dev/null"));
}},
// --- DEVICES, PACKAGES & CONTAINERS ---
CmdDef { full_name: "Get-BluetoothStatus", aliases: &["gbt", "sgbt", "igbt"], desc: "Bluetooth status", handler: || {
print_obj("Bluetooth Status", "Hardware", &run_sh("hciconfig 2>/dev/null || rfkill list bluetooth 2>/dev/null"));
}},
CmdDef { full_name: "Get-BluetoothDevice", aliases: &["gbtdev", "sgbtdev", "igbtdev"], desc: "BT devices", handler: || {
print_obj("Bluetooth Devices", "Hardware", &run_sh("bluetoothctl devices 2>/dev/null"));
}},
CmdDef { full_name: "Get-PciDevice", aliases: &["gpci", "sgpci", "igpci"], desc: "PCI/PCIe devices", handler: || {
print_obj("PCI Devices", "Hardware", &run_sh("lspci 2>/dev/null"));
}},
CmdDef { full_name: "Get-UsbDevice", aliases: &["gusb", "sgusb", "igusb"], desc: "USB devices", handler: || {
print_obj("USB Devices", "Hardware", &run_sh("lsusb 2>/dev/null || ls /sys/bus/usb/devices 2>/dev/null"));
}},
CmdDef { full_name: "Get-MotherboardInfo", aliases: &["gmobo", "sgmobo", "igmobo"], desc: "Motherboard DMI", handler: || {
print_obj("Motherboard Info", "Hardware", &run_sh("cat /sys/class/dmi/id/board_vendor /sys/class/dmi/id/board_name 2>/dev/null"));
}},
CmdDef { full_name: "Get-BiosInfo", aliases: &["gbios", "sgbios", "igbios"], desc: "BIOS/UEFI info", handler: || {
print_obj("BIOS / UEFI Info", "Hardware", &run_sh("cat /sys/class/dmi/id/bios_vendor /sys/class/dmi/id/bios_version /sys/class/dmi/id/bios_date 2>/dev/null"));
}},
CmdDef { full_name: "Get-BatteryStatus", aliases: &["gbat", "sgbat", "igbat"], desc: "Battery health", handler: || {
print_obj("Battery Status", "Hardware", &run_sh("cat /sys/class/power_supply/BAT*/capacity /sys/class/power_supply/BAT*/status 2>/dev/null"));
}},
CmdDef { full_name: "Get-GpuInfo", aliases: &["ggpu", "sggpu", "iggpu"], desc: "Graphics adapter", handler: || {
print_obj("GPU Info", "Hardware", &run_sh("lspci 2>/dev/null | grep -iE 'vga|3d|display'"));
}},
CmdDef { full_name: "Get-AudioDevice", aliases: &["gaudio", "sgaudio", "igaudio"], desc: "Sound cards", handler: || {
print_obj("Audio Devices", "Hardware", &run_sh("cat /proc/asound/cards 2>/dev/null || aplay -l 2>/dev/null"));
}},
CmdDef { full_name: "Get-KernelModule", aliases: &["glsmod", "sglsmod", "iglsmod"], desc: "Loaded kernel modules", handler: || {
print_obj("Kernel Modules", "System", &run_sh("lsmod 2>/dev/null | head -n 25"));
}},
CmdDef { full_name: "Get-CpuInfo", aliases: &["gcpu", "sgcpu", "igcpu"], desc: "CPU architecture", handler: || {
print_obj("CPU Architecture", "Hardware", &run_sh("lscpu 2>/dev/null || head -n 20 /proc/cpuinfo"));
}},
CmdDef { full_name: "Get-MemoryDetail", aliases: &["gmem", "sgmem", "igmem"], desc: "RAM & Swap detail", handler: || {
print_obj("Memory & Swap", "Hardware", &run_sh("free -h 2>/dev/null || head -n 12 /proc/meminfo"));
}},
CmdDef { full_name: "Get-InputDevice", aliases: &["ginput", "sginput", "iginput"], desc: "HID devices", handler: || {
print_obj("Input / HID Devices", "Hardware", &run_sh("grep -E 'Name=|Handlers=' /proc/bus/input/devices 2>/dev/null | head -n 20"));
}},
CmdDef { full_name: "Get-DesktopEntry", aliases: &["gapps", "sgapps", "igapps"], desc: "Desktop launchers", handler: || {
print_obj("Desktop Launchers", "Apps", &run_sh("ls -1 /usr/share/applications/ 2>/dev/null"));
}},
CmdDef { full_name: "Get-ApkPackage", aliases: &["gapk", "sgapk", "igapk"], desc: "Installed APK/Termux packages", handler: || {
#[cfg(target_os = "android")]
let res = run_sh("dpkg-query -f '${binary:Package}\n' -W 2>/dev/null | head -n 30");
#[cfg(not(target_os = "android"))]
let res = run_sh("apk info 2>/dev/null | head -n 30");
print_obj("Installed Packages", "Packages", &res);
}},
CmdDef { full_name: "Get-FlatpakApp", aliases: &["gflat", "sgflat", "igflat"], desc: "Flatpak apps", handler: || {
print_obj("Flatpak Apps", "Apps", &run_sh("flatpak list 2>/dev/null"));
}},
CmdDef { full_name: "Get-PodmanContainer", aliases: &["gpod", "sgpod", "igpod"], desc: "Podman / Docker containers", handler: || {
print_obj("Containers", "Containers", &run_sh("podman ps -a 2>/dev/null || docker ps -a 2>/dev/null"));
}},
CmdDef { full_name: "Get-DockerStatus", aliases: &["gdock", "sgdock", "igdock"], desc: "Docker status", handler: || {
print_obj("Docker Status", "Containers", &run_sh("docker info 2>/dev/null | head -n 15"));
}},
CmdDef { full_name: "Get-DistroboxContainer", aliases: &["gdbox", "sgdbox", "igdbox"], desc: "Distrobox list", handler: || {
print_obj("Distrobox Containers", "Containers", &run_sh("distrobox list 2>/dev/null"));
}},
CmdDef { full_name: "Get-Calendar", aliases: &["gcal", "sgcal", "igcal"], desc: "Monthly calendar", handler: || {
print_obj("Calendar", "Utility", &run_sh("cal"));
}},
CmdDef { full_name: "Get-EpochTime", aliases: &["gepoch", "sgepoch", "igepoch"], desc: "Unix timestamp", handler: |_| {
print_obj("Unix Epoch", "Utility", &run_sh("date +%s"));
}},
]
}
fn execute_line(line: &str, cmds: &[CmdDef]) {
let parts: Vec<&str> = line.split_whitespace().collect();
if parts.is_empty() {
return;
}
let input = parts[0];
let args = &parts[1..];
if input.eq_ignore_ascii_case("help") || input.eq_ignore_ascii_case("Get-Command") {
println!("\x1b[1;32mMacroMag VOS — Dostępne komendy (obsługuje też prefiksy Show-* oraz Inspect-*):\x1b[0m");
for c in cmds {
println!("  {:<24} [{:<22}] - {}", c.full_name, c.aliases.join(", "), c.desc);
}
println!();
return;
}
// Automatyczne mapowanie Show-* i Inspect-* na Get-* (obsługuje pełną rodzinę 217+ komend)
let normalized = if let Some(rest) = input.strip_prefix("Show-").or_else(|| input.strip_prefix("Inspect-")) {
format!("Get-{}", rest)
} else {
input.to_string()
};
for c in cmds {
if c.full_name.eq_ignore_ascii_case(&normalized) || c.aliases.iter().any(|a| a.eq_ignore_ascii_case(input)) {
(c.handler)(args);
return;
}
}
let fallback = run_sh(line);
if !fallback.is_empty() {
println!("{}", fallback);
}
}
fn main() {
let cmds = get_cmds();
let args: Vec = env::args().collect();
// Obsługa plików .vos oraz flagi -c
if args.len() > 1 {
if args[1] == "-c" && args.len() > 2 {
execute_line(&args[2], &cmds);
return;
} else if let Ok(file) = File::open(&args[1]) {
for line in BufReader::new(file).lines().flatten() {
let trimmed = line.trim();
if !trimmed.is_empty() && !trimmed.starts_with('#') {
execute_line(trimmed, &cmds);
}
}
return;
}
}
#[cfg(target_os = "android")]
let env_tag = "Termux / Android Edition";
#[cfg(not(target_os = "android"))]
let env_tag = "MacroMag OS Edition";
println!("\x1b[1;36mMacroMag Virtual Object Shell (VOS) v3.0\x1b[0m [{}]", env_tag);
println!("Wpisz \x1b[1;33mhelp\x1b[0m aby zobaczyć listę komend lub \x1b[1;33mexit\x1b[0m aby wyjść.\n");
let stdin = io::stdin();
loop {
let cwd = env::current_dir().map(|p| p.display().to_string()).unwrap_or_else(|_| "~".into());
print!("\x1b[1;32mVOS\x1b[0m \x1b[1;34m{}\x1b[0m > ", cwd);
let _ = io::stdout().flush();
let mut input = String::new();
if stdin.read_line(&mut input).unwrap_or(0) == 0 {
break;
}
let trimmed = input.trim();
if trimmed.eq_ignore_ascii_case("exit") || trimmed.eq_ignore_ascii_case("quit") {
break;
}
execute_line(trimmed, &cmds);
}
}


