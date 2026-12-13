use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    generate_locales();

    #[cfg(windows)]
    windows_rc::compile();
}

fn generate_locales() {
    let locales_dir = Path::new("assets/locales");
    println!("cargo:rerun-if-changed={}", locales_dir.display());

    let mut files: Vec<(String, String)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(locales_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            println!("cargo:rerun-if-changed={}", path.display());
            files.push((stem.to_owned(), format!("assets/locales/{stem}.json")));
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let out_dir = std::env::var_os("OUT_DIR").expect("OUT_DIR not set");
    let dest = Path::new(&out_dir).join("locales_gen.rs");
    let mut out = String::from("pub const EMBEDDED_LOCALES: &[(&str, &str)] = &[\n");
    for (code, rel_path) in files {
        out.push_str(&format!(
            "    ({code:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{rel_path}\"))),\n"
        ));
    }
    out.push_str("];\n");
    std::fs::write(dest, out).expect("failed to write locales_gen.rs");
}

#[cfg(windows)]
mod windows_rc {
    pub fn compile() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico")
            .set("ProductName", "YT-Rust")
            .set("FileDescription", "YT-Rust")
            .set_manifest(MANIFEST);
        res.compile().expect("failed to compile Windows resources");
    }

    const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <heapType xmlns="http://schemas.microsoft.com/SMI/2020/WindowsSettings">SegmentHeap</heapType>
    </windowsSettings>
  </application>
</assembly>
"#;
}
