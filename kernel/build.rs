fn main() {
    // Caminho RELATIVO a raiz do workspace: o cargo roda rustc/ld com cwd = raiz. Com caminho absoluto, mover/copiar o projeto
    // (ou o target/) deixava o cache do build script apontando para a pasta antiga: "cannot open linker script file".
    let ld = if std::env::var("CARGO_FEATURE_ALTO").is_ok() { "kernel/kernel-alto.ld" } else { "kernel/kernel.ld" };
    println!("cargo:rustc-link-arg-bins=-T{ld}");
    println!("cargo:rustc-link-arg-bins=--no-warn-rwx-segments");
    println!("cargo:rerun-if-changed=kernel.ld");
    println!("cargo:rerun-if-changed=kernel-alto.ld");
    println!("cargo:rerun-if-changed=build.rs");
}
