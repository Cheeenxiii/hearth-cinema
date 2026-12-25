//! Gathers what a package holds: the program, the libraries, the plugins of Qt
//! and the licences.

pub mod android;
pub mod kindle;
pub mod linux;
pub mod windows;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use anyhow::{Context, bail};
use serde::Deserialize;

use crate::application::Application;

/// What `qmlimportscanner` tells of a module.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Import {
    /// `None` for those that are in the program.
    path: Option<PathBuf>,
    relative_path: Option<PathBuf>,
    plugin: Option<String>,
}

struct Qt {
    libraries: PathBuf,
    programs: PathBuf,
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
            programs: path("QT_INSTALL_BINS")?,
            plugins: path("QT_INSTALL_PLUGINS")?,
            modules: path("QT_INSTALL_QML")?,
            tools: path("QT_HOST_LIBEXECS")?,
        })
    }
}

/// Copies the QML modules that the interface imports, and gives their plugins.
/// `library` tells the file of one from its name.
fn modules(
    root: &Path,
    application: Application,
    qt: &Qt,
    system: &str,
    library: impl Fn(&str) -> String,
    into: &Path,
) -> anyhow::Result<Vec<PathBuf>> {
    let design = packages(root, application.name(), system)?
        .into_iter()
        .find(|it| it.name == "hearth-design")
        .context("the program no longer uses hearth-design")?;
    let mut scanner = Command::new(qt.tools.join("qmlimportscanner"));
    let own = application.directory(root).join("qml");
    scanner.arg("-rootPath").arg(own);
    scanner.arg("-rootPath").arg(root.join("kit-ui/qml"));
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
            let file = library(&plugin);
            copy(&from.join(&file), &place.join(&file))?;
            plugins.push(place.join(file));
        }
    }
    Ok(plugins)
}

/// Gathers in `into` the licences of the program and of what was built for it,
/// with the list of the sources.
fn credit(
    root: &Path,
    application: Application,
    dependencies: &Path,
    system: &str,
    into: &Path,
) -> anyhow::Result<()> {
    copy_directory(&dependencies.join("share/licenses"), into)?;
    let sources = crate_licences(root, application.name(), system, &into.join("crates"))?;
    append(&into.join("sources.txt"), &sources)?;
    let own = into.join(application.name());
    copy(&root.join("LICENSE"), &own.join("LICENSE"))?;
    if let Some(assets) = application.assets(root) {
        notices(&assets, &own)?;
    }
    notices(&root.join("kit-ui/assets"), &own)
}

/// Copies the notices of the crates that a program is made of. Tells where
/// their sources are.
fn crate_licences(
    root: &Path,
    program: &str,
    system: &str,
    into: &Path,
) -> anyhow::Result<BTreeSet<String>> {
    let mut sources = BTreeSet::new();
    for package in packages(root, program, system)? {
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
    let mut file = File::options().append(true).create(true).open(file)?;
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

fn metadata(root: &Path, system: &str) -> anyhow::Result<Metadata> {
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut metadata = Command::new(cargo);
    metadata
        .current_dir(root)
        .args(["metadata", "--locked", "--format-version", "1"])
        .args(["--filter-platform", system]);
    Ok(serde_json::from_str(&output(&mut metadata)?)?)
}

/// The version of the application.
fn version(root: &Path, application: Application, system: &str) -> anyhow::Result<String> {
    let packages = metadata(root, system)?.packages;
    let mut packages = packages.into_iter();
    let program = packages.find(|it| it.name == application.name());
    Ok(program.context("the program has no package")?.version)
}

/// The crates that a program is made of.
fn packages(root: &Path, program: &str, system: &str) -> anyhow::Result<Vec<Package>> {
    let metadata = metadata(root, system)?;
    let nodes: HashMap<&str, &Node> = metadata
        .resolve
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node))
        .collect();
    let mut packages = metadata.packages.iter();
    let program = packages.find(|it| it.name == program);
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
