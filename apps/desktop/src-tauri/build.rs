use std::{env, fs, path::Path};

fn embed(root: &Path, dir: &Path, table: &mut String) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            embed(root, &path, table);
        } else if kind.is_file() {
            let relative = path.strip_prefix(root).unwrap();
            table.push_str(&format!("({relative:?}, include_bytes!({path:?})),\n"));
        }
    }
}

fn main() {
    // Keep single-executable distributions self-contained too.
    let root = env::current_dir().unwrap().join("../../extension/dist");
    let mut table = String::from("&[\n");
    for name in ["chrome-mv3", "firefox-mv2"] {
        let dir = root.join(name);
        println!("cargo:rerun-if-changed={}", dir.display());
        if dir.join("manifest.json").is_file() {
            embed(&root, &dir, &mut table);
        } else if env::var("PROFILE").unwrap() == "release" {
            panic!("Build browser extensions first with npm --prefix apps/extension run build:all");
        }
    }
    table.push(']');
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("extensions.rs"),
        table,
    )
    .unwrap();
    tauri_build::build()
}
