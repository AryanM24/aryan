//! `aryan` - the Aryan compiler driver.
//!
//! Pipeline:  source --lexer--> tokens --parser--> AST --codegen--> C --clang -O2--> native binary

mod ast;
mod codegen;
mod error;
mod lexer;
mod parser;
mod types;

use std::path::{Path, PathBuf};
use std::process::{exit, Command};
use std::time::Instant;

const USAGE: &str = "aryan 1.0 - a terse, fast, data-crunching language

usage:
  aryan <file.ary> [args]          compile + run
  aryan run   <file.ary> [args]    compile + run
  aryan build <file.ary> [-o out]  compile to a native binary
  aryan emit  <file.ary>           print the generated C
  aryan check <file.ary>           only type-check
  aryan -e '<code>'                run a one-liner, e.g. aryan -e 'shout(sum((1..=100)^2))'
  aryan version

env:
  ARYAN_CC      C compiler to use (default: clang if installed, else cc)
  ARYAN_CFLAGS  extra flags for the C compiler (e.g. \"-march=native\")
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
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
    let c_code = match parser::parse(&src).and_then(|p| codegen::compile(&p)) {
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
            cc(&c_code, &out);
            eprintln!("✨ built {} (aryan: {front:.1?}, C compiler: {:.1?})", out.display(), t1.elapsed());
        }
        _ => {
            let out = std::env::temp_dir().join(format!("aryan-run-{}", std::process::id()));
            cc(&c_code, &out);
            let status = Command::new(&out).args(&rest).status();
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

/// Hand the generated C to the system C compiler.
fn cc(c_code: &str, out: &Path) {
    let c_file = std::env::temp_dir().join(format!("aryan-{}.c", std::process::id()));
    std::fs::write(&c_file, c_code).expect("can't write temp file");
    // clang shares Rust's LLVM backend, so prefer it when it's installed
    let compiler = std::env::var("ARYAN_CC").unwrap_or_else(|_| {
        let has_clang = Command::new("clang").arg("--version").output().is_ok_and(|o| o.status.success());
        if has_clang { "clang".into() } else { "cc".into() }
    });
    let extra = std::env::var("ARYAN_CFLAGS").unwrap_or_default();
    let result = Command::new(&compiler)
        .args(["-std=gnu11", "-O2", "-fwrapv", "-w", "-o"])
        .arg(out)
        .arg(&c_file)
        .arg("-lm")
        .args(extra.split_whitespace())
        .output();
    let _ = std::fs::remove_file(&c_file);
    match result {
        Ok(o) if o.status.success() => {}
        Ok(o) => {
            eprintln!("aryan made C code that `{compiler}` rejected - that's an aryan bug, please report it!");
            eprintln!("{}", String::from_utf8_lossy(&o.stderr));
            exit(3);
        }
        Err(e) => {
            eprintln!("couldn't run the C compiler `{compiler}`: {e}\nset ARYAN_CC to a working C compiler (clang or gcc)");
            exit(3);
        }
    }
}
