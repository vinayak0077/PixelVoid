fn main() {
    println!("cargo:rerun-if-changed=packaging/PixelVoid.ico");
    println!("cargo:rerun-if-changed=packaging/icon.rc");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join(if msvc {
        "icon.res"
    } else {
        "icon.o"
    });
    let mut c = std::process::Command::new(if msvc { "rc.exe" } else { "windres" });
    if msvc {
        c.arg("/fo").arg(&output).arg("packaging/icon.rc");
    } else {
        c.args(["-i", "packaging/icon.rc", "-o"]).arg(&output);
    }
    if c.status().is_ok_and(|s| s.success()) {
        println!("cargo:rustc-link-arg-bin=pixelvoid={}", output.display());
    } else {
        println!(
            "cargo:warning=Resource compiler unavailable. Only the runtime icon will be used."
        );
    }
}
