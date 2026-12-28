// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-blkdiscard engine — a faithful port of util-linux 2.41.3
//! `sys-utils/blkdiscard.c`.
//!
//! Opens a block device, validates sector alignment, probes for
//! existing signatures via libblkid (dlopen'd, same entry points the
//! C tool links), then issues BLKDISCARD / BLKZEROOUT / BLKSECDISCARD
//! ioctls in `--step`-sized iterations.
//!
//! `unsafe` is used for the dlopen/dlsym FFI, ioctls and libc stdio —
//! no safe-std equivalent exists.

#![warn(missing_docs)]

use std::ffi::{CStr, CString};
use std::sync::OnceLock;

// ------------------------------------------------------------------
// diagnostics
// ------------------------------------------------------------------

static PROG: OnceLock<String> = OnceLock::new();
static QUIET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Set the program name used in diagnostics.
pub fn set_prog(name: &str) {
    let _ = PROG.set(name.to_string());
}

fn prog() -> &'static str {
    PROG.get().map(String::as_str).unwrap_or("blkdiscard")
}

/// Set the `-q/--quiet` flag (suppresses signature warnings).
pub fn set_quiet(q: bool) {
    QUIET.store(q, std::sync::atomic::Ordering::SeqCst);
}

fn quiet() -> bool {
    QUIET.load(std::sync::atomic::Ordering::SeqCst)
}

/// Write bytes to the real glibc `stdout` FILE.
pub fn stdout_write_bytes(b: &[u8]) {
    if b.is_empty() {
        return;
    }
    // SAFETY: stdout is a valid FILE*; fwrite on a plain buffer.
    unsafe {
        libc::fwrite(b.as_ptr() as *const libc::c_void, 1, b.len(), stdout);
    }
}

/// Write a string to stdout.
pub fn stdout_write(s: &str) {
    stdout_write_bytes(s.as_bytes());
}

extern "C" {
    /// The real glibc `stdout` global.
    static stdout: *mut libc::FILE;
}

/// Write bytes to stderr without panicking.
pub fn stderr_write_bytes(s: &[u8]) {
    use std::io::Write;
    let mut e = std::io::stderr().lock();
    let _ = e.write_all(s);
    let _ = e.flush();
}

/// Write a line to stderr without panicking.
pub fn stderr_write(s: &str) {
    stderr_write_bytes(s.as_bytes());
}

/// `warnx`: `<prog>: <msg>`.
pub fn warnx(msg: &str) {
    stderr_write(&format!("{}: {}\n", prog(), msg));
}

/// `warn`: `<prog>: <msg>: <strerror(errno)>`.
pub fn warn_errno(msg: &str, errno: i32) {
    stderr_write(&format!("{}: {}: {}\n", prog(), msg, errno_str(errno)));
}

/// `err`: `<prog>: <msg>: <strerror(errno)>` then exit `code`.
pub fn err_errno(code: i32, msg: &str, errno: i32) -> ! {
    warn_errno(msg, errno);
    std::process::exit(code);
}

/// `errx`: `<prog>: <msg>` then exit `code`.
pub fn errx(code: i32, msg: &str) -> ! {
    stderr_write(&format!("{}: {}\n", prog(), msg));
    std::process::exit(code);
}

/// `errtryhelp`: diagnostic + Try-line then exit `code`.
pub fn errtryhelp(code: i32, msg: &str) -> ! {
    stderr_write(&format!("{}: {}\n", prog(), msg));
    stderr_write(&format!("Try '{} --help' for more information.\n", prog()));
    std::process::exit(code);
}

/// `strerror(3)` text.
pub fn errno_str(e: i32) -> String {
    // SAFETY: strerror returns a pointer to a static/thread-local
    // buffer; contents are copied out immediately.
    unsafe {
        let p = libc::strerror(e);
        if p.is_null() {
            String::new()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

fn errno_now() -> i32 {
    // SAFETY: thread-local errno.
    unsafe { *libc::__errno_location() }
}

/// Flush stdout; `Err(errno)` on pending write error (`close_stdout`).
pub fn flush_stdout() -> Result<(), i32> {
    // SAFETY: stdout is a valid FILE* for the process lifetime.
    unsafe {
        if libc::ferror(stdout) != 0 {
            return Err(errno_now());
        }
        libc::fflush(stdout);
        if libc::ferror(stdout) != 0 {
            return Err(errno_now());
        }
    }
    Ok(())
}

/// `close_stdout_atexit` behaviour.
pub fn close_stdout_or_exit(code: i32) -> ! {
    if let Err(e) = flush_stdout() {
        if e == 0 {
            errx(1, "write error");
        } else {
            err_errno(1, "write error", e);
        }
    }
    std::process::exit(code);
}

/// Apply the locale from the environment.
pub fn init() {
    // SAFETY: setlocale is a plain libc call.
    unsafe {
        libc::setlocale(libc::LC_ALL, c"".as_ptr());
    }
}

// ------------------------------------------------------------------
// ul_parse_size port (for -l/-o/-p) — errno-reporting variant
// ------------------------------------------------------------------

const EINVAL: i32 = libc::EINVAL;
const ERANGE: i32 = libc::ERANGE;

fn digit_val(c: u8) -> Option<u32> {
    match c {
        b'0'..=b'9' => Some((c - b'0') as u32),
        b'a'..=b'f' => Some((c - b'a' + 10) as u32),
        b'A'..=b'F' => Some((c - b'A' + 10) as u32),
        _ => None,
    }
}

fn strtoumax_base0(s: &[u8], start: usize) -> Result<(u64, usize), i32> {
    let mut i = start;
    while i < s.len() && is_space_c(s[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        neg = s[i] == b'-';
        i += 1;
    }
    let (base, mut j): (u32, usize) = if i + 1 < s.len() && s[i] == b'0' {
        if matches!(s[i + 1], b'x' | b'X') {
            let mut k = i + 2;
            let mut any = false;
            while k < s.len() && digit_val(s[k]).is_some() {
                any = true;
                k += 1;
            }
            if any {
                (16, i + 2)
            } else {
                (8, i)
            }
        } else {
            (8, i)
        }
    } else {
        (10, i)
    };
    let _ = base;
    let mut val: u64 = 0;
    let mut any = false;
    let mut overflow = false;
    while j < s.len() {
        let d = match digit_val(s[j]) {
            Some(d) if d < base => d,
            _ => break,
        };
        any = true;
        match val
            .checked_mul(base as u64)
            .and_then(|v| v.checked_add(d as u64))
        {
            Some(v) => val = v,
            None => overflow = true,
        }
        j += 1;
    }
    if !any {
        return Ok((0, start));
    }
    if overflow {
        return Err(ERANGE);
    }
    if neg {
        val = val.wrapping_neg();
    }
    Ok((val, j))
}

fn do_scale_by_power(x: &mut u64, base: u64, power: u32) -> Result<(), i32> {
    for _ in 0..power {
        if u64::MAX / base < *x {
            return Err(ERANGE);
        }
        *x *= base;
    }
    Ok(())
}

/// `ul_parse_size` — returns Ok(value) or Err(errno).
pub fn parse_size(s: &str) -> Result<u64, i32> {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && is_space_c(b[i]) {
        i += 1;
    }
    let t = &s[i..];
    if t.starts_with('-') {
        return Err(EINVAL);
    }
    let s_bytes = s.as_bytes();
    let (mut x, mut p) = strtoumax_base0(s_bytes, 0)?;
    if p == 0 {
        return Err(EINVAL);
    }
    if p >= s_bytes.len() {
        return Ok(x);
    }

    let suf = b"KMGTPEZY";
    let suf2 = b"kmgtpezy";
    let mut frac: u64 = 0;
    let mut frac_zeros = 0usize;
    let mut base: u64 = 1024;
    let mut rc: i32 = 0;

    loop {
        let p1 = s_bytes.get(p + 1).copied();
        let p2 = s_bytes.get(p + 2).copied();
        let p3 = s_bytes.get(p + 3).copied();
        if p1 == Some(b'i') && matches!(p2, Some(b'B') | Some(b'b')) && p3.is_none() {
            base = 1024;
        } else if matches!(p1, Some(b'B') | Some(b'b')) && p2.is_none() {
            base = 1000;
        } else if p1.is_some() {
            if frac == 0 && s_bytes[p] == b'.' {
                let mut f = p + 1;
                while f < s_bytes.len() && s_bytes[f] == b'0' {
                    frac_zeros += 1;
                    f += 1;
                }
                if f < s_bytes.len() && s_bytes[f].is_ascii_digit() {
                    let (fv, fe) = strtoumax_base0(s_bytes, f)?;
                    frac = fv;
                    f = fe;
                    p = f;
                } else {
                    p = f;
                }
                if frac != 0 && (p >= s_bytes.len()) {
                    return Err(EINVAL);
                }
                continue;
            }
            return Err(EINVAL);
        }
        let c = s_bytes[p];
        let pwr = suf
            .iter()
            .position(|&k| k == c)
            .or_else(|| suf2.iter().position(|&k| k == c));
        match pwr {
            Some(pos) => {
                let pwr = pos as u32 + 1;
                if let Err(e) = do_scale_by_power(&mut x, base, pwr) {
                    rc = e;
                }
                if frac != 0 && pwr != 0 {
                    let mut frac_base: u64 = 1;
                    let _ = do_scale_by_power(&mut frac_base, base, pwr);
                    let mut frac_div: u64 = 10;
                    let mut frac_poz: u64 = 1;
                    while frac_div < frac {
                        if frac_div <= u64::MAX / 10 {
                            frac_div *= 10;
                        } else {
                            frac /= 10;
                        }
                    }
                    for _ in 0..frac_zeros {
                        if frac_div <= u64::MAX / 10 {
                            frac_div *= 10;
                        } else {
                            frac /= 10;
                        }
                    }
                    loop {
                        let seg = frac % 10;
                        let seg_div = frac_div / frac_poz;
                        frac /= 10;
                        frac_poz = frac_poz.wrapping_mul(10);
                        if seg != 0 && seg_div / seg != 0 {
                            x = x.wrapping_add(frac_base / (seg_div / seg));
                        }
                        if frac == 0 {
                            break;
                        }
                    }
                }
                if rc != 0 {
                    return Err(rc);
                }
                return Ok(x);
            }
            None => return Err(EINVAL),
        }
    }
}

/// `strtosize_or_err(optarg, msg)`.
pub fn strtosize_or_err(s: &str, msg: &str) -> u64 {
    match parse_size(s) {
        Ok(v) => v,
        Err(e) => {
            let m = format!("{}: '{}'", msg, s);
            if e != 0 {
                err_errno(1, &m, e);
            } else {
                errx(1, &m);
            }
        }
    }
}

/// C `isspace` (C locale).
pub fn is_space_c(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

// ------------------------------------------------------------------
// libblkid probe (dlopen/dlsym — same entry points as the C tool)
// ------------------------------------------------------------------

struct Blkid {
    new_probe: unsafe extern "C" fn() -> *mut libc::c_void,
    free_probe: unsafe extern "C" fn(*mut libc::c_void),
    set_device: unsafe extern "C" fn(*mut libc::c_void, libc::c_int, u64, u64) -> libc::c_int,
    enable_superblocks: unsafe extern "C" fn(*mut libc::c_void, libc::c_int) -> libc::c_int,
    enable_partitions: unsafe extern "C" fn(*mut libc::c_void, libc::c_int) -> libc::c_int,
    do_fullprobe: unsafe extern "C" fn(*mut libc::c_void) -> libc::c_int,
    lookup_value: unsafe extern "C" fn(
        *mut libc::c_void,
        *const libc::c_char,
        *mut *const libc::c_char,
        *mut libc::c_ulong,
    ) -> libc::c_int,
}

fn blkid() -> Option<&'static Blkid> {
    static FNS: OnceLock<Option<Blkid>> = OnceLock::new();
    FNS.get_or_init(|| unsafe {
        let lib = CString::new("libblkid.so.1").unwrap();
        let h = libc::dlopen(lib.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL);
        if h.is_null() {
            return None;
        }
        macro_rules! sym {
            ($n:literal, $t:ty) => {{
                let p = libc::dlsym(h, concat!($n, "\0").as_ptr() as *const libc::c_char);
                if p.is_null() {
                    return None;
                }
                std::mem::transmute::<*mut libc::c_void, $t>(p)
            }};
        }
        Some(Blkid {
            new_probe: sym!(
                "blkid_new_probe",
                unsafe extern "C" fn() -> *mut libc::c_void
            ),
            free_probe: sym!("blkid_free_probe", unsafe extern "C" fn(*mut libc::c_void)),
            set_device: sym!(
                "blkid_probe_set_device",
                unsafe extern "C" fn(*mut libc::c_void, libc::c_int, u64, u64) -> libc::c_int
            ),
            enable_superblocks: sym!(
                "blkid_probe_enable_superblocks",
                unsafe extern "C" fn(*mut libc::c_void, libc::c_int) -> libc::c_int
            ),
            enable_partitions: sym!(
                "blkid_probe_enable_partitions",
                unsafe extern "C" fn(*mut libc::c_void, libc::c_int) -> libc::c_int
            ),
            do_fullprobe: sym!(
                "blkid_do_fullprobe",
                unsafe extern "C" fn(*mut libc::c_void) -> libc::c_int
            ),
            lookup_value: sym!(
                "blkid_probe_lookup_value",
                unsafe extern "C" fn(
                    *mut libc::c_void,
                    *const libc::c_char,
                    *mut *const libc::c_char,
                    *mut libc::c_ulong,
                ) -> libc::c_int
            ),
        })
    })
    .as_ref()
}

/// `probe_device(fd, path)`: 0 signature found, 1 none, <0 error.
fn probe_device(fd: i32, path: &str) -> i32 {
    let Some(b) = blkid() else {
        return -1;
    };
    // SAFETY: same call sequence as libblkid's blkid probe API.
    unsafe {
        let pr = (b.new_probe)();
        if pr.is_null() || (b.set_device)(pr, fd, 0, 0) != 0 {
            if !pr.is_null() {
                (b.free_probe)(pr);
            }
            return -1;
        }
        (b.enable_superblocks)(pr, 1);
        (b.enable_partitions)(pr, 1);
        let ret = (b.do_fullprobe)(pr);
        if ret == 0 && !quiet() {
            let mut val: *const libc::c_char = std::ptr::null();
            let mut len: libc::c_ulong = 0;
            let tname = c"TYPE";
            let pname = c"PTTYPE";
            if (b.lookup_value)(pr, tname.as_ptr(), &mut val, &mut len) == 0 {
                let t = if val.is_null() {
                    "?".to_string()
                } else {
                    CStr::from_ptr(val).to_string_lossy().into_owned()
                };
                warnx(&format!("{} contains existing file system ({}).", path, t));
            } else {
                val = std::ptr::null();
                len = 0;
                if (b.lookup_value)(pr, pname.as_ptr(), &mut val, &mut len) == 0 {
                    let t = if val.is_null() {
                        "?".to_string()
                    } else {
                        CStr::from_ptr(val).to_string_lossy().into_owned()
                    };
                    warnx(&format!("{} contains existing partition ({}).", path, t));
                } else {
                    warnx(&format!("{} contains existing signature.", path));
                }
            }
        }
        (b.free_probe)(pr);
        ret
    }
}

// ------------------------------------------------------------------
// ioctl numbers (linux/fs.h)
// ------------------------------------------------------------------

const BLKSSZGET: libc::c_ulong = 0x1268; // _IO(0x12,104)
const BLKGETSIZE64: libc::c_ulong = 0x8008_1272; // _IOR(0x12,114,8)
const BLKDISCARD: libc::c_ulong = 0x1277; // _IO(0x12,119)
const BLKSECDISCARD: libc::c_ulong = 0x127d; // _IO(0x12,125)
const BLKZEROOUT: libc::c_ulong = 0x127f; // _IO(0x12,127)

/// Action selector (`enum { ACT_DISCARD, ACT_ZEROOUT, ACT_SECURE }`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    /// BLKDISCARD (default).
    Discard,
    /// BLKZEROOUT.
    Zeroout,
    /// BLKSECDISCARD.
    Secure,
}

impl Act {
    fn name(self) -> &'static str {
        match self {
            Act::Discard => "BLKDISCARD",
            Act::Zeroout => "BLKZEROOUT",
            Act::Secure => "BLKSECDISCARD",
        }
    }
    fn ioctl(self) -> libc::c_ulong {
        match self {
            Act::Discard => BLKDISCARD,
            Act::Zeroout => BLKZEROOUT,
            Act::Secure => BLKSECDISCARD,
        }
    }
}

/// `print_stats`.
fn print_stats(act: Act, path: &str, stats: [u64; 2]) {
    match act {
        Act::Zeroout => stdout_write(&format!(
            "{}: Zero-filled {} bytes from the offset {}\n",
            path, stats[1], stats[0]
        )),
        _ => stdout_write(&format!(
            "{}: Discarded {} bytes from the offset {}\n",
            path, stats[1], stats[0]
        )),
    }
}

/// `err_on_ioctl`: EOPNOTSUPP -> exit 2, else exit 1.
fn err_on_ioctl(ioctlname: &str, path: &str) -> ! {
    let e = errno_now();
    let code = if e == libc::EOPNOTSUPP { 2 } else { 1 };
    err_errno(code, &format!("{}: {} ioctl failed", ioctlname, path), e);
}

/// Post-getopt main flow.  Returns the exit code.
pub fn run(
    path: &[u8],
    force: bool,
    verbose: bool,
    act: Act,
    offset: u64,
    length: u64,
    step: u64,
) -> i32 {
    let path_s = String::from_utf8_lossy(path).into_owned();

    // fd = open(path, O_RDWR | (force ? 0 : O_EXCL))
    let flags = libc::O_RDWR | if force { 0 } else { libc::O_EXCL };
    // SAFETY: plain open(2).
    let fd = unsafe { libc::open(CString::new(path).unwrap_or_default().as_ptr(), flags) };
    if fd < 0 {
        err_errno(1, &format!("cannot open {}", path_s), errno_now());
    }

    // fstat + S_ISBLK
    let mut sb: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: valid stat buffer.
    if unsafe { libc::fstat(fd, &mut sb) } == -1 {
        err_errno(1, &format!("stat of {} failed", path_s), errno_now());
    }
    // S_ISBLK(mode): (mode & S_IFMT) == S_IFBLK
    if (sb.st_mode & libc::S_IFMT) != libc::S_IFBLK {
        errx(1, &format!("{}: not a block device", path_s));
    }

    // BLKGETSIZE64 / BLKSSZGET
    let mut blksize: u64 = 0;
    // SAFETY: ioctl on a valid fd with a u64 out-param.
    if unsafe { libc::ioctl(fd, BLKGETSIZE64, &mut blksize) } != 0 {
        err_errno(
            1,
            &format!("{}: BLKGETSIZE64 ioctl failed", path_s),
            errno_now(),
        );
    }
    let mut secsize: libc::c_int = 0;
    // SAFETY: ioctl on a valid fd with an int out-param.
    if unsafe { libc::ioctl(fd, BLKSSZGET, &mut secsize) } != 0 {
        err_errno(
            1,
            &format!("{}: BLKSSZGET ioctl failed", path_s),
            errno_now(),
        );
    }
    let secsize = secsize as u64;

    let mut range = [offset, length];

    // offset alignment
    if range[0] % secsize != 0 {
        errx(
            1,
            &format!(
                "{}: offset {} is not aligned to sector size {}",
                path_s, range[0], secsize
            ),
        );
    }
    // offset beyond device size
    if range[0] > blksize {
        errx(
            1,
            &format!("{}: offset is greater than device size", path_s),
        );
    }
    let mut end = range[0].wrapping_add(range[1]);
    if end < range[0] || end > blksize {
        end = blksize;
    }
    range[1] = if step > 0 { step } else { end - range[0] };

    // length alignment
    if range[1] % secsize != 0 {
        errx(
            1,
            &format!(
                "{}: length {} is not aligned to sector size {}",
                path_s, range[1], secsize
            ),
        );
    }

    // signature probe / force
    if force {
        if !quiet() {
            warnx("Operation forced, data will be lost!");
        }
    } else {
        match probe_device(fd, &path_s) {
            0 => {
                // signature detected
                // SAFETY: isatty(0).
                if unsafe { libc::isatty(libc::STDIN_FILENO) } == 1 {
                    errx(
                        1,
                        "This is destructive operation, data will be lost! Use the -f option to override.",
                    );
                }
            }
            1 => {}
            _ => err_errno(1, "failed to probe the device", errno_now()),
        }
    }

    let mut stats = [range[0], 0u64];
    // gettime_monotonic for verbose progress — CLOCK_MONOTONIC.
    let mut last = monotonic();
    let mut now;

    while range[0] < end {
        if range[0] + range[1] > end {
            range[1] = end - range[0];
        }
        // SAFETY: errno=0 like C; range is {start,length} u64 pair.
        unsafe {
            *libc::__errno_location() = 0;
        }
        let rc = unsafe { libc::ioctl(fd, act.ioctl(), range.as_mut_ptr()) };
        if rc != 0 {
            err_on_ioctl(act.name(), &path_s);
        }
        stats[1] += range[1];

        if verbose && step > 0 {
            now = monotonic();
            // now.tv_sec > last.tv_sec &&
            // (now.tv_usec >= last.tv_usec || now.tv_sec > last.tv_sec + 1)
            if now.0 > last.0 && (now.1 >= last.1 || now.0 > last.0 + 1) {
                print_stats(act, &path_s, stats);
                stats[0] += stats[1];
                stats[1] = 0;
                last = now;
            }
        }
        range[0] += range[1];
    }

    if verbose && stats[1] != 0 {
        print_stats(act, &path_s, stats);
    }

    // close(fd)
    // SAFETY: valid fd.
    unsafe {
        libc::close(fd);
    }
    0
}

/// CLOCK_MONOTONIC as (sec, usec) — `gettime_monotonic`.
fn monotonic() -> (i64, i64) {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: valid timespec.
    unsafe {
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts);
    }
    (ts.tv_sec, ts.tv_nsec / 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_size_basics() {
        assert_eq!(parse_size("0"), Ok(0));
        assert_eq!(parse_size("512"), Ok(512));
        assert_eq!(parse_size("1K"), Ok(1024));
        assert_eq!(parse_size("1KB"), Ok(1000));
        assert_eq!(parse_size("1KiB"), Ok(1024));
        assert_eq!(parse_size("-1"), Err(EINVAL));
        assert_eq!(parse_size("xyz"), Err(EINVAL));
        assert_eq!(parse_size(""), Err(EINVAL));
    }

    #[test]
    fn act_names_and_ioctls() {
        assert_eq!(Act::Discard.name(), "BLKDISCARD");
        assert_eq!(Act::Zeroout.name(), "BLKZEROOUT");
        assert_eq!(Act::Secure.name(), "BLKSECDISCARD");
        assert_ne!(Act::Discard.ioctl(), Act::Zeroout.ioctl());
    }
}
