//! Gera o icone (src/icone.rs) e embute nos executaveis com o rc.exe do Windows SDK.

#[path = "src/icone.rs"]
mod icone;

use std::path::PathBuf;

fn achar_rc() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("RC") { return Some(PathBuf::from(p)); }
    let base = PathBuf::from(std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into()))
        .join(r"Windows Kits\10\bin");
    let mut versoes: Vec<PathBuf> = std::fs::read_dir(&base).ok()?
        .filter_map(|e| e.ok().map(|e| e.path().join(r"x64\rc.exe")))
        .filter(|p| p.exists())
        .collect();
    versoes.sort();
    versoes.pop()
}

fn main() {
    println!("cargo:rerun-if-changed=src/icone.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let ico = out.join("alienkb.ico");
    std::fs::write(&ico, icone::ico(&[16, 20, 24, 32, 40, 48, 64, 128, 256])).unwrap();
    std::fs::write(out.join("alienkb.png"), icone::png(256)).unwrap();

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let Some(rc) = achar_rc() else {
        println!("cargo:warning=rc.exe nao encontrado: os executaveis ficam sem icone");
        return;
    };
    let rc_arq = out.join("alienkb.rc");
    std::fs::write(&rc_arq, format!("1 ICON \"{}\"\n", ico.display().to_string().replace('\\', "\\\\"))).unwrap();
    let res = out.join("alienkb.res");
    let ok = std::process::Command::new(rc).arg("/nologo").arg("/fo").arg(&res).arg(&rc_arq).status();
    match ok {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", res.display()),
        _ => println!("cargo:warning=rc.exe falhou: os executaveis ficam sem icone"),
    }
}
