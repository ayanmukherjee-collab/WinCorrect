use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    for name in ["WinCorrect.ico", "WinCorrect.rc", "WinCorrect.manifest"] {
        println!("cargo:rerun-if-changed={name}");
    }
    let path = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
        .join("Windows Kits/10/bin");
    let exe = fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join("x64/rc.exe"))
        .filter(|p| p.exists())
        .max()
        .unwrap_or("rc.exe".into());
    let dest = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("WinCorrect.res");
    assert!(Command::new(exe)
        .args(["/nologo", "/fo"])
        .arg(&dest)
        .arg("WinCorrect.rc")
        .status()
        .expect("Install the Windows SDK")
        .success());
    println!("cargo:rustc-link-arg-bin=wincorrect={}", dest.display());
    println!("cargo:rustc-link-arg-bin=wincorrect=/MANIFEST:NO");
}
