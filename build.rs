fn main() {
    println!("cargo:rerun-if-changed=packaging/PixelVoid.ico");
    println!("cargo:rerun-if-changed=packaging/icon.rc");
    println!("cargo:rerun-if-changed=packaging/PixelVoid.res");
    println!("cargo:rerun-if-env-changed=PATH");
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
    match c.status() {
        Ok(status) if status.success() => {}
        Err(e) if msvc && e.kind() == std::io::ErrorKind::NotFound => {
            // An ordinary PowerShell session can use the MSVC linker through
            // Cargo without exposing Windows SDK tools on PATH.
            std::fs::copy("packaging/PixelVoid.res", &output)
                .expect("Missing fallback icon and keyboard dialog resources");
            println!("cargo:warning=rc.exe unavailable. Using packaged Windows resources.");
        }
        Err(e)
            if !msvc
                && e.kind() == std::io::ErrorKind::NotFound
                && std::env::var("TARGET").as_deref() == Ok("x86_64-pc-windows-gnu") =>
        {
            let result = std::process::Command::new("x86_64-w64-mingw32-windres")
                .args([
                    "-J",
                    "res",
                    "-i",
                    "packaging/PixelVoid.res",
                    "-O",
                    "coff",
                    "-o",
                ])
                .arg(&output)
                .status()
                .expect("Install MinGW windres to link Windows resources");
            assert!(result.success(), "Could not convert Windows resources");
        }
        other => panic!("Windows resource compilation failed: {other:?}"),
    }
    println!("cargo:rustc-link-arg-bin=pixelvoid={}", output.display());
}
