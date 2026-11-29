//! `aryan` - the Aryan compiler driver.
//!
//! Pipeline:  source --lexer--> tokens --parser--> AST --codegen--> C --clang -O2--> native binary

mod ast;
mod codegen;
mod error;
mod lexer;
mod parser;
mod repl;
mod types;

use std::path::{Path, PathBuf};
use std::process::{exit, Command};
use std::time::Instant;

const USAGE: &str = "aryan 1.1 - a terse, fast, data-crunching language

usage:
  aryan <file.ary> [args]          compile + run
  aryan run   <file.ary> [args]    compile + run
  aryan build <file.ary> [-o out]  compile to a native binary
  aryan emit  <file.ary>           print the generated C
  aryan check <file.ary>           only type-check
  aryan -e '<code>'                run a one-liner, e.g. aryan -e 'shout(sum((1..=100)^2))'
  aryan repl                       interactive prompt
  aryan version

flags:
  --safe    build with AddressSanitizer + UndefinedBehaviorSanitizer, so any memory
            error or undefined behaviour in the generated program aborts loudly

env:
  ARYAN_CC      C compiler to use (default: clang if installed, else cc)
  ARYAN_CFLAGS  extra flags for the C compiler (e.g. \"-march=native\")
";

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // `--safe` can go anywhere before the file's own arguments
    let mut safe = false;
    if let Some(i) = args.iter().take(3).position(|a| a == "--safe") {
        args.remove(i);
        safe = true;
    }
    let Some(first) = args.first() else {
        eprint!("{USAGE}");
        exit(2);
    };
    let (cmd, file, rest): (&str, String, Vec<String>) = match first.as_str() {
        "version" | "--version" | "-V" => {
            println!("aryan {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        "help" | "--help" | "-h" => {
            print!("{USAGE}");
            return;
        }
        "repl" => {
            repl::run(safe);
            return;
        }
        "-e" => {
            let Some(code) = args.get(1) else {
                eprintln!("usage: aryan -e '<code>'");
                exit(2);
            };
            ("eval", code.clone(), args[2..].to_vec())
        }
        "run" | "build" | "emit" | "check" => {
            let Some(f) = args.get(1) else {
                eprint!("{USAGE}");
                exit(2);
            };
            (first.as_str(), f.clone(), args[2..].to_vec())
        }
        f => ("run", f.to_string(), args[1..].to_vec()),
    };

    let (src, shown) = if cmd == "eval" {
        (file.clone(), "<-e>".to_string())
    } else {
        let src = std::fs::read_to_string(&file).unwrap_or_else(|e| {
            eprintln!("can't read `{file}`: {e}");
            exit(2)
        });
        (src, file.clone())
    };

    let t0 = Instant::now();
    let c_code = match compile_source(&src) {
        Ok(c) => c,
        Err(e) => {
            eprint!("{}", e.render(&shown, &src));
            exit(1)
        }
    };
    let front = t0.elapsed();

    match cmd {
        "check" => eprintln!("✨ looks good ({front:.2?})"),
        "emit" => print!("{c_code}"),
        "build" => {
            let out = rest
                .iter()
                .position(|a| a == "-o")
                .and_then(|i| rest.get(i + 1))
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(Path::new(&file).file_stem().unwrap()));
            let t1 = Instant::now();
            if let Err(msg) = cc(&c_code, &out, safe) {
                eprintln!("{msg}");
                exit(3);
            }
            let mode = if safe { ", sanitizers on" } else { "" };
            eprintln!("✨ built {} (aryan: {front:.1?}, C compiler: {:.1?}{mode})", out.display(), t1.elapsed());
        }
        _ => {
            let out = temp_path("run");
            if let Err(msg) = cc(&c_code, &out, safe) {
                eprintln!("{msg}");
                exit(3);
            }
            let status = sanitizer_env(Command::new(&out).args(&rest), safe).status();
            let _ = std::fs::remove_file(&out);
            match status {
                Ok(s) => exit(s.code().unwrap_or(1)),
                Err(e) => {
                    eprintln!("couldn't start the program: {e}");
                    exit(1)
                }
            }
        }
    }
}

pub fn compile_source(src: &str) -> Result<String, error::AryanError> {
    parser::parse(src).and_then(|p| codegen::compile(&p))
}

pub fn temp_path(kind: &str) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("aryan-{kind}-{}-{n}", std::process::id()))
}

/// Memory is intentionally never freed in v1, so leak reports would only be noise.
pub fn sanitizer_env(cmd: &mut Command, safe: bool) -> &mut Command {
    if safe {
        cmd.env("ASAN_OPTIONS", "detect_leaks=0:abort_on_error=0")
            .env("UBSAN_OPTIONS", "print_stacktrace=1:halt_on_error=1");
    }
    cmd
}

/// Hand the generated C to the system C compiler.
pub fn cc(c_code: &str, out: &Path, safe: bool) -> Result<(), String> {
    let c_file = temp_path("src").with_extension("c");
    std::fs::write(&c_file, c_code).map_err(|e| format!("can't write temp file: {e}"))?;
    // clang shares Rust's LLVM backend, so prefer it when it's installed.
    // In --safe mode, fall back to other compilers if one lacks the sanitizer runtime.
    let candidates: Vec<String> = match std::env::var("ARYAN_CC") {
        Ok(c) => vec![c],
        Err(_) if safe => vec!["clang".into(), "gcc".into(), "cc".into()],
        Err(_) => {
            let has_clang = Command::new("clang").arg("--version").output().is_ok_and(|o| o.status.success());
            vec![if has_clang { "clang".into() } else { "cc".into() }]
        }
    };
    let extra = std::env::var("ARYAN_CFLAGS").unwrap_or_default();
    let mut last_err = String::new();
    for compiler in &candidates {
        let mut cmd = Command::new(compiler);
        cmd.args(["-std=gnu11", "-fwrapv", "-w"]);
        if safe {
            cmd.args(["-O1", "-g", "-fno-omit-frame-pointer", "-fsanitize=address,undefined,float-cast-overflow", "-fno-sanitize-recover=all"]);
        } else {
            cmd.arg("-O2");
        }
        let result = cmd.arg("-o").arg(out).arg(&c_file).arg("-lm").args(extra.split_whitespace()).output();
        match result {
            Ok(o) if o.status.success() => {
                let _ = std::fs::remove_file(&c_file);
                return Ok(());
            }
            Ok(o) => {
                let stderr = String::from_utf8_lossy(&o.stderr).to_string();
                let sanitizer_missing = safe && (stderr.contains("libclang_rt") || stderr.contains("asan") || stderr.contains("ubsan"));
                last_err = if sanitizer_missing {
                    format!("`{compiler}` can't build with sanitizers here:\n{stderr}")
                } else {
                    format!("aryan made C code that `{compiler}` rejected - that's an aryan bug, please report it!\n{stderr}")
                };
                if !sanitizer_missing {
                    break;
                }
            }
            Err(e) => last_err = format!("couldn't run the C compiler `{compiler}`: {e}\nset ARYAN_CC to a working C compiler (clang or gcc)"),
        }
    }
    let _ = std::fs::remove_file(&c_file);
    if safe {
        last_err += "\nno installed C compiler could build with sanitizers (on Linux, `apt install gcc` usually includes them)";
    }
    Err(last_err)
}
