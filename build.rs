// assets\icon.ico dosyasını exe'ye simge olarak gömer (Windows SDK rc.exe ile).
use std::path::PathBuf;
use std::process::Command;

fn find_rc() -> Option<PathBuf> {
    let root = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut vers: Vec<PathBuf> = std::fs::read_dir(&root).ok()?.flatten().map(|e| e.path()).collect();
    vers.sort();
    vers.into_iter().rev().map(|v| v.join("x64").join("rc.exe")).find(|p| p.exists())
}

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc_file = out.join("app.rc");
    let ico = std::fs::canonicalize("assets/icon.ico").unwrap();
    let ico = ico.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "\\\\");
    let man = std::fs::canonicalize("assets/app.manifest").unwrap();
    let man = man.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "\\\\");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    std::fs::write(&rc_file, format!("1 ICON \"{ico}\"\n1 24 \"{man}\"\n")).unwrap();
    let res = out.join("app.res");
    let rc = find_rc().expect("rc.exe bulunamadı (Windows SDK gerekli)");
    let ok = Command::new(rc).arg("/nologo").arg("/fo").arg(&res).arg(&rc_file).status().unwrap().success();
    assert!(ok, "rc.exe başarısız");
    println!("cargo:rustc-link-arg-bins={}", res.display());
}
