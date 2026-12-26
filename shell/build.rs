// Links the shell against the Lean core.
// Run `lake build ProvedPayments:static` in the repository root first.
//
// The Lean runtime and standard library are linked in statically, so the
// program runs on a machine without Lean. Only the parts the core uses are
// kept.
//
// The C compiler and archiver are `cc` and `ar`, or what the environment
// variables CC and AR name.
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    let target = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .parent()
        .unwrap()
        .to_path_buf();
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    // The core, as built by Lake. Its file name differs between systems.
    let core_dir = root.join(".lake/build/lib");
    let core = fs::read_dir(&core_dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            name.contains("ProvedPayments") && name.ends_with(".a")
        });
    let Some(core) = core else {
        panic!("Lean core not built: run `lake build ProvedPayments:static` in {}", root.display());
    };
    fs::copy(&core, out_dir.join("libppcore.a")).expect("copying the core");

    let out = Command::new("lean")
        .arg("--print-prefix")
        .current_dir(&root)
        .output()
        .expect("`lean` must be on PATH");
    let prefix = PathBuf::from(String::from_utf8(out.stdout).unwrap().trim());
    let toolchain_lib = prefix.join("lib");
    let lean_lib = toolchain_lib.join("lean");

    // Compile the shim against Lean's C header.
    let cc = env::var("CC").unwrap_or("cc".into());
    let ar = env::var("AR").unwrap_or("ar".into());
    let obj = out_dir.join("shim.o");
    let mut compile = Command::new(&cc);
    compile.args(["-c", "-O2", "shim.c", "-I"]).arg(prefix.join("include")).arg("-o").arg(&obj);
    if target != "windows" {
        compile.arg("-fPIC");
    }
    let ok = compile.status().unwrap_or_else(|_| panic!("a C compiler (`{cc}`) is required")).success();
    assert!(ok, "compiling shim.c failed");
    let ok = Command::new(&ar)
        .arg("crs")
        .arg(out_dir.join("libppshim.a"))
        .arg(&obj)
        .status()
        .unwrap_or_else(|_| panic!("`{ar}` is required"))
        .success();
    assert!(ok, "archiving shim.o failed");
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=ppshim");
    println!("cargo:rustc-link-lib=static=ppcore");
    println!("cargo:rerun-if-changed=shim.c");
    println!("cargo:rerun-if-changed={}", core.display());
    println!("cargo:rerun-if-env-changed=CC");
    println!("cargo:rerun-if-env-changed=AR");

    // `Init` and `leanrt` refer to each other. The GNU-style linkers need to
    // be told; Apple's linker resolves this by itself.
    let group = target != "macos";
    if group {
        println!("cargo:rustc-link-arg=-Wl,--start-group");
    }
    for name in ["Init", "leanrt"] {
        println!("cargo:rustc-link-arg={}", lean_lib.join(format!("lib{name}.a")).display());
    }
    if group {
        println!("cargo:rustc-link-arg=-Wl,--end-group");
    }
    // Libraries the Lean runtime needs. The toolchain's own copy is used
    // where it ships one, else the system's.
    let mut needs = vec!["c++", "c++abi", "gmp", "uv"];
    if target == "windows" {
        needs.extend(["pthread", "icu"]);
    }
    for name in needs {
        let file = [&toolchain_lib, &lean_lib]
            .iter()
            .map(|dir| dir.join(format!("lib{name}.a")))
            .find(|f| f.exists());
        match file {
            Some(f) => println!("cargo:rustc-link-arg={}", f.display()),
            None => println!("cargo:rustc-link-arg=-l{name}"),
        }
    }
    if target == "windows" {
        for name in [
            "psapi", "user32", "advapi32", "iphlpapi", "userenv", "ws2_32", "dbghelp", "ole32",
            "shell32", "bcrypt",
        ] {
            println!("cargo:rustc-link-arg=-l{name}");
        }
        // Lean code can recurse deeply; give the program a 16 MB stack.
        println!("cargo:rustc-link-arg-bins=-Wl,--stack,16777216");
    }
}
