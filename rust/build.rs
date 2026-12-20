//! 글꼴을 압축해 넣고, 아이콘과 버전 정보를 exe에 넣는다.
use std::{env, fs, path::Path};

fn main() {
    let font = "../assets/fonts/PretendardVariable.ttf";
    println!("cargo:rerun-if-changed={font}");
    println!("cargo:rerun-if-changed=../assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    let out = env::var("OUT_DIR").unwrap();
    let packed = miniz_oxide::deflate::compress_to_vec(&fs::read(font).expect("font"), 9);
    fs::write(Path::new(&out).join("font.bin"), packed).unwrap();

    // 앱에서 여는 라이선스 전문
    let mut notices = String::new();
    for file in ["LICENSE", "THIRD_PARTY_NOTICES.md", "assets/fonts/Pretendard-OFL.txt", "licenses/rust-crates.txt"] {
        println!("cargo:rerun-if-changed=../{file}");
        notices += &fs::read_to_string(format!("../{file}")).expect(file).replace("\r\n", "\n");
        notices += "\n\n";
    }
    fs::write(Path::new(&out).join("notices.bin"), miniz_oxide::deflate::compress_to_vec(notices.as_bytes(), 9)).unwrap();

    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = version.replace('.', ",");
    let icon = fs::canonicalize("../assets/icon.ico").unwrap().display().to_string();
    let icon = icon.trim_start_matches(r"\\?\").replace('\\', "/");
    let rc = format!(
        r#"#pragma code_page(65001)
1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "041204B0"
    BEGIN
      VALUE "FileDescription", "SilverBarista"
      VALUE "ProductName", "SilverBarista"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
      VALUE "OriginalFilename", "SilverBarista.exe"
      VALUE "LegalCopyright", "Copyright (c) 2026 Mangom72, MIT License"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0412, 1200
  END
END
"#
    );
    let path = Path::new(&out).join("app.rc");
    fs::write(&path, rc).unwrap();
    embed_resource::compile(&path, embed_resource::NONE).manifest_optional().expect("resource");
}
