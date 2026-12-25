//! What `androiddeployqt` makes the package for Android from: the program for
//! each architecture, the files of the package and how to find Qt.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, bail};
use clap::ValueEnum;
use serde_json::{Map, json};

use super::{Qt, copy, copy_directory, credit, output, packages, version};
use crate::application::Application;

/// Where things are in a Qt. Each architecture is given them, since
/// `androiddeployqt` only assumes them for one.
const DIRECTORIES: [(&str, &str); 5] = [
    ("qtDataDirectory", "."),
    ("qtLibsDirectory", "lib"),
    ("qtLibExecsDirectory", "libexec"),
    ("qtPluginsDirectory", "plugins"),
    ("qtQmlDirectory", "qml"),
];

/// An architecture, by the name that Android gives it.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Abi {
    #[value(name = "arm64-v8a")]
    Arm64,
    #[value(name = "armeabi-v7a")]
    Arm,
    #[value(name = "x86_64")]
    X86,
}

impl Abi {
    fn name(self) -> &'static str {
        match self {
            Self::Arm64 => "arm64-v8a",
            Self::Arm => "armeabi-v7a",
            Self::X86 => "x86_64",
        }
    }

    /// The system, as Rust names it.
    fn system(self) -> &'static str {
        match self {
            Self::Arm64 => "aarch64-linux-android",
            Self::Arm => "armv7-linux-androideabi",
            Self::X86 => "x86_64-linux-android",
        }
    }

    /// The same, as the NDK names it.
    fn triple(self) -> &'static str {
        match self {
            Self::Arm => "arm-linux-androideabi",
            _ => self.system(),
        }
    }
}

/// `dependencies` and `toolchain` have a directory for each of `abis`.
pub fn make(
    root: &Path,
    application: Application,
    abis: &[Abi],
    dependencies: &Path,
    toolchain: &Path,
    directory: &Path,
) -> anyhow::Result<()> {
    if directory.try_exists()? {
        bail!("{} exists already", directory.display());
    }
    let first = abis.first().context("no architecture is given")?;
    let ndk = only_entry(&toolchain.join("sdk/ndk"))?;
    let tools = ndk.join("toolchains/llvm/prebuilt/linux-x86_64");
    // The program is `lib<this>_<architecture>.so` in the package.
    let program = application.name().replace('-', "_");
    let mut architectures = Map::new();
    let mut qts = Map::new();
    for abi in abis {
        let name = abi.name();
        let libraries = directory.join("package/libs").join(name);
        let built = root.join("target").join(abi.system()).join("release");
        let library = (
            format!("lib{program}_android.so"),
            format!("lib{program}_{name}.so"),
        );
        // Android only installs, as files that can run, those with such a name.
        let helpers = application.helpers().iter();
        let helpers = helpers.map(|helper| (helper.to_string(), format!("lib{helper}.so")));
        for (from, to) in [library].into_iter().chain(helpers) {
            let to = libraries.join(to);
            copy(&built.join(from), &to)?;
            output(
                Command::new(tools.join("bin/llvm-strip"))
                    .arg("--strip-unneeded")
                    .arg(&to),
            )?;
        }
        architectures.insert(name.into(), abi.triple().into());
        qts.insert(name.into(), json!(toolchain.join("qt").join(name)));
    }

    let source = directory.join("source");
    copy_directory(&root.join("packaging/android/common"), &source)?;
    let own = application.directory(root);
    copy_directory(&own.join("packaging/android/package"), &source)?;
    copy_directory(&root.join("kit-ui/android"), &source.join("src"))?;
    let system = first.system();
    let libraries = dependencies.join(first.name());
    credit(
        root,
        application,
        &libraries,
        system,
        &source.join("assets/licenses"),
    )?;

    let qt = Qt::find()?;
    let design = packages(root, application.name(), system)?
        .into_iter()
        .find(|it| it.name == "hearth-design")
        .context("the program no longer uses hearth-design")?;
    let number = version(root, application, system)?;
    let mut settings = json!({
        "sdk": toolchain.join("sdk"),
        "sdkBuildToolsRevision": "35.0.0",
        "ndk": ndk,
        "ndk-host": "linux-x86_64",
        "toolchain-prefix": "llvm",
        "tool-prefix": "llvm",
        "useLLVM": true,
        "stdcpp-path": tools.join("sysroot/usr/lib"),
        "architectures": architectures,
        "qt": qts,
        "application-binary": program,
        "android-package-source-directory": source,
        "android-min-sdk-version": "28",
        "android-target-sdk-version": "35",
        "android-version-name": number,
        "android-version-code": code(&number)?.to_string(),
        "qml-root-path": [application.directory(root).join("qml"), root.join("kit-ui/qml"), design.directory().join("qml")],
        "qml-importscanner-binary": qt.tools.join("qmlimportscanner"),
        "rcc-binary": qt.tools.join("rcc"),
    });
    for (key, place) in DIRECTORIES {
        settings[key] = abis.iter().map(|abi| (abi.name(), place)).collect();
    }
    let file = File::create(directory.join("settings.json"))?;
    serde_json::to_writer_pretty(file, &settings)?;
    Ok(())
}

/// The number of a version: Android refuses to replace one with a lower number.
fn code(version: &str) -> anyhow::Result<u32> {
    let mut code = 0;
    for part in version.split('.') {
        let part: u32 = part
            .parse()
            .with_context(|| format!("Android needs a version of numbers alone, not {version}"))?;
        code = code * 1000 + part;
    }
    Ok(code + 1)
}

fn only_entry(directory: &Path) -> anyhow::Result<PathBuf> {
    let mut entries =
        fs::read_dir(directory).with_context(|| format!("cannot read {}", directory.display()))?;
    let entry = entries.next().context("the directory is empty")??;
    Ok(entry.path())
}
