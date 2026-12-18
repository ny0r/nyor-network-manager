fn main() {
    println!("cargo:rerun-if-changed=assets/nyor.ico");
    println!("cargo:rerun-if-changed=assets/nyor.rc");
    #[cfg(windows)]
    if std::env::var("TARGET").unwrap().ends_with("windows-msvc") {
        use std::{env, fs, path::PathBuf, process::Command};
        let root = PathBuf::from(env::var_os("ProgramFiles(x86)").expect("Windows SDK required"))
            .join(r"Windows Kits\10\bin");
        let rc = fs::read_dir(root)
            .expect("Install Windows SDK 10 or 11")
            .flatten()
            .map(|v| v.path().join(r"x64\rc.exe"))
            .filter(|v| v.is_file())
            .max()
            .expect("Windows SDK x64 resource compiler");
        let res = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("nyor.res");
        let status = Command::new(rc)
            .args(["/nologo", "/fo"])
            .arg(&res)
            .arg("assets/nyor.rc")
            .status()
            .expect("Run Windows SDK resource compiler");
        assert!(status.success(), "Unable to compile NYOR icon");
        println!("cargo:rustc-link-arg-bin=nyor={}", res.display());
    }
}
