//! The Windows exe's resources (`packaging/windows/catav.rc`): its icon (`catav.ico`, which
//! Explorer, the taskbar and the Start Menu shortcut show) and its version information ("Catav"
//! and this package's version, in Properties > Details and Task Manager). embed-resource compiles
//! them (rc.exe for MSVC, windres for the mingw cross-builds) into the binary only. For any other
//! target this does nothing.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    // rust/catav-desktop → the repository's root, by parents (no `..`, no `\\?\` prefix: rc.exe
    // reads the icon's path as written).
    let root = manifest_dir
        .parent()
        .and_then(|rust| rust.parent())
        .expect("catav-desktop lives in <root>/rust/");
    let windows = root.join("packaging").join("windows");
    let rc = windows.join("catav.rc");
    let ico = windows.join("catav.ico");
    println!("cargo:rerun-if-changed={}", rc.display());
    println!("cargo:rerun-if-changed={}", ico.display());

    // catav-resource.h, in OUT_DIR (embed-resource puts it on the include path): the version as
    // VERSIONINFO's numbers and as text, and the icon's full path as an RC string (backslashes
    // doubled).
    let var = |name: &str| env::var(name).unwrap_or_else(|_| panic!("cargo sets {name}"));
    let header = format!(
        "#define CATAV_VERSION_NUMBERS {},{},{},0\n#define CATAV_VERSION \"{}\"\n#define CATAV_ICON \"{}\"\n",
        var("CARGO_PKG_VERSION_MAJOR"),
        var("CARGO_PKG_VERSION_MINOR"),
        var("CARGO_PKG_VERSION_PATCH"),
        var("CARGO_PKG_VERSION"),
        ico.display().to_string().replace('\\', "\\\\"),
    );
    let out_dir = PathBuf::from(var("OUT_DIR"));
    fs::write(out_dir.join("catav-resource.h"), header).expect("write catav-resource.h");

    // Required, not optional: a Windows build without its icon and version fails here.
    embed_resource::compile(&rc, embed_resource::NONE)
        .manifest_required()
        .unwrap_or_else(|e| panic!("the exe's icon and version ({}): {e}", rc.display()));
}
