use std::{env, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=src/Coffre.swift");
    let out = env::var("OUT_DIR").unwrap();
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        _ => panic!("Mac non pris en charge"),
    };
    let status = Command::new("xcrun")
        .args([
            "swiftc",
            "-parse-as-library",
            "-O",
            "-emit-library",
            "-static",
            "-module-name",
            "EvoliCoffre",
            "-target",
            &format!("{arch}-apple-macosx13.0"),
            "-module-cache-path",
            &format!("{out}/modules"),
            "src/Coffre.swift",
            "-o",
            &format!("{out}/libcoffre.a"),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let swift = Command::new("xcrun").args(["--find", "swiftc"]).output().unwrap();
    let bin = std::path::Path::new(std::str::from_utf8(&swift.stdout).unwrap().trim());
    println!(
        "cargo:rustc-link-search=native={}/lib/swift/macosx",
        bin.parent().unwrap().parent().unwrap().display()
    );
    println!("cargo:rustc-link-search=native=/usr/lib/swift");
    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-lib=static=coffre");
    for f in ["Security", "Foundation", "CryptoKit"] {
        println!("cargo:rustc-link-lib=framework={f}");
    }
}
