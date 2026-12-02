use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::raw::{c_int, c_ulong};
use std::os::unix::io::AsRawFd;
use std::thread;
use std::time::Duration;

const FBIOGET_VSCREENINFO: c_ulong = 0x4600;
const FBIOGET_FSCREENINFO: c_ulong = 0x4602;
const MAP_SHARED: c_int = 0x01;
const PROT_READ: c_int = 0x01;
const PROT_WRITE: c_int = 0x02;

#[repr(C)]
#[derive(Default)]
struct FbVarScreenInfo {
    xres: u32, yres: u32, xres_virtual: u32, yres_virtual: u32,
    xoffset: u32, yoffset: u32, bits_per_pixel: u32, grayscale: u32,
    red: [u32; 3], green: [u32; 3], blue: [u32; 3], transp: [u32; 3],
    nonstd: u32, activate: u32, height: u32, width: u32, accel_flags: u32,
    pixclock: u32, left_margin: u32, right_margin: u32, upper_margin: u32,
    lower_margin: u32, hsync_len: u32, vsync_len: u32, sync: u32,
    vmode: u32, rotate: u32, colorspace: u32, reserved: [u32; 4],
}

#[repr(C)]
#[derive(Default)]
struct FbFixScreenInfo {
    id: [u8; 16], smem_start: usize, smem_len: u32, fb_type: u32,
    type_aux: u32, visual: u32, xpanstep: u16, ypanstep: u16, ywrapstep: u16,
    line_length: u32, mmio_start: usize, mmio_len: u32, accel: u32,
    capabilities: u16, reserved: [u16; 2],
}

extern "C" {
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    fn mmap(addr: *mut u8, len: usize, prot: c_int, flags: c_int, fd: c_int, offset: isize) -> *mut u8;
    fn munmap(addr: *mut u8, len: usize) -> c_int;
}

fn fill_rect(buf: &mut [u32], stride: usize, x0: usize, y0: usize, w: usize, h: usize, color: u32) {
    for y in y0..(y0 + h) {
        let row = y * stride;
        for x in x0..(x0 + w) {
            if row + x < buf.len() { buf[row + x] = color; }
        }
    }
}

fn draw_line_thick(buf: &mut [u32], stride: usize, x0: isize, y0: isize, x1: isize, y1: isize, thickness: isize, color: u32) {
    let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    for i in 0..=steps {
        let cx = x0 + (x1 - x0) * i / steps;
        let cy = y0 + (y1 - y0) * i / steps;
        let sx = (cx - thickness / 2).max(0) as usize;
        let sy = (cy - thickness / 2).max(0) as usize;
        fill_rect(buf, stride, sx, sy, thickness as usize, thickness as usize, color);
    }
}

fn draw_mm_logo(buf: &mut [u32], stride: usize, cx: usize, cy: usize) {
    let white: u32 = 0x00FF_FFFF;
    let lx = cx.saturating_sub(70);
    let ly = cy.saturating_sub(105);
    fill_rect(buf, stride, lx + 28, ly, 16, 75, white);
    fill_rect(buf, stride, lx + 96, ly, 16, 75, white);
    draw_line_thick(buf, stride, (lx + 36) as isize, (ly + 10) as isize, (lx + 70) as isize, (ly + 65) as isize, 16, white);
    draw_line_thick(buf, stride, (lx + 104) as isize, (ly + 10) as isize, (lx + 70) as isize, (ly + 65) as isize, 16, white);
    fill_rect(buf, stride, lx, ly + 60, 28, 150, white);
    fill_rect(buf, stride, lx + 112, ly + 60, 28, 150, white);
    draw_line_thick(buf, stride, (lx + 14) as isize, (ly + 70) as isize, (lx + 70) as isize, (ly + 175) as isize, 24, white);
    draw_line_thick(buf, stride, (lx + 126) as isize, (ly + 70) as isize, (lx + 70) as isize, (ly + 175) as isize, 24, white);
}

fn main() {
    if let Ok(mut tty) = OpenOptions::new().write(true).open("/dev/tty0") {
        let _ = tty.write_all(b"\x1B[?25l\x1B[2J");
    }
    let mut fb: Option<File> = None;
    for _ in 0..30 {
        if let Ok(f) = OpenOptions::new().read(true).write(true).open("/dev/fb0") { fb = Some(f); break; }
        thread::sleep(Duration::from_millis(100));
    }
    let Some(file) = fb else { return; };
    let fd = file.as_raw_fd();
    let mut vinfo = FbVarScreenInfo::default();
    let mut finfo = FbFixScreenInfo::default();
    unsafe {
        if ioctl(fd, FBIOGET_VSCREENINFO, &mut vinfo) < 0 || ioctl(fd, FBIOGET_FSCREENINFO, &mut finfo) < 0 { return; }
    }
    if vinfo.bits_per_pixel != 32 {
        loop { thread::sleep(Duration::from_secs(1)); }
    }
    let map_size = finfo.smem_len as usize;
    let ptr = unsafe { mmap(std::ptr::null_mut(), map_size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0) };
    if ptr.is_null() || ptr as isize == -1 { return; }
    let stride = (finfo.line_length / 4) as usize;
    let cx = (vinfo.xres / 2) as usize;
    let cy = (vinfo.yres / 2) as usize;
    let buf = unsafe { std::slice::from_raw_parts_mut(ptr as *mut u32, map_size / 4) };
    buf.fill(0x0000_0000);
    draw_mm_logo(buf, stride, cx, cy.saturating_sub(25));
    let mut tick: usize = 0;
    loop {
        let dot_y = cy + 125;
        let start_x = cx.saturating_sub(40);
        for i in 0..5 {
            let color = if i == (tick % 5) { 0x00FF_FFFF } else { 0x0033_3333 };
            fill_rect(buf, stride, start_x + i * 20, dot_y, 8, 8, color);
        }
        tick = tick.wrapping_add(1);
        thread::sleep(Duration::from_millis(220));
    }
    #[allow(unreachable_code)]
    unsafe { munmap(ptr, map_size); }
}
