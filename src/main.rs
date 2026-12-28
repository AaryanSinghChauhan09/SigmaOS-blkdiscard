// SPDX-License-Identifier: GPL-3.0-or-later
//! `blkdiscard` — discard the content of sectors on a device.
//!
//! Faithful port of util-linux 2.41.3 `sys-utils/blkdiscard.c`.

#![forbid(unsafe_code)]

use sigmaos_blkdiscard as bd;
use std::env;
use std::os::unix::ffi::OsStrExt;
use std::process::exit;
use std::sync::OnceLock;

static ARGV0: OnceLock<String> = OnceLock::new();
static PROG: OnceLock<String> = OnceLock::new();

fn argv0_raw() -> &'static str {
    ARGV0.get().map(String::as_str).unwrap_or("blkdiscard")
}
fn prog() -> &'static str {
    PROG.get().map(String::as_str).unwrap_or("blkdiscard")
}

const USAGE: &str = "\nUsage:\n blkdiscard [options] <device>\n\nDiscard the content of sectors on a device.\n\nOptions:\n -f, --force         disable all checking\n -l, --length <num>  length of bytes to discard from the offset\n -o, --offset <num>  offset in bytes to discard from\n -p, --step <num>    size of the discard iterations within the offset\n -q, --quiet         suppress warning messages\n -s, --secure        perform secure discard\n -v, --verbose       print aligned length and offset\n -z, --zeroout       zero-fill rather than discard\n\n -h, --help          display this help\n -V, --version       display version\n\nArguments:\n Values for <num> may be followed by a suffix: KiB, MiB,\n GiB, TiB, PiB, EiB, ZiB, or YiB (where the \"iB\" is optional).\n\nFor more details see blkdiscard(8).\n";

const VERSION: &str = "blkdiscard from util-linux 2.41.3\n";

fn usage() -> ! {
    bd::stdout_write(USAGE);
    bd::close_stdout_or_exit(0);
}

fn version() -> ! {
    bd::stdout_write(VERSION);
    bd::close_stdout_or_exit(0);
}

/// `errtryhelp`: diagnostic + Try-line then exit 1.
fn gopt_err(msg: &str) -> ! {
    bd::stderr_write(&format!("{}: {}\n", argv0_raw(), msg));
    bd::stderr_write(&format!("Try '{} --help' for more information.\n", prog()));
    exit(1);
}

/// Long option table in declaration order: (name, char, has_arg).
const LONGOPTS: &[(&str, u8, bool)] = &[
    ("force", b'f', false),
    ("help", b'h', false),
    ("length", b'l', true),
    ("offset", b'o', true),
    ("quiet", b'q', false),
    ("secure", b's', false),
    ("step", b'p', true),
    ("verbose", b'v', false),
    ("version", b'V', false),
    ("zeroout", b'z', false),
];

struct Opts {
    force: bool,
    verbose: bool,
    act: bd::Act,
    offset: u64,
    length: u64,
    step: u64,
    operands: Vec<Vec<u8>>,
}

/// Apply one resolved option, like the C switch.
fn apply(o: &mut Opts, c: u8, arg: Option<&[u8]>) {
    match c {
        b'f' => o.force = true,
        b'l' => {
            let s = String::from_utf8_lossy(arg.unwrap_or(b""));
            o.length = bd::strtosize_or_err(&s, "failed to parse length");
        }
        b'o' => {
            let s = String::from_utf8_lossy(arg.unwrap_or(b""));
            o.offset = bd::strtosize_or_err(&s, "failed to parse offset");
        }
        b'p' => {
            let s = String::from_utf8_lossy(arg.unwrap_or(b""));
            o.step = bd::strtosize_or_err(&s, "failed to parse step");
        }
        b'q' => bd::set_quiet(true),
        b's' => o.act = bd::Act::Secure,
        b'v' => o.verbose = true,
        b'z' => o.act = bd::Act::Zeroout,
        b'h' => usage(),
        b'V' => version(),
        _ => unreachable!(),
    }
}

/// getopt_long("hfVsvo:l:p:qz") emulation — permuting; operands keep
/// relative order; `--` ends options; `POSIXLY_CORRECT` stops at the
/// first non-option.
fn getopt(args: &[Vec<u8>]) -> Opts {
    let mut o = Opts {
        force: false,
        verbose: false,
        act: bd::Act::Discard,
        offset: 0,
        length: u64::MAX,
        step: 0,
        operands: Vec::new(),
    };
    let posix = env::var_os("POSIXLY_CORRECT").is_some();
    let mut i = 0usize;
    let mut boundary = false;
    while i < args.len() {
        let a = &args[i];
        if boundary {
            o.operands.push(a.clone());
            i += 1;
            continue;
        }
        let b = a.as_slice();
        if b == b"--" {
            boundary = true;
            i += 1;
            continue;
        }
        if b.len() <= 1 || b[0] != b'-' {
            if posix {
                o.operands.extend_from_slice(&args[i..]);
                break;
            }
            o.operands.push(a.clone());
            i += 1;
            continue;
        }
        if b[1] == b'-' {
            // long option
            let body = &b[2..];
            let eq = body.iter().position(|&c| c == b'=');
            let (name, attached) = match eq {
                Some(p) => (&body[..p], Some(&body[p + 1..])),
                None => (body, None),
            };
            let mut cands: Vec<&'static str> = Vec::new();
            for (lname, _, _) in LONGOPTS {
                if lname.as_bytes().starts_with(name) {
                    cands.push(*lname);
                }
            }
            let elem_str = String::from_utf8_lossy(b);
            let chosen = if cands.len() == 1 {
                cands[0]
            } else if cands.iter().any(|l| l.as_bytes() == name) {
                *cands.iter().find(|l| l.as_bytes() == name).unwrap()
            } else if cands.is_empty() {
                gopt_err(&format!("unrecognized option '{elem_str}'"));
            } else {
                let list: String = cands.iter().map(|c| format!(" '--{c}'")).collect();
                gopt_err(&format!(
                    "option '{elem_str}' is ambiguous; possibilities:{list}"
                ));
            };
            let (_, ch, req) = *LONGOPTS.iter().find(|(l, _, _)| *l == chosen).unwrap();
            let arg: Option<Vec<u8>> = if let Some(v) = attached {
                Some(v.to_vec())
            } else if req {
                i += 1;
                if i >= args.len() {
                    gopt_err(&format!("option '--{chosen}' requires an argument"));
                }
                Some(args[i].clone())
            } else {
                None
            };
            if !req && attached.is_some() {
                gopt_err(&format!("option '--{chosen}' doesn't allow an argument"));
            }
            apply(&mut o, ch, arg.as_deref());
            i += 1;
            continue;
        }
        // short cluster
        let mut j = 1usize;
        while j < b.len() {
            let c = b[j];
            match c {
                b'h' | b'f' | b'V' | b's' | b'v' | b'q' | b'z' => {
                    apply(&mut o, c, None);
                }
                b'o' | b'l' | b'p' => {
                    let argb: Vec<u8> = if j + 1 < b.len() {
                        b[j + 1..].to_vec()
                    } else {
                        i += 1;
                        if i >= args.len() {
                            gopt_err(&format!("option requires an argument -- '{}'", c as char));
                        }
                        args[i].clone()
                    };
                    apply(&mut o, c, Some(&argb));
                    j = b.len();
                }
                _ => {
                    let mut bytes = format!("{}: invalid option -- '", argv0_raw()).into_bytes();
                    bytes.push(c);
                    bytes.extend_from_slice(b"'\n");
                    use std::io::Write;
                    let _ = std::io::stderr().write_all(&bytes);
                    eprintln!("Try '{} --help' for more information.", prog());
                    exit(1);
                }
            }
            j += 1;
        }
        i += 1;
    }
    o
}

fn main() {
    let raw0 = env::args_os()
        .next()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "blkdiscard".to_string());
    let _ = ARGV0.set(raw0);
    let base = std::path::Path::new(argv0_raw())
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "blkdiscard".to_string());
    let _ = PROG.set(base);
    bd::set_prog(prog());
    bd::init();

    let args: Vec<Vec<u8>> = env::args_os()
        .skip(1)
        .map(|a| a.as_bytes().to_vec())
        .collect();
    let o = getopt(&args);

    // Post-getopt operand handling (C: optind/argc).
    if o.operands.is_empty() {
        bd::errx(1, "no device specified");
    }
    let path = o.operands[0].clone();
    if o.operands.len() > 1 {
        bd::errtryhelp(1, "unexpected number of arguments");
    }

    let rc = bd::run(&path, o.force, o.verbose, o.act, o.offset, o.length, o.step);
    bd::close_stdout_or_exit(rc);
}
