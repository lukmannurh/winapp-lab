// Native virtual capture for WinRun Lab.
//
// Replaces the ffmpeg x11grab pipe with one process that reads the Xvfb
// framebuffer through MIT-SHM. The X server writes each frame straight into
// this process, so a frame costs one server-side copy and no pipe, no second
// process, and no Python interpreter.
//
// Output schema matches services/vcapture.py: one JSON object per frame with
// frame, present_time_ms, item, dirty_rects, accumulated_frames and source.
//
// Exit codes: 0 done, 1 runtime failure, 2 bad usage, 3 MIT-SHM unavailable
// (the caller should fall back to the ffmpeg path).
use std::ffi::CString;
use std::io::Write;
use std::os::raw::{c_char, c_int, c_uint, c_ulong, c_void};
use std::time::{Duration, Instant};

type Display = c_void;
type Visual = c_void;
type XImage = c_void;

// XID and Drawable are unsigned long on every platform X11 supports here.
type Drawable = c_ulong;

// X11/extensions/XShm.h, XShmSegmentInfo. Field order and padding match the
// C struct on x86_64: 8, 4 (+4 pad), 8, 4 (+4 pad).
#[repr(C)]
struct XShmSegmentInfo {
    shmseg: c_ulong,
    shmid: c_int,
    shmaddr: *mut c_char,
    read_only: c_int,
}

#[repr(C)]
struct Timeval {
    tv_sec: i64,
    tv_usec: i64,
}

extern "C" {
    fn dlopen(file: *const c_char, flag: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    fn shmget(key: c_int, size: usize, flag: c_int) -> c_int;
    fn shmat(id: c_int, addr: *const c_void, flag: c_int) -> *mut c_void;
    fn shmctl(id: c_int, cmd: c_int, buf: *mut c_void) -> c_int;
    fn select(nfds: c_int, r: *mut u64, w: *mut u64, e: *mut u64, t: *mut Timeval) -> c_int;
    fn setpriority(which: c_int, who: c_int, prio: c_int) -> c_int;
}

const RTLD_NOW: c_int = 2;
const IPC_PRIVATE: c_int = 0;
const IPC_CREAT: c_int = 0o1000;
const IPC_RMID: c_int = 0;
const PRIO_PROCESS: c_int = 0;
const NICE_VALUE: c_int = 19;
const Z_PIXMAP: c_int = 2;
const ALL_PLANES: c_ulong = c_ulong::MAX;
const MAX_W: usize = 3840;
const MAX_H: usize = 2160;
const MAX_FRAMES: i64 = 600;
const MAX_FPS: i64 = 30;

struct Xlib {
    open_display: unsafe extern "C" fn(*const c_char) -> *mut Display,
    close_display: unsafe extern "C" fn(*mut Display) -> c_int,
    default_screen: unsafe extern "C" fn(*mut Display) -> c_int,
    default_visual: unsafe extern "C" fn(*mut Display, c_int) -> *mut Visual,
    default_depth: unsafe extern "C" fn(*mut Display, c_int) -> c_int,
    default_root: unsafe extern "C" fn(*mut Display) -> Drawable,
    shm_query: unsafe extern "C" fn(*mut Display) -> c_int,
    shm_create_image: unsafe extern "C" fn(
        *mut Display,
        *mut Visual,
        c_uint,
        c_int,
        *mut c_char,
        *mut XShmSegmentInfo,
        c_uint,
        c_uint,
    ) -> *mut XImage,
    shm_attach: unsafe extern "C" fn(*mut Display, *mut XShmSegmentInfo) -> c_int,
    shm_get_image:
        unsafe extern "C" fn(*mut Display, Drawable, *mut XImage, c_int, c_int, c_ulong) -> c_int,
    sync: unsafe extern "C" fn(*mut Display, c_int) -> c_int,
    get_geometry: unsafe extern "C" fn(
        *mut Display,
        Drawable,
        *mut c_ulong,
        *mut c_int,
        *mut c_int,
        *mut c_uint,
        *mut c_uint,
        *mut c_uint,
        *mut c_uint,
    ) -> c_int,
    free: unsafe extern "C" fn(*mut c_void) -> c_int,
    conn_number: unsafe extern "C" fn(*mut Display) -> c_int,
    query_tree: unsafe extern "C" fn(
        *mut Display,
        Drawable,
        *mut Drawable,
        *mut Drawable,
        *mut *mut Drawable,
        *mut c_uint,
    ) -> c_int,
    pending: unsafe extern "C" fn(*mut Display) -> c_int,
    next_event: unsafe extern "C" fn(*mut Display, *mut u8) -> c_int,
}

struct Damage {
    create: unsafe extern "C" fn(*mut Display, Drawable, c_int) -> c_ulong,
    subtract: unsafe extern "C" fn(*mut Display, c_ulong, c_ulong, c_ulong) -> c_int,
    query: unsafe extern "C" fn(*mut Display, *mut c_int, *mut c_int) -> c_int,
    composite_query: unsafe extern "C" fn(*mut Display, *mut c_int, *mut c_int) -> c_int,
    composite_redirect: unsafe extern "C" fn(*mut Display, Drawable, c_int),
}

impl Damage {
    // FFI signatures live in the Damage struct fields.
    #[allow(clippy::missing_transmute_annotations)]
    unsafe fn load() -> Option<Damage> {
        // Optional libraries: absence means no damage mode, not failure
        // of the fixed-rate path. dlopen directly so a missing library
        // returns None instead of exiting.
        let try_lib = |name: &str| -> *mut c_void {
            let c = CString::new(name).unwrap_or_default();
            dlopen(c.as_ptr(), RTLD_NOW)
        };
        let dmg = try_lib("libXdamage.so.1");
        let comp = try_lib("libXcomposite.so.1");
        if dmg.is_null() || comp.is_null() {
            return None;
        }
        Some(Damage {
            create: std::mem::transmute(symbol(dmg, "XDamageCreate")),
            subtract: std::mem::transmute(symbol(dmg, "XDamageSubtract")),
            query: std::mem::transmute(symbol(dmg, "XDamageQueryExtension")),
            composite_query: std::mem::transmute(symbol(comp, "XCompositeQueryExtension")),
            composite_redirect: std::mem::transmute(symbol(comp, "XCompositeRedirectWindow")),
        })
    }
}

unsafe fn symbol(handle: *mut c_void, name: &str) -> *mut c_void {
    let c = CString::new(name).unwrap_or_default();
    let p = dlsym(handle, c.as_ptr());
    if p.is_null() {
        eprintln!("wlab-capture: simbol {name} tidak ditemukan");
        std::process::exit(1);
    }
    p
}

unsafe fn open_lib(name: &str) -> *mut c_void {
    let c = CString::new(name).unwrap_or_default();
    let h = dlopen(c.as_ptr(), RTLD_NOW);
    if h.is_null() {
        eprintln!("wlab-capture: {name} tidak bisa dibuka");
        std::process::exit(3);
    }
    h
}

impl Xlib {
    // FFI signatures live in the Xlib struct fields.
    #[allow(clippy::missing_transmute_annotations)]
    unsafe fn load() -> Xlib {
        let x11 = open_lib("libX11.so.6");
        let xext = open_lib("libXext.so.6");
        Xlib {
            open_display: std::mem::transmute(symbol(x11, "XOpenDisplay")),
            close_display: std::mem::transmute(symbol(x11, "XCloseDisplay")),
            default_screen: std::mem::transmute(symbol(x11, "XDefaultScreen")),
            default_visual: std::mem::transmute(symbol(x11, "XDefaultVisual")),
            default_depth: std::mem::transmute(symbol(x11, "XDefaultDepth")),
            default_root: std::mem::transmute(symbol(x11, "XDefaultRootWindow")),
            conn_number: std::mem::transmute(symbol(x11, "XConnectionNumber")),
            query_tree: std::mem::transmute(symbol(x11, "XQueryTree")),
            pending: std::mem::transmute(symbol(x11, "XPending")),
            next_event: std::mem::transmute(symbol(x11, "XNextEvent")),
            sync: std::mem::transmute(symbol(x11, "XSync")),
            get_geometry: std::mem::transmute(symbol(x11, "XGetGeometry")),
            shm_query: std::mem::transmute(symbol(xext, "XShmQueryExtension")),
            shm_create_image: std::mem::transmute(symbol(xext, "XShmCreateImage")),
            shm_attach: std::mem::transmute(symbol(xext, "XShmAttach")),
            shm_get_image: std::mem::transmute(symbol(xext, "XShmGetImage")),
            free: std::mem::transmute(symbol(xext, "XFree")),
        }
    }
}

#[derive(Debug)]
struct Args {
    display: String,
    width: usize,
    height: usize,
    frames: i64,
    fps: i64,
    out: String,
    raw_frame: String,
    keep_alpha: bool,
    damage: bool,
}

const USAGE: &str = "pakai: wlab-capture [--display :99] [--size 1024x600] [--frames 30]\n\
                    \x20                  [--fps 10] [--out frames.jsonl] [--raw-frame FILE] [--keep-alpha] [--damage]";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2)
}

// --help and -h are requests, not errors. Print on stdout and exit 0, so a
// wrapper can show the text without treating the run as a failure.
fn wants_help(argv: &[String]) -> bool {
    argv.iter().any(|a| a == "--help" || a == "-h")
}

fn parse_args() -> Args {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if wants_help(&argv) {
        println!("{USAGE}");
        std::process::exit(0)
    }
    parse_args_from(&argv).unwrap_or_else(|msg| {
        eprintln!("{msg}");
        usage()
    })
}

// Pure parser. Returns the message that the caller prints before usage().
fn parse_args_from(argv: &[String]) -> Result<Args, String> {
    let mut display = String::from(":99");
    let mut size = String::from("1024x600");
    let mut frames: i64 = 30;
    let mut fps: i64 = 10;
    let mut out = String::from("-");
    let mut raw_frame = String::new();
    let mut keep_alpha = false;
    let mut damage = false;
    let mut i = 0;
    while i < argv.len() {
        let need = |i: usize| -> Result<String, String> {
            argv.get(i + 1)
                .cloned()
                .ok_or_else(|| format!("wlab-capture: nilai untuk {} tidak ada", argv[i]))
        };
        match argv[i].as_str() {
            "--display" => {
                display = need(i)?;
                i += 2;
            }
            "--size" => {
                size = need(i)?;
                i += 2;
            }
            "--frames" => {
                frames = need(i)?
                    .parse()
                    .map_err(|_| String::from("wlab-capture: --frames harus angka"))?;
                i += 2;
            }
            "--fps" => {
                fps = need(i)?
                    .parse()
                    .map_err(|_| String::from("wlab-capture: --fps harus angka"))?;
                i += 2;
            }
            "--out" => {
                out = need(i)?;
                i += 2;
            }
            "--raw-frame" => {
                raw_frame = need(i)?;
                i += 2;
            }
            "--keep-alpha" => {
                keep_alpha = true;
                i += 1;
            }
            "--damage" => {
                damage = true;
                i += 1;
            }
            other => return Err(format!("wlab-capture: argumen tidak dikenal: {other}")),
        }
    }
    let bad_display = !(display.starts_with(':')
        && display.len() > 1
        && display[1..]
            .split('.')
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())));
    if bad_display {
        return Err(String::from("wlab-capture: display harus :99"));
    }
    let parts: Vec<&str> = size.split('x').collect();
    let (width, height) = match parts.as_slice() {
        [a, b] => match (a.parse::<usize>(), b.parse::<usize>()) {
            (Ok(w), Ok(h)) => (w, h),
            _ => return Err(String::from("wlab-capture: size harus WxH")),
        },
        _ => return Err(String::from("wlab-capture: size harus WxH")),
    };
    if width == 0 || height == 0 || width > MAX_W || height > MAX_H {
        return Err(String::from("wlab-capture: size maksimum 3840x2160"));
    }
    if !(1..=MAX_FRAMES).contains(&frames) || !(1..=MAX_FPS).contains(&fps) {
        return Err(String::from("wlab-capture: frames 1..600, fps 1..30"));
    }
    Ok(Args {
        display,
        width,
        height,
        frames,
        fps,
        out,
        raw_frame,
        keep_alpha,
        damage,
    })
}

// Bounding box of changed pixels between two BGRA frames, or None when every
// pixel matches. Same result as dirty_rect() in services/vcapture.py.
fn dirty_rect(prev: Option<&[u8]>, cur: &[u8], w: usize, h: usize) -> Option<[i32; 4]> {
    // No previous frame: the whole item is dirty, same as vcapture.py.
    let Some(prev) = prev else {
        return Some([0, 0, w as i32, h as i32]);
    };
    if prev.len() != cur.len() {
        return Some([0, 0, w as i32, h as i32]);
    }
    if prev == cur {
        return None;
    }
    // Compare colour only. ffmpeg x11grab forces alpha 255 on every
    // pixel, so an alpha-only difference is invisible in that path too.
    // Masking alpha here removes the per-frame alpha fill pass over the
    // whole frame (4.2 MB read-modify-write at 1366x768) that the old
    // code ran before comparing. Alpha is filled only for a raw dump.
    fn px(row: &[u8], i: usize) -> u32 {
        u32::from_le_bytes([row[i], row[i + 1], row[i + 2], 0])
    }
    let stride = w * 4;
    let mut top: Option<usize> = None;
    let mut bottom = 0usize;
    let mut left = w;
    let mut right = 0usize;
    for y in 0..h {
        let a = &prev[y * stride..(y + 1) * stride];
        let b = &cur[y * stride..(y + 1) * stride];
        if a == b {
            continue;
        }
        let mut lo = 0usize;
        while lo + 4 <= stride && px(a, lo) == px(b, lo) {
            lo += 4;
        }
        if lo >= stride {
            continue;
        }
        if top.is_none() {
            top = Some(y);
        }
        bottom = y;
        let mut hi = stride;
        while hi >= lo + 4 && px(a, hi - 4) == px(b, hi - 4) {
            hi -= 4;
        }
        left = left.min(lo / 4);
        right = right.max(hi / 4);
    }
    top.map(|t| {
        [
            left as i32,
            t as i32,
            (right - left) as i32,
            (bottom - t + 1) as i32,
        ]
    })
}

fn wait_readable(fd: c_int, ms: i64) -> bool {
    let mut set = [0u64; 16];
    let slot = (fd / 64) as usize;
    if slot >= set.len() {
        std::thread::sleep(Duration::from_millis(ms as u64));
        return true;
    }
    set[slot] |= 1u64 << (fd % 64);
    let mut tv = Timeval {
        tv_sec: ms / 1000,
        tv_usec: (ms % 1000) * 1000,
    };
    let rc = unsafe {
        select(
            fd + 1,
            set.as_mut_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut tv,
        )
    };
    rc > 0
}

fn main() {
    let a = parse_args();
    unsafe {
        // Normal priority by default, same rule as winrun. WINAPP_NICE=19
        // opts into polite mode on a shared machine.
        if std::env::var_os("WINAPP_NICE").is_some() {
            setpriority(PRIO_PROCESS, 0, NICE_VALUE);
        }
        let x = Xlib::load();
        let name = CString::new(a.display.clone()).unwrap_or_default();
        let dpy = (x.open_display)(name.as_ptr());
        if dpy.is_null() {
            eprintln!("wlab-capture: display {} tidak bisa dibuka", a.display);
            std::process::exit(1);
        }
        if (x.shm_query)(dpy) == 0 {
            eprintln!("wlab-capture: MIT-SHM tidak tersedia; pakai jalur ffmpeg");
            (x.close_display)(dpy);
            std::process::exit(3);
        }
        let screen = (x.default_screen)(dpy);
        let depth = (x.default_depth)(dpy, screen) as c_uint;
        if depth != 24 && depth != 32 {
            eprintln!("wlab-capture: kedalaman visual {depth} bit tidak didukung");
            (x.close_display)(dpy);
            std::process::exit(3);
        }
        let visual = (x.default_visual)(dpy, screen);
        let root = (x.default_root)(dpy);
        // XShmGetImage fails with BadMatch when the image is larger than the
        // drawable, and Xlib then kills the process through its error handler.
        // Check the screen first so the caller gets a plain exit code.
        let (mut rw, mut rh, mut rroot) = (0 as c_uint, 0 as c_uint, 0 as c_ulong);
        let (mut gx, mut gy, mut gb, mut gd) = (0 as c_int, 0 as c_int, 0 as c_uint, 0 as c_uint);
        if (x.get_geometry)(
            dpy, root, &mut rroot, &mut gx, &mut gy, &mut rw, &mut rh, &mut gb, &mut gd,
        ) == 0
        {
            eprintln!("wlab-capture: geometri layar tidak terbaca");
            (x.close_display)(dpy);
            std::process::exit(1);
        }
        if a.width > rw as usize || a.height > rh as usize {
            eprintln!(
                "wlab-capture: ukuran {}x{} lebih besar dari layar {}x{}; pakai jalur ffmpeg",
                a.width, a.height, rw, rh
            );
            (x.close_display)(dpy);
            std::process::exit(4);
        }
        let nbytes = a.width * a.height * 4;
        let shmid = shmget(IPC_PRIVATE, nbytes, IPC_CREAT | 0o600);
        if shmid < 0 {
            eprintln!("wlab-capture: shmget gagal untuk {nbytes} byte");
            (x.close_display)(dpy);
            std::process::exit(1);
        }
        let addr = shmat(shmid, std::ptr::null(), 0) as *mut c_char;
        if addr.is_null() || addr as isize == -1 {
            eprintln!("wlab-capture: shmat gagal");
            shmctl(shmid, IPC_RMID, std::ptr::null_mut());
            (x.close_display)(dpy);
            std::process::exit(1);
        }
        let mut seg = XShmSegmentInfo {
            shmseg: 0,
            shmid,
            shmaddr: addr,
            read_only: 0,
        };
        let img = (x.shm_create_image)(
            dpy,
            visual,
            depth,
            Z_PIXMAP,
            addr,
            &mut seg,
            a.width as c_uint,
            a.height as c_uint,
        );
        if img.is_null() {
            eprintln!("wlab-capture: XShmCreateImage gagal");
            std::process::exit(1);
        }
        if (x.shm_attach)(dpy, &mut seg) == 0 {
            eprintln!("wlab-capture: XShmAttach gagal");
            std::process::exit(1);
        }
        (x.sync)(dpy, 0);
        wait_readable((x.conn_number)(dpy), 50);

        // Optional damage mode (issue 2): wait for XDamage events on the
        // largest app window instead of capturing at a fixed rate. Root
        // damage does not report child drawing, so the app window is
        // redirected with Composite and damaged directly. A one second
        // heartbeat frame keeps output flowing on a static screen.
        // Default off; any setup failure exits 5 and changes nothing.
        let mut damage_ctx: Option<(Damage, c_ulong)> = None;
        if a.damage {
            let Some(dmg) = Damage::load() else {
                eprintln!("wlab-capture: libXdamage/libXcomposite tidak ada");
                std::process::exit(5);
            };
            let (mut ev, mut er) = (0 as c_int, 0 as c_int);
            if (dmg.query)(dpy, &mut ev, &mut er) == 0
                || (dmg.composite_query)(dpy, &mut ev, &mut er) == 0
            {
                eprintln!("wlab-capture: ekstensi Damage/Composite tidak ada");
                std::process::exit(5);
            }
            let (mut rroot, mut parent, mut kids, mut nkids) = (
                0 as Drawable,
                0 as Drawable,
                std::ptr::null_mut(),
                0 as c_uint,
            );
            if (x.query_tree)(dpy, root, &mut rroot, &mut parent, &mut kids, &mut nkids) == 0
                || nkids == 0
            {
                eprintln!("wlab-capture: tidak ada jendela aplikasi untuk damage");
                std::process::exit(5);
            }
            let kid_slice = std::slice::from_raw_parts(kids, nkids as usize);
            let mut best: Drawable = 0;
            let mut best_area: u64 = 0;
            for &kid in kid_slice {
                let (mut gr, mut gx2, mut gy2, mut gw, mut gh, mut gb2, mut gd2) = (
                    0 as c_ulong,
                    0 as c_int,
                    0 as c_int,
                    0 as c_uint,
                    0 as c_uint,
                    0 as c_uint,
                    0 as c_uint,
                );
                if (x.get_geometry)(
                    dpy, kid, &mut gr, &mut gx2, &mut gy2, &mut gw, &mut gh, &mut gb2, &mut gd2,
                ) != 0
                {
                    let area = gw as u64 * gh as u64;
                    if area > best_area {
                        best_area = area;
                        best = kid;
                    }
                }
            }
            (x.free)(kids as *mut c_void);
            if best == 0 {
                eprintln!("wlab-capture: jendela aplikasi tidak ditemukan");
                std::process::exit(5);
            }
            // CompositeRedirectAutomatic = 0.
            (dmg.composite_redirect)(dpy, best, 0);
            // XDamageReportRawRectangles = 0.
            let dmg_id = (dmg.create)(dpy, best, 0);
            (x.sync)(dpy, 0);
            damage_ctx = Some((dmg, dmg_id));
        }

        let cur_buf = std::slice::from_raw_parts_mut(addr as *mut u8, nbytes);
        let mut prev: Vec<u8> = Vec::new();
        let mut sink: Box<dyn Write> = if a.out == "-" {
            Box::new(std::io::BufWriter::new(std::io::stdout()))
        } else {
            match std::fs::File::create(&a.out) {
                Ok(f) => Box::new(std::io::BufWriter::new(f)),
                Err(e) => {
                    eprintln!("wlab-capture: tidak bisa menulis {}: {e}", a.out);
                    std::process::exit(1);
                }
            }
        };
        let period = Duration::from_nanos(1_000_000_000 / a.fps as u64);
        let flush_each = a.out == "-";
        let start = Instant::now();
        let mut next = start;
        let mut changed = 0i64;
        let mut dumped = false;

        for i in 0..a.frames {
            if i > 0 {
                if let Some((dmg, dmg_id)) = &damage_ctx {
                    // Wait for a damage event, heartbeat after 1 s.
                    let deadline = Instant::now() + Duration::from_secs(1);
                    loop {
                        let mut got = false;
                        while (x.pending)(dpy) > 0 {
                            let mut evbuf = [0u8; 192];
                            (x.next_event)(dpy, evbuf.as_mut_ptr());
                            got = true;
                        }
                        if got {
                            (dmg.subtract)(dpy, *dmg_id, 0, 0);
                            break;
                        }
                        if Instant::now() >= deadline {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
            }
            if (x.shm_get_image)(dpy, root, img, 0, 0, ALL_PLANES) == 0 {
                eprintln!("wlab-capture: XShmGetImage gagal pada bingkai {i}");
                break;
            }
            if !dumped && !a.raw_frame.is_empty() {
                if !a.keep_alpha {
                    // ffmpeg x11grab writes alpha 255 for every pixel.
                    // Xvfb leaves the alpha byte at 0. Fill it for the
                    // raw dump so both paths emit the same bytes. This
                    // runs once, not per frame: dirty_rect masks alpha.
                    for px in cur_buf.as_chunks_mut::<4>().0 {
                        px[3] = 255;
                    }
                }
                if let Err(e) = std::fs::write(&a.raw_frame, &cur_buf[..]) {
                    eprintln!(
                        "wlab-capture: raw frame {} tidak bisa ditulis: {e}",
                        a.raw_frame
                    );
                }
                dumped = true;
            }
            let prev_ref = if prev.is_empty() {
                None
            } else {
                Some(prev.as_slice())
            };
            let rect = dirty_rect(prev_ref, cur_buf, a.width, a.height);
            if rect.is_some() {
                changed += 1;
            }
            let present = start.elapsed().as_millis();
            let head = format!(
                "{{\"frame\": {i}, \"present_time_ms\": {present}, \"item\": {{\"width\": {}, \"height\": {}}}, \"dirty_rects\": ",
                a.width, a.height
            );
            let tail = format!(
                ", \"accumulated_frames\": {}, \"source\": \"virtual-xvfb\"}}\n",
                if rect.is_some() { 1 } else { 0 }
            );
            let wrote = match rect {
                Some(r) => write!(
                    sink,
                    "{head}[[{}, {}, {}, {}]]{tail}",
                    r[0], r[1], r[2], r[3]
                ),
                None => write!(sink, "{head}[]{tail}"),
            };
            if wrote.is_err() {
                break;
            }
            if flush_each && sink.flush().is_err() {
                break;
            }
            // Keep the reference frame in sync only where it changed. A full
            // copy every frame was 4.2 MB at 1366x768 even when nothing moved.
            match rect {
                None => {}
                Some(r) => {
                    if prev.len() != cur_buf.len() {
                        prev.clear();
                        prev.extend_from_slice(cur_buf);
                    } else {
                        let stride = a.width * 4;
                        let x0 = r[0] as usize * 4;
                        let x1 = (r[0] + r[2]) as usize * 4;
                        let y0 = r[1] as usize;
                        let y1 = r[1] as usize + r[3] as usize;
                        for y in y0..y1 {
                            let s = y * stride + x0;
                            let e = y * stride + x1;
                            prev[s..e].copy_from_slice(&cur_buf[s..e]);
                        }
                    }
                }
            }
            next += period;
            let now = Instant::now();
            if next > now {
                std::thread::sleep(next - now);
            }
        }

        if sink.flush().is_err() {
            eprintln!("wlab-capture: keluaran tidak bisa di-flush");
        }

        (x.sync)(dpy, 0);
        (x.free)(img);
        shmctl(shmid, IPC_RMID, std::ptr::null_mut());
        (x.close_display)(dpy);
        eprintln!(
            "wlab-capture {} frames, {} changed, {}x{} virtual, MIT-SHM, not DXGI or WGC",
            a.frames, changed, a.width, a.height
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn help_flags_are_requests() {
        assert!(wants_help(&["--help".to_string()]));
        assert!(wants_help(&["-h".to_string()]));
        assert!(wants_help(&[
            "--frames".to_string(),
            "5".to_string(),
            "--help".to_string()
        ]));
        assert!(!wants_help(&[]));
        assert!(!wants_help(&["--display".to_string(), ":98".to_string()]));
    }

    #[test]
    fn usage_text_names_every_flag() {
        for flag in [
            "--display",
            "--size",
            "--frames",
            "--fps",
            "--out",
            "--raw-frame",
        ] {
            assert!(USAGE.contains(flag), "usage misses {flag}");
        }
    }

    #[test]
    fn defaults_match_the_documented_usage() {
        let a = parse_args_from(&[]).expect("empty argv is valid");
        assert_eq!(a.display, ":99");
        assert_eq!((a.width, a.height), (1024, 600));
        assert_eq!((a.frames, a.fps), (30, 10));
        assert_eq!(a.out, "-");
        assert!(a.raw_frame.is_empty());
        assert!(!a.keep_alpha);
        assert!(!a.damage);
    }

    #[test]
    fn every_flag_reaches_the_struct() {
        let a = parse_args_from(&argv(&[
            "--display",
            ":1.0",
            "--size",
            "1366x768",
            "--frames",
            "600",
            "--fps",
            "30",
            "--out",
            "/tmp/o.jsonl",
            "--raw-frame",
            "/tmp/r.rgba",
            "--keep-alpha",
            "--damage",
        ]))
        .expect("valid argv");
        assert_eq!(a.display, ":1.0");
        assert_eq!((a.width, a.height), (1366, 768));
        assert_eq!((a.frames, a.fps), (600, 30));
        assert_eq!(a.out, "/tmp/o.jsonl");
        assert_eq!(a.raw_frame, "/tmp/r.rgba");
        assert!(a.keep_alpha);
        assert!(a.damage);
    }

    #[test]
    fn size_limits_and_zero_are_rejected() {
        for size in [
            "1366",
            "0x10",
            "1366x0",
            "3840x2161",
            "3841x2160",
            "axb",
            "1366x768x1",
        ] {
            let e = parse_args_from(&argv(&["--size", size])).unwrap_err();
            assert!(e.contains("size"), "{size} gave {e}");
        }
        assert!(parse_args_from(&argv(&["--size", "3840x2160"])).is_ok());
    }

    #[test]
    fn frame_and_fps_ranges_are_enforced() {
        for bad in [
            ["--frames", "0"],
            ["--frames", "601"],
            ["--fps", "0"],
            ["--fps", "31"],
        ] {
            let e = parse_args_from(&argv(&bad)).unwrap_err();
            assert_eq!(e, "wlab-capture: frames 1..600, fps 1..30");
        }
        assert!(parse_args_from(&argv(&["--frames", "600", "--fps", "30"])).is_ok());
    }

    #[test]
    fn display_must_be_a_local_display_number() {
        for bad in ["99", ":", ":abc", ":1.", ":.0"] {
            let e = parse_args_from(&argv(&["--display", bad])).unwrap_err();
            assert_eq!(e, "wlab-capture: display harus :99");
        }
        assert!(parse_args_from(&argv(&["--display", ":0"])).is_ok());
    }

    #[test]
    fn missing_value_and_unknown_flag_are_named() {
        assert_eq!(
            parse_args_from(&argv(&["--size"])).unwrap_err(),
            "wlab-capture: nilai untuk --size tidak ada"
        );
        assert_eq!(
            parse_args_from(&argv(&["--nope"])).unwrap_err(),
            "wlab-capture: argumen tidak dikenal: --nope"
        );
        assert_eq!(
            parse_args_from(&argv(&["--frames", "x"])).unwrap_err(),
            "wlab-capture: --frames harus angka"
        );
    }

    #[test]
    fn first_frame_is_fully_dirty() {
        let cur = vec![0u8; 4 * 4 * 4];
        assert_eq!(dirty_rect(None, &cur, 4, 4), Some([0, 0, 4, 4]));
    }

    #[test]
    fn alpha_only_difference_has_no_dirty_rect() {
        // ffmpeg forces alpha 255, so alpha alone never shows as dirty.
        let prev = vec![10u8, 20, 30, 0, 40, 50, 60, 0];
        let cur = vec![10u8, 20, 30, 255, 40, 50, 60, 255];
        assert_eq!(dirty_rect(Some(&prev), &cur, 2, 1), None);
        let cur2 = vec![10u8, 20, 31, 255, 40, 50, 60, 255];
        assert_eq!(dirty_rect(Some(&prev), &cur2, 2, 1), Some([0, 0, 1, 1]));
    }

    #[test]
    fn identical_frames_have_no_dirty_rect() {
        let cur = vec![7u8; 4 * 4 * 4];
        assert_eq!(dirty_rect(Some(&cur.clone()), &cur, 4, 4), None);
    }

    #[test]
    fn a_single_changed_pixel_gives_a_one_pixel_box() {
        let prev = vec![0u8; 8 * 8 * 4];
        let mut cur = prev.clone();
        let (x, y) = (3usize, 5usize);
        cur[(y * 8 + x) * 4] = 255;
        assert_eq!(dirty_rect(Some(&prev), &cur, 8, 8), Some([3, 5, 1, 1]));
    }

    #[test]
    fn two_corner_changes_span_both() {
        let prev = vec![0u8; 8 * 8 * 4];
        let mut cur = prev.clone();
        cur[(8 + 1) * 4] = 1;
        cur[(6 * 8 + 6) * 4] = 1;
        assert_eq!(dirty_rect(Some(&prev), &cur, 8, 8), Some([1, 1, 6, 6]));
    }

    #[test]
    fn a_size_change_counts_as_fully_dirty() {
        let prev = vec![0u8; 4 * 4 * 4];
        let cur = vec![0u8; 4 * 5 * 4];
        assert_eq!(dirty_rect(Some(&prev), &cur, 4, 4), Some([0, 0, 4, 4]));
    }
}
