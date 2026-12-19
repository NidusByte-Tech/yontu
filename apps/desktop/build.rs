use std::{env, fs, path::PathBuf};

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let brand = PathBuf::from("../../assets/brand");
    println!("cargo:rerun-if-changed=../../assets/brand");
    println!("cargo:rustc-check-cfg=cfg(yontu_brand)");
    if brand.join("yontu.ico").is_file() {
        println!("cargo:rustc-cfg=yontu_brand");
    }
    for theme in ["acik", "koyu"] {
        let path = format!("../../assets/brand/yontu-logo-yatay-{theme}_tema.png");
        println!("cargo:rerun-if-changed={path}");
        if !std::path::Path::new(&path).is_file() {
            fs::write(out.join(format!("{theme}.rgba")), [0_u8; 4]).unwrap();
            continue;
        }
        let pixels = image::open(path).unwrap().thumbnail(720, 240).into_rgba8();
        assert_eq!(pixels.dimensions(), (720, 240));
        fs::write(out.join(format!("{theme}.rgba")), pixels.as_raw()).unwrap();
    }
}
