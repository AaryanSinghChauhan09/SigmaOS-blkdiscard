# SigmaOS-blkdiscard Component Wiki

blkdiscard(8)-compatible block-device sector discard: BLKDISCARD/BLKZEROOUT/BLKSECDISCARD ioctl loop with sector-alignment checks, libblkid signature probing via dlopen FFI, ul_parse_size --length/--offset/--step parsing, permuting getopt_long replica, libc-stdio + /dev/full parity (util-linux blkdiscard port)

## Overview

SigmaOS-blkdiscard is a SigmaOS component. **Language:** rust · **Tier:** ? · **Stability:** stable

**Provides:** `blkdiscard`

**Depends on:** (none)

**License:** GPL-3.0-or-later · **Maturity:** Implemented

**Test evidence:** cargo test

## Engineering principles

SigmaOS components follow fleet-wide rules: single responsibility,
fail-fast errors, secure defaults, SOLID/GRASP, DRY/KISS/YAGNI,
AAA + FIRST testing, SigmaOS identity only, GPL-3.0-or-later, and
`#![forbid(unsafe_code)]` outside kernel/driver modules.

## Development & verification

Run the build/test/lint gates before committing:

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

See `AGENTS.md` and `COMPONENT.toml` for the full contract and agent rules.

## Roadmap

**Next milestone:** Maintained

## See Also

- [Home](Home.md)
- [SigmaOS connector](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet registry and hub

---

*This page summarizes registry metadata; implementation details are established from the component repository's source, CI, and release evidence.*
