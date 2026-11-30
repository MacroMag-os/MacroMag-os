use std::fs;
use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

fn read_line(prompt: &str) -> String {
    print!("{}", prompt);
    let _ = io::stdout().flush();
    let mut s = String::new();
    let _ = io::stdin().read_line(&mut s);
    s.trim().to_string()
}

fn read_password(prompt: &str) -> String {
    print!("{}", prompt);
    let _ = io::stdout().flush();
    let _ = Command::new("/bin/stty").arg("-echo").status();
    let mut s = String::new();
    let _ = io::stdin().read_line(&mut s);
    let _ = Command::new("/bin/stty").arg("echo").status();
    println!();
    s.trim().to_string()
}

fn setup_first_user() {
    println!("\x1B[2J\x1B[1;1H\x1B[1;36m=== MacroMag OS — Initial System Setup ===\x1B[0m\n");
    let _ = fs::create_dir_all("/etc");
    let _ = fs::create_dir_all("/home");
    if !Path::new("/etc/passwd").exists() {
        let _ = fs::write("/etc/passwd", "root:x:0:0:root:/root:/bin/vos\n");
        let _ = fs::write("/etc/group", "root:x:0:\nwheel:x:10:\n");
        let _ = fs::write("/etc/shadow", "root:*:19000:0:99999:7:::\n");
    }

    let username = loop {
        let u = read_line("Enter new username (e.g. adrian): ");
        if !u.is_empty() && u != "root" && u.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
            break u;
        }
        println!("Invalid username (use lowercase letters, digits, or underscores).");
    };

    let pass = loop {
        let p1 = read_password("New password: ");
        let p2 = read_password("Retype new password: ");
        if !p1.is_empty() && p1 == p2 { break p1; }
        println!("Passwords do not match or are empty. Please try again.");
    };

    let home = format!("/home/{}", username);
    let _ = fs::create_dir_all(&home);
    let passwd_line = format!("{}:x:1000:1000:{}:{}:/bin/vos\n", username, username, home);
    let mut pw = fs::read_to_string("/etc/passwd").unwrap_or_default();
    pw.push_str(&passwd_line);
    let _ = fs::write("/etc/passwd", pw);

    let hash_out = Command::new("/bin/busybox")
        .args(["mkpasswd", "-m", "sha512", &pass])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| pass.clone());

    let mut sh = fs::read_to_string("/etc/shadow").unwrap_or_default();
    sh.push_str(&format!("{}:{}:19000:0:99999:7:::\n", username, hash_out));
    let _ = fs::write("/etc/shadow", sh);
    let _ = fs::write("/etc/macromag_setup_done", &username);
    println!("\n\x1B[1;32m[OK]\x1B[0m Account '{}' created successfully! Proceeding to login...\n", username);
}

fn verify_login(user: &str, pass: &str) -> bool {
    let Ok(shadow) = fs::read_to_string("/etc/shadow") else { return false; };
    for line in shadow.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() >= 2 && parts[0] == user {
            let stored = parts[1];
            if stored.starts_with('$') {
                if let Ok(out) = Command::new("/bin/busybox")
                    .args(["mkpasswd", "-m", "sha512", pass, stored])
                    .stdout(Stdio::piped())
                    .output()
                {
                    let computed = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    return computed == stored;
                }
            } else {
                return stored == pass;
            }
        }
    }
    false
}

fn main() {
    if !Path::new("/etc/macromag_setup_done").exists() {
        setup_first_user();
    }

    loop {
        let user = read_line("macromag login: ");
        if user.is_empty() { continue; }
        let pass = read_password("Password: ");

        if verify_login(&user, &pass) {
            std::env::set_var("USER", &user);
            let home = if user == "root" { "/root".to_string() } else { format!("/home/{}", user) };
            std::env::set_var("HOME", &home);
            let _ = std::env::set_current_dir(&home);
            let _ = Command::new("/bin/vos").arg("--shell").exec();
            break;
        } else {
            println!("Login incorrect\n");
        }
    }
}
