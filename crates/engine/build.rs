fn main() {
    println!("cargo:rerun-if-env-changed=YONTU_EMBED_TOOLS");
    println!("cargo:rerun-if-env-changed=YONTU_FFMPEG_SHA256");
    println!("cargo:rerun-if-env-changed=YONTU_FFPROBE_SHA256");
    #[cfg(feature = "embedded")]
    embedded::pack();
}

// Packs the pinned tools into one solid zstd stream for the single-file build.
// Layout per tool: name length (u8), name, size (u64 LE), bytes.
#[cfg(feature = "embedded")]
mod embedded {
    use sha2::{Digest, Sha256};
    use std::{env, fs, io::Write, path::PathBuf};
    include!("src/digests.rs");

    pub fn pack() {
        let dir = PathBuf::from(env::var_os("YONTU_EMBED_TOOLS").expect(
            "the embedded feature needs YONTU_EMBED_TOOLS: the folder with verified ffmpeg and ffprobe",
        ));
        let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
        let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
        let suffix = if os == "windows" { ".exe" } else { "" };
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("tools.zst");
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
        let mut encoder =
            zstd::stream::write::Encoder::new(fs::File::create(&out).unwrap(), 19).unwrap();
        encoder.long_distance_matching(true).unwrap();
        encoder.window_log(27).unwrap();
        encoder.include_checksum(true).unwrap();
        encoder.multithread(threads).unwrap();
        let mut id = Sha256::new();
        for (i, stem) in ["ffmpeg", "ffprobe"].into_iter().enumerate() {
            let name = format!("{stem}{suffix}");
            let path = dir.join(&name);
            println!("cargo:rerun-if-changed={}", path.display());
            let data = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let digest = format!("{:x}", Sha256::digest(&data));
            let expected = env::var(format!("YONTU_{}_SHA256", stem.to_uppercase()))
                .ok()
                .or_else(|| {
                    (os == "windows" && arch == "x86_64").then(|| WINDOWS_X64[i].to_string())
                })
                .unwrap_or_else(|| panic!("missing pinned SHA-256 for {name}"));
            assert!(
                digest.eq_ignore_ascii_case(&expected),
                "{name} does not match its pinned SHA-256"
            );
            id.update(digest.as_bytes());
            encoder.write_all(&[name.len() as u8]).unwrap();
            encoder.write_all(name.as_bytes()).unwrap();
            encoder
                .write_all(&(data.len() as u64).to_le_bytes())
                .unwrap();
            encoder.write_all(&data).unwrap();
        }
        encoder.finish().unwrap();
        println!(
            "cargo:rustc-env=YONTU_EMBED_ID={}",
            &format!("{:x}", id.finalize())[..16]
        );
    }
}
