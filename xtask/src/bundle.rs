//! Puts the program in a directory with the libraries, the plugins of Qt and
//! the licences that go with it. Nothing in it depends on where it is.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::fs::File;
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use anyhow::{Context, bail};
use serde::Deserialize;

use crate::PROGRAM;

/// What `qmlimportscanner` tells of a module.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Import {
    /// `None` for those that are in the program.
    path: Option<PathBuf>,
    relative_path: Option<PathBuf>,
    plugin: Option<String>,
}

/// What a system has already: the list that Hearth promises to the programs it
/// runs (its ADR 0041), which a recent desktop has too. These match the drivers
/// and the services of the system, so they are never brought.
const OFFERED: &[&str] = &[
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

pub fn make(root: &Path, dependencies: &Path, directory: &Path) -> anyhow::Result<()> {
    if directory.try_exists()? {
        bail!("{} exists already", directory.display());
    }
    let packaging = root.join("packaging/linux");
    let program = directory.join("usr/bin").join(PROGRAM);
    copy(&root.join("target/release").join(PROGRAM), &program)?;
    output(Command::new("strip").arg("--strip-debug").arg(&program))?;
    copy(
        &packaging.join("qt.conf"),
        &program.with_file_name("qt.conf"),
    )?;
    symlink(Path::new("usr/bin").join(PROGRAM), directory.join("AppRun"))?;

    let share = directory.join("usr/share");
    for (file, place) in [
        (format!("{PROGRAM}.desktop"), "applications"),
        (format!("{PROGRAM}.metainfo.xml"), "metainfo"),
    ] {
        copy(&packaging.join(&file), &share.join(place).join(&file))?;
    }
    let icon = format!("{PROGRAM}.svg");
    let icons = "icons/hicolor/scalable/apps";
    copy(&packaging.join(&icon), &share.join(icons).join(&icon))?;
    let desktop = format!("{PROGRAM}.desktop");
    symlink(
        Path::new("usr/share/applications").join(&desktop),
        directory.join(&desktop),
    )?;
    for name in [icon.as_str(), ".DirIcon"] {
        symlink(
            Path::new("usr/share").join(icons).join(&icon),
            directory.join(name),
        )?;
    }

    let qt = Qt::find()?;
    let mut binaries = vec![program];
    for plugin in PLUGINS {
        let place = directory.join("usr/plugins").join(plugin);
        copy(&qt.plugins.join(plugin), &place)?;
        binaries.push(place);
    }
    binaries.extend(modules(root, &qt, &directory.join("usr/qml"))?);

    let credited = [dependencies.join("lib"), qt.libraries];
    let brought = libraries(&directory.join("usr/lib"), binaries, &credited)?;

    let licences = share.join("licenses");
    copy_directory(&dependencies.join("share/licenses"), &licences)?;
    let mut sources = package_licences(&brought, &credited, &licences)?;
    sources.extend(crate_licences(root, &licences.join("crates"))?);
    append(&licences.join("sources.txt"), &sources)?;
    let own = licences.join(PROGRAM);
    copy(&root.join("LICENSE"), &own.join("LICENSE"))?;
    notices(&root.join("assets"), &own)
}

struct Qt {
    libraries: PathBuf,
    plugins: PathBuf,
    modules: PathBuf,
    tools: PathBuf,
}

impl Qt {
    fn find() -> anyhow::Result<Self> {
        let qmake = env::var_os("QMAKE").unwrap_or_else(|| "qmake6".into());
        let told = output(Command::new(qmake).arg("-query"))?;
        let path = |name: &str| {
            let mut lines = told.lines().filter_map(|line| line.split_once(':'));
            let path = lines.find(|(key, _)| *key == name);
            let (_, path) = path.with_context(|| format!("qmake does not tell {name}"))?;
            anyhow::Ok(PathBuf::from(path))
        };
        Ok(Self {
            libraries: path("QT_INSTALL_LIBS")?,
            plugins: path("QT_INSTALL_PLUGINS")?,
            modules: path("QT_INSTALL_QML")?,
            tools: path("QT_INSTALL_LIBEXECS")?,
        })
    }
}

/// Copies the QML modules that the interface imports, and gives their plugins.
fn modules(root: &Path, qt: &Qt, into: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let design = packages(root)?
        .into_iter()
        .find(|it| it.name == "hearth-design")
        .context("the program no longer uses hearth-design")?;
    let mut scanner = Command::new(qt.tools.join("qmlimportscanner"));
    scanner.arg("-rootPath").arg(root.join("qml"));
    scanner.arg("-rootPath").arg(design.directory().join("qml"));
    scanner.arg("-importPath").arg(&qt.modules);
    let imports: Vec<Import> = serde_json::from_str(&output(&mut scanner)?)?;
    let mut plugins = Vec::new();
    for import in imports {
        let (Some(from), Some(place)) = (import.path, import.relative_path) else {
            continue;
        };
        let place = into.join(place);
        copy(&from.join("qmldir"), &place.join("qmldir"))?;
        if let Some(plugin) = import.plugin {
            let file = format!("lib{plugin}.so");
            copy(&from.join(&file), &place.join(&file))?;
            plugins.push(place.join(file));
        }
    }
    Ok(plugins)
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

/// Copies the notices of the crates that the program is made of. Tells where
/// their sources are.
fn crate_licences(root: &Path, into: &Path) -> anyhow::Result<BTreeSet<String>> {
    let mut sources = BTreeSet::new();
    for package in packages(root)? {
        let Package { name, version, .. } = &package;
        notices(package.directory(), &into.join(format!("{name}-{version}")))?;
        let source = package.source.as_deref().unwrap_or_default();
        let address = match source.strip_prefix("git+") {
            Some(repository) => repository.to_owned(),
            None => format!("https://crates.io/crates/{name}/{version}"),
        };
        sources.insert(format!("{name} {address}"));
    }
    Ok(sources)
}

fn append(file: &Path, lines: &BTreeSet<String>) -> anyhow::Result<()> {
    let mut file = File::options().append(true).open(file)?;
    for line in lines {
        writeln!(file, "{line}")?;
    }
    Ok(())
}

fn notices(from: &Path, into: &Path) -> anyhow::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let lowercase = name.to_string_lossy().to_ascii_lowercase();
        let is_notice = [
            "licen",
            "copying",
            "copyright",
            "notice",
            "unlicense",
            "ofl",
        ]
        .iter()
        .any(|start| lowercase.starts_with(start));
        if entry.file_type()?.is_dir() {
            notices(&entry.path(), &into.join(name))?;
        } else if is_notice {
            copy(&entry.path(), &into.join(name))?;
        }
    }
    Ok(())
}

/// What `cargo metadata` tells.
#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    resolve: Resolve,
}

#[derive(Clone, Deserialize)]
struct Package {
    id: String,
    name: String,
    version: String,
    /// `None` for a crate of this repository.
    source: Option<String>,
    manifest_path: PathBuf,
}

impl Package {
    fn directory(&self) -> &Path {
        self.manifest_path.parent().unwrap_or(&self.manifest_path)
    }
}

#[derive(Deserialize)]
struct Resolve {
    nodes: Vec<Node>,
}

#[derive(Deserialize)]
struct Node {
    id: String,
    deps: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    pkg: String,
    dep_kinds: Vec<DependencyKind>,
}

#[derive(Deserialize)]
struct DependencyKind {
    kind: Option<String>,
}

/// The crates that the program is made of.
fn packages(root: &Path) -> anyhow::Result<Vec<Package>> {
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut metadata = Command::new(cargo);
    metadata
        .current_dir(root)
        .args(["metadata", "--locked", "--format-version", "1"])
        .args(["--filter-platform", "x86_64-unknown-linux-gnu"]);
    let metadata: Metadata = serde_json::from_str(&output(&mut metadata)?)?;
    let nodes: HashMap<&str, &Node> = metadata
        .resolve
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node))
        .collect();
    let program = metadata.packages.iter().find(|it| it.name == PROGRAM);
    let mut next = vec![program.context("the program has no package")?.id.as_str()];
    let mut used = HashSet::new();
    while let Some(id) = next.pop() {
        if used.insert(id) {
            let node = nodes.get(id).context("a crate is not resolved")?;
            // Those of a build or of the tests have a kind.
            let deps = node
                .deps
                .iter()
                .filter(|it| it.dep_kinds.iter().any(|it| it.kind.is_none()));
            next.extend(deps.map(|it| it.pkg.as_str()));
        }
    }
    let packages = metadata.packages.iter();
    Ok(packages
        .filter(|it| used.contains(it.id.as_str()) && it.source.is_some())
        .cloned()
        .collect())
}

fn output(command: &mut Command) -> anyhow::Result<String> {
    let output = command
        .output()
        .with_context(|| format!("cannot run {command:?}"))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        bail!("{command:?} failed: {error}");
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn copy(from: &Path, to: &Path) -> anyhow::Result<()> {
    if let Some(directory) = to.parent() {
        fs::create_dir_all(directory)?;
    }
    fs::copy(from, to).with_context(|| format!("cannot copy {}", from.display()))?;
    Ok(())
}

fn copy_directory(from: &Path, to: &Path) -> anyhow::Result<()> {
    let entries = fs::read_dir(from).with_context(|| format!("cannot read {}", from.display()))?;
    for entry in entries {
        let entry = entry?;
        let place = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_directory(&entry.path(), &place)?;
        } else {
            copy(&entry.path(), &place)?;
        }
    }
    Ok(())
}
