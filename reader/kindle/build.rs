//! Builds FBInk, which knows how the screen of each Kindle is refreshed, into the
//! program. `packaging/kindle/dependencies.sh` fetches it.

use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo::rerun-if-changed=src/kindle/screen.c");
    println!("cargo::rerun-if-env-changed=FBINK_SOURCE");
    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("arm") {
        return;
    }
    let Some(fbink) = env::var_os("FBINK_SOURCE").map(PathBuf::from) else {
        println!("cargo::error=FBINK_SOURCE does not tell where the source of FBInk is");
        return;
    };
    let sources = ["fbink.c", "cutef8/utf8.c", "cutef8/dfa.c"];
    cc::Build::new()
        .files(sources.map(|name| fbink.join(name)))
        .define("_GNU_SOURCE", None)
        .define("FBINK_FOR_KINDLE", None)
        .define("FBINK_MINIMAL", None)
        .define("FBINK_VERSION", "\"hearth\"")
        .warnings(false)
        .compile("fbink");
    cc::Build::new()
        .file("src/kindle/screen.c")
        .include(&fbink)
        .define("FBINK_FOR_KINDLE", None)
        .compile("screen");
}
