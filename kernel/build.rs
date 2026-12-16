fn main() {
    let d = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-arg-bins=-T{d}/kernel.ld");
    println!("cargo:rustc-link-arg-bins=--no-warn-rwx-segments");
    println!("cargo:rerun-if-changed=kernel.ld");
}
