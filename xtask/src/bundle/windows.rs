//! The program for Windows, built from Linux. The libraries are beside it, where
//! Windows looks first.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, bail};

use super::{Qt, copy, credit, modules, output};
use crate::application::Application;

const APPLICATION: Application = Application::Cinema;

/// The system, as Rust names it.
const SYSTEM: &str = "x86_64-pc-windows-gnullvm";

/// What Windows 10 has, in lowercase.
const OFFERED: &[&str] = &[
    "advapi32.dll",
    "authz.dll",
    "avrt.dll",
    "bcrypt.dll",
    "bcryptprimitives.dll",
    "combase.dll",
    "comdlg32.dll",
    "crypt32.dll",
    "d3d11.dll",
    "d3d12.dll",
    "d3d9.dll",
    "dnsapi.dll",
    "dwmapi.dll",
    "dwrite.dll",
    "dxgi.dll",
    "gdi32.dll",
    "imm32.dll",
    "iphlpapi.dll",
    "kernel32.dll",
    "mpr.dll",
    "netapi32.dll",
    "ntdll.dll",
    "ole32.dll",
    "oleaut32.dll",
    "opengl32.dll",
    "secur32.dll",
    "setupapi.dll",
    "shcore.dll",
    "shell32.dll",
    "shlwapi.dll",
    "user32.dll",
    "userenv.dll",
    "uxtheme.dll",
    "version.dll",
    "winhttp.dll",
    "winmm.dll",
    "ws2_32.dll",
    "wtsapi32.dll",
];

/// The plugins of Qt that the program can need.
const PLUGINS: &[&str] = &["imageformats/qjpeg.dll", "platforms/qwindows.dll"];

pub fn make(
    root: &Path,
    dependencies: &Path,
    toolchain: &Path,
    directory: &Path,
) -> anyhow::Result<()> {
    if directory.try_exists()? {
        bail!("{} exists already", directory.display());
    }
    let name = format!("{}.exe", APPLICATION.name());
    let program = directory.join(&name);
    let built = root.join("target").join(SYSTEM).join("release").join(&name);
    copy(&built, &program)?;
    output(
        Command::new("llvm-strip")
            .arg("--strip-debug")
            .arg(&program),
    )?;
    copy(
        &root.join("packaging/windows/qt.conf"),
        &directory.join("qt.conf"),
    )?;

    let qt = Qt::find()?;
    let mut binaries = vec![program];
    for file in PLUGINS {
        let place = directory.join("plugins").join(file);
        copy(&qt.plugins.join(file), &place)?;
        binaries.push(place);
    }
    let plugin = |name: &str| format!("{name}.dll");
    let qml = directory.join("qml");
    binaries.extend(modules(root, APPLICATION, &qt, SYSTEM, plugin, &qml)?);
    let places = [
        dependencies.join("bin"),
        qt.programs,
        toolchain.join("x86_64-w64-mingw32/bin"),
    ];
    libraries(directory, binaries, &places)?;
    credit(
        root,
        APPLICATION,
        dependencies,
        SYSTEM,
        &directory.join("licenses"),
    )
}

/// Copies from `places` the libraries that these files need and that Windows
/// lacks.
fn libraries(directory: &Path, mut files: Vec<PathBuf>, places: &[PathBuf]) -> anyhow::Result<()> {
    let mut brought = HashSet::new();
    while let Some(file) = files.pop() {
        let told = output(
            Command::new("llvm-readobj")
                .arg("--coff-imports")
                .arg(&file),
        )?;
        let needed = told
            .lines()
            .filter_map(|line| line.trim().strip_prefix("Name: "));
        for name in needed {
            let known = name.to_ascii_lowercase();
            let is_offered = known.starts_with("api-ms-win-") || OFFERED.contains(&&*known);
            if is_offered || !brought.insert(known) {
                continue;
            }
            let found = places.iter().map(|it| it.join(name)).find(|it| it.exists());
            let found = found.with_context(|| format!("Windows may not have {name}"))?;
            let library = directory.join(name);
            copy(&found, &library)?;
            files.push(library);
        }
    }
    Ok(())
}
