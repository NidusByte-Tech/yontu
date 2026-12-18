use std::{env, fs, path::PathBuf};

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for theme in ["acik", "koyu"] {
        let path = format!("../../assets/brand/yontu-logo-yatay-{theme}_tema.png");
        println!("cargo:rerun-if-changed={path}");
        let pixels = image::open(path).unwrap().thumbnail(720, 240).into_rgba8();
        assert_eq!(pixels.dimensions(), (720, 240));
        fs::write(out.join(format!("{theme}.rgba")), pixels.as_raw()).unwrap();
    }
}
