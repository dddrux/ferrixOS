fn main() {
    let d = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-arg-bins=-T{d}/boot.ld");
    println!("cargo:rerun-if-changed=boot.ld");
}
