#![allow(dead_code)]
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};

pub fn hash_password(salt: &str, password: &str) -> String {
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x84222325cbf29ce4;
    for b in salt.bytes().chain(":".bytes()).chain(password.bytes()) {
        h1 ^= b as u64;
        h1 = h1.wrapping_mul(0x100000001b3);
        h2 = h2.rotate_left(7) ^ (b as u64).wrapping_mul(0x9e3779b97f4a7c15);
    }
    format!("{:016x}{:016x}", h1, h2)
}

pub fn prompt_and_create_user(target_mount: &str) -> io::Result<()> {
    print!("Create primary username: ");
    io::stdout().flush()?;
    let mut username = String::new();
    io::stdin().read_line(&mut username)?;
    let username = username.trim();
    let username = if username.is_empty() { "user" } else { username };

    print!("Create password for {}: ", username);
    io::stdout().flush()?;
    let mut password = String::new();
    io::stdin().read_line(&mut password)?;
    let password = password.trim();

    let salt = "mmos2026";
    let pass_hash = hash_password(salt, password);

    let vos_dir = format!("{}/etc/vos", target_mount);
    let home_dir = format!("{}/home/{}", target_mount, username);
    fs::create_dir_all(&vos_dir)?;
    fs::create_dir_all(&home_dir)?;

    let user_entry = format!("{}:1000:1000:{}:{}:/home/{}
", username, salt, pass_hash, username);
    fs::write(format!("{}/users.db", vos_dir), user_entry)?;

    let passwd_content = format!(
        "root:x:0:0:root:/root:/init
{}:x:1000:1000:{}:/home/{}:/init
",
        username, username, username
    );
    fs::write(format!("{}/etc/passwd", target_mount), passwd_content)?;
    println!("User '{}' configured on target system.", username);
    Ok(())
}

pub fn partition_and_mount_gpt(disk: &str, target_mount: &str) -> Result<bool, String> {
    let is_uefi = Path::new("/sys/firmware/efi").exists();
    let part_prefix = if disk.contains("nvme") || disk.contains("mmcblk") {
        format!("{}p", disk)
    } else {
        disk.to_string()
    };

    let sfdisk_script = if is_uefi {
        "label: gpt
,256M,U,*
,,L
"
    } else {
        "label: gpt
,1M,21686148-6449-6E6F-744E-656564454649
,,L,*
"
    };

    let mut child = Command::new("sfdisk")
        .arg(disk)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("sfdisk error: {}", e))?;

    if let Some(stdin) = child.stdin.as_mut() {
        stdin.write_all(sfdisk_script.as_bytes()).map_err(|e| e.to_string())?;
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("GPT partitioning failed".into());
    }

    let root_part = format!("{}2", part_prefix);
    Command::new("mkfs.ext4").args(["-F", &root_part]).status().map_err(|e| e.to_string())?;
    fs::create_dir_all(target_mount).map_err(|e| e.to_string())?;
    Command::new("mount").args([&root_part, target_mount]).status().map_err(|e| e.to_string())?;

    if is_uefi {
        let efi_part = format!("{}1", part_prefix);
        Command::new("mkfs.vfat").args(["-F", "32", &efi_part]).status().map_err(|e| e.to_string())?;
        let efi_dir = format!("{}/boot/efi", target_mount);
        fs::create_dir_all(&efi_dir).map_err(|e| e.to_string())?;
        Command::new("mount").args([&efi_part, &efi_dir]).status().map_err(|e| e.to_string())?;
    }

    Ok(is_uefi)
}

pub fn install_grub_gpt(disk: &str, target_mount: &str, is_uefi: bool) -> Result<(), String> {
    let boot_dir = format!("--boot-directory={}/boot", target_mount);
    if is_uefi {
        let efi_dir = format!("--efi-directory={}/boot/efi", target_mount);
        Command::new("grub-install")
            .args(["--target=x86_64-efi", &efi_dir, &boot_dir, "--removable", "--no-nvram"])
            .status()
            .map_err(|e| format!("UEFI grub-install failed: {}", e))?;
    } else {
        Command::new("grub-install")
            .args(["--target=i386-pc", &boot_dir, disk])
            .status()
            .map_err(|e| format!("BIOS grub-install failed: {}", e))?;
    }
    Ok(())
}
