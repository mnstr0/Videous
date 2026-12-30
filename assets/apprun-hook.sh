# shellcheck shell=bash
# Runs before Videous in the AppImage and the tar.gz. linuxdeploy's AppRun script sets
# $this_dir to the folder it is in.

# So that the bundled ffprobe is found, also where FFmpeg isn't installed.
export PATH="${this_dir:?}/usr/bin:$PATH"

# The bundled libva only knows Ubuntu's driver folder. These are the ones of Arch, Fedora and
# Debian/Ubuntu, so hardware decoding works on AMD and Intel cards.
if [ -z "${LIBVA_DRIVERS_PATH:-}" ]; then
	export LIBVA_DRIVERS_PATH=/usr/lib/x86_64-linux-gnu/dri:/usr/lib64/dri-nonfree:/usr/lib64/dri-freeworld:/usr/lib64/dri:/usr/lib/dri
fi
