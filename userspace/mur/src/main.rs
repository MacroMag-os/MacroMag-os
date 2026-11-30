
fn get_tmp_dir() -> String {
    std::env::var("TMPDIR").unwrap_or_else(|_| "/tmp".to_string())
}

fn get_mur_root() -> String {
    std::env::var("MUR_ROOT").unwrap_or_else(|_| "".to_string())
}

use std::collections::HashMap;
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

const MUR_ARCHIVE_URL: &str = "https://github.com/MacroMag-os/mur/archive/refs/heads/main.tar.gz";
const MUR_CACHE_DIR: &str = "/var/cache/mur";
const MUR_PACKAGES_DIR: &str = "/var/cache/mur/packages";
fn system_bin_dir() -> String { format!("{}/usr/bin", get_mur_root()) }

struct PkgManifest {
    name: String,
    version: String,
    description: String,
    url: String,
    bin: String,
    sha256: String,
    archive: String,
}

fn parse_manifest(pkg_name: &str) -> Option<PkgManifest> {
    let manifest_path = format!("{}/{}/mur.pkg", MUR_PACKAGES_DIR, pkg_name);
    let content = fs::read_to_string(manifest_path).ok()?;
    let mut map = HashMap::new();
    for line in content.lines() {
        if let Some((k, v)) = line.split_once("=") {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    Some(PkgManifest {
        name: map.get("name").cloned().unwrap_or_else(|| pkg_name.to_string()),
        version: map.get("version").cloned().unwrap_or_else(|| "unknown".to_string()),
        description: map.get("description").cloned().unwrap_or_else(|| "Missing opisu".to_string()),
        url: {
            let arch_key = if cfg!(target_arch = "aarch64") { "url_aarch64" } else { "url_x86_64" };
            let alt_key = if cfg!(target_arch = "aarch64") { "url_arm64" } else { "url_amd64" };
            map.get(arch_key)
                .or_else(|| map.get(alt_key))
                .or_else(|| map.get("source_archive").or_else(|| map.get("url")).or_else(|| map.get("source")))
                .or_else(|| map.get("source"))
                .cloned()
                .unwrap_or_default()
        },
        bin: map.get("bin").cloned().unwrap_or_else(|| pkg_name.to_string()),
        sha256: map.get("sha256").cloned().unwrap_or_default(),
        archive: map.get("archive").cloned().unwrap_or_default(),
    })
}

fn download_file(url: &str, dest: &str) -> bool {
    if let Ok(status) = Command::new("curl").args(["-fSL", "--connect-timeout", "10", "-o", dest, url]).status() {
        if status.success() { return true; }
    }
    Command::new("wget").args(["-q", "-O", dest, url]).status().map(|s| s.success()).unwrap_or(false)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 { print_help(); return; }
    match args.get(1).map(|s| s.as_str()).unwrap_or("") {
        "sync" => sync_repository(),
        "list" => list_packages(),
        "info" => if let Some(pkg) = args.get(2) { info_package(pkg); } else { eprintln!("[MUR Error]: Specify a package name"); },
        "install" => if let Some(pkg) = args.get(2) { install_package(pkg); } else { eprintln!("[MUR Error]: Specify a package name"); },
        "sys-check" => sys_check(),
        "sys-upgrade" => sys_upgrade(),
        "remove" => if let Some(pkg) = args.get(2) { remove_package(pkg); } else { eprintln!("[MUR Error]: Specify a package name"); },
        _ => print_help(),
    }
}

fn print_help() {
    println!("MUR (MacroMag User Repository) v0.3.0\nUsage: mur sync | list | info <pkg> | install <pkg> | remove <pkg>");
}

fn sync_repository() {
    println!("[MUR] Downloading package index from GitHub...");
    let _ = fs::create_dir_all(MUR_CACHE_DIR);
    let archive_path = &format!("{}/mur-main.tar.gz", "/tmp".to_string());
    if !download_file(MUR_ARCHIVE_URL, archive_path) {
        eprintln!("[MUR Error]: Failed to download package index.");
        return;
    }
    let _ = fs::remove_dir_all(MUR_PACKAGES_DIR);
    let tar_ok = Command::new("/bin/tar").args(["-xzf", archive_path, "-C", MUR_CACHE_DIR, "--strip-components=1"]).status().map(|s| s.success()).unwrap_or(false);
    let _ = fs::remove_file(archive_path);
    if tar_ok { println!("[MUR] Package index updated!"); } else { eprintln!("[MUR Error]: Extraction failed."); }
}

fn list_packages() {
    println!("Available packages in MUR:");
    let Ok(entries) = fs::read_dir(MUR_PACKAGES_DIR) else { println!("  (Run 'mur sync' first)"); return; };
    for entry in entries.flatten() {
        if entry.path().is_dir() {
            let dir_name = entry.file_name().to_string_lossy().to_string();
            if let Some(m) = parse_manifest(&dir_name) {
                let inst = if fs::metadata(format!("{}/{}", &system_bin_dir(), m.bin)).is_ok() { " [ZAINSTALOWANO]" } else { "" };
                println!("  - {} ({}){} — {}", m.name, m.version, inst, m.description);
            }
        }
    }
}

fn info_package(pkg_name: &str) {
    match parse_manifest(pkg_name) {
        Some(m) => println!("Package: {} ({})\nBin: {}/{}\nDescription: {}\nURL: {}", m.name, m.version, &system_bin_dir(), m.bin, m.description, m.url),
        None => eprintln!("[MUR Error]: Package not found {}.", pkg_name),
    }
}

fn install_package(pkg_name: &str) {
    let Some(m) = parse_manifest(pkg_name) else { eprintln!("[MUR Error]: Package '{}' does not exist.", pkg_name); return; };
    let _ = fs::create_dir_all(&system_bin_dir());
    let dst_bin = format!("{}/{}", &system_bin_dir(), m.bin);
    println!("[MUR] Downloading {} v{}...", m.name, m.version);
    let tmp_dl = "/tmp/mur_pkg_dl";
    let tmp_ext = "/tmp/mur_pkg_ext";
    let _ = fs::remove_file(tmp_dl);
    let _ = fs::remove_dir_all(tmp_ext);
    if !download_file(&m.url, tmp_dl) { eprintln!("[MUR Error]: Download failed."); return; }
    if !m.sha256.is_empty() {
        if let Ok(out) = Command::new("/bin/sha256sum").arg(tmp_dl).output() {
            let actual = String::from_utf8_lossy(&out.stdout).split_whitespace().next().unwrap_or("").to_string();
            if actual != m.sha256 { let _ = fs::remove_file(tmp_dl); eprintln!("[MUR Security Error]: SHA256 mismatch!"); return; }
        }
    }
    let is_gzip = fs::read(tmp_dl).map(|b| b.starts_with(&[0x1f, 0x8b])).unwrap_or(false);
    if is_gzip || m.url.ends_with(".tar.gz") || m.url.ends_with(".tgz") || m.url.ends_with(".apk") {
        let _ = fs::create_dir_all(tmp_ext);
        let tar_ok = Command::new("/bin/tar").args(["-xzf", tmp_dl, "-C", tmp_ext]).status().map(|st| st.success()).unwrap_or(false);
        let _ = fs::remove_file(tmp_dl);
        if !tar_ok { eprintln!("[MUR Error]: Extraction failed."); return; }
        let find_cmd = format!("find {} -path '*/bin/{}' -type f | head -n 1", tmp_ext, m.bin);
        let mut found = Command::new("/bin/sh").args(["-c", &find_cmd]).output().ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        if found.is_empty() {
            let find_any = format!("find {} -name '{}' -type f | head -n 1", tmp_ext, m.bin);
            found = Command::new("/bin/sh").args(["-c", &find_any]).output().ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        }
        if found.is_empty() || fs::copy(&found, &dst_bin).is_err() {
            let _ = fs::remove_dir_all(tmp_ext);
            eprintln!("[MUR Error]: Binary '{}' not found in archive.", m.bin);
            return;
        }
        let _ = fs::remove_dir_all(tmp_ext);
    } else if fs::rename(tmp_dl, &dst_bin).is_err() {
        let _ = fs::copy(tmp_dl, &dst_bin);
        let _ = fs::remove_file(tmp_dl);
    }
    if let Ok(meta) = fs::metadata(&dst_bin) { let mut p = meta.permissions(); p.set_mode(0o755); let _ = fs::set_permissions(&dst_bin, p); }
    println!("[MUR] Installed {} to {}!", m.name, dst_bin);
}

fn remove_package(pkg_name: &str) {
    let bin = parse_manifest(pkg_name).map(|m| m.bin).unwrap_or_else(|| pkg_name.to_string());
    if fs::remove_file(format!("{}/{}", &system_bin_dir(), bin)).is_ok() { println!("[MUR] Removed {}.", pkg_name); } else { eprintln!("[MUR Error]: Package not found."); }
}


const OS_RELEASE_API: &str = "https://github.com/MacroMag-os/mur/archive/refs/heads/main.tar.gz";
const VERSION_FILE: &str = "/etc/macromag_version";

fn get_local_os_version() -> String {
    fs::read_to_string(VERSION_FILE).unwrap_or_else(|_| "v0.1.0".into()).trim().to_string()
}

fn fetch_latest_release_info() -> Option<(String, String, String)> {
    let out = Command::new("curl")
        .args(["-fsSL", "-H", "User-Agent: MacroMag-MUR", OS_RELEASE_API])
        .output().ok()?;
    if !out.status.success() { return None; }
    let json = String::from_utf8_lossy(&out.stdout);
    let tag = json.split("\"tag_name\":\"").nth(1)?.split("\"").next()?.to_string();
    let mut vos_url = String::new();
    let mut mur_url = String::new();
    for part in json.split("\"browser_download_url\":\"") {
        if let Some(u) = part.split("\"").next() {
            if u.ends_with("/vos") { vos_url = u.to_string(); }
            if u.ends_with("/mur") { mur_url = u.to_string(); }
        }
    }
    Some((tag, vos_url, mur_url))
}

fn sys_check() {
    let local = get_local_os_version();
    println!("[MUR OTA] Local MacroMag OS version: {}", local);
    match fetch_latest_release_info() {
        Some((latest, vos_u, _)) => {
            println!("[MUR OTA] Latest release on GitHub: {}", latest);
            if local != latest {
                println!("\x1B[1;33m[UPDATE AVAILABLE]\x1B[0m Run: mur sys-upgrade");
                if vos_u.is_empty() { println!("(Uwaga: to wydanie zawiera tylko ISO — pobierz je z GitHub Releases)"); }
            } else {
                println!("\x1B[1;32m[OK]\x1B[0m Your system is up to date!");
            }
        }
        None => eprintln!("[MUR Error]: Failed to connect to GitHub Releases API."),
    }
}

fn sys_upgrade() {
    let Some((latest, vos_url, mur_url)) = fetch_latest_release_info() else {
        eprintln!("[MUR Error]: No connection to GitHub Releases.");
        return;
    };
    if vos_url.is_empty() || mur_url.is_empty() {
        eprintln!("[MUR OTA]: Wydanie {} nie zawiera samodzielnych binarek vos/mur (wymaga nowego ISO).", latest);
        return;
    }
    println!("[MUR OTA] Updating base components to {}...", latest);
    if download_file(&vos_url, "/bin/vos.new") && download_file(&mur_url, "/usr/bin/mur.new") {
        let _ = fs::set_permissions("/bin/vos.new", fs::Permissions::from_mode(0o755));
        let _ = fs::set_permissions("/usr/bin/mur.new", fs::Permissions::from_mode(0o755));
        let _ = fs::rename("/bin/vos.new", "/bin/vos");
        let _ = fs::copy("/bin/vos", "/init");
        let _ = fs::rename("/usr/bin/mur.new", "/usr/bin/mur");
        let _ = fs::write(VERSION_FILE, format!("{}\n", latest));
        println!("\x1B[1;32m[SUKCES]\x1B[0m System updated to {}! Run sys.reboot().", latest);
    } else {
        eprintln!("[MUR Error]: Failed to download update files.");
    }
}
