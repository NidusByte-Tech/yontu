![Yontu](assets/brand/readme-header-light-1280x320.png)

# Yontu

**Local video conversion and compression · Desktop v1.3.0 · by NidusByte**

Yontu converts and compresses videos entirely on your device. It encodes to the format or size you choose, verifies the result and saves it as a separate file. Your original is never modified, and no video data leaves your computer.

## Download

Every release ships for three platforms, each as a single click-to-run file and as a folder archive:

| Platform | Single file | Archive |
|---|---|---|
| Windows x64 | `Yontu.exe` | `YONTU-<version>-windows-x64.zip` |
| Linux x64 | `Yontu.AppImage` | `YONTU-<version>-linux-x64.tar.gz` |
| macOS Apple Silicon | `Yontu.dmg` | `YONTU-<version>-macos-arm64.zip` |

Each package comes with a matching `Sources-…tar.gz` archive and SHA-256 checksum files. Download them from [GitHub Releases](https://github.com/NidusByte-Tech/yontu/releases).

- **Windows:** Run the `.exe`. It contains FFmpeg and FFprobe, unpacks them once to `%LOCALAPPDATA%\YONTU\tools` and verifies them with SHA-256 before every use. Damaged or altered tools are unpacked again.
- **macOS:** Open the `.dmg` and drag Yontu into Applications.
- **Linux:** Make the `.AppImage` executable and run it.
- **Archives:** Extract the archive and open `yontu-desktop.exe` (Windows), `yontu-desktop` (Linux) or `Yontu.app` (macOS). On Windows and Linux, keep the `bin` folder next to the application. `BUILD.txt` records the version, build profile and source commit.

Builds are not code-signed. Windows SmartScreen and macOS Gatekeeper may show a warning on first launch.

## Getting started

Drop videos onto the window, or use **Choose files** or **Add folder**. Then choose a target in **Output settings**:

- **Convert** copies the streams that already match the target profile and re-encodes only what is needed. The file can grow.
- **Compress** re-encodes the video to reduce its size.

Results are saved with a sequence number in a `YONTU` folder next to each source. The output location must support hard links.

## Editing a video

Click the scissors next to a video to change only that video. Changes last until you remove it from the list, and your original stays untouched.

- **Start** and **End** keep one part of the video. Enter seconds, `MM:SS` or `HH:MM:SS`, with decimals if needed. Subtitles and chapters follow the cut.
- **Mute** removes every audio track. On its own, it does not re-encode a picture that already matches the target.
- **Rotate** turns the picture 90° right, 180° or 90° left and re-encodes it.

Cuts are exact by default, which re-encodes the picture. In Convert mode, H.264 targets then use CRF 18 to keep the original look. **Fast cut** copies the picture instead: it is quick and lossless, but the clip starts at the keyframe before the chosen time, often a few seconds earlier. It is available when the picture already matches the target. HDR and 10-bit videos cannot be re-encoded, so they can only be trimmed with a fast cut and cannot be rotated.

### Saving only the sound

In Convert mode, choose **MP3** or **M4A** as the format. Matching audio is copied; anything else is encoded at 192 kb/s. Chapters are kept. Only the first audio track is saved, and Yontu asks before leaving out others. Sound with more than two channels is saved only when it can be copied.

## Supported formats

| Input and output extensions | Target video | Target audio |
|---|---|---|
| MP4, M4V, MOV, MKV, FLV, TS, 3GP | H.264 | AAC |
| MTS, M2TS | H.264 | AC-3 |
| WebM | VP9 | Opus |
| AVI | MPEG-4 Part 2 | MP3 |
| WMV | WMV2 | WMA2 |
| MPEG, MPG | MPEG-2 | MP2 |

- M4V uses the MP4 container.
- Audio is never added to silent videos.
- MKV targets can copy HEVC video.
- Re-encoding supports selected 8-bit SDR pixel formats.
- Multichannel audio is not re-encoded.
- Older targets may reject some frame rates and resolutions.

### Additional tracks

Yontu keeps additional audio tracks, subtitles, chapters, cover art and attachments whenever the target can hold them:

| Target | Additional audio | Subtitles | Chapters | Other |
|---|---|---|---|---|
| MP4, M4V | Yes | Text, as MP4 text | Yes | Cover art, timecode |
| MOV | Yes | Text, as MP4 text | Yes | Timecode |
| MKV | Yes | Text and image (PGS, VobSub, DVB) | Yes | Attachments such as fonts |
| WebM | Yes | Text, as WebVTT | Yes | — |
| TS, MTS, M2TS | Yes | No | No | — |
| AVI, WMV, FLV, MPEG, MPG, 3GP | No | No | No | — |

Additional audio is copied or converted to the target codec. Tracks with more than two channels are kept only when they can be copied. Converting styled ASS subtitles to MP4 text or WebVTT can lose positioning and fonts.

If anything cannot be kept, Yontu lists it before starting and asks you to continue or skip those videos. The CLI stops with exit code 3 unless you add `--allow-loss`.

The format matrix is covered by 182 conversion tests on short 320 × 180, 25 FPS samples with a single audio track.

## Files and queue

Folder imports skip subfolders, and each file path is listed only once. Files are analyzed in the background, and each row shows size, duration, resolution and frame rate. Hover over a file name for the full path, container and codecs. Unknown values are shown as —. A file that cannot be read does not block the others.

**Start** processes ready files in order:

- **Reorder:** Use the arrows to reorder waiting jobs.
- **Cancel:** Cancel a single job or the whole queue.
- **Pause after current:** Lets the running video finish, then waits for you to resume.
- **Retry:** Queues the selected file again.
- **Requeue:** Prepares failed and cancelled jobs to run again.
- **Clear completed:** Removes finished jobs from the list but never deletes files.

Choose a shared output folder at the bottom of the window. **Reset** returns to the `YONTU` folder next to each source.

The theme, mode, target format, compression profile, decoder and output folder are saved to `settings.json` in your user folder:

| System | Settings folder |
|---|---|
| Windows | `%APPDATA%\Yontu` |
| macOS | `~/Library/Application Support/Yontu` |
| Linux | `$XDG_CONFIG_HOME/yontu`, by default `~/.config/yontu` |

Settings from version 1.2.0 or earlier, kept in a `config` folder next to the application, are moved there on first launch. Source paths and job history are never stored. If the settings folder is not writable, settings are kept in memory. An unreadable settings file, or one from an unknown version, is left untouched.

## Language and theme

The desktop app starts in Turkish. Switch languages with the TR / EN button in the top-right corner, or launch with `yontu-desktop --lang en` or `--lang tr`. The choice is saved.

Click the theme icon to switch between light and dark mode. Right-click it to follow the system theme again.

The CLI language is chosen per call, for example `yontu --lang en probe "video.mp4" --json`. JSON field names never change. System error messages may appear in the operating system's language.

## About and branding

The **About** dialog shows:

- the Yontu logo, motto and a short description
- the version, platform and package type (for example *Windows x64 · Single file*)
- the developer, the app license and the FFmpeg license
- update status, with buttons to check again or open the project on GitHub

A **by NidusByte** credit at the bottom links to [nidusbyte.com](https://nidusbyte.com). The Yontu and NidusByte logos follow the light or dark theme.

Release packages carry the Yontu icon:

- **Windows:** The icon and version details (product, company, version) are embedded in the executable, so they appear in Explorer, shortcuts and the taskbar.
- **Linux:** The AppImage includes PNG icons for file managers and AppImage launchers.
- **macOS:** The `.app` bundle has the icon, and the disk image shows it as the volume icon.

## Compression

### Profiles

H.264 targets offer three profiles, all using libx264:

| Profile | CRF | CLI value |
|---|---|---|
| Maximum quality | 18 | `quality` |
| Balanced | 23 | `balanced` |
| Maximum compression | 28 | `small` |

Other encoders use their own defaults.

### Target size

For MP4, MKV and MOV, **Target size** encodes each file in two passes. 1 MB is 1,000,000 bytes. Audio, if present, is encoded as AAC at 128 kb/s.

A normal target is approximate. With a strict maximum, the engine retries once at a lower bitrate if the output is too large. If the output is still too large, it is not saved. Jobs without a known duration, or without enough budget, stop.

### Cancelling

**Cancel** in the desktop app stops the active job and the waiting queue. Closing the window waits for cleanup to finish. In the CLI, Ctrl+C cancels with exit code 130.

## Custom profile and hardware

Open **Compress → Custom → Advanced settings** for these options:

- **H.264 rate control:** an average video bitrate, or CPU quality (CRF).
- **MKV:** HEVC encoding on the CPU.
- **Maximum height:** never upscales the source.
- **Frame rate:** 0 keeps the source timing.
- **Audio bitrate:** setting one re-encodes the existing audio.
- **Thread count:** passed to FFmpeg. It does not cap system-wide CPU use.

**Automatic** encoding picks the first encoder that passes a short local H.264 bitrate test. Quality and target-size profiles encode on the CPU. If a manually selected engine fails, the job stops. With automatic selection, a recognized driver error triggers one retry on the CPU.

Decoding and encoding are chosen separately; use the **Video decoder** menu in the custom profile.

- **H.264, HEVC, VP9, AV1 and MPEG-2:** Automatic decoding first tries the same device as the encoder. If a short test on the first four frames fails, it tries the other suitable devices, then the CPU.
- **Other codecs:** Automatic decoding stays on the CPU.
- **Convert mode:** Stream copy needs no decoding. Any required re-encoding runs on the CPU.

| CLI option | Values |
|---|---|
| `--decoder` | `auto`, `cpu`, `nvdec`, `qsv`, `vaapi`, `videotoolbox` |
| `--engine` | `auto`, `cpu`, `nvenc`, `qsv`, `amf`, `vaapi`, `videotoolbox` |

The `hardware` command reports results for an H.264 sample. NVDEC decoding can work even when NVENC encoding fails. Advanced parameters enable the custom profile. The default custom profile uses 4000 kb/s H.264. Intel QSV encoding is verified on Windows x64. Other GPU paths are experimental.

```sh
yontu hardware
yontu compress "sample.mkv" --decoder nvdec --engine qsv --video-kbps 3500
yontu compress "sample.mkv" --decoder cpu --target-mb 100 --strict-max
yontu compress "sample.mkv" --profile custom --engine auto --video-kbps 3500 --max-height 720 --fps 25 --audio-kbps 128 --threads 4
yontu compress "sample.mp4" --format mkv --codec hevc --engine cpu --crf 26
```

## Command line

The `yontu` CLI ships next to the desktop app in every archive.

```sh
yontu probe "sample.mkv" --json
yontu convert "sample.mkv" --copy-only
yontu convert "sample.mov" --format webm
yontu compress "sample.avi" --format mkv
yontu compress "sample.mkv" --profile balanced
yontu compress "sample.mov" --target-mb 100 --strict-max
yontu convert "sample.mp4" --start 1:30 --end 2:45.5
yontu convert "sample.mp4" --start 90 --fast-cut
yontu compress "sample.mp4" --mute --rotate 90
yontu convert "sample.mp4" --format mp3
```

`--start`, `--end`, `--mute` and `--rotate` (90, 180 or 270 degrees clockwise) work with both commands. `--fast-cut` and the `mp3` and `m4a` formats belong to `convert`.

| Exit code | Meaning |
|---|---|
| 0 | Success |
| 2 | Invalid request |
| 3 | Unsupported media |
| 4 | Processing error |
| 5 | Verification error |
| 130 | Cancelled |

## Updates

On launch, Yontu checks published releases and downloads the newer package for this computer in the background. Download and SHA-256 verification progress appear in **About**. When the download finishes, **Show downloaded package** opens its folder. To update, close Yontu and extract the archive yourself. Update checks and downloads use GitHub. Video files are never sent.

## Development

You need stable Rust, Python 3.11+ and native build tools. Run these commands from the repository root:

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
python packaging/stage.py
python tests/desktop.py
python tests/smoke.py
python tests/tracks.py
python tests/editing.py
python tests/compression.py
python tests/advanced.py
python tests/decoding.py
python tests/formats.py
python packaging/archive.py
```

The development build places the CLI at `target/YONTU-dev/yontu`.

### FFmpeg

- **Windows x64:** `stage.py` verifies the Gyan FFmpeg 9.1 essentials archive by SHA-256, from the local path `target/tools.zip`. The tool license is in the `LICENSE` file of the development folder.
- **Linux and macOS:** Pass a trusted folder containing FFmpeg and FFprobe to `stage.py`. Set `YONTU_FFMPEG_SHA256` and `YONTU_FFPROBE_SHA256` to their verified digests.

The app checks the tool digests in `bin` before running them. CI uses system packages for tests only and does not bundle dynamic libraries.

### Local packages

`packaging/archive.py` verifies the staged files for the current platform. It writes an archive and a single-file package to `target`, named with the version and architecture and paired with a SHA-256 file. Archive formats:

- Windows x64: ZIP
- Linux: tar.gz
- macOS: ZIP containing `Yontu.app`

The AppImage tool and runtime are downloaded at pinned versions and verified by SHA-256.

To build the Windows single file manually, point `YONTU_EMBED_TOOLS` at a folder of verified tools and run `cargo build --release -p yontu-desktop --features single`. The build stops if the tool digests do not match the pinned values.

### Release builds

1. Extract the `media-<target>` artifact for your platform, from a **Build** run of the same revision, into `target/native-tools`.
2. With `YONTU_RELEASE=1` and `YONTU_BIN=target/YONTU-release`, run `python packaging/native_tools.py`.
3. Run `python packaging/archive.py`.

See the [media build recipe](packaging/media/README.md).

### GitHub Actions

| Workflow | Runs | Purpose |
|---|---|---|
| [CI](.github/workflows/ci.yml) | Every branch push and pull request | Formatting, Clippy, unit tests and the media test suites on Windows, Linux and macOS. On `main`, it also refills the FFmpeg build cache when the media recipe changes. |
| [Build](.github/workflows/build.yml) | Manually | Release-profile packages for one or all platforms, kept as artifacts for 7 days. Optionally encrypted for a given certificate, and optionally with rendering and video benchmarks. |
| [Release](.github/workflows/release.yml) | Manually, on a version tag | Builds and tests the packages, tests them offline on clean machines, attests their provenance and creates the GitHub release, as a draft or published. |

FFmpeg is built from the pinned sources by a shared step in [.github/actions/media](.github/actions/media/action.yml). Builds and releases reuse the verified build cached from `main`.

To release, tag the commit with the application version and run the workflow on that tag:

```sh
gh workflow run release.yml --ref v1.2.0 -f tag=v1.2.0
```

Add `-f publish=true` to publish without reviewing the draft first. Packages are not code-signed. Each one carries a signed build provenance attestation, which you can check with `gh attestation verify <file> --repo NidusByte-Tech/yontu`.

## Linux runtime

On Ubuntu 24.04 x64, FFmpeg needs the `libva2`, `libva-drm2` and `libdrm2` system packages. Install them before using Yontu offline. GPU acceleration also requires compatible hardware and the vendor driver.

## License

Yontu is licensed under GPL-3.0-or-later. The Yontu and NidusByte names, logos and the artwork in `assets/brand` are excluded from that grant; see [Licensing and source distribution](LICENSING.md). When redistributing, provide the `Sources` archive of the same version and architecture and both SHA-256 files alongside each application package.

© 2026 NidusByte
