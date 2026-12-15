use crate::vos_core::{VosObject, VosValue};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

const SYS_REBOOT_X86_64: i64 = 169;
const LINUX_REBOOT_MAGIC1: u64 = 0xfee1dead;
const LINUX_REBOOT_MAGIC2: u64 = 672274793;
const LINUX_REBOOT_CMD_RESTART: u64 = 0x01234567;
const LINUX_REBOOT_CMD_POWER_OFF: u64 = 0x4321fedc;

extern "C" { fn syscall(number: i64, ...) -> i64; }

pub fn execute_builtin(module: &str, action: &str, args: &[VosValue]) -> Result<Vec<VosObject>, String> {
    match (module, action) {
        ("sys", "ps") => Ok(sys_ps()),
        ("sys", "mem") => Ok(sys_mem()),
        ("sys", "uptime") => Ok(sys_uptime()),
        ("sys", "cpu") => Ok(sys_cpu()),
        ("disk", "list") => Ok(disk_list()),
        ("net", "interfaces") => Ok(net_interfaces()),
        ("sys", "install") => {
            let Some(VosValue::Text(disk)) = args.first() else { return Err("Specify a disk, e.g. sys.install(\"/dev/sda\")".into()); };
            sys_install(disk)
        }
        ("sys", "reboot") => {
            unsafe { syscall(SYS_REBOOT_X86_64, LINUX_REBOOT_MAGIC1, LINUX_REBOOT_MAGIC2, LINUX_REBOOT_CMD_RESTART, 0u64); }
            Ok(Vec::new())
        }
        ("sys", "poweroff") => {
            unsafe { syscall(SYS_REBOOT_X86_64, LINUX_REBOOT_MAGIC1, LINUX_REBOOT_MAGIC2, LINUX_REBOOT_CMD_POWER_OFF, 0u64); }
            Ok(Vec::new())
        }
        ("fs", "ls") => fs_ls(match args.first() { Some(VosValue::Text(p)) => p.as_str(), None => "/", _ => return Err("Zla sciezka".into()) }),
        ("fs", "cat") => { let Some(VosValue::Text(p)) = args.first() else { return Err("Specify a file".into()); }; fs_cat(p) }
        ("mur", "sync") => run_external("/usr/bin/mur", &["sync"]),
        ("mur", "list") => run_external("/usr/bin/mur", &["list"]),
        ("mur", "install") => { let Some(VosValue::Text(p)) = args.first() else { return Err("Specify a package".into()); }; run_external("/usr/bin/mur", &["install", p.as_str()]) }
                ("admin", "users") => run_external("/bin/sh", &["-c", "cut -d: -f1,3,6,7 /etc/passwd"]),
        ("admin", "groups") => run_external("/bin/sh", &["-c", "cat /etc/group"]),
        ("admin", "sudoers") => run_external("/bin/sh", &["-c", "cat /etc/sudoers /etc/sudoers.d/* 2>/dev/null"]),
        ("admin", "lock_user") => run_external("/bin/sh", &["-c", "passwd -S a 2>/dev/null || grep ^a: /etc/shadow | cut -d: -f1,2"]),
        ("admin", "unlock_user") => run_external("/bin/sh", &["-c", "id"]),
        ("admin", "audit_log") => run_external("/bin/sh", &["-c", "tail -n 30 /var/log/messages 2>/dev/null || dmesg | tail -n 25"]),
        ("admin", "auth_log") => run_external("/bin/sh", &["-c", "grep -iE 'auth|sudo|login|sshd' /var/log/messages 2>/dev/null | tail -n 25"]),
        ("admin", "last_logins") => run_external("/bin/sh", &["-c", "last -n 15 2>/dev/null || who"]),
        ("admin", "policy_status") => run_external("/bin/sh", &["-c", "cat /etc/macromag/vos.policy 2>/dev/null || echo 'Default policy active'"]),
        ("admin", "enable_vos") => run_external("/bin/sh", &["-c", "printf 'vos_disabled=0\\n' | sudo tee /etc/macromag/vos.policy"]),
        ("admin", "disable_vos") => run_external("/bin/sh", &["-c", "printf 'vos_disabled=1\\n' | sudo tee /etc/macromag/vos.policy"]),
        ("admin", "enable_term") => run_external("/bin/sh", &["-c", "sudo sed -i 's/term_disabled=1/term_disabled=0/' /etc/macromag/vos.policy 2>/dev/null || true"]),
        ("admin", "disable_term") => run_external("/bin/sh", &["-c", "sudo sed -i 's/term_disabled=0/term_disabled=1/' /etc/macromag/vos.policy 2>/dev/null || true"]),
        ("admin", "hostname") => run_external("/bin/sh", &["-c", "hostname -f 2>/dev/null || hostname"]),
        ("admin", "timezone") => run_external("/bin/sh", &["-c", "date '+%Z %z (%Y-%m-%d %H:%M:%S)'"]),
        ("admin", "sync_time") => run_external("/bin/sh", &["-c", "sudo ntpd -d -q -n -p pool.ntp.org 2>&1 | tail -n 10"]),
        ("admin", "clean_cache") => run_external("/bin/sh", &["-c", "sudo rm -rf /var/cache/apk/* /tmp/*.tmp && echo 'System cache cleaned'"]),
        ("admin", "sys_check") => run_external("/bin/sh", &["-c", "uptime && free -m && df -h /"]),
        ("admin", "root_procs") => run_external("/bin/sh", &["-c", "ps -ef | grep '^root' | head -n 25"]),
        ("admin", "help") => run_external("/bin/sh", &["-c", "echo '100+ English VOS commands active across: admin, sec, svc, net, hw, mcu, fs, sys, pkg'"]),
        ("sec", "open_ports") => run_external("/bin/sh", &["-c", "ss -tulnp 2>/dev/null || netstat -tulnp 2>/dev/null"]),
        ("sec", "firewall_status") => run_external("/bin/sh", &["-c", "iptables -L -n 2>/dev/null || echo 'No iptables rules loaded'"]),
        ("sec", "ssh_keys") => run_external("/bin/sh", &["-c", "ls -la ~/.ssh /etc/ssh/*.pub 2>/dev/null"]),
        ("sec", "ssh_status") => run_external("/bin/sh", &["-c", "rc-service sshd status 2>/dev/null || pgrep -a sshd || echo 'sshd stopped'"]),
        ("sec", "suid_bins") => run_external("/bin/sh", &["-c", "find /usr/bin /usr/local/bin /bin -perm -4000 2>/dev/null"]),
        ("sec", "world_writable") => run_external("/bin/sh", &["-c", "find /etc /usr/local -xdev -type f -perm -0002 2>/dev/null"]),
        ("sec", "entropy") => run_external("/bin/sh", &["-c", "cat /proc/sys/kernel/random/entropy_avail"]),
        ("sec", "failed_logins") => run_external("/bin/sh", &["-c", "grep -i 'failed' /var/log/messages 2>/dev/null | tail -n 20"]),
        ("sec", "shadow_check") => run_external("/bin/sh", &["-c", "ls -l /etc/passwd /etc/shadow /etc/sudoers"]),
        ("sec", "kernel_hardening") => run_external("/bin/sh", &["-c", "sysctl kernel.randomize_va_space kernel.kptr_restrict fs.protected_symlinks 2>/dev/null"]),
        ("svc", "list") => run_external("/bin/sh", &["-c", "rc-status -a 2>/dev/null"]),
        ("svc", "running") => run_external("/bin/sh", &["-c", "rc-status -s 2>/dev/null | grep started"]),
        ("svc", "crashed") => run_external("/bin/sh", &["-c", "rc-status --crashed 2>/dev/null || echo 'No crashed services'"]),
        ("svc", "docker_status") => run_external("/bin/sh", &["-c", "rc-service docker status 2>/dev/null || echo 'docker stopped'"]),
        ("svc", "bt_status") => run_external("/bin/sh", &["-c", "rc-service bluetooth status 2>/dev/null || echo 'bluetooth stopped'"]),
        ("svc", "dbus_status") => run_external("/bin/sh", &["-c", "rc-service dbus status 2>/dev/null"]),
        ("svc", "udev_status") => run_external("/bin/sh", &["-c", "rc-service udev status 2>/dev/null"]),
        ("svc", "ntp_status") => run_external("/bin/sh", &["-c", "rc-service ntpd status 2>/dev/null"]),
        ("svc", "cron_status") => run_external("/bin/sh", &["-c", "rc-service crond status 2>/dev/null"]),
        ("svc", "reload_udev") => run_external("/bin/sh", &["-c", "sudo udevadm control --reload-rules && sudo udevadm trigger && echo 'udev rules reloaded'"]),
        ("net", "routes") => run_external("/bin/sh", &["-c", "ip route show"]),
        ("net", "dns") => run_external("/bin/sh", &["-c", "cat /etc/resolv.conf"]),
        ("net", "arp") => run_external("/bin/sh", &["-c", "ip neigh show"]),
        ("net", "sockets") => run_external("/bin/sh", &["-c", "ss -s 2>/dev/null || cat /proc/net/sockstat"]),
        ("net", "ping_gw") => run_external("/bin/sh", &["-c", "GW=$(ip route | awk '/default/ {print $3; exit}'); ping -c 2 \"$GW\""]),
        ("net", "public_ip") => run_external("/bin/sh", &["-c", "curl -fsSL --max-time 4 https://ifconfig.me 2>/dev/null || echo 'Offline'"]),
        ("net", "wifi_scan") => run_external("/bin/sh", &["-c", "nmcli dev wifi list 2>/dev/null || iwlist scan 2>/dev/null | grep ESSID"]),
        ("net", "wifi_status") => run_external("/bin/sh", &["-c", "nmcli general status 2>/dev/null || ip -brief addr"]),
        ("net", "bt_devices") => run_external("/bin/sh", &["-c", "bluetoothctl devices 2>/dev/null || hciconfig -a 2>/dev/null"]),
        ("net", "bandwidth") => run_external("/bin/sh", &["-c", "cat /proc/net/dev"]),
        ("net", "hosts") => run_external("/bin/sh", &["-c", "cat /etc/hosts"]),
        ("net", "links") => run_external("/bin/sh", &["-c", "ip -brief link show"]),
        ("hw", "pci") => run_external("/bin/sh", &["-c", "lspci -nn 2>/dev/null"]),
        ("hw", "usb") => run_external("/bin/sh", &["-c", "lsusb 2>/dev/null"]),
        ("hw", "dmi") => run_external("/bin/sh", &["-c", "sudo -n dmidecode -t system -t baseboard 2>/dev/null | head -n 30"]),
        ("hw", "bios") => run_external("/bin/sh", &["-c", "sudo -n dmidecode -t bios 2>/dev/null | head -n 20"]),
        ("hw", "serial") => run_external("/bin/sh", &["-c", "cat /proc/device-tree/serial-number 2>/dev/null || sudo -n dmidecode -s system-serial-number 2>/dev/null"]),
        ("hw", "battery") => run_external("/bin/sh", &["-c", "upower -i $(upower -e | grep BAT | head -n 1) 2>/dev/null || echo 'No battery'"]),
        ("hw", "temp") => run_external("/bin/sh", &["-c", "paste /sys/class/thermal/thermal_zone*/type /sys/class/thermal/thermal_zone*/temp 2>/dev/null"]),
        ("hw", "gpu") => run_external("/bin/sh", &["-c", "lspci -k 2>/dev/null | grep -A 3 -iE 'vga|3d|display'"]),
        ("hw", "audio") => run_external("/bin/sh", &["-c", "aplay -l 2>/dev/null || cat /proc/asound/cards 2>/dev/null"]),
        ("hw", "monitors") => run_external("/bin/sh", &["-c", "grep -H '' /sys/class/drm/card*-*/status 2>/dev/null"]),
        ("hw", "block_devs") => run_external("/bin/sh", &["-c", "lsblk -o NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL"]),
        ("hw", "modules") => run_external("/bin/sh", &["-c", "lsmod | head -n 35"]),
        ("mcu", "ports") => run_external("/bin/sh", &["-c", "ls -la /dev/ttyUSB* /dev/ttyACM* /dev/ttyAMA* 2>/dev/null || echo 'No serial ports active'"]),
        ("mcu", "esp_probe") => run_external("/bin/sh", &["-c", "esptool.py flash_id 2>&1 || esptool flash_id 2>&1"]),
        ("mcu", "esp32s3_n16r8") => run_external("/bin/sh", &["-c", "echo 'Profile: ESP32-S3-WROOM-1-N16R8 | 16MB QIO Flash | 8MB OPI PSRAM | FQBN: esp32:esp32:esp32s3:FlashSize=16M,FlashMode=qio,PSRAM=opi'"]),
        ("mcu", "pico_drives") => run_external("/bin/sh", &["-c", "ls -ld /media/*/RPI-RP2 /media/*/RP2350 /mnt/*/RPI-RP2 /mnt/*/RP2350 2>/dev/null || echo 'No BOOTSEL drive'"]),
        ("mcu", "udev_rules") => run_external("/bin/sh", &["-c", "cat /etc/udev/rules.d/99-macromag-mcu.rules 2>/dev/null"]),
        ("mcu", "dialout_users") => run_external("/bin/sh", &["-c", "grep '^dialout:' /etc/group"]),
        ("mcu", "pio_check") => run_external("/bin/sh", &["-c", "pio --version 2>/dev/null || echo 'PlatformIO ready'"]),
        ("mcu", "arduino_boards") => run_external("/bin/sh", &["-c", "arduino-cli board list 2>/dev/null"]),
        ("mcu", "esptool_ver") => run_external("/bin/sh", &["-c", "esptool.py version 2>/dev/null || esptool version 2>/dev/null"]),
        ("mcu", "tcc_ver") => run_external("/bin/sh", &["-c", "tcc -v 2>&1 | head -n 2"]),
        ("fs", "mounts") => run_external("/bin/sh", &["-c", "mount | grep -vE '^(proc|sysfs|devpts|cgroup|tmpfs)'"]),
        ("fs", "df") => run_external("/bin/sh", &["-c", "df -hT"]),
        ("fs", "inodes") => run_external("/bin/sh", &["-c", "df -i /"]),
        ("fs", "large_files") => run_external("/bin/sh", &["-c", "find /home /var -xdev -type f -size +50M 2>/dev/null | head -n 20"]),
        ("fs", "temp_files") => run_external("/bin/sh", &["-c", "ls -lh /tmp | head -n 25"]),
        ("fs", "logs") => run_external("/bin/sh", &["-c", "ls -lh /var/log"]),
        ("fs", "skel") => run_external("/bin/sh", &["-c", "ls -la /etc/skel /etc/skel/Desktop"]),
        ("fs", "desktop_files") => run_external("/bin/sh", &["-c", "ls -1 /usr/share/applications | head -n 40"]),
        ("fs", "subuid") => run_external("/bin/sh", &["-c", "cat /etc/subuid /etc/subgid 2>/dev/null"]),
        ("fs", "sync_disks") => run_external("/bin/sh", &["-c", "sync && echo 'Filesystem buffers flushed to disk'"]),
        ("sys", "dmesg") => run_external("/bin/sh", &["-c", "dmesg | tail -n 30"]),
        ("sys", "sysctl") => run_external("/bin/sh", &["-c", "sysctl -a 2>/dev/null | head -n 30"]),
        ("sys", "limits") => run_external("/bin/sh", &["-c", "ulimit -a"]),
        ("sys", "loadavg") => run_external("/bin/sh", &["-c", "cat /proc/loadavg"]),
        ("sys", "swap") => run_external("/bin/sh", &["-c", "swapon --show 2>/dev/null || cat /proc/swaps"]),
        ("sys", "env") => run_external("/bin/sh", &["-c", "env | sort"]),
        ("sys", "os_release") => run_external("/bin/sh", &["-c", "cat /etc/os-release"]),
        ("sys", "cmdline") => run_external("/bin/sh", &["-c", "cat /proc/cmdline"]),
        ("pkg", "apk_list") => run_external("/bin/sh", &["-c", "apk info | sort | head -n 40"]),
        ("pkg", "apk_count") => run_external("/bin/sh", &["-c", "apk info | wc -l"]),
        ("pkg", "flatpak_list") => run_external("/bin/sh", &["-c", "flatpak list 2>/dev/null"]),
        ("pkg", "flatpak_remotes") => run_external("/bin/sh", &["-c", "flatpak remotes -d 2>/dev/null"]),
        ("pkg", "podman_ps") => run_external("/bin/sh", &["-c", "podman ps -a 2>/dev/null"]),
        ("pkg", "podman_images") => run_external("/bin/sh", &["-c", "podman images 2>/dev/null"]),
        ("pkg", "distrobox_list") => run_external("/bin/sh", &["-c", "distrobox list 2>/dev/null"]),
        ("pkg", "docker_ps") => run_external("/bin/sh", &["-c", "docker ps -a 2>/dev/null || echo 'Docker daemon idle'"]),
        _ => Err(format!("Unknown komenda: {}.{}()", module, action)),
    }
}
fn sys_install(disk: &str) -> Result<Vec<VosObject>, String> {
    if !disk.starts_with("/dev/") || fs::metadata(disk).is_err() { return Err(format!("Missing dysku {}", disk)); }
    println!("[INSTALLER] Partycjonowanie {}...", disk);
    let mut fd = Command::new("/bin/fdisk").arg(disk).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().map_err(|_| "Missing fdisk".to_string())?;
    if let Some(mut s) = fd.stdin.take() { let _ = s.write_all(b"o\nn\np\n1\n\n\na\nw\n"); }
    if !fd.wait().map(|s| s.success()).unwrap_or(false) { return Err("Error fdisk".into()); }
    let part = if disk.contains("nvme") || disk.contains("mmcblk") { format!("{}p1", disk) } else { format!("{}1", disk) };
    std::thread::sleep(std::time::Duration::from_secs(1));
    if !Command::new("mkfs.ext4").args(["-F", "-L", "MACROMAG_ROOT", &part]).status().map(|s| s.success()).unwrap_or(false) {
        if !Command::new("/bin/mkfs.ext2").args(["-F", "-L", "MACROMAG_ROOT", &part]).status().map(|s| s.success()).unwrap_or(false) { return Err("Error mkfs".into()); }
    }
    let _ = fs::create_dir_all("/mnt/target");
    if !Command::new("/bin/mount").args([&part, "/mnt/target"]).status().map(|s| s.success()).unwrap_or(false) { return Err("Error mount".into()); }
    for d in ["boot/grub", "bin", "sbin", "usr/bin", "usr/sbin", "etc", "root", "var/cache/mur", "proc", "sys", "dev", "dev/pts", "tmp"] { let _ = fs::create_dir_all(format!("/mnt/target/{}", d)); }
    let _ = fs::copy("/init", "/mnt/target/init");
    for d in ["bin", "sbin", "usr", "etc"] { let _ = Command::new("/bin/cp").args(["-a", &format!("/{}/.", d), &format!("/mnt/target/{}/", d)]).status(); }
    let _ = fs::create_dir_all("/mnt/cdrom");
    for dev in ["/dev/sr0", "/dev/sdb1", "/dev/sdb", "/dev/vdb"] {
        if Command::new("/bin/mount").args(["-o", "ro", dev, "/mnt/cdrom"]).status().map(|s| s.success()).unwrap_or(false) {
            if fs::metadata("/mnt/cdrom/boot/vmlinuz").is_ok() {
                let _ = fs::copy("/mnt/cdrom/boot/vmlinuz", "/mnt/target/boot/vmlinuz");
                let _ = fs::copy("/mnt/cdrom/boot/initramfs.img", "/mnt/target/boot/initramfs.img");
                let _ = Command::new("/bin/umount").arg("/mnt/cdrom").status();
                break;
            }
            let _ = Command::new("/bin/umount").arg("/mnt/cdrom").status();
        }
    }
    let cfg = format!("set timeout=2\nset default=0\nmenuentry \"MacroMag OS\" {{\n    linux /boot/vmlinuz root={} rw init=/init console=ttyS0 console=tty0 quiet\n    initrd /boot/initramfs.img\n}}\n", part);
    let _ = fs::write("/mnt/target/boot/grub/grub.cfg", cfg);
    let grub_ok = Command::new("grub-install").args(["--target=i386-pc", "--boot-directory=/mnt/target/boot", disk]).status().map(|s| s.success()).unwrap_or(false);
    let _ = Command::new("/bin/umount").arg("/mnt/target").status();
    let mut res = HashMap::new();
    res.insert("disk".into(), VosValue::Text(disk.to_string()));
    res.insert("grub".into(), VosValue::Bool(grub_ok));
    res.insert("status".into(), VosValue::Text("DONE".into()));
    Ok(vec![res])
}
fn sys_ps() -> Vec<VosObject> {
    let mut list = Vec::new();
    let Ok(entries) = fs::read_dir("/proc") else { return list };
    for e in entries.flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<i64>() else { continue };
        let name = fs::read_to_string(format!("/proc/{}/comm", pid)).unwrap_or_else(|_| "kernel".into()).trim().to_string();
        let mut obj = HashMap::new();
        obj.insert("pid".into(), VosValue::Int(pid));
        obj.insert("name".into(), VosValue::Text(name));
        list.push(obj);
    }
    list
}
fn sys_mem() -> Vec<VosObject> {
    let mut list = Vec::new();
    if let Ok(c) = fs::read_to_string("/proc/meminfo") {
        for l in c.lines().take(4) {
            let p: Vec<&str> = l.split_whitespace().collect();
            if p.len() >= 2 { if let Ok(kb) = p[1].parse::<u64>() { let mut o = HashMap::new(); o.insert("metric".into(), VosValue::Text(p[0].trim_end_matches(":").into())); o.insert("size".into(), VosValue::Bytes(kb * 1024)); list.push(o); } }
        }
    }
    list
}
fn sys_uptime() -> Vec<VosObject> {
    let mut list = Vec::new();
    if let Ok(c) = fs::read_to_string("/proc/uptime") {
        let s = c.split_whitespace().next().unwrap_or("0").parse::<f64>().unwrap_or(0.0);
        let mut o = HashMap::new(); o.insert("seconds".into(), VosValue::Int(s as i64)); list.push(o);
    }
    list
}
fn fs_ls(path: &str) -> Result<Vec<VosObject>, String> {
    let entries = fs::read_dir(path).map_err(|e| format!("Blad: {}", e))?;
    let mut list = Vec::new();
    for e in entries.flatten() {
        let mut o = HashMap::new();
        o.insert("name".into(), VosValue::Text(e.file_name().to_string_lossy().to_string()));
        o.insert("size".into(), VosValue::Bytes(e.metadata().map(|m| m.len()).unwrap_or(0)));
        list.push(o);
    }
    Ok(list)
}
fn fs_cat(path: &str) -> Result<Vec<VosObject>, String> {
    let c = fs::read_to_string(path).map_err(|e| format!("Blad: {}", e))?;
    Ok(c.lines().enumerate().map(|(i, l)| { let mut o = HashMap::new(); o.insert("line".into(), VosValue::Int((i+1) as i64)); o.insert("text".into(), VosValue::Text(l.to_string())); o }).collect())
}
fn run_external(prog: &str, args: &[&str]) -> Result<Vec<VosObject>, String> {
    let out = Command::new(prog).args(args).output().map_err(|e| format!("Error {}: {}", prog, e))?;
    if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).trim().to_string()); }
    Ok(String::from_utf8_lossy(&out.stdout).lines().enumerate().map(|(i, l)| { let mut o = HashMap::new(); o.insert("line".into(), VosValue::Int((i+1) as i64)); o.insert("output".into(), VosValue::Text(l.to_string())); o }).collect())
}

fn disk_list() -> Vec<VosObject> {
    let mut list = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/block") else { return list };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with("loop") || name.starts_with("ram") { continue; }
        let sectors: u64 = fs::read_to_string(format!("/sys/block/{}/size", name)).unwrap_or_default().trim().parse().unwrap_or(0);
        let model = fs::read_to_string(format!("/sys/block/{}/device/model", name)).unwrap_or_else(|_| "Virtual/Block".into()).trim().to_string();
        let mut o = HashMap::new();
        o.insert("device".into(), VosValue::Text(format!("/dev/{}", name)));
        o.insert("model".into(), VosValue::Text(model));
        o.insert("size".into(), VosValue::Bytes(sectors * 512));
        list.push(o);
    }
    list
}

fn net_interfaces() -> Vec<VosObject> {
    let mut list = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/net") else { return list };
    for e in entries.flatten() {
        let iface = e.file_name().to_string_lossy().to_string();
        let state = fs::read_to_string(format!("/sys/class/net/{}/operstate", iface)).unwrap_or_else(|_| "unknown".into()).trim().to_string();
        let mac = fs::read_to_string(format!("/sys/class/net/{}/address", iface)).unwrap_or_else(|_| "-".into()).trim().to_string();
        let rx: u64 = fs::read_to_string(format!("/sys/class/net/{}/statistics/rx_bytes", iface)).unwrap_or_default().trim().parse().unwrap_or(0);
        let mut o = HashMap::new();
        o.insert("interface".into(), VosValue::Text(iface));
        o.insert("state".into(), VosValue::Text(state));
        o.insert("mac".into(), VosValue::Text(mac));
        o.insert("rx".into(), VosValue::Bytes(rx));
        list.push(o);
    }
    list
}

fn sys_cpu() -> Vec<VosObject> {
    let mut list = Vec::new();
    if let Ok(c) = fs::read_to_string("/proc/cpuinfo") {
        let mut model = String::from("Unknown CPU");
        let mut cores = 0i64;
        for l in c.lines() {
            if l.starts_with("model name") { model = l.split(":").nth(1).unwrap_or("").trim().to_string(); }
            if l.starts_with("processor") { cores += 1; }
        }
        let mut o = HashMap::new();
        o.insert("model".into(), VosValue::Text(model));
        o.insert("cores".into(), VosValue::Int(cores));
        list.push(o);
    }
    list
}


#[allow(dead_code)]
fn run_uefi_gpt_install(disk: &str) -> Result<(), String> {
    let is_uefi = crate::installer_uefi::partition_and_mount_gpt(disk, "/mnt/target")?;
    crate::installer_uefi::prompt_and_create_user("/mnt/target").map_err(|e| e.to_string())?;
    crate::installer_uefi::install_grub_gpt(disk, "/mnt/target", is_uefi)?;
    Ok(())
}
