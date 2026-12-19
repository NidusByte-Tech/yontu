# Rebuilding the media tools

The build uses FFmpeg 8.1.4 with GPL and version 3 enabled. Nonfree components and FFmpeg network access are disabled. The programs run as separate executables. OS graphics libraries and the hardware manufacturer's runtime drivers are not included.

Use a fresh directory on Ubuntu 24.04 for Linux and Windows (cross-compiled), or macOS 15 for macOS. Use a native CPU of the target architecture except for Windows x64, which uses Linux x64 with g++-mingw-w64-x86-64-posix. Install a C/C++ compiler, make, pkg-config, perl, tar, NASM, Python 3.12 and the Python packages meson==1.7.2, ninja==1.11.1.4 and cmake==3.31.6. On Linux install libva-dev and libdrm-dev. On macOS install the Xcode command line tools.

From the extracted media directory run `bash build.sh "$(cat target.txt)"`. Sources in archives are checked against sources.lock before extraction. In a project checkout run `bash packaging/media/build.sh linux-x64` or substitute linux-arm64, windows-x64, macos-x64 or macos-arm64. Build outputs appear in target/media-<target>/tools. Start in an empty build directory after changing source, options or compiler. The Windows source bundle contains only the AMF headers used by this build and their license. Its original download checksum is in upstream.lock. Configuration paths reflect the original build machine.

FFmpeg and FFprobe are distributed under GPL-3.0-or-later. See LICENSE and licenses/ in the companion package. Each dependency retains its own copyright, terms and notices. No patent rights are implied.
