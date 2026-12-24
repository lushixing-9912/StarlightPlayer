use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/app.rc");
    if env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() != "windows" {
        return;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let obj = out_dir.join("app_res.o");
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));

    let windres = env::var("WINDRES")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            for c in ["x86_64-w64-mingw32-windres", "windres"] {
                if Command::new(c)
                    .arg("--version")
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
                {
                    return Some(c.to_string());
                }
            }
            None
        });

    if let Some(w) = windres {
        let status = Command::new(&w)
            .arg("--input")
            .arg("assets/app.rc")
            .arg("--output")
            .arg(&obj)
            .arg("--output-format=coff")
            .arg("--include-dir")
            .arg("assets")
            .arg("--codepage=65001")
            .status();
        if let Ok(st) = status {
            if st.success() {
                println!("cargo:rustc-link-arg-bins={}", obj.display());
                return;
            }
        }
    }
    // windres 不可用时仅告警，不影响构建（exe 仍可由安装包内置图标展示）
    let ico = manifest.join("assets").join("app.ico");
    if ico.is_file() {
        println!("cargo:warning=windres 不可用，跳过 exe 图标与版本资源嵌入");
    }
}