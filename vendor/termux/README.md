# Vendored Termux packages (proot runtime)

`scripts/stage-proot.sh` reads these three files by default, so a shipping build
does not depend on packages.termux.dev being up or on Termux keeping old pool
files. The extraction and the DT_NEEDED rewrite still run in the script; nothing
here is pre-patched.

Source: official Termux aarch64 packages, fetched 2026-12-06 from
https://packages.termux.dev/apt/termux-main/

| file | bytes | sha256 | URL path |
| --- | --- | --- | --- |
| proot_5.1.107.104_aarch64.deb | 116360 | deecd14c8f2e05f2235d9edddc211ba288033091e10dbc06c0619a5af6f064db | pool/main/p/proot/ |
| libtalloc_2.5.0_aarch64.deb | 34036 | 556591f43bb773ad8777e1a29522640866a55f95dab71914418b94a8c58ad5a7 | pool/main/libt/libtalloc/ |
| libandroid-shmem_0.7_aarch64.deb | 7216 | 0da3a24d558b93c92bcf8d611e0826a99ff96e396b148e6cdf33b47c47c57ff6 | pool/main/liba/libandroid-shmem/ |

The pinned sha256 values live in `scripts/stage-proot.sh` and are checked on
every run, vendored or fetched.

To refresh: set `TERMUX_MIRROR=https://packages.termux.dev/apt/termux-main` and
run the script, which downloads into this directory; then update the versions,
shas and fetch date here and in the script in the same commit.
