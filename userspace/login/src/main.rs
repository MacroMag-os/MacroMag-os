use std::ffi::{CStr, CString};
use std::fs;
use std::io::{self, Write};
use std::os::raw::c_char;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

extern "C" {
    fn crypt(phrase: *const c_char, setting: *const c_char) -> *mut c_char;
}

fn hash_password(pass: &str, salt: &str) -> String {
    let Ok(c_pass) = CString::new(pass) else { return pass.to_string(); };
    let Ok(c_salt) = CString::new(salt) else { return pass.to_string(); };
    unsafe {
        let res = crypt(c_pass.as_ptr(), c_salt.as_ptr());
        if !res.is_null() {
            if let Ok(s) = CStr::from_ptr(res).to_str() {
                if !s.is_empty() && !s.starts_with('*') {
                    return s.to_string();
                }
            }
        }
    }
    pass.to_string()
}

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
        let _ = fs::write("/etc/shadow", "root::19000:0:99999:7:::\n");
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

    let hashed = hash_password(&pass, "$6$macromag$");
    let mut sh = fs::read_to_string("/etc/shadow").unwrap_or_default();
    sh.push_str(&format!("{}:{}:19000:0:99999:7:::\n", username, hashed));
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
            if stored.is_empty() {
                return pass.is_empty();
            }
            if stored.starts_with('$') {
                return hash_password(pass, stored) == stored;
            }
            return stored == pass;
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
