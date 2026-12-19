# YONTU licensing

YONTU source code is free software under the GNU General Public License as published by the Free Software Foundation, either version 3 or, at your option, any later version (SPDX GPL-3.0-or-later). It is provided without warranty, including merchantability or fitness for a particular purpose. See LICENSE for the full terms.

The grant excludes YONTU trademarks, logos, assets/brand and the corporate identity guide. No rights to use those marks or redistribute that artwork are granted here. They are separable from the software. Remove or replace the artwork for independent builds. No additional restrictions apply to the GPL code.

FFmpeg and FFprobe run as separate programs. Release builds use GPL-3.0-or-later. See media/LICENSE, media/licenses and media/configuration.txt in the binary package. Rust dependencies retain their own licenses in THIRD_PARTY.txt. Preserve all applicable notices. Codec patents and hardware driver licenses require separate consideration.

## Corresponding source

Distribute each binary alongside its matching Sources-*.tar.gz and both SHA-256 files, with equivalent access at no additional charge. Keep them available together. BUILD.txt identifies the revision. Include your changes, dates and build scripts when redistributing modified builds.

Extract the source archive. From its root use Cargo with the configuration in .cargo/config.toml and run `cargo build --release --locked --offline --workspace`. This builds without the optional artwork. Extract media-source.tar.gz separately and follow media/README.md to rebuild the tools. Use the two resulting executable SHA-256 values as YONTU_FFMPEG_SHA256 and YONTU_FFPROBE_SHA256 and set YONTU_MEDIA_LICENSE=GPL-3.0-or-later before compiling Rust. Place the tools in bin next to the application. The workflow files list platform prerequisites. The software does not require a signing key to build.
