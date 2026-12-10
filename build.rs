// Embeds every assets/locales/<lang>/**/*.lang catalog (see src/i18n.rs).
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn collect(dir: &Path, root: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect(&path, root, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("lang") {
            let rel = path.strip_prefix(root).unwrap().with_extension("");
            let namespace = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>().join(".");
            out.push((namespace, path));
        }
    }
}

fn main() {
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets").join("locales");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut code = String::from("const CATALOGS: &[(&str, &str, &str)] = &[\n");
    if let Ok(langs) = fs::read_dir(&root) {
        let mut langs: Vec<PathBuf> = langs.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        langs.sort();
        for lang_dir in langs {
            let lang = lang_dir.file_name().unwrap().to_string_lossy().into_owned();
            let mut files = Vec::new();
            collect(&lang_dir, &lang_dir, &mut files);
            for (namespace, path) in files {
                println!("cargo:rerun-if-changed={}", path.display());
                code.push_str(&format!("    ({:?}, {:?}, include_str!({:?})),\n", lang, namespace, path.display().to_string()));
            }
        }
    }
    code.push_str("];\n");
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("catalogs.rs"), code).unwrap();
}
