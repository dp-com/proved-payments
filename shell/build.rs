// Links the shell against the Lean core.
// Run `lake build ProvedPayments:static` in the repository root first.
use std::{env, path::PathBuf, process::Command};

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .parent()
        .unwrap()
        .to_path_buf();
    let core = root.join(".lake/build/lib");
    let lib = core.join("libProvedPayments_ProvedPayments.a");
    assert!(
        lib.exists(),
        "Lean core not built: run `lake build ProvedPayments:static` in {}",
        root.display()
    );

    let out = Command::new("lean")
        .arg("--print-prefix")
        .current_dir(&root)
        .output()
        .expect("`lean` must be on PATH");
    let lean_lib = PathBuf::from(String::from_utf8(out.stdout).unwrap().trim()).join("lib/lean");

    // Compile the reference-counting shim against Lean's C header.
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let include = lean_lib.parent().unwrap().parent().unwrap().join("include");
    let obj = out_dir.join("shim.o");
    let ok = Command::new("cc")
        .args(["-c", "-O2", "-fPIC", "shim.c", "-I"])
        .arg(&include)
        .arg("-o")
        .arg(&obj)
        .status()
        .expect("a C compiler (`cc`) is required")
        .success();
    assert!(ok, "compiling shim.c failed");
    let ok = Command::new("ar")
        .arg("crs")
        .arg(out_dir.join("libppshim.a"))
        .arg(&obj)
        .status()
        .expect("`ar` is required")
        .success();
    assert!(ok, "archiving shim.o failed");
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=ppshim");
    println!("cargo:rerun-if-changed=shim.c");

    println!("cargo:rustc-link-search=native={}", core.display());
    println!("cargo:rustc-link-lib=static=ProvedPayments_ProvedPayments");
    // Link the Lean runtime and standard library statically, so the program
    // runs on a machine without Lean. Only the parts the core uses are kept.
    let toolchain_lib = lean_lib.parent().unwrap();
    println!("cargo:rustc-link-search=native={}", lean_lib.display());
    println!("cargo:rustc-link-search=native={}", toolchain_lib.display());
    println!("cargo:rustc-link-arg=-Wl,--start-group");
    for name in ["Init", "leanrt"] {
        println!("cargo:rustc-link-arg={}", lean_lib.join(format!("lib{name}.a")).display());
    }
    println!("cargo:rustc-link-arg=-Wl,--end-group");
    for name in ["c++", "c++abi", "gmp", "uv"] {
        println!("cargo:rustc-link-arg={}", toolchain_lib.join(format!("lib{name}.a")).display());
    }
    println!("cargo:rerun-if-changed={}", lib.display());
}
