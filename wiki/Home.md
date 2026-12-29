# SigmaOS-blkdiscard

blkdiscard(8)-compatible block-device sector discard: BLKDISCARD/BLKZEROOUT/BLKSECDISCARD ioctl loop with sector-alignment checks, libblkid signature probing via dlopen FFI, ul_parse_size --length/--offset/--step parsing, permuting getopt_long replica, libc-stdio + /dev/full parity (util-linux blkdiscard port)

## Overview

`SigmaOS-blkdiscard` — blkdiscard(8)-compatible block-device sector discard: BLKDISCARD/BLKZEROOUT/BLKSECDISCARD ioctl loop with sector-alignment checks, libblkid signature probing via dlopen FFI, ul_parse_size --length/--offset/--step parsing, permuting getopt_long replica, libc-stdio + /dev/full parity (util-linux blkdiscard port). It follows the fleet-wide
engineering principles: single responsibility, fail-fast errors, secure
defaults, AAA-tested code, and SigmaOS identity only.

## Component Contract

See `COMPONENT.toml` for the machine-readable contract (`provides`,
`depends_on`, maturity). See `AGENTS.md` for agent/contributor rules.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector and registry
