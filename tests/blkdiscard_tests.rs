// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for sigmaos-blkdiscard.

use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_sigmaos-blkdiscard"))
}

#[test]
fn help_and_version() {
    let o = bin().arg("--help").output().unwrap();
    assert!(o.status.success());
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("Usage:"));
    assert!(out.contains("Discard the content of sectors"));

    let o = bin().arg("--version").output().unwrap();
    assert!(o.status.success());
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "blkdiscard from util-linux 2.41.3\n"
    );
}

#[test]
fn no_device() {
    let o = bin().output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("no device specified"));
}

#[test]
fn extra_operands() {
    let o = bin().args(["/dev/null", "x"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("unexpected number of arguments"));
}

#[test]
fn nonexistent_device() {
    let o = bin().arg("/nonexistent-xyz").output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("cannot open /nonexistent-xyz"));
}

#[test]
fn not_a_block_device() {
    std::fs::write("/tmp/sigmaos-blkdiscard-testfile", b"x").unwrap();
    for dev in ["/dev/null", "/tmp/sigmaos-blkdiscard-testfile"] {
        let o = bin().arg(dev).output().unwrap();
        assert_eq!(o.status.code(), Some(1));
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains(&format!("{}: not a block device", dev)));
    }
}

#[test]
fn bad_numbers() {
    for (flag, msg) in [
        ("-l", "failed to parse length"),
        ("-o", "failed to parse offset"),
        ("-p", "failed to parse step"),
    ] {
        let o = bin().args([flag, "xyz", "/dev/null"]).output().unwrap();
        assert_eq!(o.status.code(), Some(1));
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains(msg), "{} -> {}", flag, err);
    }
}

#[test]
fn size_suffixes_parse() {
    // Valid suffixes reach the device check (not a parse error).
    for v in ["1K", "1KiB", "1KB", "512", "0x200", "1.5K"] {
        let o = bin().args(["-l", v, "/dev/null"]).output().unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains("not a block device"), "-l {} -> {}", v, err);
    }
}

#[test]
fn invalid_option() {
    let o = bin().arg("-z9").output().unwrap();
    // '-z9' parses as -z then invalid '9'
    assert_eq!(o.status.code(), Some(1));
}

#[test]
fn unrecognized_long() {
    let o = bin().arg("--bogus").output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("unrecognized option '--bogus'"));
}

#[test]
fn ambiguous_long() {
    let o = bin().arg("--s").output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("ambiguous"));
}

#[test]
fn quiet_suppresses_nothing_on_error_paths() {
    let o = bin().args(["-q", "/dev/null"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("not a block device"));
}
