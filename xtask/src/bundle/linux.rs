//! The program for Linux: nothing in the directory depends on where it is.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::env;
use std::iter;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, bail};

use super::{Qt, append, copy, credit, modules, output};
use crate::application::Application;

/// The system, as Rust names it: the one that this runs on.
#[cfg(target_arch = "x86_64")]
const SYSTEM: &str = "x86_64-unknown-linux-gnu";
#[cfg(target_arch = "aarch64")]
const SYSTEM: &str = "aarch64-unknown-linux-gnu";

/// What a system has already: the list that Hearth promises to the programs it
/// runs (its ADR 0041), which a recent desktop has too. These match the drivers
/// and the services of the system, so they are never brought.
const OFFERED: &[&str] = &[
    "ld-linux-aarch64.so.1",
    "ld-linux-x86-64.so.2",
    "libEGL.so.1",
    "libGL.so.1",
    "libGLESv2.so.2",
    "libOpenGL.so.0",
    "libc.so.6",
    "libdl.so.2",
    "libdrm.so.2",
    "libfontconfig.so.1",
    "libfreetype.so.6",
    "libgbm.so.1",
    "libgcc_s.so.1",
    "libm.so.6",
    "libpipewire-0.3.so.0",
    "libpthread.so.0",
    "libresolv.so.2",
    "librt.so.1",
    "libstdc++.so.6",
    "libva-drm.so.2",
    "libva-wayland.so.2",
    "libva.so.2",
    "libvulkan.so.1",
    "libwayland-client.so.0",
    "libwayland-cursor.so.0",
    "libwayland-egl.so.1",
    "libxkbcommon.so.0",
];

/// The plugins of Qt that the program can need.
const PLUGINS: &[&str] = &[
    "imageformats/libqjpeg.so",
    "platforms/libqwayland-egl.so",
    "platforms/libqwayland-generic.so",
    "platforms/libqxcb.so",
    "wayland-graphics-integration-client/libqt-plugin-wayland-egl.so",
    "wayland-shell-integration/libxdg-shell.so",
    "xcbglintegrations/libqxcb-egl-integration.so",
    "xcbglintegrations/libqxcb-glx-integration.so",
];

pub fn make(
    root: &Path,
    application: Application,
    dependencies: &Path,
    directory: &Path,
) -> anyhow::Result<()> {
    if directory.try_exists()? {
        bail!("{} exists already", directory.display());
    }
    let name = application.name();
    let packaging = application.directory(root).join("packaging/linux");
    let programs = directory.join("usr/bin");
    let mut binaries = Vec::new();
    for program in iter::once(&name).chain(application.helpers()) {
        let place = programs.join(program);
        copy(&root.join("target/release").join(program), &place)?;
        output(Command::new("strip").arg("--strip-debug").arg(&place))?;
        binaries.push(place);
    }
    copy(
        &root.join("packaging/linux/qt.conf"),
        &programs.join("qt.conf"),
    )?;
    symlink(Path::new("usr/bin").join(name), directory.join("AppRun"))?;

    let share = directory.join("usr/share");
    for (file, place) in [
        (format!("{name}.desktop"), "applications"),
        (format!("{name}.metainfo.xml"), "metainfo"),
    ] {
        copy(&packaging.join(&file), &share.join(place).join(&file))?;
    }
    let icon = format!("{name}.svg");
    let icons = "icons/hicolor/scalable/apps";
    copy(&packaging.join(&icon), &share.join(icons).join(&icon))?;
    let desktop = format!("{name}.desktop");
    symlink(
        Path::new("usr/share/applications").join(&desktop),
        directory.join(&desktop),
    )?;
    for link in [icon.as_str(), ".DirIcon"] {
        symlink(
            Path::new("usr/share").join(icons).join(&icon),
            directory.join(link),
        )?;
    }

    let qt = Qt::find()?;
    let plugin = |name: &str| format!("lib{name}.so");
    for file in PLUGINS {
        let place = directory.join("usr/plugins").join(file);
        copy(&qt.plugins.join(file), &place)?;
        binaries.push(place);
    }
    binaries.extend(modules(
        root,
        application,
        &qt,
        SYSTEM,
        plugin,
        &directory.join("usr/qml"),
    )?);

    let credited = [dependencies.join("lib"), qt.libraries];
    let brought = libraries(&directory.join("usr/lib"), binaries, &credited)?;

    let licences = share.join("licenses");
    credit(root, application, dependencies, SYSTEM, &licences)?;
    let sources = package_licences(&brought, &credited, &licences)?;
    append(&licences.join("sources.txt"), &sources)
}

/// Copies the libraries that these files need and that the system may lack,
/// and has the files look for them there. Gives where they were.
fn libraries(
    into: &Path,
    binaries: Vec<PathBuf>,
    first: &[PathBuf],
) -> anyhow::Result<Vec<PathBuf>> {
    let first = env::join_paths(first)?;
    let mut paths = Vec::new();
    let mut brought = HashSet::new();
    let mut files = VecDeque::from(binaries);
    while let Some(file) = files.pop_front() {
        let listed = output(
            Command::new("ldd")
                .arg(&file)
                .env("LD_LIBRARY_PATH", &first),
        )?;
        let found: HashMap<&str, &str> = listed
            .lines()
            .filter_map(|line| line.trim().split_once(" => "))
            .filter_map(|(name, path)| Some((name, path.split_once(" (")?.0)))
            .collect();
        let needed = output(Command::new("patchelf").arg("--print-needed").arg(&file))?;
        for name in needed.lines().filter(|name| !OFFERED.contains(name)) {
            if !brought.insert(name.to_owned()) {
                continue;
            }
            let path = found.get(name);
            let path = path.with_context(|| format!("{name} is not on this system"))?;
            let library = into.join(name);
            copy(Path::new(path), &library)?;
            paths.push(PathBuf::from(path));
            files.push_back(library);
        }
        let place = way(&file, into).context("a file is out of the directory")?;
        let place = Path::new("$ORIGIN").join(place);
        output(
            Command::new("patchelf")
                .arg("--set-rpath")
                .arg(place)
                .arg(&file),
        )?;
    }
    Ok(paths)
}

/// The way from the directory of `file` to `directory`.
fn way(file: &Path, directory: &Path) -> Option<PathBuf> {
    let from = file.parent()?;
    let common = from.ancestors().find(|it| directory.starts_with(it))?;
    let up = from.strip_prefix(common).ok()?.components().map(|_| "..");
    Some(
        up.collect::<PathBuf>()
            .join(directory.strip_prefix(common).ok()?),
    )
}

/// Copies the licences of the packages of the distribution that these
/// libraries come from, but for those that are `credited` already. Tells where
/// the sources are.
fn package_licences(
    libraries: &[PathBuf],
    credited: &[PathBuf],
    into: &Path,
) -> anyhow::Result<BTreeSet<String>> {
    let mut sources = BTreeSet::new();
    let others = libraries
        .iter()
        .filter(|library| !credited.iter().any(|it| library.starts_with(it)));
    for library in others {
        let library = library.canonicalize()?;
        let owner = output(Command::new("dpkg-query").arg("--search").arg(&library))?;
        let package = owner.split(':').next().unwrap_or_default();
        copy(
            &Path::new("/usr/share/doc").join(package).join("copyright"),
            &into.join(package).join("copyright"),
        )?;
        let format = "https://launchpad.net/ubuntu/+source/${source:Package}/${source:Version}\n";
        let query = ["--show", "--showformat", format, package];
        let address = output(Command::new("dpkg-query").args(query))?;
        let address = address.lines().next().unwrap_or_default();
        sources.insert(format!("{package} {address}"));
    }
    Ok(sources)
}
