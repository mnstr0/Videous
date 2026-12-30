# Making a release

Releases are made automatically by `.github/workflows/release.yml`.

1. In the pull request, raise `version` in `Cargo.toml` (for example `0.1.0` → `0.1.1`), then
   run `cargo build` so `Cargo.lock` picks up the new version, and commit both files.
2. Merge the pull request into `main`.
3. A while later a release `v0.1.1` appears under **Releases**, with notes listing the merged
   pull requests, and these downloads:
   - `Videous-<version>-x86_64.AppImage`: the player as one file (`chmod +x`, then run it).
   - `videous_<version>-1_amd64.deb`: package for Ubuntu 26.04, with the launcher entry and the
     icon.
   - `videous-<version>-linux-x86_64.tar.gz`: the contents of the AppImage as a normal folder.
     Unpack it and run `AppRun`.
   - `SHA256SUMS`: checksums of the files above.

A pull request merged **without** a new version makes no release: the workflow sees that the tag
already exists and stops with a notice. To retry a failed release, fix the problem, then start
the workflow by hand under **Actions → Release → Run workflow** on `main` (if the failed run left
a half-made release or tag behind, delete it first).

## Where the downloads run

The files are built on Ubuntu 26.04, the oldest Ubuntu with Qt 6.10, which Qt Bridge needs.

- The **AppImage** and **tar.gz** bring their own Qt, MpvQt, mpv, FFmpeg and `ffprobe`. They need
  a distribution at least as new as Ubuntu 26.04 (glibc 2.43), and take the graphics drivers,
  ALSA, PipeWire and Wayland's library from the system.
- The **.deb** uses the system's Qt and MpvQt. Videous uses Qt's private parts, which change
  between versions, so the package only fits the Ubuntu release it was built on.

## Trying the packaging locally

```bash
cargo build --release --locked
./scripts/package-linux.sh              # dist/: AppImage and tar.gz
cargo deb --no-build --output dist/     # dist/: .deb (needs `cargo install cargo-deb`)
```

This works properly only on Ubuntu 26.04 (a container is fine), because the files take over the
library versions of the system they are made on. The packages to install are listed in the
workflow.
