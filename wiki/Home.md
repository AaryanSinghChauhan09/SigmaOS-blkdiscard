# SigmaOS-blkdiscard

Discard block device sectors via BLKDISCARD/BLKZEROOUT/BLKSECDISCARD ioctls with sector-alignment checks and libblkid signature probing (util-linux blkdiscard port)

**Status:** implemented · GPL-3.0-or-later

## Component Contract

- **Provides:** `blkdiscard`
- **Depends on:** none declared

## Overview

Discard block device sectors — a faithful Rust port of util-linux
`blkdiscard(8)` (v2.41.3).

## What it does

Opens a block device, validates offset/length against sector size and
device size, probes for existing filesystem/partition signatures via
libblkid, then issues `BLKDISCARD`, `BLKZEROOUT`, or `BLKSECDISCARD`
ioctls in `--step`-sized iterations.

## Fidelity notes

- `ul_parse_size` port for `-l`/`-o`/`-p` (K/M/G suffixes, fractions,
  `KiB`/`KB` bases, errno-faithful EINVAL/ERANGE via `strtosize_or_err`).
- libblkid signature probe via `dlopen`/`dlsym` — same
  `blkid_new_probe`/`blkid_do_fullprobe`/`blkid_probe_lookup_value`
  entry points the C tool links.
- getopt_long replica `hfVsvo:l:p:qz` — permuting scan, unique-prefix
  abbreviation, canonical-name diagnostics, `POSIXLY_CORRECT` mode.
- Exact ioctl numbers from `linux/fs.h`; `EOPNOTSUPP` -> exit 2.
- libc-stdio output + non-panicking stderr; `/dev/full` write-error
  parity verified.

## Verification

Differential harness vs `/usr/sbin/blkdiscard` (util-linux 2.41.3):
**127 invocations byte-identical** (stdout/stderr/rc raw), covering all
getopt diagnostics, operand errors, `strtosize` failures, device-open
and not-a-block-device paths, and `/dev/full`. Real-device ioctl paths
require a block device the test user cannot open; they are ported
faithfully by construction.

```sh
cargo build && cargo test
cargo clippy --all-targets -- -D warnings && cargo fmt --check
```

## License

GPL-3.0-or-later

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-blkdiscard)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
