use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../../go.mod");
    println!("cargo:rerun-if-changed=../../cmd/desktop/main.go");
    println!("cargo:rerun-if-changed=../../pkg");
    println!("cargo:rerun-if-changed=../../internal");

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let resources = manifest.join("resources");
    let binary = resources.join("gopeed-server");
    let _ = std::fs::create_dir_all(&resources);

    if let Ok(path) = std::env::var("GOPEED_SERVER_BIN") {
        let path = PathBuf::from(path);
        if path.is_file() && path != binary {
            let _ = std::fs::copy(&path, &binary);
            return;
        }
    }

    let repo_root = manifest.join("../..");
    let go_bin = find_go();
    let Some(go_bin) = go_bin else {
        if binary.is_file() {
            return;
        }
        panic!("Go toolchain not found and resources/gopeed-server is missing");
    };

    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let status = Command::new(&go_bin)
        .arg("build")
        .arg("-ldflags")
        .arg(format!(
            "-X github.com/GopeedLab/gopeed/pkg/base.Version={version}"
        ))
        .arg("-o")
        .arg(&binary)
        .arg("./cmd/desktop")
        .current_dir(&repo_root)
        .env("CGO_ENABLED", "0")
        .status();
    match status {
        Ok(status) if status.success() => {}
        _ => {
            if !binary.is_file() {
                panic!("failed to build Go desktop server binary");
            }
        }
    }
}

fn find_go() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("GO_BIN") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("go");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let candidate = PathBuf::from(home).join(".local/share/go-toolchain/go/bin/go");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    for candidate in ["/usr/local/go/bin/go", "/usr/lib/go/bin/go"] {
        let candidate = PathBuf::from(candidate);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
