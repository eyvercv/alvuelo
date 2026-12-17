//! Packs the folder named by `ALVUELO_PAYLOAD` into the installer.

use std::io::Write;
use std::path::{Path, PathBuf};

fn add(zip: &mut zip::ZipWriter<std::fs::File>, root: &Path, folder: &Path) {
    let mut entries: Vec<_> = std::fs::read_dir(folder)
        .expect("read the payload")
        .map(|e| e.expect("payload entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            add(zip, root, &path);
            continue;
        }
        let name = path.strip_prefix(root).unwrap().to_str().unwrap();
        let options = zip::write::SimpleFileOptions::default().compression_level(Some(9));
        zip.start_file(name.replace('\\', "/"), options).unwrap();
        zip.write_all(&std::fs::read(&path).unwrap()).unwrap();
        println!("cargo:rerun-if-changed={}", path.display());
    }
}

fn main() {
    println!("cargo:rerun-if-env-changed=ALVUELO_PAYLOAD");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("payload.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(out).unwrap());
    if let Some(folder) = std::env::var_os("ALVUELO_PAYLOAD") {
        let folder = PathBuf::from(folder);
        println!("cargo:rerun-if-changed={}", folder.display());
        add(&mut zip, &folder, &folder);
    }
    zip.finish().unwrap();

    let mut res = tauri_winres::WindowsResource::new();
    res.set_icon("../app/icons/icon.ico")
        .set("ProductName", "Alvuelo")
        .set("FileDescription", "Alvuelo Setup")
        .set_manifest(
            r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
<requestedExecutionLevel level="asInvoker" uiAccess="false"/>
</requestedPrivileges></security></trustInfo>
<application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
<dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
</windowsSettings></application>
</assembly>"#,
        );
    res.compile().expect("embed the icon and manifest");
}
