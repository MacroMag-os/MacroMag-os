#![allow(dead_code)]
use std::io::{self, Read, Write};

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
}

const ICANON: u32 = 0o000002;
const ECHO: u32 = 0o000010;
const TCSANOW: i32 = 0;

const VOS_COMMANDS: &[&str] = &[
    "sys.ps()", "sys.mem()", "sys.cpu()", "sys.uptime()", "sys.install("/dev/sda")",
    "sys.reboot()", "sys.poweroff()", "disk.list()", "net.interfaces()",
    "fs.ls()", "fs.cat()", "mur sync", "mur list", "mur install ", "mur remove ", "mur upgrade",
    "where ", "select ", "limit ", "exit", "help"
];

pub fn read_line_interactive(prompt: &str, history: &mut Vec<String>) -> io::Result<String> {
    print!("{}", prompt);
    io::stdout().flush()?;

    let mut orig: Termios = unsafe { std::mem::zeroed() };
    if unsafe { tcgetattr(0, &mut orig) } != 0 {
        let mut fallback = String::new();
        io::stdin().read_line(&mut fallback)?;
        return Ok(fallback.trim_end().to_string());
    }

    let mut raw = orig;
    raw.c_lflag &= !(ICANON | ECHO);
    unsafe { tcsetattr(0, TCSANOW, &raw) };

    let mut buf = String::new();
    let mut hist_idx = history.len();
    let mut stdin = io::stdin();
    let mut byte = [0u8; 1];

    while stdin.read_exact(&mut byte).is_ok() {
        match byte[0] {
            b'' | b'
' => {
                println!();
                break;
            }
            127 | 8 => {
                // Backspace
                if !buf.is_empty() {
                    buf.pop();
                    print!(" ");
                    io::stdout().flush()?;
                }
            }
            b'	' => {
                // Autouzupełnianie Tab (#40)
                if let Some(matched) = VOS_COMMANDS.iter().find(|c| c.starts_with(&buf)) {
                    let rest = &matched[buf.len()..];
                    buf.push_str(rest);
                    print!("{}", rest);
                    io::stdout().flush()?;
                }
            }
            27 => {
                // Sekwencje strzałek ESC [ A / B
                let mut seq = [0u8; 2];
                if stdin.read_exact(&mut seq).is_ok() && seq[0] == b'[' {
                    if seq[1] == b'A' && hist_idx > 0 {
                        hist_idx -= 1;
                        buf = history[hist_idx].clone();
                        print!("[2K{}{}", prompt, buf);
                        io::stdout().flush()?;
                    } else if seq[1] == b'B' {
                        if hist_idx + 1 < history.len() {
                            hist_idx += 1;
                            buf = history[hist_idx].clone();
                        } else {
                            hist_idx = history.len();
                            buf.clear();
                        }
                        print!("[2K{}{}", prompt, buf);
                        io::stdout().flush()?;
                    }
                }
            }
            3 => {
                // Ctrl+C
                buf.clear();
                println!("^C");
                break;
            }
            c if c >= 32 => {
                buf.push(c as char);
                print!("{}", c as char);
                io::stdout().flush()?;
            }
            _ => {}
        }
    }

    unsafe { tcsetattr(0, TCSANOW, &orig) };
    let trimmed = buf.trim().to_string();
    if !trimmed.is_empty() && history.last() != Some(&trimmed) {
        history.push(trimmed.clone());
    }
    Ok(trimmed)
}
