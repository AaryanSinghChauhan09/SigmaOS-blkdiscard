# STATUS

- [x] Port of util-linux blkdiscard(8) v2.41.3 (`sys-utils/blkdiscard.c`)
- [x] ul_parse_size port for -l/-o/-p
- [x] libblkid probe via dlopen/dlsym FFI
- [x] BLKDISCARD/BLKZEROOUT/BLKSECDISCARD ioctl loop with --step
- [x] getopt_long replica + all diagnostics
- [x] Differential verified: 127 cases byte-identical incl. /dev/full
- [x] Tests: 2 lib + 11 CLI green; clippy -D warnings; fmt clean
- [x] Published to GitHub
