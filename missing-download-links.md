# What is missing in the sandbox — direct download links

## NOT missing anymore
- **Cargo / Rust**: already installed from your `rust-split` Drive upload.
  - cargo 1.100.0, rustc 1.100.0 — nothing to download.
  - Only as reference, the official toolchain file was:
    https://static.rust-lang.org/dist/rust-1.100.0-x86_64-unknown-linux-gnu.tar.xz
- **Git dependencies** (110 packages from 6 GitHub repos): already downloaded
  in the sandbox (GitHub is allowed here), ~701 MB in ~/.cargo/git.
  - https://github.com/storytold/craft-libs (rev 0b8bbaf4c842da2d47de7b3fddd7170ba6115541)
  - https://github.com/storytold/egui.git (rev b9770908e0f304896f9658d239a7b29cf8af1564)
  - https://github.com/the winit fork.git (rev a517b3846ee8457d84ee4975110bfda6797c44dc)
  - https://github.com/storytold/harfbuzz.git (rev f32ed1e548eaa8852bff47e49a90629a013a2faa)
  - https://github.com/storytold/vectorcraft.git (rev 6b3a6b8788ebcb420d69449199cbdf323888d27e)
  - https://github.com/storytold/winprint.rs (revs 64e7afd4... / 8ae097ef...)

## MISSING: 754 crates.io packages from Cargo.lock
There is no one official file containing them. Each package is one direct file:

    https://static.crates.io/crates/<name>/<name>-<version>.crate

Examples:
- https://static.crates.io/crates/serde/serde-1.0.229.crate
- https://static.crates.io/crates/accesskit/accesskit-0.25.1.crate
- https://static.crates.io/crates/adler2/adler2-2.0.1.crate

The full, exact list for this project's Cargo.lock is in:
- `crate-urls.txt`  — 754 direct links, one per line (import into any download manager)
- `crate-list.tsv`  — name, version, URL, and SHA-256 checksum from Cargo.lock

Each individual .crate file is small (typically < 5 MB, well under 100 MB).
Only the combined total of all 754 exceeds 100 MB.

## How to get them to the agent
1. Download every link in `crate-urls.txt` (754 `.crate` files) into one folder.
2. Put ALL `.crate` files into ONE archive (e.g. `crates.zip`).
   Do NOT upload 754 separate files to Drive — the agent can only fetch
   one Drive file per call.
3. If the archive is > 100 MB, split it into parts of ~70 MB,
   named like you did before:
   `crates.zip.part1`, `crates.zip.part2`, `crates.zip.part3`, ...
4. Upload all parts to a Google Drive folder named `crates-split`.
5. Tell the agent: "crates-split uploaded".

The agent will download each part (< 100 MB each), rejoin them, verify every
.crate against the SHA-256 checksums already in Cargo.lock, and configure
Cargo to build/test offline.
