use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    pad_bridge();
    tauri_build::build()
}

fn pad_bridge() {
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pad-bridge");
    for path in ["src", "Cargo.toml", "Cargo.lock", "build.rs"] {
        println!("cargo:rerun-if-changed={}", source.join(path).display());
    }
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let dll = if windows {
        build_pad_bridge(&source, &out)
    } else {
        let empty = out.join("pad_bridge.dll");
        std::fs::write(&empty, []).expect("write the empty pad bridge");
        empty
    };
    println!("cargo:rustc-env=PAD_BRIDGE_DLL={}", dll.display());
}

fn build_pad_bridge(source: &Path, out: &Path) -> PathBuf {
    let target = std::env::var("TARGET").expect("TARGET");
    let host = std::env::var("HOST").expect("HOST");
    let target_dir = out.ancestors().nth(4).unwrap_or(out).join("pad-bridge");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut c = Command::new(cargo);
    c.args(["build", "--release", "--locked", "--target-dir"])
        .arg(&target_dir)
        .arg("--manifest-path")
        .arg(source.join("Cargo.toml"));
    if target != host {
        c.args(["--target", &target]);
    }
    for var in [
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET",
        "CARGO_ENCODED_RUSTFLAGS",
        "RUSTFLAGS",
        "CARGO_MAKEFLAGS",
        "CARGO_PRIMARY_PACKAGE",
    ] {
        c.env_remove(var);
    }
    c.env("CARGO_ENCODED_RUSTFLAGS", "-Ctarget-feature=+crt-static");
    let status = c.status().expect("run cargo for pad-bridge");
    assert!(status.success(), "building pad-bridge failed");
    let release = if target != host {
        target_dir.join(&target).join("release")
    } else {
        target_dir.join("release")
    };
    release.join("pad_bridge.dll")
}
