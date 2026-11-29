use std::fs;
use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::process::Command;

#[repr(C)]
struct Termios {
    c_iflag: u32,
    c_oflag: u32,
    c_cflag: u32,
    c_lflag: u32,
    c_line: u8,
    c_cc: [u8; 32],
    c_ispeed: u32,
    c_ospeed: u32,
}

extern "C" {
    fn tcgetattr(fd: i32, termios_p: *mut Termios) -> i32;
    fn tcsetattr(fd: i32, optional_actions: i32, termios_p: *const Termios) -> i32;
    fn setgid(gid: u32) -> i32;
    fn setuid(uid: u32) -> i32;
}

const ECHO: u32 = 0o000010;
const TCSANOW: i32 = 0;

fn read_password() -> io::Result<String> {
    let mut term: Termios = unsafe { std::mem::zeroed() };
    unsafe { tcgetattr(0, &mut term) };
    let orig_lflag = term.c_lflag;
    term.c_lflag &= !ECHO;
    unsafe { tcsetattr(0, TCSANOW, &term) };

    let mut pass = String::new();
    let res = io::stdin().read_line(&mut pass);

    term.c_lflag = orig_lflag;
    unsafe { tcsetattr(0, TCSANOW, &term) };
    println!();
    res?;
    Ok(pass.trim_end().to_string())
}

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

fn main() {
    let db = match fs::read_to_string("/etc/vos/users.db") {
        Ok(content) if !content.trim().is_empty() => content,
        _ => {
            let err = Command::new("/init").arg("--shell").exec();
            eprintln!("Live shell fallback error: {}", err);
            std::process::exit(1);
        }
    };

    loop {
        print!("MacroMag OS login: ");
        io::stdout().flush().unwrap();
        let mut user = String::new();
        if io::stdin().read_line(&mut user).is_err() {
            continue;
        }
        let user = user.trim();
        if user.is_empty() {
            continue;
        }

        print!("Password: ");
        io::stdout().flush().unwrap();
        let pass = match read_password() {
            Ok(p) => p,
            Err(_) => continue,
        };

        let mut authenticated = None;
        for line in db.lines() {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() == 6 && parts[0] == user {
                let uid: u32 = parts[1].parse().unwrap_or(1000);
                let gid: u32 = parts[2].parse().unwrap_or(1000);
                let salt = parts[3];
                let expected_hash = parts[4];
                let home = parts[5];

                if hash_password(salt, &pass) == expected_hash {
                    authenticated = Some((uid, gid, home.to_string()));
                    break;
                }
            }
        }

        if let Some((uid, gid, home)) = authenticated {
            let _ = fs::create_dir_all(&home);
            std::env::set_var("USER", user);
            std::env::set_var("HOME", &home);
            let _ = std::env::set_current_dir(&home);

            unsafe {
                setgid(gid);
                setuid(uid);
            }

            let err = Command::new("/init").arg("--shell").exec();
            eprintln!("Failed to exec VOS: {}", err);
            std::process::exit(1);
        } else {
            println!("Login incorrect
");
        }
    }
}
