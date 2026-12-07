fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");

    #[cfg(windows)]
    windows_rc::compile();
}

#[cfg(windows)]
mod windows_rc {
    pub fn compile() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico")
            .set("ProductName", "YouTube — yt-rust")
            .set("FileDescription", "YouTube Desktop Client (yt-rust)")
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
