use std::env;
use std::ffi::{CStr, CString};
use std::fs;
use std::io::{self, Write};
use std::os::raw::{c_char, c_int};
use std::os::unix::process::CommandExt;
use std::process::{Command, exit};

extern "C" {
    fn crypt(phrase: *const c_char, setting: *const c_char) -> *mut c_char;
    fn getuid() -> u32;
    fn setgid(gid: u32) -> c_int;
    fn setuid(uid: u32) -> c_int;
}

fn hash_password(pass: &str, salt: &str) -> String {
    let Ok(c_pass) = CString::new(pass) else { return String::new(); };
    let Ok(c_salt) = CString::new(salt) else { return String::new(); };
    unsafe {
        let res = crypt(c_pass.as_ptr(), c_salt.as_ptr());
        if !res.is_null() {
            if let Ok(s) = CStr::from_ptr(res).to_str() {
                return s.to_string();
            }
        }
    }
    String::new()
}

fn get_username_by_uid(uid: u32) -> Option<String> {
    let passwd = fs::read_to_string("/etc/passwd").ok()?;
    for line in passwd.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() >= 3 && parts[2].parse::<u32>().ok() == Some(uid) {
            return Some(parts[0].to_string());
        }
    }
    None
}

fn is_in_wheel(username: &str) -> bool {
    let Ok(groups) = fs::read_to_string("/etc/group") else { return false; };
    for line in groups.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() >= 4 && parts[0] == "wheel" {
            let members: Vec<&str> = parts[3].split(',').collect();
            return members.contains(&username);
        }
    }
    false
}

fn verify_user_password(username: &str, pass: &str) -> bool {
    let Ok(shadow) = fs::read_to_string("/etc/shadow") else { return false; };
    for line in shadow.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() >= 2 && parts[0] == username {
            let stored = parts[1];
            if stored.is_empty() { return pass.is_empty(); }
            if stored.starts_with('$') {
                return hash_password(pass, stored) == stored;
            }
            return stored == pass;
        }
    }
    false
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

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: sudo <command> [args...]");
        exit(1);
    }

    let real_uid = unsafe { getuid() };
    if real_uid != 0 {
        let Some(username) = get_username_by_uid(real_uid) else {
            eprintln!("sudo: unknown user UID {}", real_uid);
            exit(1);
        };

        if !is_in_wheel(&username) {
            eprintln!("sudo: user '{}' is not in the wheel group.", username);
            exit(1);
        }

        let prompt = format!("[sudo] password for {}: ", username);
        let pass = read_password(&prompt);
        if !verify_user_password(&username, &pass) {
            eprintln!("sudo: Sorry, try again.");
            exit(1);
        }
    }

    unsafe {
        if setgid(0) != 0 || setuid(0) != 0 {
            eprintln!("sudo: failed to escalate privileges to root.");
            exit(1);
        }
    }

    env::set_var("USER", "root");
    env::set_var("HOME", "/root");

    let err = Command::new(&args[1])
        .args(&args[2..])
        .exec();

    eprintln!("sudo: {}: {}", args[1], err);
    exit(1);
}
