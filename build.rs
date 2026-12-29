use std::path::PathBuf;
use std::process::Command;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    println!("cargo:rerun-if-changed=assets/rustnote.rc");
    println!("cargo:rerun-if-changed=assets/rustnote.ico");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR not set"));
    let out_obj = out_dir.join("rustnote_res.o");

    let status = match Command::new("windres")
        .args([
            "-I",
            "assets",
            "assets/rustnote.rc",
            "-O",
            "coff",
            "-o",
            out_obj.to_str().expect("non-utf8 OUT_DIR"),
        ])
        .status()
    {
        Ok(s) => s,
        Err(e) => {
            println!("cargo:warning=windres not found ({e}); skipping Windows icon resource");
            return;
        }
    };

    if !status.success() {
        println!("cargo:warning=windres failed with status {status}; skipping Windows icon resource");
        return;
    }

    println!("cargo:rustc-link-arg-bins={}", out_obj.display());
}
