//! Puts the libraries it needs beside the program, where it looks for them.

use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN");
    }
    // …/release/build/sajilo-listener-<hash>/out
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets it"));
    let beside = out.ancestors().nth(3).expect("cargo's folders");
    // Neither is there on a Mac, where all of it is in the program.
    for from in [
        "DEP_TRANSCRIBE_CPP_RUNTIME_DIR",
        "DEP_TRANSCRIBE_CPP_MODULE_DIR",
    ] {
        println!("cargo:rerun-if-env-changed={from}");
        if let Some(from) = env::var_os(from) {
            assert!(
                copy_libraries(Path::new(&from), beside) > 0,
                "no libraries in {}",
                Path::new(&from).display()
            );
        }
    }
}

/// Links become files: an installer may not keep them.
fn copy_libraries(from: &Path, to: &Path) -> usize {
    fs::read_dir(from)
        .unwrap_or_else(|error| panic!("{}: {error}", from.display()))
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| {
            let is = |ending| Path::new(name).extension().is_some_and(|it| it == ending);
            is("dll") || is("so") || name.contains(".so.")
        })
        .inspect(|name| {
            fs::copy(from.join(name), to.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        })
        .count()
}
