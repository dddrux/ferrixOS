use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=probe.rs");
    println!("cargo:rerun-if-changed=probe.ld");
    if env::var("TARGET").unwrap() != "x86_64-unknown-uefi" {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let obj = dir.join("probe.o");
    assert!(Command::new(env::var_os("RUSTC").unwrap())
        .args([
            "--edition=2021",
            "-Cpanic=abort",
            "-Copt-level=s",
            "-Crelocation-model=pic",
            "--target=x86_64-unknown-linux-gnu",
            "--emit=obj",
            "--crate-type=lib",
            "probe.rs",
            "-o"
        ])
        .arg(&obj)
        .status()
        .unwrap()
        .success());
    assert!(Command::new("ld")
        .args([
            "-m",
            "elf_x86_64",
            "-shared",
            "-Bsymbolic",
            "--no-undefined",
            "-T",
            "probe.ld",
            "-o"
        ])
        .arg(dir.join("probe.elf"))
        .arg(obj)
        .status()
        .unwrap()
        .success());
}
