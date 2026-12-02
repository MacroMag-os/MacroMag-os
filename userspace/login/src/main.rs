use std::ffi::{CStr, CString};
use std::fs;
use std::io::{self, Write};
use std::os::raw::{c_char, c_int};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

extern "C" {
    fn crypt(phrase: *const c_char, setting: *const c_char) -> *mut c_char;
    fn chown(pathname: *const c_char, owner: u32, group: u32) -> c_int;
    fn setgid(gid: u32) -> c_int;
    fn setuid(uid: u32) -> c_int;
    fn initgroups(user: *const c_char, group: u32) -> c_int;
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

    if !Path::new("/etc/passwd").exists() {
        let _ = fs::write("/etc/passwd", "root:x:0:0:root:/root:/bin/vos\n");
        let _ = fs::write("/etc/shadow", "root::19000:0:99999:7:::\n");
        let groups = format!(
            "root:x:0:\nwheel:x:10:{0}\naudio:x:18:{0}\nvideo:x:27:{0}\ninput:x:97:{0}\n{0}:x:1000:\n",
            username
        );
        let _ = fs::write("/etc/group", groups);
    }

    let home = format!("/home/{}", username);
    let _ = fs::create_dir_all(&home);
    if let Ok(c_home) = CString::new(home.clone()) {
        unsafe { chown(c_home.as_ptr(), 1000, 1000); }
    }

    let passwd_line = format!("{}:x:1000:1000:{}:{}:/bin/vos\n", username, username, home);
    let mut pw = fs::read_to_string("/etc/passwd").unwrap_or_default();
    pw.push_str(&passwd_line);
    let _ = fs::write("/etc/passwd", pw);

    let hashed = hash_password(&pass, "$6$macromag$");
    let mut sh = fs::read_to_string("/etc/shadow").unwrap_or_default();
    sh.push_str(&format!("{}:{}:19000:0:99999:7:::\n", username, hashed));
    let _ = fs::write("/etc/shadow", sh);

    let _ = fs::set_permissions("/etc/shadow", fs::Permissions::from_mode(0o600));
    if Path::new("/etc/resolv.conf").exists() {
        let _ = fs::set_permissions("/etc/resolv.conf", fs::Permissions::from_mode(0o644));
    }

    let _ = fs::write("/etc/macromag_setup_done", &username);
    println!("\n\x1B[1;32m[OK]\x1B[0m Account '{}' created successfully! Proceeding to login...\n", username);
}

fn get_user_ids(user: &str) -> Option<(u32, u32, String)> {
    let passwd = fs::read_to_string("/etc/passwd").ok()?;
    for line in passwd.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() >= 6 && parts[0] == user {
            let uid = parts[2].parse::<u32>().ok()?;
            let gid = parts[3].parse::<u32>().ok()?;
            let home = parts[5].to_string();
            return Some((uid, gid, home));
        }
    }
    None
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

fn start_system_gui_services() {
    let _ = Command::new("/sbin/udevd").arg("--daemon").status();
    let _ = Command::new("/sbin/udevadm").args(["trigger", "--action=add"]).status();
    let _ = Command::new("/sbin/udevadm").arg("settle").status();
    let _ = fs::create_dir_all("/run/dbus");
    let _ = Command::new("/usr/bin/dbus-daemon").args(["--system", "--fork"]).status();
}

fn main() {
    let _ = std::process::Command::new("/usr/bin/pkill").args(["-x", "splash"]).status();
    if !Path::new("/etc/macromag_setup_done").exists() {
        setup_first_user();
    }

    loop {
        let user = read_line("macromag login: ");
        if user.is_empty() { continue; }
        let pass = read_password("Password: ");

        if verify_login(&user, &pass) {
            let (uid, gid, home) = get_user_ids(&user).unwrap_or((0, 0, "/root".to_string()));
            let runtime_dir = format!("/run/user/{}", uid);

            let _ = fs::create_dir_all(&runtime_dir);
            let _ = fs::set_permissions(&runtime_dir, fs::Permissions::from_mode(0o700));
            if let Ok(c_run) = CString::new(runtime_dir.clone()) {
                unsafe { chown(c_run.as_ptr(), uid, gid); }
            }

            let has_gui = Path::new("/usr/bin/startxfce4").exists() && Path::new("/usr/bin/startx").exists();
            if uid != 0 && has_gui {
                start_system_gui_services();
            }

            if uid != 0 {
                if let Ok(c_user) = CString::new(user.clone()) {
                    unsafe {
                        initgroups(c_user.as_ptr(), gid);
                        if setgid(gid) != 0 || setuid(uid) != 0 {
                            println!("Critical error: failed to drop root privileges!");
                            continue;
                        }
                    }
                }
            }

            std::env::set_var("USER", &user);
            std::env::set_var("LOGNAME", &user);
            std::env::set_var("HOME", &home);
            std::env::set_var("SHELL", "/bin/vos");
            std::env::set_var("XDG_RUNTIME_DIR", &runtime_dir);

            let _ = std::env::set_current_dir(&home);

            if uid != 0 && has_gui {
                println!("Starting MacroMag Desktop Environment...");
                let cmd_str = r#"cp -rn /etc/skel/. "$HOME/" 2>/dev/null || true; exec startx"#;
let _ = Command::new("/bin/sh")
    .args(["-c", cmd_str])
    .exec();

            }

            let _ = Command::new("/bin/vos").arg("--shell").exec();
            break;
        } else {
            println!("Login incorrect\n");
        }
    }
}
