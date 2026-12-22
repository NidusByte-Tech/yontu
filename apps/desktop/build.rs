use std::{env, fs, path::Path, path::PathBuf};

// Brand artwork is optional: source archives leave assets/brand out, and those builds
// get blank logos and no icon instead of failing.
const BRAND: &str = "../../assets/brand";

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let brand = Path::new(BRAND);
    println!("cargo:rerun-if-changed={BRAND}");
    println!("cargo:rustc-check-cfg=cfg(yontu_brand)");
    let branded = brand.join("yontu.ico").is_file();
    if branded {
        println!("cargo:rustc-cfg=yontu_brand");
    }
    // The YONTU wordmark keeps its full canvas, so the header layout stays put.
    for theme in ["acik", "koyu"] {
        art(
            &brand.join(format!("yontu-logo-yatay-seffaf_{theme}.png")),
            None,
            (720, 240),
            &out.join(format!("{theme}.rgba")),
        );
        // The NidusByte mark is cropped to its outline for the developer credit.
        art(
            &brand.join(format!("nidusbyte-{theme}.png")),
            Some((48, 50, 904, 604)),
            (150, 100),
            &out.join(format!("nidusbyte-{theme}.rgba")),
        );
    }
    // Explorer, the taskbar and shortcuts read the icon from the executable itself.
    if branded && env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon(&format!("{BRAND}/yontu.ico"))
            .set("ProductName", "Yontu")
            .set("FileDescription", "Yontu")
            .set("CompanyName", "NidusByte")
            .set(
                "LegalCopyright",
                "Copyright (C) 2026 NidusByte. GPL-3.0-or-later.",
            )
            .set("OriginalFilename", "yontu-desktop.exe");
        res.compile().expect("Windows resources");
    }
}

fn art(path: &Path, crop: Option<(u32, u32, u32, u32)>, size: (u32, u32), dest: &Path) {
    println!("cargo:rerun-if-changed={}", path.display());
    if !path.is_file() {
        fs::write(dest, [0_u8; 4]).unwrap();
        return;
    }
    let mut image = image::open(path).unwrap();
    if let Some((x, y, w, h)) = crop {
        image = image.crop_imm(x, y, w, h);
    }
    let pixels = image
        .resize_exact(size.0, size.1, image::imageops::FilterType::Lanczos3)
        .into_rgba8();
    fs::write(dest, pixels.as_raw()).unwrap();
}
